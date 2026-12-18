import { describe, expect, it } from "vitest";
import { punct, selfcorrect } from "./spoken";

describe("spoken punctuation", () => {
  it("turns the words into marks", () => {
    expect(punct("hi john comma i checked it period thanks")).toBe("hi john, i checked it. thanks");
    expect(punct("is it ready question mark")).toBe("is it ready?");
    expect(punct("wow exclamation mark")).toBe("wow!");
    expect(punct("buy milk semicolon buy eggs colon now")).toBe("buy milk; buy eggs: now");
    expect(punct("that is all full stop")).toBe("that is all.");
  });
  it("leaves set phrases and lone words alone", () => {
    expect(punct("the grace period ends friday")).toBe("the grace period ends friday");
    expect(punct("a period of time")).toBe("a period of time");
    expect(punct("the comma splice")).toBe("the comma splice");
    expect(punct("period")).toBe("period");
    expect(punct("colon cancer")).toBe("colon cancer");
  });
});

describe("self-corrections", () => {
  it.each([
    ["send it to rahul no wait send it to anjali", "send it to anjali"],
    ["i need to send the report by friday no wait make that thursday", "i need to send the report by thursday"],
    ["the answer is forty two no sorry forty three", "the answer is forty three"],
    ["we should go with option b i mean option c", "we should go with option c"],
    ["meet me at the cafe no actually at the office", "meet me at the office"],
    ["call john no sorry call james about the invoice", "call james about the invoice"],
    ["the meeting is on monday scratch that tuesday at noon", "the meeting is on tuesday at noon"],
    ["the meeting is at four no actually five o clock", "the meeting is at five o clock"],
    ["the meeting is on wednesday actually thursday at two", "the meeting is on thursday at two"],
    ["i will be there at five no sorry six pm sharp", "i will be there at six pm sharp"],
    ["send the file to anjali no wait to priya by end of day", "send the file to priya by end of day"],
  ])("%s", (said, want) => {
    expect(selfcorrect(said)).toBe(want);
  });
  it("never touches ordinary speech", () => {
    for (const same of ["i actually like it", "no wait", "i mean it", "that is what i mean to say", "he said no and left", "make that happen"]) {
      expect(selfcorrect(same)).toBe(same);
    }
  });
});
