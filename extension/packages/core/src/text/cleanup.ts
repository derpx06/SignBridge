// The rules-only cleanup: spoken punctuation, self-corrections, numbers/dates/times/money, fillers and stutters,
// run-on sentences, grammar slips, capitals and end marks, lists and emails, tone, and the user's custom instructions.
// Same behaviour as the desktop engine's rules path (cleanup.rs `rules`); there is no language model in the extension.

import { assembleEmail, splitEmail } from "./email";
import { capitalise, formalise, polish, punctuate } from "./grammar";
import { applyInstructions } from "./instructions";
import { itn } from "./numwords";
import { defaultStyle, numberList, resolveText, type CleanupStyle } from "./style";
import { punct, selfcorrect } from "./spoken";
import { capFirst, keyPlain, normalize, words } from "./util";

/** Internal layout markers the pipeline puts where the speaker said "new line" / "new paragraph". Never in user text. */
export const BREAK_LINE = "";
export const BREAK_PARA = "";

const FILLERS = new Set(["um", "umm", "uh", "uhh", "uhm", "erm", "er", "hmm", "mm", "mhm", "ah"]);
const UNIVERSAL_FILLERS = new Set(["um", "umm", "uh", "uhh", "uhm", "hmm"]);
/** Words that are real when doubled ("had had", "very very", "bye bye"), so never stutters. */
const LEGIT_REPEATS = new Set(["had", "that", "very", "bye", "no", "so", "well", "really", "many", "far"]);
const NUMBER_WORDS = new Set([
  "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety", "hundred", "thousand", "million", "billion",
  "first", "second", "third", "half", "quarter", "dozen", "point", "percent",
]);

const ENGLISH = new Set(["the", "and", "to", "of", "is", "it", "you", "that", "this", "for", "with", "my", "we", "i", "in", "on", "are", "have", "be", "not"]);
const OTHER = new Set([
  "der", "die", "das", "und", "ich", "nicht", "ist", "ein", "eine", "mit", "für", "kommt", "heute", "nein", "ja", "bitte", "danke",
  "el", "los", "las", "que", "por", "pero", "es", "una", "con", "para", "gracias", "vale",
  "le", "les", "des", "est", "je", "pas", "vous", "nous", "oui", "bonjour", "merci", "avec", "dans",
]);
const LATIN_EXTRA = new Set(["é", "è", "ñ", "ü", "ö", "ä", "ß", "ç", "à", "ê", "í", "ó", "ú", "á"]);

/** True for text that is plainly another language (another script, or distinctive German, Spanish or French words with no English function word). Anything ambiguous counts as English. */
export function clearlyNotEnglish(text: string): boolean {
  for (const c of text) if (/\p{L}/u.test(c) && c.charCodeAt(0) > 127 && !LATIN_EXTRA.has(c)) return true;
  const ws = words(text).map(normalize);
  return !ws.some((w) => ENGLISH.has(w)) && ws.some((w) => OTHER.has(w));
}

/** Drops filler words and immediate stutters ("the the"), keeps everything else verbatim, capitalises the first letter. */
export function ruleClean(raw: string, removeFillers = true): string {
  const english = !clearlyNotEnglish(raw);
  const out: string[] = [];
  for (const word of words(raw)) {
    const n = normalize(word);
    // "er", "ah", "mm" are real words elsewhere ("er kommt"): only the universal ones go otherwise
    if (removeFillers && FILLERS.has(n) && (english || UNIVERSAL_FILLERS.has(n))) continue;
    if (english && out.length && normalize(out[out.length - 1] as string) === n && n !== "" && !LEGIT_REPEATS.has(n) && !NUMBER_WORDS.has(n) && Array.from(n).length > 1) continue;
    out.push(word);
  }
  return capFirst(out.join(" "));
}

