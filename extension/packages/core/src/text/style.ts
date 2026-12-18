// How the text is written: tone, structure and context, plus the spoken commands ("make it formal", "as a list",
// "email mode") that change them for one dictation. A command only counts at the very start or the very end of a
// dictation; in the middle of a sentence it is speech and is typed as words.

import { looksLikeEmail } from "./email";
import { punct } from "./spoken";
import { capFirst, isAlnum } from "./util";

export type Styling = "casual" | "semi-casual" | "semi-formal" | "formal";
export type Structure = "auto" | "prose" | "lists";
export type Context = "general" | "email";

export const STYLINGS: readonly Styling[] = ["casual", "semi-casual", "semi-formal", "formal"];

export interface CleanupStyle {
  styling: Styling;
  /** "auto": prose, unless the speaker enumerates (first/second/third, "bullet ...") or dictates an email. */
  structure: Structure;
  context: Context;
  /** Spoken commands, spoken punctuation, self-corrections and number formatting are off: words are typed as heard. */
  ignoreVoice: boolean;
  /** The user's custom instructions (sanitised). */
  instructions: string;
  /** Lists are written 1. 2. 3. (the speaker said "numbered list" or "steps"). */
  numbered: boolean;
  /** "new line" / "new paragraph" typed as words are layout breaks (default true; the pipeline converts them itself). */
  spokenBreaks: boolean;
  /** A last line shorter than this many words gets no final period (default 1: always). */
  finalMinWords: number;
  /** false: never add a final period or question mark. */
  finalMark: boolean;
  /** false: "um" and "uh" stay in the text (default true). */
  removeFillers: boolean;
}

export const defaultStyle = (): CleanupStyle => ({
  styling: "semi-formal",
  structure: "auto",
  context: "general",
  ignoreVoice: false,
  instructions: "",
  numbered: false,
  spokenBreaks: true,
  finalMinWords: 1,
  finalMark: true,
  removeFillers: true,
});

/** Settings found in what was said. */
export interface Directive {
  styling?: Styling;
  structure?: Structure;
  context?: Context;
  /** "numbered list" / "steps": a list with 1. 2. 3. instead of bullets. */
  numbered: boolean;
}

const isEmptyDirective = (d: Directive) => d.styling === undefined && d.structure === undefined && d.context === undefined && !d.numbered;

type Effect = { styling: Styling } | { structure: Structure } | { context: Context } | { numbered: true };

function setEffect(d: Directive, e: Effect): void {
  if ("styling" in e) d.styling = e.styling;
  else if ("structure" in e) d.structure = e.structure;
  else if ("context" in e) d.context = e.context;
  else {
    d.structure = "lists";
    d.numbered = true;
  }
}

// ---- the command grammar:  [lead-in] [verb [it|this|...] [as|in|into|to]] [a] TARGET [and [as|in] TARGET]...

/** Words that may open a command without being part of it. */
const LEADS: readonly (readonly string[])[] = [
  ["please"], ["kindly"], ["okay"], ["ok"], ["so"], ["um"], ["uh"], ["hey"], ["alright"], ["now"], ["and"], ["then"], ["just"], ["can", "you"], ["could", "you"], ["would", "you"], ["will", "you"],
  ["i", "want", "you", "to"], ["i", "need", "you", "to"], ["i", "want", "this", "to", "be"], ["i", "want", "it", "to", "be"], ["i", "want", "this"], ["i", "want", "it"], ["i", "want"], ["i", "would", "like", "this"],
  ["i", "would", "like", "it"], ["i", "would", "like"], ["i'd", "like"], ["i", "need"], ["let's"], ["lets"], ["let", "us"], ["go", "ahead", "and"], ["to"],
];
const VERBS = new Set(["write", "make", "put", "format", "turn", "give", "type", "convert", "present", "do", "keep", "set", "use", "structure", "organize", "organise", "list"]);
/** What the verb acts on ("make it", "turn all of this", "give me this"). */
const OBJECTS = new Set(["it", "this", "that", "these", "them", "everything", "all", "of", "me"]);
const PREPS = new Set(["as", "into", "in", "to", "be", "like", "using", "with"]);
const ARTICLES = new Set(["a", "an", "the", "some"]);
const SUFFIXES = new Set(["mode", "format", "tone", "style", "way", "manner", "version", "form", "formatting"]);
/** Said just after a command ("make it a list please"). */
const POLITE = new Set(["please", "thanks", "thank", "you", "okay", "ok"]);

