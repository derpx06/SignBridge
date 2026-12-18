import { useEffect, useRef, useState, type ReactNode } from "react";
import { meetingMarkdown, type Meeting, type Settings } from "@voicio/core";
import { Button, Card, Chip, Icon, IconButton, Segmented, Switch, comb, hexPath } from "@voicio/ui";
import { Pill, PILL_THEMES, contrast, customPalette, hexRgb, resolvePalette, type PillPalette, type PillState, type PillThemeId } from "@voicio/ui/pill";
import { applyRetention, clearHistory, deleteEntry, getHistory, type HistoryEntry } from "../shared/history";
import { deleteMeeting, getMeetings } from "../shared/meetings";
import { MeetingCard, fmtTime } from "../shared/widgets";

type P = { settings: Settings; set: (p: Partial<Settings>) => void };
const systemDark = () => matchMedia("(prefers-color-scheme: dark)").matches;
export const effectiveDark = (s: Settings) => s.theme === "dark" || (s.theme === "system" && systemDark());

/* ---------- Pill: theme tiles, accent hue, live preview ---------- */

const MINI = comb(86);
/** A theme tile painted with that theme's real palette: its ink, cream cells and accent core. */
function Tile({ id, name, pal, on, onPick }: { id: PillThemeId; name: string; pal: PillPalette; on: boolean; onPick: () => void }) {
  const cream = pal.cream[1], core = pal.core[1];
  return (
    <button role="radio" aria-checked={on} aria-label={name} onClick={onPick} data-theme-tile={id}
      style={{ border: 0, padding: 0, borderRadius: 18, background: "var(--surf)", boxShadow: on ? "inset 0 0 0 2px var(--ink)" : "var(--lift)", display: "flex", flexDirection: "column", alignItems: "stretch", overflow: "hidden", textAlign: "left" }}>
      <span style={{ display: "grid", placeItems: "center", height: 66, background: pal.ink, borderBottom: `1px solid ${pal.light ? "rgba(0,0,0,.12)" : "rgba(255,255,255,.08)"}` }}>
        <svg width="56" height="56" viewBox="-50 -50 100 100" aria-hidden>
          {MINI.cells.map((c) => <path key={`${c.q},${c.r}`} d={hexPath(c.x, c.y, MINI.s * 0.82)} fill={c.ring === 0 ? core : cream} opacity={[1, 0.9, 0.62, 0.36][c.ring]} />)}
        </svg>
      </span>
      <span style={{ display: "flex", alignItems: "center", gap: 8, padding: "9px 12px" }}>
        <i style={{ width: 12, height: 12, borderRadius: "50%", background: core, boxShadow: "inset 0 0 0 1px rgba(0,0,0,.2)", flex: "none" }} />
        <span className="p-label" style={{ flex: 1 }}>{name}</span>
        {on && <Icon name="check" size={14} stroke={2.6} />}
      </span>
    </button>
  );
}

