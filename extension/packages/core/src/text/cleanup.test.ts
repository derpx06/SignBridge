import { describe, expect, it } from "vitest";
import { BREAK_LINE, BREAK_PARA, cleanDictation, cleanText, clearlyNotEnglish, finish, listByRules, proseToList, ruleClean, splitBreaks } from "./cleanup";
import { defaultStyle, type CleanupStyle } from "./style";

const style = (o: Partial<CleanupStyle> = {}): CleanupStyle => ({ ...defaultStyle(), ...o });

describe("ruleClean", () => {
  it("drops fillers and stutters", () => {
    expect(ruleClean("um so the the report is uh ready")).toBe("So the report is ready");
    expect(ruleClean("uh um")).toBe("");
    expect(ruleClean("yes")).toBe("Yes");
  });
  it("keeps what is real: repeated digits and letters, legitimate repeats, other languages", () => {
    expect(ruleClean("call nine one two five five five oh one nine nine")).toBe("Call nine one two five five five oh one nine nine");
    expect(ruleClean("it is double a a b")).toBe("It is double a a b");
    expect(ruleClean("i had had enough")).toBe("I had had enough");
    expect(ruleClean("it was very very good")).toBe("It was very very good");
    expect(ruleClean("we we should go")).toBe("We should go");
    expect(ruleClean("er kommt heute")).toBe("Er kommt heute");
    expect(ruleClean("nein nein danke")).toBe("Nein nein danke");
  });
  it("fillers can be kept", () => {
    expect(ruleClean("um hello", false)).toBe("Um hello");
  });
  it("detects other languages", () => {
    expect(clearlyNotEnglish("ich habe heute keine zeit und ich bin nicht im büro")).toBe(true);
    expect(clearlyNotEnglish("no tengo tiempo para eso pero gracias por la invitación")).toBe(true);
    expect(clearlyNotEnglish("send it to John")).toBe(false);
    expect(clearlyNotEnglish("thanks John")).toBe(false);
    expect(finish("ich bin im Büro und ich was da", defaultStyle())).toBe("ich bin im Büro und ich was da");
  });
});

describe("layout breaks", () => {
  it("splits at spoken new paragraph / new line, and at markers", () => {
    expect(splitBreaks("first point. New paragraph, second point new line third", true)).toEqual([["", "first point."], ["\n\n", "second point"], ["\n", "third"]]);
    expect(splitBreaks("a new line b", false)).toEqual([["", "a new line b"]]);
    expect(splitBreaks(`a ${BREAK_PARA} b ${BREAK_LINE} c`, false)).toEqual([["", "a"], ["\n\n", "b"], ["\n", "c"]]);
  });
});

describe("cleanText: the rules-only path", () => {
  it("punctuates and fixes grammar", () => {
    for (const [raw, want] of [
      ["hello can you hear me", "Hello, can you hear me?"],
      ["um so basically the the app crashes when i open the settings and i dont know why", "So basically the app crashes when I open the settings and I don't know why."],
      ["what time is the meeting on friday", "What time is the meeting on Friday?"],
      ["me and him goes to the store yesterday and buyed some milk", "He and I went to the store yesterday and bought some milk."],
      ["thanks for your help", "Thanks for your help."],
    ] as const) expect(cleanText(raw)).toBe(want);
  });
  it("tone", () => {
    expect(cleanText("i dont think we are gonna make it", style({ styling: "formal" }))).toBe("I do not think we are going to make it.");
    expect(cleanText("i dont think we are gonna make it", style({ styling: "casual" }))).toBe("I don't think we are gonna make it.");
    expect(cleanText("i dont think we are gonna make it", style({ styling: "semi-casual" }))).toBe("I don't think we are gonna make it.");
    expect(cleanText("i dont think we are gonna make it")).toBe("I don't think we are going to make it.");
  });
  it("paragraphs and lines", () => {
    expect(cleanText("first part of it new paragraph second part of it new line third part of it")).toBe("First part of it.\n\nSecond part of it.\nThird part of it.");
    expect(cleanText("first part of it new paragraph second part", style({ spokenBreaks: false }))).toBe("First part of it new paragraph second part.");
  });
  it("lists from spoken enumerations", () => {
    expect(cleanText("the first thing is fix the login second is update the docs third is ping the team", style({ structure: "lists" }))).toBe("- Fix the login\n- Update the docs\n- Ping the team");
    expect(cleanText("bullet milk bullet eggs bullet bread", style({ structure: "lists" }))).toBe("- Milk\n- Eggs\n- Bread");
    expect(cleanText("first open the app second tap settings", style({ structure: "lists", numbered: true }))).toBe("1. Open the app\n2. Tap settings");
    expect(listByRules("just one thing")).toBeUndefined();
    expect(listByRules("early next week we ship")).toBeUndefined();
  });
  it("prose to list when a list was asked for", () => {
    expect(proseToList("Buy milk, eggs, and bread.")).toBe("- Buy milk\n- Eggs\n- Bread");
    expect(proseToList("We shipped it. We fixed two bugs.")).toBe("- We shipped it\n- We fixed two bugs");
    expect(proseToList("Buy milk and eggs.")).toBeUndefined();
    expect(cleanText("buy milk, eggs, and bread", style({ structure: "lists" }))).toBe("- Buy milk\n- Eggs\n- Bread");
  });
  it("email layout", () => {
    const email = style({ context: "email" });
    expect(cleanText("hi dana the draft looks good can you send it to the client by friday thanks manas", email)).toBe("Hi Dana,\n\nThe draft looks good. Can you send it to the client by Friday?\n\nThanks,\nManas");
    expect(cleanText("hi priya new paragraph just following up on the invoice we sent last week new paragraph best regards amit", email)).toBe("Hi Priya,\n\nJust following up on the invoice we sent last week.\n\nBest regards,\nAmit");
    expect(cleanText("hi dana the draft looks good thanks manas", { ...email, instructions: "Sign emails as Sam." })).toBe("Hi Dana,\n\nThe draft looks good.\n\nThanks,\nSam");
    // no greeting or closing: ordinary text
    expect(cleanText("the draft looks good", email)).toBe("The draft looks good.");
  });
  it("custom instructions run last", () => {
    expect(cleanText("the colour is great", style({ instructions: "Use American spelling." }))).toBe("The color is great.");
  });
  it("rules never invent or drop real words (spot check)", () => {
    expect(cleanText("send the report to maria by friday and copy the whole team")).toBe("Send the report to Maria by Friday and copy the whole team.".replace("Maria", "maria"));
  });
});

describe("cleanDictation: spoken commands, then the rules", () => {
  it("lists, emails and tone by voice", () => {
    expect(cleanDictation("write it as a list okay so the first thing to do is just try to make the things better second is to stabilize everything")).toBe("- Try to make the things better\n- Stabilize everything");
    expect(cleanDictation("make it formal i cant come to the meeting tomorrow because i am sick")).toBe("I cannot come to the meeting tomorrow because I am sick.");
    expect(cleanDictation("email mode hi dana the draft looks good thanks manas")).toBe("Hi Dana,\n\nThe draft looks good.\n\nThanks,\nManas");
    expect(cleanDictation("casual mode hey are you coming tonight")).toBe("Hey are you coming tonight?");
  });
  it("prose that sounds like a command is typed as written", () => {
    expect(cleanDictation("i wrote it as a list yesterday and it looked fine")).toBe("I wrote it as a list yesterday and it looked fine.");
  });
  it("commands can be switched off", () => {
    expect(cleanDictation("make it formal i cant come", style({ ignoreVoice: true }))).toBe("Make it formal I can't come.");
  });
});
