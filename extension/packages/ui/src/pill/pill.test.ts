import { describe, expect, it } from "vitest";
import { CELLS, PillModel, ringOf, rmsFromLevel } from "./model";
import { PALETTES, contrast, customPalette, hexRgb, resolvePalette } from "./theme";

describe("themes", () => {
  it("every preset reads: text and the accent core against the ink", () => {
    for (const [id, p] of Object.entries(PALETTES)) {
      expect(contrast(hexRgb(p.text), hexRgb(p.ink)), `${id} text`).toBeGreaterThanOrEqual(4.5);
      expect(contrast(hexRgb(p.amberText), hexRgb(p.ink)), `${id} amber`).toBeGreaterThanOrEqual(4.5);
      expect(contrast(hexRgb(p.limeText), hexRgb(p.ink)), `${id} lime`).toBeGreaterThanOrEqual(4.5);
      expect(contrast(hexRgb(p.coralText), hexRgb(p.ink)), `${id} coral`).toBeGreaterThanOrEqual(4.5);
    }
  });
  it("the Custom accent is lifted to 4.5:1 on its ink at every hue", () => {
    for (let h = 0; h < 360; h += 5) {
      const p = customPalette(h);
      expect(contrast(hexRgb(p.core[1]), hexRgb(p.ink)), `hue ${h}`).toBeGreaterThanOrEqual(4.5);
      expect(contrast(hexRgb(p.text), hexRgb(p.ink)), `hue ${h} text`).toBeGreaterThanOrEqual(4.5);
    }
  });
  it("a red accent keeps the problem colour distinguishable", () => { expect(customPalette(5).coral).toBe("#ff8f7a"); expect(customPalette(200).coral).toBe("#ff6b5b"); });
  it("Auto follows the system", () => { expect(resolvePalette("auto", 0, true).light).toBe(false); expect(resolvePalette("auto", 0, false).light).toBe(true); });
});

const run = (m: PillModel, secs: number, rms: number) => { for (let t = 0; t < secs - 1e-9; t += 0.004) m.advance(Math.min(0.004, secs - t), rms); };
const loud = 0.2, room = 0.0018;

describe("pill model", () => {
  it("has 37 cells in rings 1/6/12/18", () => {
    expect(CELLS.length).toBe(37);
    const n = [0, 0, 0, 0]; CELLS.forEach((c) => n[ringOf(c)]!++);
    expect(n).toEqual([1, 6, 12, 18]);
  });
  it("attacks in about 8 ms and releases in about 120 ms", () => {
    const m = new PillModel(PALETTES.ember);
    run(m, 0.5, room);
    run(m, 0.03, loud);
    expect(m.voice).toBeGreaterThan(0.6);
    const peak = m.voice;
    run(m, 0.012, room);
    expect(m.voice).toBeGreaterThan(peak * 0.7); // release is slow
    run(m, 0.5, room);
    expect(m.voice).toBeLessThan(0.1);
  });
  it("ripples out from the core: ring 0 leads, ring 3 follows", () => {
    const m = new PillModel(PALETTES.ember);
    run(m, 0.5, room);
    run(m, 0.06, loud);
    expect(m.rings[0]!).toBeGreaterThan(m.rings[1]!);
    expect(m.rings[1]!).toBeGreaterThan(m.rings[3]!);
    expect(m.rings[3]!).toBe(0); // the outer ring has not heard it yet (3 x 35 ms)
    run(m, 0.1, loud);
    expect(m.rings[3]!).toBeGreaterThan(0.2);
  });
  it("states settle: typed lights the tick, problems go coral", () => {
    const m = new PillModel(PALETTES.ember);
    m.setState("done"); run(m, 1, room);
    expect(m.done).toBeGreaterThan(0.95);
    m.setState("error"); run(m, 1, room);
    expect(m.fail).toBeGreaterThan(0.95);
    expect(m.calm).toBeLessThan(0.1);
  });
  it("reduced motion jumps to the state with no ripple or wave", () => {
    const m = new PillModel(PALETTES.ember, true);
    m.setState("warn"); run(m, 0.01, room);
    expect(m.amber).toBeGreaterThan(0.99);
  });
  it("maps the offscreen level back to an amplitude", () => { expect(rmsFromLevel(0)).toBeCloseTo(0.001, 3); expect(rmsFromLevel(1)).toBeCloseTo(0.178, 2); });
});
