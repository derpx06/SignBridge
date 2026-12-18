// Things people say that are not text yet: "comma", "period", and self-corrections ("send it to Rahul no wait
// Anjali"). Pure string rules; the same behaviour as the desktop engine's spoken.rs.

import { endsWithAny, findLast, keyOf, words } from "./util";

const BEFORE = new Set(["a", "the", "this", "that", "grace", "trial", "time", "same", "full", "last", "first", "one", "every", "each", "long", "short", "oxford", "serial", "that's", "of", "new", "my", "your", "our", "its", "their", "his", "her"]);

const endsPunct = (w: string) => endsWithAny(w, ",.?!;:");

/** "hi john comma thanks period" -> "hi john, thanks." A word after a determiner or in a set phrase is left alone. */
export function punct(raw: string): string {
  const ws = words(raw);
  const out: string[] = [];
  let i = 0;
  while (i < ws.length) {
    const k = keyOf(ws[i] as string);
    const two = ws[i + 1] === undefined ? "" : keyOf(ws[i + 1] as string);
    let mark = "";
    let used = 0;
    if (k === "comma") [mark, used] = [",", 1];
    else if (k === "period") [mark, used] = [".", 1];
    else if (k === "full" && two === "stop") [mark, used] = [".", 2];
    else if (k === "question" && two === "mark") [mark, used] = ["?", 2];
    else if (k === "exclamation" && (two === "mark" || two === "point")) [mark, used] = ["!", 2];
    else if (k === "semicolon") [mark, used] = [";", 1];
    else if (k === "colon" && i > 0) [mark, used] = [":", 1];
    const prev = i > 0 ? keyOf(ws[i - 1] as string) : "";
    const next = ws[i + used] === undefined ? "" : keyOf(ws[i + used] as string);
    const applies =
      used > 0 &&
      out.length > 0 &&
      !BEFORE.has(prev) &&
      !(mark === "." && next === "of") &&
      !(mark === "," && (next === "splice" || next === "separated")) &&
      !(mark === "." && ["piece", "drama", "table", "pain", "cramps", "end"].includes(next));
    if (!applies) {
      out.push(ws[i] as string);
      i++;
      continue;
    }
    const last = out[out.length - 1] as string;
    if (!endsPunct(last)) out[out.length - 1] = last + mark;
    else if (mark !== "," && !endsWithAny(last, ".?!")) out[out.length - 1] = last.slice(0, -1) + mark;
    i += used;
  }
  return out.join(" ");
}

type Class = "day" | "month" | "number";

const DAYS = new Set(["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "today", "tomorrow", "yesterday"]);
const MONTHS = new Set(["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"]);
const NUMBERS = new Set(["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety", "hundred", "thousand", "million"]);

function classOf(w: string): Class | undefined {
  if (DAYS.has(w)) return "day";
  if (MONTHS.has(w)) return "month";
  if (NUMBERS.has(w) || (w !== "" && /^[0-9]+$/.test(w))) return "number";
  return undefined;
}

/** The cue words at `i` ("no wait", "scratch that", ...): [words used, strong]. A weak cue counts only when it is plain which words it replaces. */
function cue(k: string[], i: number): [number, boolean] | undefined {
  const w = (j: number) => k[i + j] ?? "";
  const tail = (n: number) => ((w(n) === "make" && w(n + 1) === "that") || (w(n) === "i" && (w(n + 1) === "mean" || w(n + 1) === "meant")) ? n + 2 : n);
  const [a, b] = [w(0), w(1)];
  if ((a === "no" || a === "wait") && (b === "wait" || b === "sorry" || b === "actually" || b === "no") && a !== b) return [tail(2), true];
  if ((a === "no" || a === "sorry") && b === "i" && (w(2) === "mean" || w(2) === "meant")) return [3, true];
  if ((a === "scratch" && b === "that") || (a === "or" && b === "rather")) return [2, true];
  if ((a === "i" && (b === "mean" || b === "meant")) || (a === "make" && b === "that")) return [2, false];
  if (a === "actually") return [1, false];
  return undefined;
}

const TRIVIAL = new Set(["the", "a", "an", "and", "of", "is", "it", "i", "we", "you", "to"]);

/** Where in `pre` the replaced words begin, if they can be pinned down. */
function replacedFrom(pre: string[], r: string[], strong: boolean): number | undefined {
  const first = r[0];
  if (first === undefined) return undefined;
  // 1. the same kind of thing: monday -> tuesday, forty two -> forty three
  const cls = classOf(first);
  if (cls) {
    const end = findLast(pre, (w) => classOf(w) === cls);
    if (end >= 0) {
      let start = end;
      while (cls === "number" && start > 0 && classOf(pre[start - 1] as string) === cls) start--;
      // words between the replaced thing and the cue must be repeated ("four pm no sorry five pm")
      const tail = pre.slice(end + 1);
      let skip = 0;
      while (skip < r.length && classOf(r[skip] as string) === cls) skip++;
      const rTail = r.slice(skip);
      if (tail.length <= rTail.length && tail.every((x, j) => x === rTail[j])) return start;
    }
    if (!strong) return undefined;
  }
  // 2. the sentence restarts: "send it to rahul no wait send it to anjali"
  if ((!strong && (r.length < 2 || TRIVIAL.has(first))) || (r.length < 2 && TRIVIAL.has(first))) return undefined;
  for (let j = pre.length - 1; j >= Math.max(0, pre.length - 6); j--) if (pre[j] === first) return j;
  return undefined;
}

/**
 * Resolves spoken corrections: "send it to rahul no wait send it to anjali" -> "send it to anjali". Only acts when the
 * replaced words can be pinned down; otherwise the text stays exactly as spoken, apart from a strong cue itself.
 */
export function selfcorrect(raw: string): string {
  const ws = words(raw);
  scan: for (let round = 0; round < 8; round++) {
    const keys = ws.map(keyOf);
    for (let c = 1; c < keys.length; c++) {
      const found = cue(keys, c);
      if (!found) continue;
      const [len, strong] = found;
      if (c + len >= keys.length) continue; // nothing follows the cue
      // the correction belongs to the clause it interrupts
      const prevEnd = findLast(ws.slice(0, c), (w) => endsWithAny(w, ".?!"));
      const clauseStart = prevEnd < 0 ? 0 : prevEnd + 1;
      const from = replacedFrom(keys.slice(clauseStart, c), keys.slice(c + len), strong);
      if (from !== undefined) {
        ws.splice(clauseStart + from, c + len - (clauseStart + from));
        continue scan;
      }
      if (strong) {
        ws.splice(c, len);
        continue scan;
      }
    }
    break;
  }
  return ws.join(" ");
}
