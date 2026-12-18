/* The pill's motion model: the same constants and curves as the desktop `pill/model.rs` / `paint.rs` (and the GNOME
   extension's `Pill`). Pure and time-injected, so it is unit-tested; the canvas painter only reads it.
   Ripple leaves the core: each ring hears the voice RING_DELAY later than the one inside it. Attack ~8 ms, release ~120 ms. */
import { hexRgb, type PillPalette, type RGB } from "./theme";

export type PillState = "listening" | "warming" | "working" | "done" | "info" | "warn" | "error";

export const CELLS: [number, number][] = [];
for (let r = -3; r <= 3; r++) for (let q = -3; q <= 3; q++) if (Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r)) <= 3) CELLS.push([q, r]);
export const ringOf = ([q, r]: [number, number]) => Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r));
export const cellPos = ([q, r]: [number, number]): [number, number] => [Math.sqrt(3) * (q + r / 2), 1.5 * r];
const TICK = new Set(["-1,-1", "-1,0", "-1,1", "0,0", "1,-1", "2,-2", "3,-3"]);

export const PITCH = (92 / 11.6) * 0.32, HEX = 0.9, LATTICE_X = 26, CAP_H = 40;
const REST = [1, 0.86, 0.68, 0.5], VOICE = [1, 1, 0.97, 0.9], REST_K = [1.12, 0.9, 0.86, 0.84], VOICE_K = [1.3, 1.1, 1.06, 1.02];
export const RING_DELAY = 0.035, CELL_JITTER = 0.02, LIFT_UP = 0.018, LIFT_DOWN = 0.09, VOICE_UP = 0.008, VOICE_DOWN = 0.12, STEP = 1 / 240;

const mix = (a: readonly number[], b: readonly number[], t: number): number[] => a.map((v, i) => v + (b[i]! - v) * t);
const flat = (s: RGB[]): RGB[] => [mix(s[1]!, s[0]!, 0.5) as RGB, s[1]!, mix(s[1]!, s[2]!, 0.45) as RGB];
const bevel = (c: RGB): RGB[] => [mix(c, [1, 1, 1], 0.4) as RGB, c, mix(c, [0, 0, 0], 0.25) as RGB];
const jit = (i: number) => (((i * 37) % 11) / 11) * CELL_JITTER;
const smooth = (a: number, b: number, x: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };

export interface Look { k: number; a: number; s: RGB[] }
const lerpLook = (a: Look, b: Look, t: number): Look => (t <= 0 ? a : { k: a.k + (b.k - a.k) * t, a: a.a + (b.a - a.a) * t, s: a.s.map((c, i) => mix(c, b.s[i]!, t) as RGB) });

/** Loudness in dBFS against the room and the speaker's peak (`Level` in model.rs). Returns 0..1. */
export class Level {
  peak = -46; room = -62; started = false;
  feed(rms: number, dt: number): number {
    const db = 20 * Math.log10(Math.max(0, rms) + 1e-6);
    if (!this.started && rms <= 1e-5) return 0;
    if (!this.started) { this.started = true; this.room = Math.max(-62, db); }
    this.peak = db > this.peak ? db : this.peak - Math.max(0, this.peak - db) * (1 - Math.exp(-dt / 2.5));
    this.room = db < this.room ? this.room + (db - this.room) * (1 - Math.exp(-dt / 0.3)) : this.room + (db - this.room) * (1 - Math.exp(-dt / 6)) * 0.2;
    this.room = Math.max(-62, this.room);
    this.peak = Math.max(this.peak, this.room + 14, -46);
    return Math.pow(Math.min(1, Math.max(0, (db - this.room - 4.5) / (this.peak - this.room - 4.5))), 0.8);
  }
}

/** The offscreen document reports (dB + 60) / 45 clamped to 0..1; back to an RMS amplitude. */
export const rmsFromLevel = (v: number) => Math.pow(10, (Math.max(0, Math.min(1, v)) * 45 - 60) / 20);

