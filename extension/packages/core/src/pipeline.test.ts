import { describe, expect, it } from "vitest";
import { pipelineOptionsFrom, runPipeline } from "./pipeline";
import { initialSession, reduce } from "./state";
import { loadSettings, defaultSettings } from "./settings";
import { isForbiddenField } from "./fields";

const run = (s: string, o: Parameters<typeof runPipeline>[1] = {}) => runPipeline(s, o).text;

describe("pipeline", () => {
  it("capitalises and ends a plain sentence", () => {
    expect(run("welcome to the new office")).toBe("Welcome to the new office.");
    expect(run("hello there my friend")).toBe("Hello, there my friend."); // a comma after an opener, as on the desktop
  });
  it("new line and new paragraph", () => {
    expect(run("first line new line second line")).toBe("First line\nSecond line");
    expect(run("alpha beta gamma new paragraph delta epsilon zeta")).toBe("Alpha beta gamma.\n\nDelta epsilon zeta.");
  });
  it("scratch that removes the last phrase", () => {
    expect(run("send it to bob scratch that send it to alice")).toBe("Send it to alice.");
    expect(run("Good morning. buy milk scratch that")).toBe("Good morning.");
  });
  it("literally escapes a command", () => {
    expect(run("say literally new line to start a line")).toBe("Say new line to start a line.");
  });
  it("press enter and stop listening set flags", () => {
    const r = runPipeline("hello world press enter");
    expect(r.pressEnter).toBe(true);
    expect(r.text).toBe("Hello world");
    expect(runPipeline("hi there stop listening ignored words").stop).toBe(true);
  });
  it("applies dictionary corrections, longest first", () => {
    const dictionary = [
      { when: "kube control", write: "kubectl" },
      { when: "voice yo", write: "Voicio" },
      { when: "jason", write: "JSON" },
    ];
    expect(run("run kube control now please", { dictionary })).toBe("Run kubectl now please.");
    expect(run("welcome to voice yo", { dictionary })).toBe("Welcome to Voicio.");
    expect(run("parse jason, then stop", { dictionary })).toBe("Parse JSON, then stop.");
  });
  it("removes fillers but keeps words", () => {
    expect(run("so um I think uh we should go")).toBe("So I think we should go.");
    expect(runPipeline("um hello there friend", { removeFillers: false }).text).toBe("Um hello there friend.");
  });
  it("respects disabled commands", () => {
    expect(run("a b c new line d e f", { commands: { newLine: false } })).toBe("A b c new line d e f.");
  });
  it("fixes the pronoun I", () => {
    expect(run("i think i'm right here")).toBe("I think I'm right here.");
  });
  it("writes the way the desktop does: numbers, corrections, spoken punctuation, grammar", () => {
    expect(run("send it to rahul no wait send it to anjali")).toBe("Send it to anjali.");
    expect(run("the meeting is at three thirty p m tomorrow")).toBe("The meeting is at 3:30 p.m. tomorrow.");
    expect(run("thanks for the update comma i will check it period")).toBe("Thanks for the update, I will check it.");
    expect(run("me and him goes to the store yesterday and buyed some milk")).toBe("He and I went to the store yesterday and bought some milk.");
    expect(run("i dont think we should of shipped it")).toBe("I don't think we should have shipped it.");
  });
  it("tone: casual keeps the speaker's voice, formal writes it out", () => {
    const said = "i dont think we are gonna make it";
    expect(run(said, { tone: "casual" })).toBe("I don't think we are gonna make it.");
    expect(run(said, { tone: "semi-formal" })).toBe("I don't think we are going to make it.");
    expect(run(said, { tone: "formal" })).toBe("I do not think we are going to make it.");
  });
  it("spoken commands: style directives at the start or end, and they can be switched off", () => {
    expect(run("make it formal i cant come tomorrow because i am sick")).toBe("I cannot come tomorrow because I am sick.");
    expect(run("first open the app second tap settings third sign out")).toBe("- Open the app\n- Tap settings\n- Sign out");
    expect(run("buy milk eggs and bread make it a list")).toBe("Buy milk eggs and bread.");
    expect(run("make it formal i cant come tomorrow", { spokenCommands: false })).toBe("Make it formal I can't come tomorrow.");
    // ordinary sentences are not commands
    expect(run("i wrote it as a list yesterday and it looked fine")).toBe("I wrote it as a list yesterday and it looked fine.");
  });
  it("always lists and always email", () => {
    expect(run("buy milk, eggs, and bread", { alwaysLists: true })).toBe("- Buy milk\n- Eggs\n- Bread");
    expect(run("first fix the login second update the docs", { alwaysLists: true })).toBe("- Fix the login\n- Update the docs");
    expect(run("hi dana the draft looks good can you send it by friday thanks manas", { alwaysEmail: true })).toBe("Hi Dana,\n\nThe draft looks good. Can you send it by Friday?\n\nThanks,\nManas");
    expect(run("hi dana the draft looks good thanks manas")).toBe("Hi Dana,\n\nThe draft looks good.\n\nThanks,\nManas"); // auto-detected
    expect(run("just a plain sentence here", { alwaysEmail: true })).toBe("Just a plain sentence here.");
  });
  it("custom instructions", () => {
    expect(run("the color of the logo is great", { customInstructions: "Use British spelling." })).toBe("The colour of the logo is great.");
    expect(run("this is great news!", { customInstructions: "Never use exclamation marks." })).toBe("This is great news.");
    expect(run("hi dana the draft looks good thanks manas", { customInstructions: "Sign emails as Sam." })).toBe("Hi Dana,\n\nThe draft looks good.\n\nThanks,\nSam");
    expect(run("we use voicio daily", { customInstructions: "Product names: Voicio" })).toBe("We use Voicio daily.");
  });
  it("new line markers survive the cleanup, and literally still escapes them", () => {
    expect(run("first line new line second line")).toBe("First line\nSecond line");
    expect(run("say literally new paragraph when you want one")).toBe("Say new paragraph when you want one.");
  });
  it("settings map to pipeline options", () => {
    const o = pipelineOptionsFrom({ ...defaultSettings(), tone: "formal", alwaysLists: true, instructions: "British spelling" });
    expect([o.tone, o.alwaysLists, o.customInstructions, o.spokenCommands]).toEqual(["formal", true, "British spelling", true]);
  });
  it("returns empty for nothing", () => {
    expect(run("")).toBe("");
    expect(run("um uh")).toBe("");
  });
});

