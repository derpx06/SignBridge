// The user's free-text "custom instructions" ("Use British spelling. Sign emails as Sam. Product names: Voicio, Parakeet.").
// There is no language model in the extension, so the patterns below are applied as deterministic rules after the cleanup.
// Each rule only swaps spelling, a name, punctuation marks or a sign-off line: never numbers or meaning.

import { cap, lines } from "./util";

export const MAX_INSTRUCTION_CHARS = 500;

/** Control characters out (tabs become spaces, newlines stay), length capped. */
export function sanitizeInstructions(text: string): string {
  let kept = "";
  for (const c of text) {
    if (c === "\t") kept += " ";
    else if (c === "\n" || !/\p{Cc}/u.test(c)) kept += c;
  }
  return Array.from(kept.trim()).slice(0, MAX_INSTRUCTION_CHARS).join("");
}

export interface InstructionRules {
  /** true: British, false: American. */
  british?: boolean;
  noExclamation: boolean;
  noEmoji: boolean;
  signOff?: string;
  terms: string[];
}

/** ASCII-only lower-casing: keeps string offsets valid. */
const lowerAscii = (s: string) => s.replace(/[A-Z]/g, (c) => c.toLowerCase());

const isTermLabel = (label: string) => ["names", "name", "terms", "term", "words", "spellings", "spell", "vocabulary", "brands", "products", "people"].some((k) => label.trim().endsWith(k));
const usableTerm = (t: string) => Array.from(t).length <= 40 && /\p{L}/u.test(t) && /^[\p{L}\p{N} .'&+#_-]+$/u.test(t);

/** Sentences and lines; a '.' inside "Node.js" or "3.5" does not end one. */
function clauses(text: string): string[] {
  const out = [""];
  const chars = Array.from(text);
  chars.forEach((c, i) => {
    const next = chars[i + 1];
    if (c === "\n" || (".!?".includes(c) && (next === undefined || /\s/u.test(next)))) out.push("");
    else out[out.length - 1] += c;
  });
  return out.map((s) => s.trim()).filter(Boolean);
}

const SIGN_KEYS = ["sign off as ", "sign-off as ", "sign off with ", "sign emails as ", "sign emails with ", "sign email as ", "sign it as ", "sign them as ", "sign as ", "sign with ", "sign off: ", "sign-off: ", "signature: "];

/** Reads the patterns this module can apply out of free text; everything else is ignored. */
export function parseInstructions(instructions: string): InstructionRules {
  const r: InstructionRules = { noExclamation: false, noEmoji: false, terms: [] };
  for (const clause of clauses(sanitizeInstructions(instructions))) {
    const lower = lowerAscii(clause);
    const negated = ["no ", "never", "avoid", "don't", "dont", "do not", "without", "stop", "remove"].some((n) => lower.includes(n));
    const colon = lower.indexOf(":");
    if (colon >= 0 && isTermLabel(lower.slice(0, colon))) {
      for (const part of clause.slice(colon + 1).split(/[,;]/)) {
        const t = part.trim().replace(/^["'.]+|["'.]+$/g, "").trim();
        if (usableTerm(t)) r.terms.push(t);
      }
      continue;
    }
    if (["british", "uk english", "uk spelling", "en-gb", "en_gb"].some((k) => lower.includes(k))) r.british = true;
    else if (["american", "us english", "us spelling", "en-us", "en_us"].some((k) => lower.includes(k))) r.british = false;
    if (lower.includes("exclamation") && negated) r.noExclamation = true;
    if ((lower.includes("emoji") && negated) || lower.includes("plain text")) r.noEmoji = true;
    for (const key of SIGN_KEYS) {
      const i = lower.indexOf(key);
      if (i < 0) continue;
      let name = clause.slice(i + key.length).trim().replace(/^["']+|["']+$/g, "").trim();
      name = (name.split(" if ")[0] as string).trim();
      const n = Array.from(name).length;
      if (n >= 1 && n <= 40 && /\p{L}/u.test(name) && name.split(/\s+/).filter(Boolean).length <= 4) r.signOff = name;
      break;
    }
  }
  return r;
}

// British stem, American stem, shared suffixes.
const OUR = ["", "s", "ed", "ing", "ful", "able", "ite", "ites", "al"];
const ISE = ["e", "es", "ed", "ing", "ation", "ations", "er", "ers"];
const ONE = ["", "s"];
const LL = ["ed", "ing", "er", "ers"];
const NONE = [""];
const PAIRS: ReadonlyArray<readonly [string, string, readonly string[]]> = [
  ["colour", "color", OUR], ["favour", "favor", OUR], ["honour", "honor", OUR], ["behaviour", "behavior", OUR], ["neighbour", "neighbor", OUR],
  ["humour", "humor", OUR], ["flavour", "flavor", OUR], ["harbour", "harbor", OUR], ["rumour", "rumor", OUR], ["armour", "armor", OUR], ["odour", "odor", OUR],
  ["organis", "organiz", ISE], ["recognis", "recogniz", ISE], ["realis", "realiz", ISE], ["apologis", "apologiz", ISE], ["summaris", "summariz", ISE],
  ["prioritis", "prioritiz", ISE], ["finalis", "finaliz", ISE], ["customis", "customiz", ISE], ["minimis", "minimiz", ISE], ["maximis", "maximiz", ISE],
  ["optimis", "optimiz", ISE], ["authoris", "authoriz", ISE], ["categoris", "categoriz", ISE], ["emphasis", "emphasiz", ["e", "es", "ed", "ing"]], ["criticis", "criticiz", ISE],
  ["specialis", "specializ", ISE], ["utilis", "utiliz", ISE], ["standardis", "standardiz", ISE], ["normalis", "normaliz", ISE], ["memoris", "memoriz", ISE],
  ["visualis", "visualiz", ISE], ["synchronis", "synchroniz", ISE], ["centralis", "centraliz", ISE], ["localis", "localiz", ISE], ["analys", "analyz", ["e", "es", "ed", "ing", "er", "ers"]],
  ["centre", "center", ONE], ["litre", "liter", ONE], ["theatre", "theater", ONE], ["fibre", "fiber", ONE], ["kilometre", "kilometer", ONE], ["centimetre", "centimeter", ONE], ["millimetre", "millimeter", ONE],
  ["defence", "defense", ONE], ["offence", "offense", ONE], ["pretence", "pretense", ONE], ["catalogue", "catalog", ONE],
  ["travell", "travel", LL], ["cancell", "cancel", LL], ["labell", "label", LL], ["modell", "model", LL], ["levell", "level", LL], ["signall", "signal", LL], ["fuell", "fuel", LL],
  ["grey", "gray", ONE], ["ageing", "aging", NONE], ["judgement", "judgment", ONE], ["acknowledgement", "acknowledgment", ONE], ["fulfil", "fulfill", NONE], ["enrol", "enroll", NONE],
  ["instalment", "installment", ONE], ["skilful", "skillful", NONE], ["wilful", "willful", NONE], ["cosy", "cozy", NONE], ["sceptic", "skeptic", ["", "s", "al"]],
  ["jewellery", "jewelry", NONE], ["pyjamas", "pajamas", NONE], ["plough", "plow", ONE], ["mould", "mold", ONE], ["moustache", "mustache", ONE], ["sulphur", "sulfur", NONE],
  ["artefact", "artifact", ONE], ["manoeuvre", "maneuver", ONE], ["paediatric", "pediatric", NONE], ["anaemia", "anemia", NONE], ["encyclopaedia", "encyclopedia", NONE],
  ["aluminium", "aluminum", NONE], ["tyres", "tires", NONE],
];
/** American forms with a second British meaning or use: never converted to British. */
const ONE_WAY = new Set(["tyres", "tires", "mould", "mold", "plough", "plow"]);

let maps: { toUs: Map<string, string>; toUk: Map<string, string> } | undefined;
function spellingMaps() {
  if (maps) return maps;
  const toUs = new Map<string, string>();
  const toUk = new Map<string, string>();
  for (const [b, a, suffixes] of PAIRS) {
    for (const s of suffixes) {
      const [bw, aw] = [b + s, a + s];
      if (!ONE_WAY.has(aw)) toUk.set(aw, bw);
      toUs.set(bw, aw);
    }
  }
  // "meters", "license", "program", "practice": American and British senses differ, so only the clear -tre/-ce nouns above are used.
  return (maps = { toUs, toUk });
}

function withCase(word: string, next: string): string {
  const upper = (s: string) => s === s.toUpperCase() && s !== s.toLowerCase();
  if (word.length > 1 && Array.from(word).every((c) => upper(c))) return next.toUpperCase();
  if (upper(word[0] as string)) return cap(next);
  return next;
}

const isAlpha = (c: string | undefined) => c !== undefined && /\p{L}/u.test(c);
const isAlnum = (c: string | undefined) => c !== undefined && /[\p{L}\p{N}]/u.test(c);

function spelling(text: string, british: boolean): string {
  const { toUs, toUk } = spellingMaps();
  const map = british ? toUk : toUs;
  const chars = Array.from(text);
  let out = "";
  let i = 0;
  while (i < chars.length) {
    const c = chars[i] as string;
    if (!isAlpha(c)) {
      out += c;
      i++;
      continue;
    }
    let j = i;
    while (j < chars.length && (isAlnum(chars[j]) || chars[j] === "_")) j++;
    const word = chars.slice(i, j).join("");
    const prev = chars[i - 1];
    const next = chars[j];
    const after = chars[j + 1];
    const embedded = (prev !== undefined && "@/_.#\\-".includes(prev)) || (next !== undefined && "@/_".includes(next)) || (next === "." && isAlnum(after));
    const swap = embedded ? undefined : map.get(word.toLowerCase());
    out += swap !== undefined ? withCase(word, swap) : word;
    i = j;
  }
  return out;
}

/** Whole-word, case-insensitive: "voicio" -> "Voicio". ASCII case folding keeps offsets valid. */
function fixTerms(text: string, terms: string[]): string {
  let out = text;
  const isWord = (c: string | undefined) => c !== undefined && (isAlnum(c) || c === "_");
  for (const term of terms) {
    const lo = lowerAscii(out);
    const tl = lowerAscii(term);
    let res = "";
    let from = 0;
    for (;;) {
      const p = lo.indexOf(tl, from);
      if (p < 0) break;
      const [s, e] = [p, p + tl.length];
      const [before, after] = [out[s - 1], out[e]];
      const ok = !isWord(before) && !isWord(after) && !(before !== undefined && "@/.".includes(before)) && !(after !== undefined && "@/".includes(after));
      res += out.slice(from, s) + (ok ? term : out.slice(s, e));
      from = e;
    }
    out = res + out.slice(from);
  }
  return out;
}

function noExclamation(text: string): string {
  let out = "";
  const chars = Array.from(text);
  for (let i = 0; i < chars.length; i++) {
    const c = chars[i] as string;
    if (c !== "!" || chars[i + 1] === "=") {
      out += c;
      continue;
    }
    while (chars[i + 1] === "!") i++;
    if (!".?!".includes(out[out.length - 1] ?? "\0") && chars[i + 1] !== "?") out += ".";
  }
  return out;
}

function isEmoji(cp: number): boolean {
  return (cp >= 0x1f000 && cp <= 0x1faff) || (cp >= 0x2600 && cp <= 0x27bf) || cp === 0x2b50 || cp === 0x2b55 || cp === 0xfe0f || cp === 0x200d || (cp >= 0x1f1e6 && cp <= 0x1f1ff);
}

function noEmoji(text: string): string {
  const chars = Array.from(text);
  if (!chars.some((c) => isEmoji(c.codePointAt(0) as number))) return text;
  const stripped = chars.filter((c) => !isEmoji(c.codePointAt(0) as number)).join("");
  let tidy = lines(stripped).map((l) => l.split(/\s+/).filter(Boolean).join(" ")).join("\n");
  for (const p of [" .", " ,", " !", " ?"]) tidy = tidy.split(p).join(p.slice(1));
  return tidy;
}

const SIGN_CLOSINGS = ["best regards", "kind regards", "warm regards", "regards", "best wishes", "sincerely", "yours sincerely", "yours faithfully", "yours truly", "cheers", "thanks", "thank you", "best", "many thanks", "all the best", "take care"];

/** Email only: a greeting first and a closing ("Best regards,") near the end; the name after it is replaced. */
function signOff(text: string, name: string): string {
  const ls = lines(text);
  const first = ls.length ? lowerAscii((ls[0] as string).trim()) : "";
  if (ls.length < 3 || !["dear ", "hi ", "hi,", "hello", "hey "].some((g) => first.startsWith(g))) return text;
  const isClosing = (l: string) => SIGN_CLOSINGS.includes(lowerAscii(l.trim().replace(/[,.!]+$/, "")));
  const n = ls.length;
  const c = isClosing(ls[n - 1] as string) ? n - 1 : n >= 2 && isClosing(ls[n - 2] as string) ? n - 2 : -1;
  if (c < 2) return text;
  const tail = (ls[c + 1] ?? "").trim();
  const tailWords = tail.split(/\s+/).filter(Boolean).length;
  if (tailWords > 4 || (/[.?]$/.test(tail) && tailWords > 2)) return text; // a sentence, not a name
  const kept = ls.slice(0, c + 1);
  if (!(kept[c] as string).trimEnd().endsWith(",")) kept[c] = `${(kept[c] as string).trimEnd().replace(/[.!]+$/, "")},`;
  kept.push(name);
  return kept.join("\n");
}

/** Applies the parsed rules to cleaned text. Empty instructions: the text unchanged. */
export function applyInstructions(text: string, instructions: string): string {
  if (!instructions.trim() || !text) return text;
  const r = parseInstructions(instructions);
  let t = text;
  if (r.british !== undefined) t = spelling(t, r.british);
  if (r.noExclamation) t = noExclamation(t);
  if (r.noEmoji) t = noEmoji(t);
  if (r.signOff !== undefined) t = signOff(t, r.signOff);
  if (r.terms.length) t = fixTerms(t, r.terms);
  return t;
}
