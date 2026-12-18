import { Component, useEffect, useReducer, useRef, useState, type KeyboardEvent as RKE, type PointerEvent as RPE, type ReactNode } from "react";
import { UNSETTLED_WORDS, type Settings, type Snapshot, type ToBackground } from "@voicio/core";
import { Button, Icon, Tooltip } from "@voicio/ui";
import { Pill, type PillState } from "@voicio/ui/pill";
import { fieldRect, type Field } from "./fields";
import { errorCopy, type FixAction } from "../shared/errors";
import { patchSettings } from "../shared/storage";
import { t, wordsN } from "../shared/strings";

export type Notice = { kind: "info" | "warn"; text: string };
export interface Bridge {
  get(): { snap: Snapshot | null; field: Field | null; settings: Settings; notice: Notice | null; dark: boolean };
  listeners: Set<() => void>;
  notify(): void;
  send(m: ToBackground): void;
  level?: (v: number) => void;
  /** Undo the last insert (the content script knows the field). */
  undo(): void;
}

const PILL_W = 340, CAP_BOX = 58, CARD_W = 360, STACK_H = CAP_BOX + 8 + 110; // the stack reserves room for an error card, so the capsule never jumps
// Keep mousedown from moving focus out of the field.
const keepFocus = (e: { preventDefault(): void }) => e.preventDefault();

/** A page must never be broken by the pill: if it crashes it disappears, says why in the log, and tries again on the next state change. */
export class Guard extends Component<{ bridge: Bridge; children: ReactNode }, { err?: string }> {
  state: { err?: string } = {};
  static getDerivedStateFromError(e: Error) { return { err: String(e?.stack ?? e).slice(0, 400) }; }
  componentDidCatch(e: Error) { this.props.bridge.send({ t: "off-log", msg: `pill render failed: ${String(e?.message ?? e).slice(0, 200)}` }); const fn = () => this.setState({ err: undefined }); this.props.bridge.listeners.add(fn); setTimeout(() => this.props.bridge.listeners.delete(fn), 60_000); }
  render() { return this.state.err ? null : this.props.children; }
}

