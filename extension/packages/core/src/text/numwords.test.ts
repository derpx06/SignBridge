import { describe, expect, it } from "vitest";
import { itn } from "./numwords";

describe("inverse text normalisation", () => {
  it.each([
    ["the total came to twenty three thousand four hundred and fifty dollars", "the total came to $23,450"],
    ["it costs ninety nine dollars and fifty cents", "it costs $99.50"],
    ["we grew revenue by twelve point five percent last quarter", "we grew revenue by 12.5% last quarter"],
    ["a ten percent discount", "a 10% discount"],
    ["version two point four point one fixes the crash", "version 2.4.1 fixes the crash"],
    ["the budget is two point five million dollars", "the budget is $2.5 million"],
    ["the meeting is at three thirty p m tomorrow", "the meeting is at 3:30 p.m. tomorrow"],
    ["review at ten thirty a m in the main room", "review at 10:30 a.m. in the main room"],
    ["call me at five p m or after six", "call me at 5 p.m. or after six"],
    ["can we move the standup to ten fifteen instead of ten", "can we move the standup to 10:15 instead of ten"],
    ["see you at five o clock", "see you at five o'clock"],
    ["the event is on the twenty first of december", "the event is on the 21st of December"],
    ["the flight leaves on march third", "the flight leaves on March 3"],
    ["the flight is on the fifteenth of january", "the flight is on the 15th of January"],
    ["it takes around forty five minutes", "it takes around 45 minutes"],
    ["we need five people for the first phase and ten for the second", "we need five people for the first phase and ten for the second"],
    ["the order was for one thousand two hundred and five items", "the order was for 1,205 items"],
    ["the invoice number is eight four seven two one", "the invoice number is 84721"],
    ["room four oh two", "room 402"],
    ["the fifteenth to the nineteenth of december", "the 15th to the 19th of December"],
    ["on twelfth december", "on 12th December"],
    ["in twenty twenty six we launch", "in 2026 we launch"],
    ["send it to john dot smith at example dot com", "send it to john.smith@example.com"],
    ["please email it to support at whispr dot dev before noon", "please email it to support@whispr.dev before noon"],
    ["the docs are at example dot com slash help please", "the docs are at example.com/help please"],
    ["meet me at the office", "meet me at the office"],
    ["fifty thousand rupees", "50,000 rupees"],
    ["thirty-five items", "35 items"],
    ["one of the two", "one of the two"],
  ])("%s", (said, want) => {
    expect(itn(said)).toBe(want);
  });
  it("keeps punctuation around what it rewrites", () => {
    expect(itn("it was twenty five, maybe thirty.")).toBe("it was 25, maybe 30.");
    expect(itn("at nine thirty.")).toBe("at 9:30.");
    expect(itn("")).toBe("");
  });
  it("does not read 'oh' or ordinary words as numbers", () => {
    expect(itn("oh I see")).toBe("oh I see");
    expect(itn("it is a nine to five job")).toBe("it is a nine to five job");
  });
});
