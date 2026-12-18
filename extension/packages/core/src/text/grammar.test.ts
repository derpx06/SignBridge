import { describe, expect, it } from "vitest";
import { agree, capitalise, formalise, polish, punctuate } from "./grammar";

describe("grammar polish", () => {
  it("fixes agreement, tense and contractions", () => {
    expect(polish("Tomorrow we meets at 10 in the room.")).toBe("Tomorrow we meet at 10 in the room.");
    expect(polish("Please let me know if you has any question.")).toBe("Please let me know if you have any questions.");
    expect(polish("Yesterday, I go to the doctor and he tell me to rest.")).toBe("Yesterday, I went to the doctor and he told me to rest.");
    expect(polish("My battery drains fast and it overheat sometimes.")).toBe("My battery drains fast and it overheats sometimes.");
    expect(polish("He don't know. i dont care")).toBe("He doesn't know. I don't care");
    expect(polish("Their is a problem.")).toBe("There is a problem.");
    expect(polish("If I would have known earlier, I will have told you.")).toBe("If I had known earlier, I would have told you.");
    expect(polish("The customers is upset and we discuss about it.")).toBe("The customers are upset and we discuss it.");
    expect(polish("The status is green, the news was good.")).toBe("The status is green, the news was good.");
    expect(polish("I seen the email.")).toBe("I saw the email.");
    expect(polish("The meeting is at 3:30pm or 10am.")).toBe("The meeting is at 3:30 p.m. or 10 a.m.");
    expect(polish("Meet at 5pm.")).toBe("Meet at 5 p.m.");
    expect(polish("Their going to the store, and me and him was late.")).toBe("They're going to the store, and he and I were late.");
    expect(polish("Their meeting is at noon.")).toBe("Their meeting is at noon.");
    expect(polish("It is from like a like a college, yeah, and I like, really it.")).toBe("It is from like a college, and I like, really it.");
    expect(polish("I was going to send it I was going to send it on Monday.")).toBe("I was going to send it on Monday.");
    expect(polish("We did it, you know, and then, I mean, left.")).toBe("We did it, and then, left.");
  });
  it("fixes its/it's, there/their, should of, your/you're, then/than, to/too", () => {
    expect(polish("we should of called. lets go. its not ready")).toBe("we should have called. let's go. it's not ready");
    expect(agree("they finished there part")).toBe("they finished their part");
    expect(polish("Your welcome. That is more then enough, I said to much.")).toBe("You're welcome. That is more than enough, I said too much.");
    expect(polish("Me and him goes to the store yesterday and buyed some milk.")).toBe("He and I went to the store yesterday and bought some milk.");
  });
  it("leaves correct text alone", () => {
    for (const s of ["Did he have the file?", "Let it go.", "She said we need it, and it works.", "I think we should go.", "If I were you, I would go.", "Make it work.", "They have the keys.", "I will tell him tomorrow.", "Then we left. Your report is ready."]) {
      expect(polish(s)).toBe(s);
    }
  });
  it("agree: narrow slips only", () => {
    expect(agree("its kinda urgent and its not done")).toBe("it's kinda urgent and it's not done");
    expect(agree("the app lost its name and its icon")).toBe("the app lost its name and its icon");
    expect(agree("But the build were broken.")).toBe("But the build was broken.");
    expect(agree("the website are down")).toBe("the website is down");
    expect(agree("and it overheats sometimes")).toBe("and it overheats sometimes");
    expect(agree("It fail when I click.")).toBe("It fails when I click.");
    expect(agree("let it drain first")).toBe("let it drain first");
    expect(agree("Do you have any question about it?")).toBe("Do you have any questions about it?");
    expect(agree("there is a problem")).toBe("there is a problem");
    expect(agree("Could you check it? Because the page is down.")).toBe("Could you check it, because the page is down.");
    expect(agree("Why? Because I said so.")).toBe("Why? Because I said so.");
    expect(agree("the servers are fine")).toBe("the servers are fine");
  });
});

describe("capitals and punctuation", () => {
  it("capitalises sentences and list items", () => {
    expect(capitalise("hello there. i am here")).toBe("Hello there. I am here");
    expect(capitalise("the list:\n- milk\n1. eggs")).toBe("The list:\n- Milk\n1. Eggs");
  });
  it("punctuates unpunctuated speech", () => {
    expect(punctuate("can you send me the report", true)).toBe("Can you send me the report?");
    expect(punctuate("what time is the meeting tomorrow", true)).toBe("What time is the meeting tomorrow?");
    expect(punctuate("what i need is a quiet room", true)).toBe("What I need is a quiet room.");
    expect(punctuate("do not forget the keys", true)).toBe("Do not forget the keys.");
    expect(punctuate("okay so we ship it on friday", true)).toBe("Okay, so we ship it on Friday.");
    expect(punctuate("it was late so we left but the bus was gone", true)).toBe("It was late so we left, but the bus was gone.");
    expect(punctuate("hello there. how are you", true)).toBe("Hello there. How are you?");
    expect(punctuate("Already done.", true)).toBe("Already done.");
    expect(punctuate("Hi John,\nthanks for the update on the plan\nBest regards,\nSam", true)).toBe("Hi John,\nThanks for the update on the plan.\nBest regards,\nSam");
    expect(punctuate("- milk\n- eggs", true)).toBe("- Milk\n- Eggs");
  });
  it("breaks run-on requests into sentences", () => {
    expect(punctuate("the report is attached for the client call please confirm the numbers", true)).toBe("The report is attached for the client call. Please confirm the numbers.");
    expect(punctuate("we reviewed the plan for the launch can we do it on friday", true)).toBe("We reviewed the plan for the launch. Can we do it on Friday?");
  });
  it("final mark options", () => {
    expect(punctuate("hello there", { commas: true, finalMinWords: 3 })).toBe("Hello there");
    expect(punctuate("hello there my friend", { commas: true, finalMark: false })).toBe("Hello, there my friend");
  });
  it("formalise expands informal forms; contractions only when formal", () => {
    expect(formalise("we're gonna go and I don't know", true)).toBe("we are going to go and I do not know");
    expect(formalise("we're gonna go and I don't know", false)).toBe("we're going to go and I don't know");
  });
});