/** Splits at "new paragraph" / "new line" (markers always; the words only when `spoken`): [separator before the part, the part]. */
export function splitBreaks(raw: string, spoken: boolean): [string, string][] {
  const ws = words(raw);
  const parts: [string, string[]][] = [["", []]];
  let i = 0;
  while (i < ws.length) {
    const w = ws[i] as string;
    const nextKey = ws[i + 1] === undefined ? "" : keyPlain(ws[i + 1] as string);
    if (w === BREAK_PARA || w === BREAK_LINE) {
      parts.push([w === BREAK_PARA ? "\n\n" : "\n", []]);
      i++;
    } else if (spoken && keyPlain(w) === "new" && (nextKey === "paragraph" || nextKey === "line")) {
      parts.push([nextKey === "paragraph" ? "\n\n" : "\n", []]);
      i += 2;
    } else {
      (parts[parts.length - 1] as [string, string[]])[1].push(w);
      i++;
    }
  }
  return parts.filter(([, w]) => w.length).map(([s, w]) => [s, w.join(" ")]);
}

/** What the cleanup sees of the raw words: spoken punctuation, self-corrections and numbers/dates/times/money/addresses written out. Not applied when the user switched spoken commands off. */
function prep(raw: string, style: CleanupStyle): string {
  if (style.ignoreVoice || clearlyNotEnglish(raw)) return raw;
  return itn(selfcorrect(punct(raw)));
}

/** Drops "um"/"uh" with the comma that followed them. */
function stripFillers(text: string): string {
  return text
    .split("\n")
    .map((line) => line.split(" ").filter((w) => !["um", "umm", "uh", "uhh", "uhm", "erm", "hmm"].includes(normalize(w))).join(" "))
    .join("\n");
}

/** Deterministic polish: grammar slips, capitals and end marks, and the written forms of the chosen tone. */
export function finish(text: string, style: CleanupStyle): string {
  if (clearlyNotEnglish(text)) return text; // the English grammar tables must not rewrite another language
  const informal = style.styling === "casual" || style.styling === "semi-casual";
  const stripped = style.removeFillers ? stripFillers(text) : text;
  // capitals and end marks in every register ("casual" keeps its looser commas, "gonna" and contractions)
  const punctuated = punctuate(stripped, { commas: style.styling !== "casual", finalMinWords: style.finalMinWords, finalMark: style.finalMark });
  let polished = polish(punctuated);
  if (!informal) polished = formalise(polished, style.styling === "formal");
  return capitalise(polished);
}

const ORD = ["first", "second", "third", "fourth", "fifth", "sixth", "next", "finally", "lastly"];
const DETS = new Set(["the", "a", "an", "our", "my", "that", "this", "and", "then", "also", "so", "okay", "um", "well"]);
const NOT_STEP = new Set(["week", "month", "year", "time", "monday", "tuesday", "wednesday", "thursday", "friday"]);

/** "the first thing is X second is Y" / "bullet milk bullet eggs" as "- X\n- Y". Undefined unless there are two or more items. */
export function listByRules(raw: string): string | undefined {
  const ws = words(raw);
  const w = (i: number) => (ws[i] === undefined ? "" : normalize(ws[i] as string));
  const marks: [number, number][] = []; // [marker index, first word of the item]
  let i = 0;
  while (i < ws.length) {
    const k = w(i);
    if (k === "bullet" || (k === "next" && w(i + 1) === "bullet")) {
      const at = k === "next" ? i + 1 : i;
      const skip = at + 1 + (w(at + 1) === "point" ? 1 : 0);
      marks.push([i, skip]);
      i = skip;
      continue;
    }
    if (ORD.includes(k) && !(k === "next" && NOT_STEP.has(w(i + 1)))) {
      let j = i + 1;
      if (["thing", "step", "point", "item", "task", "priority"].includes(w(j))) j++;
      if (w(j) === "to" && w(j + 1) === "do") j += 2;
      if (["is", "are", "would", "will", "be"].includes(w(j))) j++;
      marks.push([i, j]);
      i = Math.max(j, i + 1);
      continue;
    }
    i++;
  }
  if (marks.length < 2) return undefined;
  const trimEnd = (e: number, from: number) => {
    while (e > from && DETS.has(w(e - 1))) e--;
    return e;
  };
  const lines: string[] = [];
  // what came before the first marker is kept only if it says something ("okay so the" is not)
  let introStart = 0;
  while (introStart < (marks[0] as [number, number])[0] && DETS.has(w(introStart))) introStart++;
  const introEnd = trimEnd((marks[0] as [number, number])[0], introStart);
  if (introEnd - introStart >= 4) lines.push(`${ws.slice(introStart, introEnd).join(" ")}:`);
  marks.forEach(([, from], m) => {
    const to = trimEnd(marks[m + 1]?.[0] ?? ws.length, from);
    const item = ws.slice(Math.min(from, to), to);
    while (item.length && ["to", "just", "is"].includes(normalize(item[0] as string))) item.shift();
    if (item.length) lines.push(`- ${item.join(" ")}`);
  });
  return lines.filter((l) => l.startsWith("- ")).length >= 2 ? lines.join("\n") : undefined;
}