export function App({ bridge }: { bridge: Bridge }) {
  const [, force] = useReducer((n: number) => n + 1, 0);
  const level = useRef(0); // read by the pill every frame; no re-render per audio chunk
  const heard = useRef(false); // a first level has arrived: the microphone and the model are up
  const [hover, setHover] = useState<Field | null>(null);
  const drag = useRef<{ dx: number; dy: number; moved: boolean } | null>(null);
  const saved = bridge.get().settings.pillOffset; // where the user last left the capsule (synced setting)
  const [offset, setOffsetRaw] = useState(saved);
  // Never let the offset run far past the window: the position is clamped on screen, but a huge offset would stick to the edge.
  const clamp = (o: { x: number; y: number }) => ({ x: Math.max(-innerWidth, Math.min(innerWidth, o.x)), y: Math.max(-innerHeight, Math.min(innerHeight, o.y)) });
  const setOffset = (o: { x: number; y: number }) => setOffsetRaw(clamp(o));
  useEffect(() => { if (!drag.current) setOffsetRaw(saved); }, [saved.x, saved.y]);
  const saveTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  // Debounced: storage.sync allows only a few writes a minute, and a held arrow key repeats fast.
  const remember = (o: { x: number; y: number }) => { clearTimeout(saveTimer.current); saveTimer.current = setTimeout(() => void patchSettings({ pillOffset: { x: Math.round(o.x), y: Math.round(o.y) } }).catch(() => {}), 500); };
  const [shortcut, setShortcut] = useState("");
  useEffect(() => { void chrome.runtime.sendMessage({ t: "shortcut" } satisfies ToBackground).then((r) => typeof r === "string" && setShortcut(r)).catch(() => {}); }, []);

  useEffect(() => {
    const fn = () => force();
    bridge.listeners.add(fn);
    bridge.level = (v) => { level.current = v; if (!heard.current) { heard.current = true; force(); } };
    return () => { bridge.listeners.delete(fn); bridge.level = undefined; };
  }, [bridge]);

  // The field mic follows the hovered field.
  useEffect(() => {
    const over = (e: MouseEvent) => {
      const t = e.composedPath()[0] as Element | undefined;
      const el = t instanceof HTMLElement ? (t.closest("textarea, input, [contenteditable='true'], [contenteditable=''], [contenteditable='plaintext-only']") as Field | null) : null;
      setHover(el && el.offsetHeight >= 24 ? el : null);
    };
    document.addEventListener("mousemove", over, { passive: true });
    return () => document.removeEventListener("mousemove", over);
  }, []);

  const { snap, field, settings, notice, dark } = bridge.get();
  const rec = snap?.rec ?? "ready";
  if (rec !== "listening") heard.current = false;
  const busy = rec !== "ready";
  const page = snap?.into === "page" && busy;
  const never = settings.sites.some((s) => s.host === location.hostname && s.rule === "never");

  const showMic = settings.fieldMic && !never && !busy && hover && hover.isConnected;
  const mic = showMic ? micPos(hover!) : null;

  const showNotice = !!notice && !page;
  const anchor = field && field.isConnected && (page || showNotice) ? fieldRect(field) : null;
  // Default: a pill docked at the bottom centre, like a dictation bar. It also stands in when no field was found.
  const pos = !(page || showNotice) ? null : anchor && settings.pillPos !== "dock" ? pillPos(anchor, settings.pillPos, offset) : dockPos(offset);

  const down = (e: RPE) => {
    if ((e.target as HTMLElement).closest("button")) return;
    drag.current = { dx: e.clientX - offset.x, dy: e.clientY - offset.y, moved: false };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  };
  const move = (e: RPE) => { if (drag.current) { drag.current.moved = true; setOffset({ x: e.clientX - drag.current.dx, y: e.clientY - drag.current.dy }); } };
  const up = () => { if (drag.current?.moved) remember(offset); drag.current = null; };
  /** Arrow keys move the focused capsule (Shift for bigger steps), the keyboard version of dragging it. */
  const nudge = (e: RKE) => {
    const step = e.shiftKey ? 32 : 8;
    const d = ({ ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] } as Record<string, [number, number]>)[e.key];
    if (!d || e.target !== e.currentTarget) return;
    e.preventDefault(); e.stopPropagation();
    const next = clamp({ x: offset.x + d[0], y: offset.y + d[1] });
    setOffset(next); remember(next);
  };

  const unsettledFrom = Math.max(0, (snap?.partial.length ?? 0) - UNSETTLED_WORDS);
  void unsettledFrom;
  const cmd = (c: "cancel" | "start" | "toggle" | "stop") => bridge.send({ t: "cmd", cmd: c, from: "pill" });
  const theme = { id: settings.pillTheme, hue: settings.pillHue, dark };
  const maxWidth = Math.min(PILL_W, Math.max(190, innerWidth - 24));
  const capProps = { role: "group", tabIndex: 0, "aria-label": t("pillLabel"), onKeyDown: nudge, onPointerDown: down, onPointerMove: move, onPointerUp: up } as const;
  const vertical = pos?.vertical ?? "up";

  return (
    <>
      {mic && (
        <div style={{ position: "fixed", left: mic.x, top: mic.y, pointerEvents: "none" }}>
          <Tooltip text={t("dictate")} hint={shortcut}>
            <button className="fieldmic" style={{ position: "static" }} aria-label={t("dictateField")} onMouseDown={keepFocus}
              onClick={() => { (hover as HTMLElement).focus({ preventScroll: true }); bridge.send({ t: "cmd", cmd: "start", from: "field" }); }}>
              <Icon name="mic" size={14} />
            </button>
          </Tooltip>
        </div>
      )}

      {pos && (snap || notice) && (
        <div className={`stack ${pos.vertical} ${pos.side}`} style={{ left: pos.x, top: pos.y }} onMouseDown={keepFocus}>
          {page && rec === "error" && snap && <ErrorCard snap={snap} cmd={cmd} />}
          {page && rec === "nomodel" && (
            <div className="card glass" role="alert">
              <h4>{t("downloadFirst")}</h4>
              <p className="sub">{t("downloadBody")}</p>
              <div className="actions">
                <Button kind="primary" onClick={() => void chrome.runtime.sendMessage({ t: "open", page: "options" } satisfies ToBackground).catch(() => {})}>{t("openSettings")}</Button>
                <Button kind="ghost" onClick={() => cmd("cancel")}>{t("notNow")}</Button>
              </div>
            </div>
          )}
          {page && snap
            ? <PillFor snap={snap} level={level} heard={heard.current} theme={theme} maxWidth={maxWidth} anchor={vertical === "up" ? "bottom" : "top"} capProps={capProps} cancel={() => cmd("cancel")} undo={bridge.undo} />
            : notice && <Pill state={notice.kind === "warn" ? "warn" : "info"} label={notice.text} theme={theme} maxWidth={maxWidth} anchor={vertical === "up" ? "bottom" : "top"} capProps={capProps} />}
          {/* Screen readers hear state changes only, never the live transcript. */}
          <span className="sr" role="status" aria-live="polite">{notice && !page ? notice.text : snap ? stateText(snap) : ""}</span>
        </div>
      )}
    </>
  );
}