const SENT = "so the plan for tomorrow is to fix the pill then test the hotkey and ship it on friday".split(" ");
/** The pill playing a whole dictation (warming, listening with words, tidying, typed) with a synthetic voice, so a theme can be judged live. */
export function PillPreview({ theme, replay }: { theme: { id: PillThemeId; hue: number; dark: boolean }; replay: number }) {
  const [st, setSt] = useState<{ state: PillState; words: string[] }>({ state: "warming", words: [] });
  const level = useRef(0);
  useEffect(() => {
    let dead = false, t0 = performance.now(), words = 0, lastWord = 0, phase = 0;
    const timers: ReturnType<typeof setTimeout>[] = [];
    const go = (state: PillState, ms: number, next: () => void) => { if (dead) return; setSt((s) => ({ state, words: state === "listening" ? s.words : [] })); timers.push(setTimeout(next, ms)); };
    const cycle = () => {
      words = 0; phase = 0;
      go("warming", 1300, () => { t0 = performance.now(); phase = 1; setSt({ state: "listening", words: [] });
        timers.push(setTimeout(() => { phase = 0; go("working", 1700, () => go("done", 2600, cycle)); }, 6200)); });
    };
    cycle();
    // a synthetic voice: syllables and a pause, as an mic level in the units the offscreen document sends
    const tick = setInterval(() => {
      const t = (performance.now() - t0) / 1000;
      if (phase !== 1) { level.current = 0.03; return; }
      const talk = (t % 5.2) < 3.8;
      const syll = Math.pow(0.5 + 0.5 * Math.sin(t * 13), 2) * (0.35 + 0.65 * Math.abs(Math.sin(t * 2.1)));
      const rms = 0.0018 + (talk ? 0.04 + 0.22 * syll : 0);
      level.current = Math.max(0, Math.min(1, (20 * Math.log10(rms) + 60) / 45));
      if (talk && t - lastWord > 0.3) { lastWord = t; words = words >= SENT.length ? 1 : words + 1; setSt({ state: "listening", words: SENT.slice(0, words) }); }
    }, 33);
    return () => { dead = true; clearInterval(tick); timers.forEach(clearTimeout); };
  }, [replay]);
  const label = st.state === "warming" ? "Warming up…" : st.state === "working" ? "Tidying…" : st.state === "done" ? <><b>Typed</b> · 14 words</> : undefined;
  return (
    <div role="img" aria-label="Live preview of the dictation pill" style={{ display: "grid", placeItems: "center", height: 118, borderRadius: 20, background: "var(--sunk)", boxShadow: "inset 0 0 0 1px var(--line2)", position: "relative", overflow: "hidden" }}>
      <div style={{ position: "relative", width: 340, height: 58, maxWidth: "100%", marginTop: 8 }}>
        <Pill state={st.state} words={st.state === "listening" ? st.words : undefined} label={label} levelRef={level} theme={theme} contentKey={st.state} />
      </div>
    </div>
  );
}

export function PillSection({ settings, set }: P) {
  const [replay, setReplay] = useState(0);
  const dark = effectiveDark(settings);
  const pal = resolvePalette(settings.pillTheme, settings.pillHue, dark);
  const accent = pal.core[1];
  const ratio = contrast(hexRgb(accent), hexRgb(pal.ink));
  const pos: { v: Settings["pillPos"]; label: string }[] = [{ v: "dock", label: "Bottom centre" }, { v: "above-left", label: "Above left" }, { v: "above-right", label: "Above right" }, { v: "below-left", label: "Below left" }, { v: "below-right", label: "Below right" }];
  return (
    <>
      <p className="p-sec">Preview</p>
      <PillPreview theme={{ id: settings.pillTheme, hue: settings.pillHue, dark }} replay={replay} />
      <div className="p-row" style={{ justifyContent: "space-between", margin: "10px 0 22px" }}>
        <span className="p-hint">This is the pill that appears next to the field you dictate into.</span>
        <Button icon="play" onClick={() => setReplay((n) => n + 1)}>Play a full dictation</Button>
      </div>
      <p className="p-sec">Theme</p>
      <div role="radiogroup" aria-label="Pill theme" style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill,minmax(128px,1fr))", gap: 12, marginBottom: 20 }}>
        {PILL_THEMES.map((t) => <Tile key={t.id} id={t.id} name={t.name} pal={resolvePalette(t.id, settings.pillHue, dark)} on={settings.pillTheme === t.id} onPick={() => set({ pillTheme: t.id })} />)}
      </div>
      <Card style={{ padding: "16px 20px" }}>
        <label style={{ display: "block" }}>
          <span className="p-row" style={{ justifyContent: "space-between", marginBottom: 10 }}>
            <span className="p-label">Accent hue (Custom theme)</span>
            <span className="p-hint p-mono" aria-live="polite">{settings.pillTheme === "custom" ? `${settings.pillHue}° · contrast ${ratio.toFixed(1)}:1` : "pick Custom to use it"}</span>
          </span>
          <input type="range" min={0} max={359} step={1} value={settings.pillHue} aria-label="Accent hue for the Custom theme" className="hue"
            style={{ ["--sw" as string]: customPalette(settings.pillHue).core[1] }} onChange={(e) => set({ pillHue: +e.target.value, pillTheme: "custom" })} />
        </label>
        <div className="p-hint" style={{ marginTop: 8 }}>The accent is lifted until it reads at 4.5:1 or better on the pill's ink.</div>
      </Card>
      <div style={{ height: 22 }} />
      <p className="p-sec">Position</p>
      <div role="radiogroup" aria-label="Pill position" style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill,minmax(150px,1fr))", gap: 12 }}>
        {pos.map((p) => (
          <button key={p.v} role="radio" aria-checked={settings.pillPos === p.v} onClick={() => set({ pillPos: p.v })} style={{ background: "var(--surf)", borderRadius: 20, padding: 14, border: 0, boxShadow: settings.pillPos === p.v ? "inset 0 0 0 2px var(--ink)" : "var(--lift)", textAlign: "left" }}>
            <div style={{ position: "relative", height: 54, background: "var(--surf2)", borderRadius: 12, marginBottom: 8 }}>
              <i style={{ position: "absolute", width: 40, height: 10, borderRadius: 8, background: "var(--ink)", [p.v.startsWith("above") ? "top" : "bottom"]: p.v === "dock" ? 6 : -5, ...(p.v === "dock" ? { left: "50%", marginLeft: -20 } : { [p.v.endsWith("left") ? "left" : "right"]: 8 }) }} /></div>
            <span className="p-label">{p.label}</span></button>))}
      </div>
      <p className="p-hint" style={{ marginTop: 10 }}>You can also drag the pill, or focus it and use the arrow keys (Shift for bigger steps). Reduced motion in your system settings turns the animation down.</p>
    </>
  );
}