export class PillModel {
  state: PillState = "listening";
  level = new Level();
  voice = 0; slow = 0; kick = 0; working = 0; done = 0; fail = 0; amber = 0; warming = 0; glow = 0; noise = 0; clock = 0;
  hist: number[] = Array(48).fill(0);
  lift: number[] = Array(37).fill(0);
  rings = [0, 0, 0, 0];
  /** Onsets since the last read, for the outer ripple rings. */
  onsets = 0;
  private acc = 0;
  private wasKick = false;
  pal: PillPalette;
  ink = ""; CREAM: RGB[] = []; CORE: RGB[] = []; AMBER: RGB[] = []; LIME: RGB[] = []; CORAL: RGB[] = []; SLATE: RGB[] = [];
  text: RGB = [1, 1, 1]; dim: RGB = [1, 1, 1];
  reduced: boolean;

  constructor(pal: PillPalette, reduced = false) { this.pal = pal; this.reduced = reduced; this.setPalette(pal); }

  setPalette(p: PillPalette) {
    this.pal = p; this.ink = p.ink;
    this.CREAM = p.cream.map(hexRgb); this.CORE = p.core.map(hexRgb);
    this.AMBER = bevel(hexRgb(p.amber)); this.LIME = bevel(hexRgb(p.lime)); this.CORAL = bevel(hexRgb(p.coral)); this.SLATE = bevel(hexRgb(p.hush));
    this.text = hexRgb(p.text); this.dim = mix(hexRgb(p.text), hexRgb(p.ink), 0.3) as RGB;
  }

  setState(s: PillState) {
    if (s === this.state) return;
    if (s === "listening" || s === "warming") { if (this.state !== "listening" && this.state !== "warming") this.level = new Level(); }
    this.state = s;
  }

  private approach(k: "working" | "done" | "fail" | "amber" | "warming" | "glow" | "noise", t: number, rate: number, h: number) {
    this[k] += (t - this[k]) * (this.reduced ? 1 : 1 - Math.exp(-rate * h));
  }

  /** Advance by any elapsed time (fixed 1/240 s steps, so the 8 ms attack is exact at any frame rate). `rms` is the newest mic RMS. */
  advance(dt: number, rms: number) {
    this.acc += Math.min(0.25, dt);
    while (this.acc >= STEP) { this.acc -= STEP; this.step(STEP, rms); }
  }

  step(h: number, rms: number) {
    this.clock += h;
    const st = this.state, listening = st === "listening" || st === "warming";
    const lv = listening ? this.level.feed(rms, h) : 0;
    this.voice += (lv - this.voice) * (1 - Math.exp(-h / (lv > this.voice ? VOICE_UP : VOICE_DOWN)));
    this.slow += (this.voice - this.slow) * (1 - Math.exp(-h / 0.12));
    this.kick = Math.max(this.kick * Math.exp(-h / 0.15), Math.min(1, Math.max(0, (this.voice - this.slow) * 3)));
    // An onset: the kick crosses a threshold upward (for the outer ripple rings).
    const hot = this.kick > 0.5;
    if (hot && !this.wasKick) this.onsets++;
    this.wasKick = hot;
    this.approach("working", st === "working" || st === "done" ? 1 : 0, 9, h);
    this.approach("done", st === "done" || st === "info" ? 1 : 0, 11, h);
    this.approach("fail", st === "error" ? 1 : 0, 14, h);
    this.approach("amber", st === "warn" ? 1 : 0, 14, h);
    this.approach("warming", st === "warming" ? 1 : 0, 3, h);
    this.approach("glow", listening ? this.voice : 0, 10, h);
    this.approach("noise", listening && this.level.started ? Math.min(1, Math.max(0, (this.level.room + 60) / 26)) : 0, 3, h);
    const d = listening && st === "listening" ? Math.min(1, 1.15 * (1 - Math.exp(-1.5 * (this.voice + 0.35 * this.kick)))) : 0;
    this.hist.pop(); this.hist.unshift(d);
    const ease = (x: number, t: number) => (this.reduced ? t : x + (t - x) * (1 - Math.exp(-h / (t > x ? LIFT_UP : LIFT_DOWN))));
    for (let k = 0; k < 4; k++) this.rings[k] = ease(this.rings[k]!, this.hist[Math.round((k * RING_DELAY) / h)] ?? 0);
    for (let i = 0; i < 37; i++) { const g = ringOf(CELLS[i]!); this.lift[i] = ease(this.lift[i]!, this.hist[Math.round((g * RING_DELAY + jit(i)) / h)] ?? 0); }
  }

