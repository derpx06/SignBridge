/* The dictation shortcut as a pure state machine: a port of the desktop `engine/crates/app/src/trigger.rs`, so the browser
   and the desktop app behave the same. Time is passed in (ms), nothing here touches the DOM.
   - hold:        listens exactly while the key is held; a press under MIN_HOLD is discarded with a hint, never latched.
   - toggle:      a press starts, the next press stops.
   - hold-or-tap: holding is push-to-talk, a quick tap latches until the next tap.
   Key auto-repeat is never a second press; a release always ends a hold (after a short tail, so the last word is not clipped);
   a lost release (focus change, tab switch) is healed by `forgetHold` / `release` from the caller. */

export type Mode = "hold" | "toggle" | "hold-or-tap";
export type Dictation = "idle" | "listening" | "busy";
export type Action = "none" | "start" | "stop" | "discard" | "busy";

export const HOLD_TO_TALK = 300, MIN_HOLD = 250, RELEASE_GRACE = 50, RELEASE_TAIL = 150, DEBOUNCE = 30, STALE_HELD = 1500;

export class Trigger {
  private held = false;
  private startedAt: number | null = null;
  private lastPress: number | null = null;
  private release_: { at: number; effective: number } | null = null;
  private queued = false;
  private active: Mode;
  private lastEvent: number | null = null;
  constructor(private mode: Mode = "hold") { this.active = mode; }

  setMode(m: Mode) { this.mode = m; }
  hasQueued() { return this.queued; }
  /** The previous dictation just finished: true when the key pressed meanwhile is still down, which then starts a new hold. */
  takeQueued(now: number): boolean {
    const go = this.queued && this.held; this.queued = false;
    if (go) { this.startedAt = now; this.active = this.mode; }
    return go;
  }
  holding() { return this.held && this.startedAt !== null; }
  isDown() { return this.held; }

  press(now: number, d: Dictation): Action {
    if (this.release_) {
      if (now - this.release_.at < RELEASE_GRACE) { this.release_ = null; this.held = true; this.lastEvent = now; return "none"; } // repeat
      const settled = this.settle();
      this.held = false;
      if (settled === "stop" || settled === "discard") { this.held = true; this.lastPress = now; this.lastEvent = now; this.queued = true; return settled; }
    }
    if (this.held) {
      if (this.lastEvent !== null && now - this.lastEvent > STALE_HELD) { this.held = false; this.startedAt = null; } // the release never arrived
      else { this.lastEvent = now; return "none"; } // auto-repeat
    }
    if (this.lastPress !== null && now - this.lastPress < DEBOUNCE) return "none";
    this.held = true; this.lastPress = now; this.lastEvent = now;
    if (d === "idle") { this.startedAt = now; this.active = this.mode; return "start"; }
    if (d === "listening") { this.startedAt = null; return "stop"; }
    this.startedAt = null; this.queued = this.mode !== "toggle"; return "busy";
  }

  release(now: number) {
    if (!this.held) return;
    this.held = false; this.queued = false; this.lastEvent = now;
    if (this.startedAt !== null) {
      const heldToTalk = this.active !== "toggle" && now - this.startedAt >= Math.min(MIN_HOLD, HOLD_TO_TALK);
      this.release_ = { at: now, effective: now + (heldToTalk ? RELEASE_TAIL : RELEASE_GRACE) };
    }
  }

  /** Call when time passes: acts on a release whose grace period has ended. */
  due(now: number): Action { return this.release_ && now >= this.release_.effective ? this.settle() : "none"; }
  deadline(): number | null { return this.release_ ? this.release_.effective : null; }

  private settle(): Action {
    const r = this.release_; this.release_ = null;
    if (!r || this.startedAt === null) return "none";
    const heldFor = r.at - this.startedAt; this.startedAt = null;
    if (this.active === "hold") return heldFor >= MIN_HOLD ? "stop" : "discard";
    if (this.active === "hold-or-tap" && heldFor >= HOLD_TO_TALK) return "stop";
    return "none"; // a tap: keep listening until the next press
  }

  /** The key-up was lost (focus change, screen lock): stop waiting for it. */
  forgetHold() { this.held = false; }
  /** The dictation ended some other way (cancel, error, silence). The key may still be down, so `held` survives: a repeat is not a new press. */
  reset() { const { held, queued, lastEvent, active } = this; this.held = held; this.startedAt = null; this.lastPress = null; this.release_ = null; this.queued = queued; this.lastEvent = lastEvent; this.active = active; }
}

/** "Alt+Shift+V" / "F9" / "Ctrl+Space": the key and the modifiers it needs. */
export interface Combo { ctrl: boolean; alt: boolean; shift: boolean; meta: boolean; key: string }
export function parseCombo(text: string): Combo | null {
  const parts = text.split("+").map((s) => s.trim()).filter(Boolean);
  if (!parts.length) return null;
  const c: Combo = { ctrl: false, alt: false, shift: false, meta: false, key: "" };
  for (const p of parts) {
    const l = p.toLowerCase();
    if (l === "ctrl" || l === "control" || l === "⌃") c.ctrl = true;
    else if (l === "alt" || l === "option" || l === "⌥") c.alt = true;
    else if (l === "shift" || l === "⇧") c.shift = true;
    else if (l === "meta" || l === "cmd" || l === "command" || l === "⌘" || l === "win") c.meta = true;
    else c.key = l === "space" ? " " : l;
  }
  return c.key ? c : null;
}
const keyOf = (e: { key: string; code: string }) => (/^Key[A-Z]$/.test(e.code) ? e.code.slice(3).toLowerCase() : /^Digit\d$/.test(e.code) ? e.code.slice(5) : e.key.toLowerCase());
export const comboDown = (c: Combo, e: KeyboardEvent) => keyOf(e) === c.key && e.ctrlKey === c.ctrl && e.altKey === c.alt && e.shiftKey === c.shift && e.metaKey === c.meta;
/** Releasing the main key or any of its modifiers ends a hold. */
export const comboUp = (c: Combo, e: KeyboardEvent) => keyOf(e) === c.key || (c.alt && e.key === "Alt") || (c.shift && e.key === "Shift") || (c.ctrl && e.key === "Control") || (c.meta && e.key === "Meta");
/** A modifier the combo needs is no longer down on this event: the release was lost. */
export const modifierLost = (c: Combo, e: { ctrlKey: boolean; altKey: boolean; shiftKey: boolean; metaKey: boolean }) => (c.ctrl && !e.ctrlKey) || (c.alt && !e.altKey) || (c.shift && !e.shiftKey) || (c.meta && !e.metaKey);
export const comboLabel = (c: Combo) => [c.ctrl && "Ctrl", c.alt && "Alt", c.shift && "Shift", c.meta && "Meta", c.key === " " ? "Space" : c.key.length === 1 ? c.key.toUpperCase() : c.key.toUpperCase().replace(/^F(\d+)$/, "F$1")].filter(Boolean).join("+");