/* ---------- Writing style ---------- */

const TONES: { value: Settings["tone"]; label: string; hint: string }[] = [
  { value: "casual", label: "Casual", hint: "Light touch: lower-case starts and loose punctuation are left as spoken." },
  { value: "semi-casual", label: "Relaxed", hint: "Everyday messages: capitals and full stops, contractions kept." },
  { value: "semi-formal", label: "Standard", hint: "Clean sentences, proper punctuation. The default." },
  { value: "formal", label: "Formal", hint: "Contractions spelled out and fillers removed, for work writing." },
];
export const MAX_INSTRUCTIONS = 500;
export function StyleSection({ settings, set }: P) {
  const left = MAX_INSTRUCTIONS - Array.from(settings.instructions).length;
  const row = (label: string, hint: string, control: ReactNode) => <div className="p-row opt-row" style={{ justifyContent: "space-between", padding: "14px 0", gap: 24 }}><div><div className="p-label">{label}</div><div className="p-hint">{hint}</div></div><div style={{ flex: "none" }}>{control}</div></div>;
  return (
    <>
      <p className="p-sec">Tone</p>
      <Card style={{ padding: "16px 20px" }}>
        <Segmented label="Tone" block value={settings.tone} onChange={(tone) => set({ tone })} options={TONES.map((t) => ({ value: t.value, label: t.label }))} />
        <div className="p-hint" style={{ marginTop: 10 }} aria-live="polite">{TONES.find((t) => t.value === settings.tone)?.hint}</div>
      </Card>
      <div style={{ height: 16 }} />
      <Card style={{ padding: "4px 22px" }}>
        {row("Spoken commands", "Say “make it formal”, “as a list”, “new line” or “scratch that” while dictating.", <Switch label="Spoken commands" checked={settings.spokenCommands} onChange={(spokenCommands) => set({ spokenCommands })} />)}
        {row("Always write lists", "Turn a spoken run of items (“first, second, third”) into a numbered list.", <Switch label="Always write lists" checked={settings.alwaysLists} onChange={(alwaysLists) => set({ alwaysLists })} />)}
        {row("Always write emails", "Lay dictation out as an email: greeting, body, sign-off.", <Switch label="Always write emails" checked={settings.alwaysEmail} onChange={(alwaysEmail) => set({ alwaysEmail })} />)}
      </Card>
      <div style={{ height: 20 }} />
      <p className="p-sec">Custom instructions</p>
      <Card style={{ padding: "16px 20px" }}>
        <label htmlFor="instr" className="p-label" style={{ display: "block", marginBottom: 8 }}>Your rules for the cleaner</label>
        <textarea id="instr" className="p-input" rows={5} maxLength={MAX_INSTRUCTIONS} value={settings.instructions} placeholder="Use British spelling. No exclamation marks. Sign emails as Sam. Names: Voicio, Parakeet."
          aria-describedby="instr-help instr-count" style={{ width: "100%", height: "auto", padding: "12px 14px", lineHeight: "20px", resize: "vertical" }} onChange={(e) => set({ instructions: e.target.value })} />
        <div className="p-row" style={{ justifyContent: "space-between", alignItems: "flex-start", marginTop: 8 }}>
          <span id="instr-help" className="p-hint">Short rules in plain words. They run on your computer as simple text rules: spelling, names, punctuation and sign-offs. Nothing is sent anywhere.</span>
          <span id="instr-count" className="p-hint p-mono" style={{ flex: "none", color: left < 40 ? "var(--warn)" : undefined }} aria-live="polite">{left} left</span>
        </div>
      </Card>
    </>
  );
}