  /** Brightness of the loudness border glow, 0..1 (also what the bloom and rim light scale with). */
  get glowLevel() { return Math.min(1, this.glow * 2.5 + 0.4 * this.kick); }
  /** 1 while the capsule is in a calm listening look, 0 once working / typed / problem colours take over. */
  get calm() { return (1 - this.working) * (1 - this.done) * (1 - this.fail) * (1 - this.amber); }

  look(i: number): Look {
    const c = CELLS[i]!, g = ringOf(c), [x, y] = cellPos(c), t = this.clock, v = this.lift[i]!;
    const wave = this.reduced ? 0 : Math.sin(Math.PI * 2 * t / 2.4 - g * 0.9 - jit(i) * 40);
    const warm = g === 1 ? 0.3 + 0.55 * v : g === 2 ? 0.45 * v : g === 3 ? 0.35 * v : 0;
    let l: Look = {
      k: (REST_K[g]! + (VOICE_K[g]! - REST_K[g]!) * v) * (1 + 0.035 * wave * (1 - v)),
      a: Math.min(1, REST[g]! + (VOICE[g]! - REST[g]!) * v + 0.06 * wave * (1 - v)),
      s: g === 0 ? this.CORE : flat([0, 1, 2].map((k) => mix(this.CREAM[k]!, this.CORE[k]!, warm) as RGB)),
    };
    if (g === 3) {
      const hush = Math.min(1, Math.max(0, smooth(0.45, 0.9, this.noise) * Math.pow(1 - Math.max(v, this.lift[0]!), 2)));
      l = lerpLook(l, { k: 0.92, a: 0.8, s: this.SLATE }, hush);
    }
    if (this.warming > 0.001) {
      const lit = Math.min(1, Math.max(0, (this.warming * 1.3 - (g / 3) * 0.45) * 3));
      const hl = Math.max(0, 1 - Math.abs(g - ((t * 2.4) % 5) + 1) / 1.2);
      l = { ...l, a: Math.min(1, l.a * (0.25 + 0.75 * lit) + 0.3 * hl * lit), k: l.k + 0.06 * hl * lit };
    }
    const w = Math.pow((Math.cos(Math.atan2(y, x) + 0.9 - t * 4 + g * 0.75) + 1) / 2, 1.5), beat = this.reduced ? 0 : Math.sin(t * 5);
    const work: Look = g === 0 ? { k: 0.92 + 0.06 * beat, a: 0.8 + 0.2 * beat, s: this.AMBER } : { k: 0.82 + 0.2 * w, a: 0.14 + 0.86 * w, s: this.AMBER };
    l = lerpLook(l, work, this.working);
    const d = Math.min(1, Math.max(0, this.done * 1.5 - g * 0.12)), pop = 0.12 * Math.sin(Math.PI * d), tk = TICK.has(c.join(","));
    const typed: Look = tk ? { k: 0.88 + 0.16 * d + pop, a: 0.28 + 0.72 * d, s: this.LIME } : { k: 0.88 - 0.04 * pop, a: 0.28, s: flat(this.CREAM) };
    l = lerpLook(l, typed, Math.min(1, this.done));
    l = lerpLook(l, { k: 0.9, a: 0.6 * (0.88 + 0.12 * Math.sin(t * 2.4 - g * 0.6)), s: this.AMBER }, this.amber);
    return lerpLook(l, { k: 0.92 + 0.02 * Math.sin(t * 3), a: (g >= 2 ? 0.6 : 0.95) * (0.9 + 0.1 * Math.sin(t * 3 - g * 0.5)), s: this.CORAL }, this.fail);
  }
}