const TARGETS: ReadonlyArray<readonly [readonly string[], Effect]> = [
  [["semi", "formal"], { styling: "semi-formal" }],
  [["semi", "casual"], { styling: "semi-casual" }],
  [["more", "formal"], { styling: "formal" }],
  [["more", "casual"], { styling: "casual" }],
  [["formal"], { styling: "formal" }],
  [["formally"], { styling: "formal" }],
  [["professional"], { styling: "formal" }],
  [["professionally"], { styling: "formal" }],
  [["casual"], { styling: "casual" }],
  [["casually"], { styling: "casual" }],
  [["informal"], { styling: "casual" }],
  [["email"], { context: "email" }],
  [["e", "mail"], { context: "email" }],
  [["numbered", "list"], { numbered: true }],
  [["numbered", "steps"], { numbered: true }],
  [["numbered", "points"], { numbered: true }],
  [["numbered"], { numbered: true }],
  [["steps"], { numbered: true }],
  [["bulleted", "list"], { structure: "lists" }],
  [["bullet", "point", "list"], { structure: "lists" }],
  [["bullet", "list"], { structure: "lists" }],
  [["bullet", "points"], { structure: "lists" }],
  [["bullet", "point"], { structure: "lists" }],
  [["bullets"], { structure: "lists" }],
  [["bulleted"], { structure: "lists" }],
  [["checklist"], { structure: "lists" }],
  [["list"], { structure: "lists" }],
  [["paragraphs"], { structure: "prose" }],
  [["paragraph"], { structure: "prose" }],
  [["prose"], { structure: "prose" }],
];

interface Tok {
  key: string;
  start: number;
  end: number;
  /** ends a sentence or clause ("list.", "list,") */
  marked: boolean;
}

function tokens(text: string): Tok[] {
  const out: Tok[] = [];
  for (const m of text.matchAll(/\S+/g)) {
    const raw = m[0];
    const key = raw.replace(/^[^\p{L}\p{N}']+|[^\p{L}\p{N}']+$/gu, "").toLowerCase().replace(/-/g, " ");
    const marked = /[.,?!;:]$/.test(raw);
    // "e-mail" / "semi-formal" are two words for the grammar
    const parts = key.split(" ");
    parts.forEach((p, j) => out.push({ key: p, start: m.index, end: m.index + raw.length, marked: marked && j + 1 === parts.length }));
  }
  return out;
}

const at = (k: Tok[], i: number) => k[i]?.key ?? "";
const matchesAt = (k: Tok[], i: number, phrase: readonly string[]) => phrase.every((w, j) => at(k, i + j) === w);

function skipLeads(k: Tok[], start: number): number {
  let i = start;
  for (;;) {
    let best = 0;
    for (const l of LEADS) if (matchesAt(k, i, l) && l.length > best) best = l.length;
    if (best === 0) return i;
    i += best;
  }
}

/** One target at `i`: [effect, next index, saw a "mode"-style suffix]. */
function target(k: Tok[], i: number): [Effect, number, boolean] | undefined {
  let best: (typeof TARGETS)[number] | undefined;
  for (const t of TARGETS) if (matchesAt(k, i, t[0]) && (!best || t[0].length >= best[0].length)) best = t;
  if (!best) return undefined;
  let j = i + best[0].length;
  const suffix = SUFFIXES.has(at(k, j));
  if (suffix) j++;
  return [best[1], j, suffix];
}

/** "formal and as a list": a target, then more of them joined by and / as / in. */
function targetChain(k: Tok[], i: number, d: Directive): number | undefined {
  const first = target(k, i);
  if (!first) return undefined;
  setEffect(d, first[0]);
  let j = first[1];
  for (;;) {
    let p = j;
    while (["and", "as", "in", "into", "with", "using", "a", "an", "the"].includes(at(k, p)) && p < j + 3) p++;
    const next = p > j ? target(k, p) : undefined;
    if (!next) return j;
    setEffect(d, next[0]);
    j = next[1];
  }
}

/** A command starting at `i` (after any lead-ins): [what it sets, next index]. `bare` allows "as a list" with no verb. */
function command(k: Tok[], i: number, bare: boolean): [Directive, number] | undefined {
  const j = skipLeads(k, i);
  const d: Directive = { numbered: false };
  if (VERBS.has(at(k, j))) {
    let p = j + 1;
    let obj = false;
    while (OBJECTS.has(at(k, p))) {
      p++;
      obj = true;
    }
    let prep = false;
    while (PREPS.has(at(k, p))) {
      p++;
      prep = true;
    }
    if (ARTICLES.has(at(k, p))) p++;
    // "make a list of groceries" and "do the dishes" are ordinary sentences: a verb needs its "it/this" or an "as/in"
    if (obj || prep || at(k, j) === "use") {
      const end = targetChain(k, p, d);
      if (end !== undefined) return [d, end];
    }
  }
  // "email mode", "formal tone", "list mode": a target and a word that says it is a setting
  const t = target(k, j);
  if (t && t[2]) {
    setEffect(d, t[0]);
    return [d, t[1]];
  }
  // "as a list", "in bullet points"
  if (bare && ["as", "in", "into"].includes(at(k, j))) {
    const p = j + 1 + (ARTICLES.has(at(k, j + 1)) ? 1 : 0);
    const end = targetChain(k, p, d);
    if (end !== undefined) return [d, end];
  }
  return undefined;
}

function merge(into: Directive, d: Directive): void {
  into.styling = d.styling ?? into.styling;
  into.structure = d.structure ?? into.structure;
  into.context = d.context ?? into.context;
  into.numbered ||= d.numbered;
}

