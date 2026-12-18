import { describe, expect, it } from "vitest";
import { MAX_INSTRUCTION_CHARS, applyInstructions as apply, parseInstructions, sanitizeInstructions } from "./instructions";

describe("custom instructions", () => {
  it("British and American spelling", () => {
    expect(apply("I organized the color theme. Colors are great.", "Use British spelling.")).toBe("I organised the colour theme. Colours are great.");
    expect(apply("We recognise the behaviour of the centre.", "Please use American English")).toBe("We recognize the behavior of the center.");
    expect(apply("He travelled and cancelled it.", "use British spelling")).toBe("He travelled and cancelled it.");
    expect(apply("He traveled and canceled it.", "use British spelling")).toBe("He travelled and cancelled it.");
    expect(apply("COLOR and Color", "British spelling")).toBe("COLOUR and Colour");
    // senses that differ are left alone
    expect(apply("Install the program and the tires.", "British spelling")).toBe("Install the program and the tires.");
    // emails and URLs are not respelled
    expect(apply("Mail color@example.com or see example.com/color.", "British spelling")).toBe("Mail color@example.com or see example.com/color.");
  });
  it("exclamation marks and emoji", () => {
    expect(apply("Great news! See you soon!!", "Never use exclamation marks.")).toBe("Great news. See you soon.");
    expect(apply("a != b", "No exclamation marks")).toBe("a != b");
    expect(apply("Really?!", "No exclamation marks")).toBe("Really?");
    expect(apply("Nice work \u{1F600} thanks \u{1F44D}", "no emojis")).toBe("Nice work thanks");
    expect(apply("Fine \u{2764}\u{FE0F}.", "Plain text only.")).toBe("Fine.");
  });
  it("product names and terms", () => {
    expect(apply("i use voicio with parakeet daily", "Product names: Voicio, Parakeet.")).toBe("i use Voicio with Parakeet daily");
    expect(apply("Mail voicio@x.com about voicios", "Names: Voicio")).toBe("Mail voicio@x.com about voicios");
    expect(apply("ask open ai", "Terms: OpenAI, Open AI")).toBe("ask Open AI");
    expect(apply("it costs 5", "Terms: 5, 55")).toBe("it costs 5"); // numbers can never be a term
  });
  it("sign-off, in emails only", () => {
    const mail = "Hi John,\nThanks for the update.\nBest regards,\nSarah";
    expect(apply(mail, "Sign emails as Manas.")).toBe("Hi John,\nThanks for the update.\nBest regards,\nManas");
    expect(apply("Hi John,\nThanks for the update.\nBest regards,", "sign off as Manas")).toBe("Hi John,\nThanks for the update.\nBest regards,\nManas");
    const plain = "Thanks for the update.\nBest regards,\nSarah";
    expect(apply(plain, "Sign emails as Manas.")).toBe(plain);
  });
  it("ignores what it cannot apply, and sanitises", () => {
    expect(apply("Keep it short and sweet.", "Keep it short. Be concise.")).toBe("Keep it short and sweet.");
    expect(apply("Hello.", "")).toBe("Hello.");
    expect(sanitizeInstructions("a\u0000b\u0007c")).toBe("abc");
    expect(Array.from(sanitizeInstructions("x".repeat(900))).length).toBe(MAX_INSTRUCTION_CHARS);
    const r = parseInstructions("Use British spelling. Never use exclamation marks. Sign emails as Manas. Product names: Voicio, Parakeet.");
    expect([r.british, r.noExclamation, r.signOff, r.terms.length]).toEqual([true, true, "Manas", 2]);
  });
});
