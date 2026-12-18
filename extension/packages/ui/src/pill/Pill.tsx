import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, type CSSProperties, type HTMLAttributes, type ReactNode } from "react";
import { CAP_H, CELLS, HEX, LATTICE_X, PITCH, PillModel, cellPos, rmsFromLevel, type PillState } from "./model";
import { resolvePalette, type PillThemeId } from "./theme";

/* The Voicio pill: ink capsule, honeycomb of 37 cells that react to the mic, live words inside the capsule.
   One canvas paints the capsule body, glow, rim light, ripple rings and the cells (pixel-exact at any devicePixelRatio);
   the words are real DOM text (so RTL, CJK and Hindi shape correctly and wrap instead of being cut).
   The animation loop runs only while this component is mounted and the tab is visible. */

const PAD = 34, LINE = 18, PAD_L = 52, MIN_W = 190, MIN_W_LABEL = 112;

export interface PillTheme { id: PillThemeId; hue: number; dark: boolean }
export interface PillProps {
  state: PillState;
  /** Live words (listening). The last `unsettled` ones start dim and settle bright. */
  words?: string[];
  unsettled?: number;
  /** Shown instead of words in every state that is not listening-with-words. */
  label?: ReactNode;
  /** The mic level exactly as the offscreen document sends it (0..1, (dB + 60) / 45). Read every frame; no re-render needed. */
  levelRef?: { current: number };
  theme: PillTheme;
  maxWidth?: number;
  /** Which edge stays put when the capsule grows to a second line. */
  anchor?: "bottom" | "top";
  /** Buttons at the right edge of the capsule. */
  actions?: ReactNode;
  reduced?: boolean;
  /** Attributes for the capsule element (role, tabIndex, aria-label, pointer and key handlers). */
  capProps?: HTMLAttributes<HTMLDivElement>;
  /** Changes whenever `label` changes in a way a string cannot show (a count inside a node). */
  contentKey?: string;
}

const tone = (s: PillState) => (s === "done" || s === "info" ? "lime" : s === "working" || s === "warn" ? "amber" : s === "error" ? "coral" : "text");

