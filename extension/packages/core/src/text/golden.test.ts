// Parity with the desktop engine: the rules-only path scored on the desktop's own evaluation sets
// (engine/eval/*.tsv, shared via the repository). Prints per-category WER like the Rust `rules_baseline_on_fluency_set` test.
// Ceilings are the measured values of this TypeScript port: lower them when the rules improve, never raise them.
// Rust rules-only reference (engine/eval/results/after-summary.txt): fluency WER 2.5 %, emails 30/39 exact.

import fs from "node:fs";
import { describe, expect, it } from "vitest";
import { cleanDictation, cleanText } from "./cleanup";
import { defaultStyle } from "./style";
import { exactPct, formatReport, parseGolden, score, wer, wordErrors, type GoldenCase } from "./golden";

const DIR = new URL("../../../../../engine/eval/", import.meta.url);
const read = (name: string) => (fs.existsSync(new URL(name, DIR)) ? fs.readFileSync(new URL(name, DIR), "utf8") : undefined);
const fluency = read("fluency.tsv");
const reallife = read("reallife.tsv");
const emails = read("emails.tsv");
const verbose = !!process.env.VOICIO_EVAL_VERBOSE;
const miss = (c: GoldenCase, got: string) => {
  if (verbose) console.log(`MISS [${c.category}] ${c.input}\n   want: ${JSON.stringify(c.reference)}\n   got:  ${JSON.stringify(got)}`);
};

/** Highest rules-only WER (percent) accepted per category of fluency.tsv, as measured on this port. */
const FLUENCY_CEILINGS: Record<string, number> = {
  correct: 0,
  disfluency: 2.67,
  formatting: 3.99,
  grammar: 6.56,
  longform: 0.42,
  "other-language": 0,
  selfcorrect: 0,
  short: 0,
  trap: 0.73,
};
const FLUENCY_TOTAL_CEILING = 2.51;
/** Rust rules-only on the same file is 2.5 %; the port must stay within 10 % of it. */
const RUST_FLUENCY_WER = 2.5;

/** reallife.tsv also holds model-grade references (lists with periods, names to capitalise): those are the gaps of a model-free path. */
const REALLIFE_CEILINGS: Record<string, number> = {
  chat: 3.34,
  command: 6.67,
  email: 0,
  hesitation: 5.41,
  "indian-english": 0,
  names: 0,
  notes: 0,
  numbers: 0,
  selfcorrect: 0,
  standup: 0,
  tech: 0,
  trap: 0,
};
const REALLIFE_TOTAL_CEILING = 3.23;

/** Rust rules-only: 30/39 exact. */
const EMAIL_EXACT_FLOOR = 30;
const EMAIL_WER_CEILING = 0.13;

describe.skipIf(!fluency)("golden: fluency.tsv, rules only", () => {
  it("per-category WER stays under its ceiling", () => {
    const r = score(parseGolden(fluency as string), (c) => cleanText(c.input, defaultStyle()), miss);
    console.log(formatReport("fluency.tsv (rules only)", r));
    for (const [cat, ceiling] of Object.entries(FLUENCY_CEILINGS)) {
      const t = r.byCategory.get(cat);
      expect(t, `category ${cat} present`).toBeDefined();
      expect(wer(t!), `rules-only WER for '${cat}'`).toBeLessThanOrEqual(ceiling);
    }
    expect(r.total.n).toBeGreaterThanOrEqual(100);
    expect(wer(r.total)).toBeLessThanOrEqual(FLUENCY_TOTAL_CEILING);
    expect(wer(r.total)).toBeLessThanOrEqual(RUST_FLUENCY_WER * 1.1);
  });
});

describe.skipIf(!reallife)("golden: reallife.tsv, rules only (spoken commands resolved)", () => {
  it("per-category WER stays under its ceiling", () => {
    const r = score(parseGolden(reallife as string), (c) => cleanDictation(c.input, defaultStyle()), miss);
    console.log(formatReport("reallife.tsv (rules only, with spoken commands)", r));
    for (const [cat, ceiling] of Object.entries(REALLIFE_CEILINGS)) {
      const t = r.byCategory.get(cat);
      expect(t, `category ${cat} present`).toBeDefined();
      expect(wer(t!), `rules-only WER for '${cat}'`).toBeLessThanOrEqual(ceiling);
    }
    expect(wer(r.total)).toBeLessThanOrEqual(REALLIFE_TOTAL_CEILING);
  });
});

describe.skipIf(!emails)("golden: emails.tsv, rules only (email context)", () => {
  it("keeps the layout", () => {
    const style = { ...defaultStyle(), context: "email" as const };
    const r = score(
      parseGolden(emails as string),
      (c) => cleanText(c.input, c.category === "email-sign" ? { ...style, instructions: "Sign emails as Manas." } : style),
      miss,
    );
    console.log(formatReport("emails.tsv (rules only)", r));
    expect(r.total.n).toBeGreaterThanOrEqual(30);
    expect(r.total.exact).toBeGreaterThanOrEqual(EMAIL_EXACT_FLOOR);
    expect(wer(r.total)).toBeLessThanOrEqual(EMAIL_WER_CEILING);
    console.log(`emails, rules only: exact ${r.total.exact}/${r.total.n} (${exactPct(r.total).toFixed(1)}%), WER ${wer(r.total).toFixed(1)}%`);
  });
});

describe("golden harness", () => {
  it("parses the engine's TSV format", () => {
    const cases = parseGolden("# header\ngrammar\ta b c\tA b c.\n\nemail\thi\tHi,\\n\\nBye\n");
    expect(cases).toHaveLength(2);
    expect(cases[1]).toEqual({ category: "email", input: "hi", reference: "Hi,\n\nBye" });
  });
  it("counts word errors the way the engine does", () => {
    expect(wordErrors("Hello, world!", "hello world")).toEqual([0, 2]);
    expect(wordErrors("the cat sat", "the bat sat down")).toEqual([2, 3]);
    expect(wordErrors("", "noise")).toEqual([1, 0]);
  });
});