const BLOCK_BEFORE_END = new Set(["should", "would", "could", "will", "can", "must", "might", "i", "we", "they", "he", "she", "also", "not", "never", "dont", "don't", "wont", "won't", "to"]);

/** Takes spoken commands off the start and the end of `raw`. Returns them and the text that remains. */
export function extractDirective(raw: string): [Directive, string] {
  const k = tokens(raw);
  const directive: Directive = { numbered: false };
  let i = 0;
  for (;;) {
    const c = command(k, i, true);
    if (!c) break;
    merge(directive, c[0]);
    i = c[1];
  }
  // the end: a command whose last word is the last word (or is followed only by "please")
  const n = k.length;
  let bodyEnd = n;
  for (let p = Math.max(i, n - 14); p < n; p++) {
    const prev = p > i ? at(k, p - 1) : "";
    if (BLOCK_BEFORE_END.has(prev)) continue;
    // "she shared the recipe as a list" is a sentence; "... okay as a list" is a command
    const bareOk = p === i || (p > 0 && (k[p - 1] as Tok).marked) || skipLeads(k, p) > p;
    const c = command(k, p, bareOk);
    if (!c) continue;
    let end = c[1];
    while (end < n && POLITE.has(at(k, end))) end++;
    if (end === n) {
      merge(directive, c[0]);
      bodyEnd = p;
      break;
    }
  }
  if (isEmptyDirective(directive)) return [directive, raw.trim()];
  const from = i === 0 ? 0 : (k[i - 1] as Tok).end;
  const to = bodyEnd <= i ? from : (k[bodyEnd - 1] as Tok).end;
  let text = raw.slice(from, to);
  // trim leading non-alphanumerics, trailing space and , ; :
  let s = 0;
  while (s < text.length && !isAlnum(text[s] as string)) s++;
  text = text.slice(s).trimEnd().replace(/[,;:]+$/, "");
  return [directive, capFirst(text)];
}

function applyDirective(style: CleanupStyle, d: Directive): CleanupStyle {
  return { ...style, styling: d.styling ?? style.styling, structure: d.structure ?? style.structure, context: d.context ?? style.context, numbered: style.numbered || d.numbered };
}

/** "the first thing is X second is Y": first/second/third, "one ... two ... three" after a list-ish lead, or a bulleted request. */
function looksEnumerated(w: string[]): boolean {
  const has = (x: string) => w.some((v, i) => v === x && (i === 0 || !["the", "a", "our", "my", "that", "this"].includes(w[i - 1] as string)));
  const ordinals = ["first", "second", "third", "fourth"].filter(has).length;
  // "early next week" is a date, not a list step
  const nextStep = w.some((v, i) => v === "next" && !["week", "month", "year", "time", "quarter", "weekend", "sprint", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"].includes(w[i + 1] ?? ""));
  if (has("first") && has("second") && ordinals >= 2 && (has("third") || has("finally") || has("lastly") || nextStep)) return true;
  // "action items one update ... two email ... three book": numbers in order
  const [a, b, c] = [w.indexOf("one"), w.indexOf("two"), w.indexOf("three")];
  if (a >= 0 && b >= 0 && c >= 0 && a < b && b < c && b - a >= 2 && c - b >= 2 && w.some((v) => ["items", "steps", "points", "tasks", "things", "list", "agenda", "numbers"].includes(v))) return true;
  // "bullet milk bullet eggs bullet bread"
  return w.filter((v) => v === "bullet").length >= 2 || w.some((v, i) => v === "bullet" && ["point", "points", "list"].includes(w[i + 1] ?? ""));
}

/** For `structure: "auto"`: looks at the whole dictation and switches to lists or email layout when the speaker clearly dictated one. */
export function resolveStyle(style: CleanupStyle, raw: string): CleanupStyle {
  if (style.structure !== "auto") return style;
  const ws = raw.split(/\s+/).map((w) => w.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, "").toLowerCase()).filter(Boolean);
  const out = { ...style };
  if (out.context === "general" && looksLikeEmail(style.ignoreVoice ? raw : punct(raw))) out.context = "email";
  if (looksEnumerated(ws)) out.structure = "lists";
  return out;
}

/**
 * The whole dictation: takes spoken commands off its start and end, applies them, then resolves "auto".
 * Returns the style to clean with and the text that remains.
 */
export function resolveText(style: CleanupStyle, raw: string): [CleanupStyle, string] {
  if (style.ignoreVoice) return [resolveStyle(style, raw), raw];
  const [d, text] = extractDirective(raw);
  return [resolveStyle(applyDirective(style, d), text), text];
}

/** "- milk\n- eggs" -> "1. milk\n2. eggs" for a "numbered list". */
export function numberList(text: string): string {
  let n = 0;
  return text
    .split("\n")
    .map((l) => {
      const rest = l.startsWith("- ") || l.startsWith("* ") ? l.slice(2) : undefined;
      return rest === undefined ? l : `${++n}. ${rest}`;
    })
    .join("\n");
}