function stateText(s: Snapshot): string {
  switch (s.rec) {
    case "listening": return t("listening");
    case "processing": return s.phase === "typing" ? t("typing") : t("tidying");
    case "done": return `${t("typed")}, ${wordsN(s.wordCount)}`;
    case "error": return errorCopy(s.error, s.detail, s.device, location.hostname).title;
    case "nomodel": return t("modelMissing");
    default: return "";
  }
}

function PillFor({ snap, level, heard, theme, maxWidth, anchor, capProps, cancel, undo }: {
  snap: Snapshot; level: { current: number }; heard: boolean; theme: { id: Settings["pillTheme"]; hue: number; dark: boolean }; maxWidth: number;
  anchor: "bottom" | "top"; capProps: Parameters<typeof Pill>[0]["capProps"]; cancel: () => void; undo: () => void;
}) {
  const [copied, setCopied] = useState(false);
  useEffect(() => setCopied(false), [snap.final, snap.rec]);
  const copy = () => { void navigator.clipboard.writeText(snap.final).then(() => setCopied(true)).catch(() => {}); };
  const x = <button className="vp-x" aria-label={t("cancel")} onMouseDown={keepFocus} onClick={cancel}><Icon name="x" size={12} /></button>;
  const cloud = snap.cloud ? <span className="vp-tag" title={t("cloudTip")}>{t("cloud")}</span> : null;
  let state: PillState = "listening", label: React.ReactNode, actions: React.ReactNode = <>{cloud}{x}</>;
  const partial = snap.partial;
  switch (snap.rec) {
    case "listening": state = heard || partial.length ? "listening" : "warming"; label = state === "warming" ? t("warming") : undefined; break;
    case "processing": state = "working"; label = snap.phase === "typing" ? t("typing") : t("tidying"); break;
    case "done":
      state = copied ? "info" : "done"; label = copied ? t("copied") : <><b>{t("typed")}</b> · {wordsN(snap.wordCount)}</>;
      actions = <>{cloud}{snap.final && <><button className="vp-btn" onMouseDown={keepFocus} onClick={undo}>{t("undo")}</button><button className="vp-btn" onMouseDown={keepFocus} onClick={copy}>{t("copy")}</button></>}</>;
      break;
    case "error": {
      const c = errorCopy(snap.error, snap.detail, snap.device, location.hostname);
      state = snap.error === "no-speech" || snap.error === "mic-silent" ? "warn" : "error";
      label = snap.error === "no-speech" ? t("nothingHeard") : snap.error === "mic-silent" ? t("micMuted") : c.title;
      break;
    }
    case "nomodel": state = "error"; label = t("modelMissing"); break;
  }
  return <Pill state={state} words={snap.rec === "listening" ? partial : undefined} unsettled={UNSETTLED_WORDS} label={label} levelRef={level} theme={theme} maxWidth={maxWidth} anchor={anchor} actions={actions} capProps={capProps} contentKey={`${snap.rec}${snap.wordCount}${copied}`} />;
}