const hasListLines = (text: string) => text.split("\n").some((l) => l.startsWith("- ") || l.startsWith("* ") || /^[0-9]+\. /.test(l));

/**
 * The speaker asked for a list but the text is prose: several sentences become items, or one sentence of three or
 * more comma/"and" parts ("Buy milk, eggs, and bread."). Anything else stays prose. (The desktop leaves this to its
 * language model; the extension has none, so a requested list is laid out here.)
 */
export function proseToList(text: string): string | undefined {
  if (text.includes("\n")) return undefined;
  const item = (t: string) => {
    const x = t.trim().replace(/[.,]+$/, "");
    return x ? capFirst(x) : undefined;
  };
  const sentences = (text.match(/[^.?!]+[.?!]*/g) ?? []).map((s) => s.trim()).filter(Boolean);
  const parts =
    sentences.length >= 2
      ? sentences.map(item)
      : text.trim().replace(/\.$/, "").replaceAll(", and ", ", ").replaceAll(" and ", ", ").split(", ").map(item);
  const kept = parts.filter((p): p is string => p !== undefined);
  return kept.length >= (sentences.length >= 2 ? 2 : 3) ? kept.map((p) => `- ${p}`).join("\n") : undefined;
}

function rulesBody(raw: string, style: CleanupStyle): string {
  if (style.structure === "lists") {
    const list = listByRules(ruleClean(raw, style.removeFillers));
    if (list !== undefined) return finish(list, style);
  }
  let text = "";
  for (const [sep, part] of splitBreaks(raw, style.spokenBreaks && !style.ignoreVoice)) {
    const c = finish(ruleClean(part, style.removeFillers), style);
    if (!c) continue;
    if (text) text += sep || " ";
    text += c;
  }
  // asked for a list, and no enumeration was spoken: lay prose out as one when it clearly is one
  if (style.structure === "lists" && !hasListLines(text)) return proseToList(text) ?? text;
  return text;
}

/**
 * Rules only (no model): spoken punctuation, corrections, numbers, fillers, stutters, grammar slips, layout. The style is
 * used as given; use {@link cleanDictation} to also obey spoken commands ("as a list", "make it formal", "email mode").
 */
export function cleanText(raw: string, style: CleanupStyle = defaultStyle()): string {
  const r = prep(raw, style);
  const parts = style.context === "email" ? splitEmail(r) : undefined;
  let text = parts ? assembleEmail(parts, parts.body ? rulesBody(parts.body, style) : "") : rulesBody(r, style);
  if (style.numbered) text = numberList(text);
  return applyInstructions(text, style.instructions);
}

/** The whole path a dictation takes: spoken commands off its start/end, "auto" lists and emails resolved, then {@link cleanText}. */
export function cleanDictation(raw: string, style: CleanupStyle = defaultStyle()): string {
  const [resolved, text] = resolveText(style, raw);
  return cleanText(text, resolved);
}