describe("state machine", () => {
  it("runs a full take", () => {
    let s = initialSession(true);
    s = reduce(s, { type: "start" });
    s = reduce(s, { type: "partial", words: ["hi"] });
    s = reduce(s, { type: "stop" });
    s = reduce(s, { type: "final", text: "Hi." });
    s = reduce(s, { type: "inserted" });
    expect(s.rec).toBe("done");
  });
  it("cannot start without a model; Esc returns to ready", () => {
    expect(reduce(initialSession(false), { type: "start" }).rec).toBe("nomodel");
    expect(reduce(initialSession(false), { type: "start", cloudOnly: true }).rec).toBe("listening");
    const l = reduce(initialSession(true), { type: "start" });
    expect(reduce(l, { type: "cancel" }).rec).toBe("ready");
    expect(reduce(l, { type: "fail", error: "mic-blocked" }).error).toBe("mic-blocked");
  });
});

describe("settings and fields", () => {
  it("recovers from broken storage", () => {
    expect(loadSettings({ mode: "nope", insertAs: "paste" }).insertAs).toBe("paste");
    expect(loadSettings({ mode: "nope" }).mode).toBe(defaultSettings().mode);
    expect(loadSettings(null)).toEqual(defaultSettings());
    expect(loadSettings({ pillOffset: { x: 12, y: -40 } }).pillOffset).toEqual({ x: 12, y: -40 });
    expect(loadSettings({ pillOffset: "nope" }).pillOffset).toEqual({ x: 0, y: 0 });
  });
  it("blocks password and card fields", () => {
    expect(isForbiddenField({ type: "password" })).toBe(true);
    expect(isForbiddenField({ type: "text", autocomplete: "section-x cc-number" })).toBe(true);
    expect(isForbiddenField({ type: "text", autocomplete: "email" })).toBe(false);
  });
});