export function Pill({ state, words = [], unsettled = 3, label, levelRef, theme, maxWidth = 340, anchor = "bottom", actions, reduced, capProps, contentKey }: PillProps) {
  const reduce = reduced ?? (typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches);
  const pal = useMemo(() => resolvePalette(theme.id, theme.hue, theme.dark), [theme.id, theme.hue, theme.dark]);
  const cv = useRef<HTMLCanvasElement>(null), cap = useRef<HTMLDivElement>(null), txt = useRef<HTMLDivElement>(null), line = useRef<HTMLDivElement>(null);
  const meas = useRef<HTMLSpanElement>(null), act = useRef<HTMLDivElement>(null), caret = useRef<HTMLSpanElement>(null);
  const live = useRef({ state, words, reduce, maxWidth, anchor, levelRef, pal });
  live.current = { state, words, reduce, maxWidth, anchor, levelRef, pal };
  const model = useRef<PillModel | null>(null);
  model.current ??= new PillModel(pal, reduce);
  const wake = useRef<() => void>(() => {});
  const showWords = state === "listening" && words.length > 0;
  const key = (showWords ? words.join(" ") : (typeof label === "string" ? label : "") + (contentKey ?? "")) + "|" + state;

  // Layout targets (measured after every content change; the loop eases toward them).
  const target = useRef({ w: MIN_W, h: CAP_H, room: MIN_W - PAD_L - 14, lines: 1 });
  useLayoutEffect(() => {
    const m = model.current!;
    m.reduced = reduce; m.setPalette(pal); m.setState(state);
    const textW = meas.current ? meas.current.getBoundingClientRect().width : 0;
    const actW = act.current ? act.current.getBoundingClientRect().width : 0;
    const rightPad = actW ? actW + 10 : 14;
    const min = showWords || state === "listening" || state === "warming" ? MIN_W : MIN_W_LABEL;
    const maxW = Math.min(maxWidth, Math.max(min, window.innerWidth - 24));
    const w = Math.min(maxW, Math.max(min, PAD_L + textW + 6 + rightPad));
    const room = Math.max(40, w - PAD_L - rightPad);
    const ln = line.current;
    let lines = 1;
    if (ln) {
      ln.style.width = `${room}px`;
      if (caret.current) caret.current.style.transform = "none"; // its old position must not count as text height
      lines = Math.max(1, Math.round(ln.scrollHeight / LINE));
    }
    target.current = { w, h: lines > 1 ? CAP_H + LINE * (Math.min(lines, 2) - 1) : CAP_H, room, lines };
    wake.current();
  }, [key, state, pal, maxWidth, reduce, !!actions]);

  useEffect(() => {
    const canvas = cv.current!, ctx = canvas.getContext("2d");
    if (!ctx) return;
    const m = model.current!;
    let skip = false, dpr = 0, CW = 0, CH = 0, raf = 0, last = performance.now(), W = target.current.w, H = target.current.h, scrollY = 0, caretX = 0, caretY = 0, idleAt = 0, vw = -1;
    const ripples: number[] = [];
    let lastLv = -1;
    const size = () => {
      const maxW = Math.min(live.current.maxWidth, Math.max(MIN_W_LABEL, window.innerWidth - 24));
      const d = Math.min(3, window.devicePixelRatio || 1);
      if (d === dpr && maxW === vw) return;
      dpr = d; vw = maxW; CW = maxW + PAD * 2; CH = CAP_H + LINE + PAD * 2;
      canvas.width = Math.round(CW * dpr); canvas.height = Math.round(CH * dpr);
      canvas.style.width = `${CW}px`; canvas.style.height = `${CH}px`;
    };
    const rr = (x: number, y: number, w: number, h: number, r: number) => { ctx.beginPath(); ctx.roundRect(x, y, w, h, r); };
    const hexPath = (cx: number, cy: number, R: number) => {
      const pts: [number, number][] = [];
      for (let i = 0; i < 6; i++) { const a = (Math.PI / 180) * (60 * i - 90); pts.push([cx + R * Math.cos(a), cy + R * Math.sin(a)]); }
      ctx.beginPath();
      for (let i = 0; i < 6; i++) {
        const p = pts[i]!, pr = pts[(i + 5) % 6]!, pn = pts[(i + 1) % 6]!;
        const a = [p[0] + (pr[0] - p[0]) * 0.28, p[1] + (pr[1] - p[1]) * 0.28], b = [p[0] + (pn[0] - p[0]) * 0.28, p[1] + (pn[1] - p[1]) * 0.28];
        if (i) ctx.lineTo(a[0]!, a[1]!); else ctx.moveTo(a[0]!, a[1]!);
        ctx.quadraticCurveTo(p[0], p[1], b[0]!, b[1]!);
      }
      ctx.closePath();
    };
    const rgba = (c: readonly number[], a: number) => `rgba(${Math.round(c[0]! * 255)},${Math.round(c[1]! * 255)},${Math.round(c[2]! * 255)},${a})`;
    const hexA = (h: string, a: number) => { const v = parseInt(h.slice(1), 16); return `rgba(${v >> 16 & 255},${v >> 8 & 255},${v & 255},${a})`; };

    const frame = (now: number) => {
      raf = 0;
      if (document.hidden) { last = now; raf = requestAnimationFrame(frame); return; }
      const L0 = live.current;
      // Resting (listening, nobody speaking, nothing resizing): 30 fps is indistinguishable and halves the cost.
      if (L0.state === "listening" && m.glowLevel < 0.03 && Math.abs(target.current.w - W) < 0.05 && (skip = !skip)) { raf = requestAnimationFrame(frame); return; }
      const dt = Math.min(0.25, (now - last) / 1000); last = now;
      const L = L0, pal = L.pal, tg = target.current;
      size();
      const listening = L.state === "listening" || L.state === "warming";
      const v = L.levelRef?.current ?? 0;
      m.advance(dt, listening ? rmsFromLevel(v) : 0);
      // capsule geometry eases toward the measured target
      const ease = L.reduce ? 1 : 1 - Math.exp(-dt * 8);
      W += (tg.w - W) * ease; H += (tg.h - H) * ease;
      if (Math.abs(tg.w - W) < 0.05) W = tg.w; if (Math.abs(tg.h - H) < 0.05) H = tg.h;
      const maxW = CW - PAD * 2;
      const left = Math.round(((maxW - W) / 2) * dpr) / dpr;
      const top = L.anchor === "bottom" ? CAP_H + LINE - H : 0;
      const capEl = cap.current;
      if (capEl) { capEl.style.width = `${W}px`; capEl.style.height = `${H}px`; capEl.style.left = `${left}px`; capEl.style.top = `${top}px`; capEl.style.borderRadius = `${Math.min(CAP_H / 2, H / 2)}px`; }
      const tx = txt.current;
      const shown = Math.min(tg.lines, 2), pad = Math.max(0, (H - shown * LINE) / 2);
      // the text box is exactly the visible lines, so a scrolled-away line is never half visible above or below
      if (tx) { tx.style.right = `${(W - PAD_L - tg.room).toFixed(2)}px`; tx.style.top = `${pad.toFixed(2)}px`; tx.style.bottom = `${pad.toFixed(2)}px`; }
      // words: vertical centring of one or two lines; more than two scroll up smoothly
      const ln = line.current;
      if (ln) {
        const want = tg.lines > 2 ? -(tg.lines - 2) * LINE : 0;
        scrollY += (want - scrollY) * (L.reduce ? 1 : 1 - Math.exp(-dt * 12));
        ln.style.transform = `translateY(${scrollY.toFixed(2)}px)`;
        tx?.toggleAttribute("data-scrolled", scrollY < -1);
        const cEl = caret.current, last = ln.children[ln.children.length - 2] as HTMLElement | undefined;
        if (cEl) {
          if (L.state === "listening" && L.words.length && last && last.dataset.w) {
            const rtl = getComputedStyle(ln).direction === "rtl";
            const cx = rtl ? last.offsetLeft - 3 : last.offsetLeft + last.offsetWidth + 3, cy = last.offsetTop;
            const k = L.reduce ? 1 : 0.35; caretX += (cx - caretX) * k; caretY += (cy - caretY) * k;
            cEl.style.opacity = String(L.reduce ? 0.8 : 0.4 + 0.6 * (0.5 + 0.5 * Math.sin(m.clock * 6.5)));
            cEl.style.transform = `translate(${caretX.toFixed(2)}px,${caretY.toFixed(2)}px)`;
          } else cEl.style.opacity = "0";
        }
      }

      /* ---- paint ---- */
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, CW, CH);
      const x = PAD + left, y = PAD + top, r = Math.min(CAP_H / 2, H / 2);
      const lv = m.glowLevel, calm = m.calm, glow = lv * calm;
      // drop shadow, then the bloom (wide, soft, scales with loudness); the body paints over both
      if (glow > 0.02) {
        ctx.save(); ctx.fillStyle = pal.ink;
        ctx.shadowColor = hexA(pal.glow, 0.1 + 0.38 * glow); ctx.shadowBlur = (8 + 30 * glow) * dpr; rr(x, y, W, H, r); ctx.fill();
        ctx.restore();
      }
      // body: calm ink with a faint lacquer (light from the top, depth at the bottom) and a soft warm lift on the cell side
      ctx.save(); rr(x, y, W, H, r); ctx.clip();
      ctx.fillStyle = pal.ink; ctx.fillRect(x, y, W, H);
      const lac = ctx.createLinearGradient(0, y, 0, y + H);
      lac.addColorStop(0, pal.light ? "rgba(255,255,255,.55)" : "rgba(255,255,255,.075)"); lac.addColorStop(0.45, "rgba(255,255,255,0)"); lac.addColorStop(1, pal.light ? "rgba(60,40,10,.06)" : "rgba(0,0,0,.28)");
      ctx.fillStyle = lac; ctx.fillRect(x, y, W, H);
      const breath = 0.5 + 0.5 * Math.sin((Math.PI * 2 * m.clock) / 3.6);
      const gb = calm * (L.reduce ? 0.05 : 0.04 * breath * (1 - lv)) + calm * 0.2 * lv;
      if (gb > 0.002) { const g = ctx.createLinearGradient(x, 0, x + W, 0); g.addColorStop(0, hexA(pal.glow, gb)); g.addColorStop(0.6, hexA(pal.glow, 0)); ctx.fillStyle = g; ctx.fillRect(x, y, W, H); }
      const gx = x + LATTICE_X, gy = y + H / 2;
      const gl = 0.4 * (0.35 + 0.65 * m.rings[0]!) * calm;
      if (gl > 0.01) { const rr2 = 3.2 * PITCH, g = ctx.createRadialGradient(gx, gy, 0, gx, gy, rr2); g.addColorStop(0, rgba(m.CORE[1]!, gl)); g.addColorStop(1, rgba(m.CORE[1]!, 0)); ctx.fillStyle = g; ctx.fillRect(gx - rr2, gy - rr2, rr2 * 2, rr2 * 2); }
      // tight inner edge: a thin glow line just inside the rim that brightens with loudness
      if (glow > 0.03) { ctx.lineWidth = 1.6; ctx.strokeStyle = hexA(pal.glow, Math.min(0.9, 0.9 * glow)); rr(x + 0.8, y + 0.8, W - 1.6, H - 1.6, Math.max(0, r - 0.8)); ctx.stroke(); }
      ctx.restore();
      // hairline rim
      ctx.lineWidth = 1; ctx.strokeStyle = hexA(pal.rim, pal.light ? 0.26 : 0.13); rr(x + 0.5, y + 0.5, W - 1, H - 1, Math.max(0, r - 0.5)); ctx.stroke();
      // orbiting rim light: a short bright arc that circles the capsule; faint at rest, strong with the voice
      const orbit = calm * (0.18 + 0.82 * lv) * (listening || L.state === "warming" ? 1 : 0.35);
      if (orbit > 0.03 && typeof ctx.createConicGradient === "function") {
        const g = ctx.createConicGradient(L.reduce ? 0.6 : m.clock * 1.7, x + W / 2, y + H / 2);
        const c0 = hexA(pal.text, 0), c1 = hexA(pal.text, Math.min(0.85, 0.55 * orbit + 0.15 * lv));
        g.addColorStop(0, c0); g.addColorStop(0.13, c1); g.addColorStop(0.27, c0); g.addColorStop(1, c0);
        ctx.lineWidth = 1.5; ctx.strokeStyle = g; rr(x + 0.75, y + 0.75, W - 1.5, H - 1.5, Math.max(0, r - 0.75)); ctx.stroke();
      }
      // outer ripple rings: one per loud onset, expanding and fading
      while (m.onsets > 0) { m.onsets--; if (!L.reduce && calm > 0.6 && ripples.length < 3) ripples.push(m.clock); }
      for (let i = ripples.length - 1; i >= 0; i--) {
        const e = (m.clock - ripples[i]!) / 0.75;
        if (e >= 1) { ripples.splice(i, 1); continue; }
        const o = (1 - Math.pow(1 - e, 3)) * 17;
        ctx.lineWidth = 1.2; ctx.strokeStyle = hexA(pal.glow, 0.34 * (1 - e) * (1 - e));
        rr(x - o, y - o, W + 2 * o, H + 2 * o, r + o); ctx.stroke();
      }
      // the honeycomb
      for (let i = 0; i < 37; i++) {
        const [ux, uy] = cellPos(CELLS[i]!), l = m.look(i), R = HEX * PITCH * l.k, cx = gx + ux * PITCH, cy2 = gy + uy * PITCH;
        const gr = ctx.createLinearGradient(cx - R * 0.87, cy2 - R, cx + R * 0.87, cy2 + R);
        gr.addColorStop(0, rgba(l.s[0]!, l.a)); gr.addColorStop(0.55, rgba(l.s[1]!, l.a)); gr.addColorStop(1, rgba(l.s[2]!, l.a));
        hexPath(cx, cy2, R); ctx.fillStyle = gr; ctx.fill();
      }
      // onsets only matter when they happen; keep the rest of the loop cheap
      const moving = !L.reduce || listening || Math.abs(tg.w - W) > 0.05 || Math.abs(tg.h - H) > 0.05 || now < idleAt;
      lastLv = v;
      if (moving) raf = requestAnimationFrame(frame);
    };
    wake.current = () => { idleAt = performance.now() + 700; if (!raf) { last = performance.now(); raf = requestAnimationFrame(frame); } };
    size(); wake.current();
    return () => { cancelAnimationFrame(raf); raf = 0; wake.current = () => {}; void lastLv; };
  }, []);

  const vars = {
    "--vp-text": pal.text, "--vp-dim": `color-mix(in srgb, ${pal.text} 70%, ${pal.ink})`, "--vp-glow": pal.glow,
    "--vp-amber": pal.amberText, "--vp-lime": pal.limeText, "--vp-coral": pal.coralText, "--vp-ink": pal.ink, "--vp-shadow": pal.light ? "rgba(40,30,15,.22)" : "rgba(0,0,0,.34)",
    width: maxWidth, height: CAP_H + LINE,
  } as CSSProperties;
  const first = Math.max(0, words.length - unsettled);
  const body = showWords
    ? words.map((w, i) => <Fragment key={i}><span className={i >= first ? "w n" : "w"} data-w="1">{w}</span>{" "}</Fragment>)
    : <span className={`lbl ${tone(state)}`} key={String(key)}>{label}</span>;
  return (
    <div className={`vp${reduce ? " reduce" : ""}`} data-state={state} style={vars}>
      <canvas ref={cv} className="vp-cv" aria-hidden />
      <div ref={cap} className="vp-cap" {...capProps}>
        <div ref={txt} className="vp-txt" dir="auto" aria-hidden>
          <div ref={line} className="vp-line">{body}<span ref={caret} className="vp-caret" /></div>
        </div>
        <span ref={meas} className="vp-meas" aria-hidden>{showWords ? words.join(" ") : label}</span>
        {actions && <div ref={act} className="vp-act">{actions}</div>}
      </div>
    </div>
  );
}
