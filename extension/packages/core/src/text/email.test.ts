import { describe, expect, it } from "vitest";
import { assembleEmail, looksLikeEmail, splitEmail } from "./email";

const g = (s: string) => splitEmail(s)?.greeting;

describe("email greetings and closings", () => {
  it("finds greetings and names", () => {
    expect(g("hi dana the draft looks good")).toBe("Hi Dana,");
    expect(g("hi team the review is on")).toBe("Hi team,");
    expect(g("dear sir i am writing")).toBe("Dear Sir,");
    expect(g("dear sir or madam i am writing")).toBe("Dear Sir or Madam,");
    expect(g("dear mr mehta i would like")).toBe("Dear Mr. Mehta,");
    expect(g("Dear Mr. Singh, I am writing to confirm")).toBe("Dear Mr. Singh,");
    expect(g("hi i have not received my order")).toBe("Hi,");
    expect(g("hello sir this is to inform you")).toBe("Hello Sir,");
    expect(g("dear customer we are sorry")).toBe("Dear Customer,");
    expect(g("Hi John, how are you")).toBe("Hi John,");
    expect(g("the draft looks good")).toBeUndefined();
  });
  it("finds closings and the sender's name", () => {
    let p = splitEmail("hi dana the draft looks good thanks manas")!;
    expect([p.body, p.closing]).toEqual(["the draft looks good", { phrase: "Thanks", name: "Manas" }]);
    p = splitEmail("hello team the review is on best regards neha")!;
    expect(p.closing).toEqual({ phrase: "Best regards", name: "Neha" });
    p = splitEmail("hi ravi send it thanks and regards suresh kumar")!;
    expect(p.closing).toEqual({ phrase: "Thanks and regards", name: "Suresh Kumar" });
    p = splitEmail("dear ms kapoor thank you for the reply i updated it thank you rahul")!;
    expect([p.body, p.closing]).toEqual(["thank you for the reply i updated it", { phrase: "Thank you", name: "Rahul" }]);
    p = splitEmail("hi all the deployment went fine thanks")!;
    expect(p.closing).toEqual({ phrase: "Thanks", name: undefined });
    // not a closing: a name does not follow a plain sentence
    expect(splitEmail("hi dana that was the best thing ever")!.closing).toBeUndefined();
  });
  it("needs a greeting for a weak closing, but not for 'best regards'", () => {
    expect(splitEmail("i will send the files tomorrow thanks")).toBeUndefined();
    expect(splitEmail("please review the attached file today best regards amit")?.closing).toEqual({ phrase: "Best regards", name: "Amit" });
  });
  it("assembles the layout", () => {
    const p = splitEmail("hi dana the draft looks good thanks manas")!;
    expect(assembleEmail(p, "The draft looks good.")).toBe("Hi Dana,\n\nThe draft looks good.\n\nThanks,\nManas");
    expect(assembleEmail({ body: "", closing: { phrase: "Thanks" } }, "")).toBe("Thanks,");
  });
  it("looksLikeEmail wants a greeting, a closing and a few words between", () => {
    expect(looksLikeEmail("hi dana the draft looks good thanks manas")).toBe(true);
    expect(looksLikeEmail("hi dana thanks")).toBe(false);
    expect(looksLikeEmail("the draft looks good")).toBe(false);
  });
});
