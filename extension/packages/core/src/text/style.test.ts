import { describe, expect, it } from "vitest";
import { defaultStyle, extractDirective, numberList, resolveStyle, resolveText } from "./style";

describe("spoken commands (style directives)", () => {
  it("at the start: change the style and are removed", () => {
    let [d, rest] = extractDirective("Email mode. hey sarah just following up on the proposal");
    expect(d.context).toBe("email");
    expect(rest).toBe("Hey sarah just following up on the proposal");
    [d, rest] = extractDirective("make it formal, i cannot attend tomorrow");
    expect(d.styling).toBe("formal");
    expect(rest).toBe("I cannot attend tomorrow");
    [d, rest] = extractDirective("casual mode as a list. milk eggs and bread");
    expect([d.styling, d.structure]).toEqual(["casual", "lists"]);
    expect(rest).toBe("Milk eggs and bread");
  });
  it.each([
    ["write it as a list okay so the first thing to do is fix it second is to test it", "lists", "Okay so the first thing to do is fix it second is to test it"],
    ["Please make this a list. milk eggs and bread", "lists", "Milk eggs and bread"],
    ["okay so can you put this in bullet points the plan is a b and c", "lists", "The plan is a b and c"],
    ["turn this into bullet points we need milk eggs and bread", "lists", "We need milk eggs and bread"],
    ["I want this as a numbered list buy milk then buy eggs", "lists", "Buy milk then buy eggs"],
    ["give me this as a list apples oranges pears", "lists", "Apples oranges pears"],
    ["buy milk eggs and bread make it a list", "lists", "Buy milk eggs and bread"],
    ["buy milk eggs and bread. Put that in bullet points please", "lists", "Buy milk eggs and bread."],
    ["buy milk eggs and bread and as a list", "lists", "Buy milk eggs and bread"],
    ["format this as a list: milk, eggs", "lists", "Milk, eggs"],
    ["use bullet points the app needs three things", "lists", "The app needs three things"],
    ["make it as a paragraph first this then that", "prose", "First this then that"],
  ])("commands at the start or end are obeyed and removed: %s", (said, structure, text) => {
    const [d, t] = extractDirective(said);
    expect(d.structure).toBe(structure);
    expect(t).toBe(text);
  });
  it("tone and email commands", () => {
    let [d, t] = extractDirective("make it more formal i cannot come tomorrow");
    expect([d.styling, t]).toEqual(["formal", "I cannot come tomorrow"]);
    [d, t] = extractDirective("i cannot come tomorrow could you make that formal");
    expect([d.styling, t]).toEqual(["formal", "I cannot come tomorrow"]);
    [d] = extractDirective("write this as an email and make it formal hi dana thanks");
    expect([d.context, d.styling]).toEqual(["email", "formal"]);
    [d] = extractDirective("make it a numbered list one two three");
    expect([d.numbered, d.structure]).toEqual([true, "lists"]);
    [d, t] = extractDirective("make it formal");
    expect([d.styling, t]).toEqual(["formal", ""]);
  });
  it.each([
    "I wrote it as a list yesterday",
    "she shared the recipe as a list",
    "Email John about the meeting tomorrow",
    "we should write this as an email",
    "we should write this as an email later",
    "make a list of the things to buy",
    "the list mode of the app is broken",
    "I like bullet points in slides",
    "do the dishes before dinner",
    "he wants it formal",
    "the steps to reproduce are in the ticket",
    "send it to the team in a formal way tomorrow",
    "can you check the list",
    "that was a casual conversation",
    "steps to fix it",
    "The list mode of the app is broken",
  ])("ordinary prose is never a command: %s", (said) => {
    const [d, t] = extractDirective(said);
    expect(d).toEqual({ numbered: false });
    expect(t).toBe(said);
  });
  it("auto structure finds lists and emails by itself", () => {
    expect(resolveStyle(defaultStyle(), "first open it second test it third ship it").structure).toBe("lists");
    expect(resolveStyle(defaultStyle(), "bullet milk bullet eggs").structure).toBe("lists");
    expect(resolveStyle(defaultStyle(), "the first was too expensive and the second was late").structure).toBe("auto");
    expect(resolveStyle(defaultStyle(), "we leave early next week").structure).toBe("auto");
    expect(resolveStyle(defaultStyle(), "hi dana the draft looks good thanks manas").context).toBe("email");
    expect(resolveStyle({ ...defaultStyle(), structure: "prose" }, "first a second b third c").structure).toBe("prose");
  });
  it("resolveText honours ignoreVoice", () => {
    const [s, t] = resolveText({ ...defaultStyle(), ignoreVoice: true }, "make it formal i cant come");
    expect([s.styling, t]).toEqual(["semi-formal", "make it formal i cant come"]);
  });
  it("numbered lists", () => {
    expect(numberList("Intro\n- milk\n* eggs\n- bread")).toBe("Intro\n1. milk\n2. eggs\n3. bread");
  });
});
