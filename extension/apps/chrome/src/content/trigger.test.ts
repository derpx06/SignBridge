import { describe, expect, it } from "vitest";
import { Trigger, parseCombo } from "./trigger";

describe("Trigger: hold", () => {
  it("records while held and stops after the tail", () => {
    const t = new Trigger("hold");
    expect(t.press(0, "idle")).toBe("start"); expect(t.holding()).toBe(true);
    t.release(2000);
    expect(t.due(2100)).toBe("none"); expect(t.due(2160)).toBe("stop");
  });
  it("a quick tap never latches", () => {
    const t = new Trigger("hold");
    t.press(0, "idle"); t.release(120);
    expect(t.due(200)).toBe("discard");
    expect(t.press(1000, "idle")).toBe("start");
  });
  it("key repeat is never a second press, release always stops", () => {
    const t = new Trigger("hold");
    expect(t.press(0, "idle")).toBe("start");
    expect(t.press(500, "listening")).toBe("none"); expect(t.press(540, "listening")).toBe("none");
    t.release(900); expect(t.due(1100)).toBe("stop");
  });
  it("a hold begun while finishing starts when that ends; a tap does not", () => {
    const t = new Trigger("hold");
    expect(t.press(0, "busy")).toBe("busy");
    expect(t.takeQueued(400)).toBe(true); t.release(2000); expect(t.due(2200)).toBe("stop");
    const u = new Trigger("hold"); u.press(0, "busy"); u.release(100); expect(u.takeQueued(400)).toBe(false);
  });
  it("a cancel while the key is down does not restart on repeat", () => {
    const t = new Trigger("hold");
    t.press(0, "idle"); t.reset();
    expect(t.press(500, "idle")).toBe("none");
    t.release(900); expect(t.due(1100)).toBe("none");
    expect(t.press(2000, "idle")).toBe("start");
  });
  it("heals a lost release: a press long after the last event is a new press", () => {
    const t = new Trigger("hold");
    t.press(0, "idle");
    expect(t.press(5000, "idle")).toBe("start");
  });
  it("forgetHold lets the next press start", () => {
    const t = new Trigger("hold"); t.press(0, "idle"); t.forgetHold(); expect(t.press(10, "idle")).toBe("none"); // inside the debounce window
    expect(t.press(400, "idle")).toBe("start");
  });
});

describe("Trigger: toggle and hold-or-tap", () => {
  it("toggle: press starts, next press stops, release does nothing", () => {
    const t = new Trigger("toggle");
    expect(t.press(0, "idle")).toBe("start"); t.release(2000); expect(t.due(2300)).toBe("none");
    expect(t.press(5000, "listening")).toBe("stop");
  });
  it("hold-or-tap: a tap latches, a hold is push-to-talk", () => {
    const t = new Trigger("hold-or-tap");
    expect(t.press(0, "idle")).toBe("start"); t.release(120); expect(t.due(300)).toBe("none");
    expect(t.press(3000, "listening")).toBe("stop"); t.release(3100);
    const h = new Trigger("hold-or-tap");
    h.press(0, "idle"); h.release(1500); expect(h.due(1700)).toBe("stop");
  });
  it("a mode switch mid-dictation does not change how it ends", () => {
    const t = new Trigger("hold"); t.press(0, "idle"); t.setMode("toggle"); t.release(1500); expect(t.due(1700)).toBe("stop");
  });
});

describe("parseCombo", () => {
  it("reads keys and modifiers", () => {
    expect(parseCombo("Alt+Shift+V")).toEqual({ ctrl: false, alt: true, shift: true, meta: false, key: "v" });
    expect(parseCombo("F9")?.key).toBe("f9");
    expect(parseCombo("")).toBeNull(); expect(parseCombo("Alt+")).toBeNull();
  });
});