/* ---------- History ---------- */

const RETENTION: { value: string; label: string }[] = [{ value: "0", label: "Off" }, { value: "1", label: "1 day" }, { value: "7", label: "7 days" }, { value: "30", label: "30 days" }];
export function HistorySection({ settings, set }: P) {
  const [list, setList] = useState<HistoryEntry[]>([]);
  const [copied, setCopied] = useState("");
  useEffect(() => {
    const read = () => void getHistory().then(setList);
    read();
    const fn = (c: Record<string, unknown>, a: string) => { if (a === "local" && c.history) read(); };
    chrome.storage.onChanged.addListener(fn as never);
    return () => chrome.storage.onChanged.removeListener(fn as never);
  }, []);
  const days = String(RETENTION.some((r) => r.value === String(settings.historyDays)) ? settings.historyDays : 30);
  const off = settings.historyDays === 0;
  return (
    <>
      <Card style={{ padding: "16px 20px" }}>
        <div className="p-row" style={{ justifyContent: "space-between", gap: 20, flexWrap: "wrap" }}>
          <div style={{ flex: "1 1 260px" }}><div className="p-label">Keep a history on this computer</div>
            <div className="p-hint">Off by default. When on, the text you dictate is saved here, in this browser only, and deleted after the time you choose. Audio is never saved.</div></div>
          <Segmented label="Keep history for" value={days === "0" ? "0" : days} onChange={(v) => { const n = Number(v); set({ historyDays: n }); void applyRetention(n); }} options={RETENTION} />
        </div>
      </Card>
      <div style={{ height: 14 }} />
      {off && list.length === 0 && <Card><div className="p-hint" style={{ textAlign: "center", padding: 14 }}>History is off, so nothing is saved. Choose a retention above to start keeping dictations.</div></Card>}
      {!off && list.length === 0 && <Card><div className="p-hint" style={{ textAlign: "center", padding: 14 }}>Nothing yet. Your next dictation will appear here.</div></Card>}
      {list.length > 0 && (
        <Card style={{ padding: 4 }}>
          {list.map((e) => (
            <div key={e.id} className="v-row" style={{ alignItems: "flex-start", padding: "10px 12px", gap: 12 }}>
              <div style={{ flex: 1, minWidth: 0 }}>
                <div style={{ font: "400 14px/20px var(--font)", overflowWrap: "anywhere" }} dir="auto">{e.text}</div>
                <div className="p-hint">{new Date(e.t).toLocaleString([], { dateStyle: "medium", timeStyle: "short" })}{e.host ? ` · ${e.host}` : ""} · {e.words} {e.words === 1 ? "word" : "words"}</div>
              </div>
              <Button icon={copied === e.id ? "check" : "copy"} onClick={() => { void navigator.clipboard.writeText(e.text).then(() => { setCopied(e.id); setTimeout(() => setCopied(""), 1500); }); }}>{copied === e.id ? "Copied" : "Copy"}</Button>
              <IconButton icon="trash" label="Delete this entry" destructive onClick={() => void deleteEntry(e.id)} />
            </div>))}
        </Card>
      )}
      {list.length > 0 && <div style={{ marginTop: 12 }}><Button kind="danger" icon="trash" onClick={() => void clearHistory()}>Delete all history</Button></div>}
      <p className="p-hint" style={{ marginTop: 12 }}>Tip: right after a dictation the pill shows Undo, and Ctrl+Z in the field also takes it back.</p>
      <Chip kind="line">Stored in this browser only</Chip>
    </>
  );
}