function ErrorCard({ snap, cmd }: { snap: Snapshot; cmd: (c: "cancel" | "start") => void }) {
  const c = errorCopy(snap.error, snap.detail, snap.device, location.hostname);
  const open = (page: "permission" | "permission-blocked" | "mic-settings" | "restart") => void chrome.runtime.sendMessage({ t: "open", page } satisfies ToBackground).catch(() => {});
  const label: Record<FixAction, string> = { retry: t("retry"), allow: t("allow"), unblock: t("unblock"), "choose-mic": t("chooseMic"), restart: t("restart") };
  const run = (a: FixAction) => (a === "retry" ? cmd("start") : a === "allow" ? open("permission") : a === "unblock" ? open("permission-blocked") : a === "restart" ? open("restart") : open("mic-settings"));
  return (
    <div className="card glass" role="alert">
      <h4>{c.title}</h4>
      <p className="sub">{c.body}</p>
      <div className="actions">
        {c.actions.map((a, i) => <Button key={a} kind={i === 0 ? "primary" : "secondary"} onClick={() => run(a)}>{label[a]}</Button>)}
        <Button kind="ghost" onClick={() => cmd("cancel")}>{t("dismiss")}</Button>
      </div>
    </div>
  );
}

function micPos(el: Field) {
  const r = fieldRect(el);
  return { x: Math.min(window.innerWidth - 34, r.right - 34), y: Math.max(2, Math.min(window.innerHeight - 34, r.bottom - 34)) };
}

/** The part of the page the user can actually see: the visual viewport (pinch-zoom, on-screen keyboard), and the part of the
 * window that is on the monitor the window is on (a window can extend past the screen edge). Screen geometry is only used
 * when the window sits inside one screen's work area; in multi-monitor layouts the screen object describes a single display
 * and would wrongly shrink the box, so it is ignored there. */
function visibleBox() {
  const vv = window.visualViewport;
  const ox = vv?.offsetLeft ?? 0, oy = vv?.offsetTop ?? 0;
  let w = Math.min(window.innerWidth, vv?.width ?? Infinity), h = Math.min(window.innerHeight, vv?.height ?? Infinity);
  const sc = window.screen as Screen & { availLeft?: number; availTop?: number; isExtended?: boolean };
  if (!sc.isExtended) {
    const top = window.screenY + Math.max(0, window.outerHeight - window.innerHeight);
    const left = window.screenX + Math.max(0, (window.outerWidth - window.innerWidth) / 2);
    const roomH = (sc.availTop ?? 0) + sc.availHeight - top, roomW = (sc.availLeft ?? 0) + sc.availWidth - left;
    if (roomH > 120) h = Math.min(h, roomH);
    if (roomW > 200) w = Math.min(w, roomW);
  }
  return { w, h, ox, oy };
}

function dockPos(off: { x: number; y: number }) {
  const { w, h, ox, oy } = visibleBox();
  const total = STACK_H;
  const x = ox + Math.max(8, Math.min(w - CARD_W - 8, (w - CARD_W) / 2 + off.x));
  const y = oy + Math.max(8, Math.min(h - total - 8, h - total - 22 + off.y));
  return { x, y, vertical: "up", side: "mid" } as const;
}

function pillPos(r: DOMRect, where: Settings["pillPos"], off: { x: number; y: number }) {
  const above = where.startsWith("above");
  const right = where.endsWith("right");
  const w = CARD_W;
  let x = right ? r.right - w : r.left;
  let y = above ? r.top - 8 - STACK_H : r.bottom + 8;
  const vb = visibleBox();
  x = vb.ox + Math.max(8, Math.min(vb.w - w - 8, x - vb.ox + off.x));
  y = vb.oy + Math.max(8, Math.min(vb.h - STACK_H - 8, y - vb.oy + off.y));
  // card sits on the far side of the capsule from the field
  return { x, y, vertical: above ? "up" : "down", side: right ? "right" : "left" } as const;
}