/** Saved meeting notes, newest first: read, copy, download as Markdown (same layout as the desktop app's notes) or delete. */
export function MeetingsSection() {
  const [list, setList] = useState<Meeting[]>([]);
  const [open, setOpen] = useState("");
  const [copied, setCopied] = useState("");
  useEffect(() => {
    const read = () => void getMeetings().then(setList);
    read();
    const fn = (c: Record<string, unknown>, a: string) => { if (a === "local" && c.meetings) read(); };
    chrome.storage.onChanged.addListener(fn as never);
    return () => chrome.storage.onChanged.removeListener(fn as never);
  }, []);
  const download = (m: Meeting) => {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([meetingMarkdown(m)], { type: "text/markdown" }));
    a.download = `${m.title.replace(/^Meeting notes, /, "meeting-").replace(/[: ]/g, "-")}.md`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  };
  return (
    <>
      <MeetingCard micOnly />
      <div style={{ height: 14 }} />
      {list.length === 0 && <Card><div className="p-hint" style={{ textAlign: "center", padding: 14 }}>No meeting notes yet. Open the call in a tab, then press Start in the Voicio popup's Meeting tab.</div></Card>}
      {list.length > 0 && (
        <Card style={{ padding: 4 }}>
          {list.map((m) => (
            <div key={m.id} className="v-row" style={{ alignItems: "flex-start", padding: "10px 12px", gap: 12, flexWrap: "wrap" }}>
              <button className="p-link" style={{ flex: 1, minWidth: 0, textAlign: "left", textDecoration: "none", color: "var(--tx)" }} aria-expanded={open === m.id} onClick={() => setOpen(open === m.id ? "" : m.id)}>
                <div className="p-label">{m.title.replace(/^Meeting notes, /, "Meeting, ")}</div>
                <div className="p-hint">{fmtTime(m.secs)} · {[...new Set(m.lines.map((l) => l.who))].join(", ")} · {m.lines.length} {m.lines.length === 1 ? "line" : "lines"}</div>
              </button>
              <Button icon={copied === m.id ? "check" : "copy"} onClick={() => { void navigator.clipboard.writeText(meetingMarkdown(m)).then(() => { setCopied(m.id); setTimeout(() => setCopied(""), 1500); }); }}>{copied === m.id ? "Copied" : "Copy"}</Button>
              <Button icon="download" onClick={() => download(m)}>Download</Button>
              <IconButton icon="trash" label="Delete these notes" destructive onClick={() => void deleteMeeting(m.id)} />
              {open === m.id && <div style={{ flexBasis: "100%", whiteSpace: "pre-wrap", font: "400 14px/21px var(--font)", overflowWrap: "anywhere" }} dir="auto">{meetingMarkdown(m).split("\n").slice(3).join("\n").replace(/\*\*/g, "")}</div>}
            </div>))}
        </Card>
      )}
      <div style={{ marginTop: 12 }}><Chip kind="line">Stored in this browser only</Chip></div>
    </>
  );
}
