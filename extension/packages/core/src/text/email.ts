// Dictated emails: the greeting ("hi dana", "dear mr rao"), the closing ("thanks and regards") with the sender's name,
// and the body between them, found by rule on the spoken words. Parts are put back as "Hi Dana,", a blank line, the
// paragraphs, a blank line, "Thanks," and the name on its own line.

import { cap, endsWithAny, keyOf, words } from "./util";

export interface EmailParts {
  /** "Hi Dana," (finished, with its comma). */
  greeting?: string;
  /** The words between greeting and closing, as spoken. */
  body: string;
  /** "Best regards," and the name ("Amit"), if one was said. */
  closing?: { phrase: string; name?: string };
}

const SALUTATIONS = ["dear", "hi", "hello", "hey", "hiya", "respected", "greetings"];
const TITLES: Record<string, string> = { mr: "Mr.", mrs: "Mrs.", ms: "Ms.", dr: "Dr.", prof: "Prof.", professor: "Professor", miss: "Miss", mister: "Mr." };
/** Addressees that are not a person's name ("hi team"): lower case after the casual greetings. */
const GROUPS = new Set(["team", "all", "everyone", "everybody", "guys", "folks", "there", "friends", "colleagues", "customer", "sir", "madam", "maam", "manager", "recipient", "teammates", "both", "support"]);
/** Words that start a sentence, so the greeting has no name in it ("hi i have not received my order"). */
const STARTERS = new Set([
  "i", "i'm", "i've", "i'll", "i'd", "we", "we're", "we've", "we'll", "the", "this", "that", "these", "those", "my", "our", "your", "it", "it's", "its", "there", "here", "just", "please", "thanks", "thank", "can", "could", "would", "will", "should", "hope",
  "hoping", "quick", "are", "is", "am", "was", "were", "do", "does", "did", "have", "has", "had", "how", "what", "when", "where", "why", "who", "sorry", "as", "so", "and", "but", "for", "per", "following", "kindly", "regarding", "further", "good", "today",
  "tomorrow", "yesterday", "attached", "wanted", "want", "need", "needed", "let", "looks", "looking", "trust", "reaching", "writing", "apologies", "unfortunately", "also", "if", "with", "any", "um", "uh", "hey", "hello", "hi", "a", "an", "to", "in", "on", "at",
  "no", "yes", "okay", "ok", "see", "not", "first", "next", "new", "last", "one", "some", "many", "much", "very", "really", "still", "now", "then", "again", "thanks,", "once", "yeah",
]);
const STOP = new Set([
  "the", "a", "an", "and", "or", "is", "are", "to", "for", "of", "in", "on", "at", "it", "you", "me", "my", "i", "we", "he", "she", "they", "so", "but", "if", "as", "be", "by", "this", "that", "with", "from", "not", "no", "yes", "will", "can", "have", "has", "was",
  "were", "do", "did", "am", "please", "kindly", "just", "very", "all", "your", "our", "us", "them", "him", "her", "his", "their", "its", "which", "who", "what", "when", "where", "how", "why", "than", "then", "too", "also", "again", "soon", "later", "today",
  "tomorrow", "yesterday", "tonight", "now", "here", "there", "up", "out", "off", "over", "about", "any", "some", "more", "much", "many", "one", "two", "three",
]);

/** Closing phrases (the words as spoken, as written, strong). Strong ones are accepted even without a greeting. */
const CLOSINGS: ReadonlyArray<readonly [string, string, boolean]> = [
  ["thanks and regards", "Thanks and regards", true],
  ["thank you and regards", "Thank you and regards", true],
  ["with best regards", "With best regards", true],
  ["with kind regards", "With kind regards", true],
  ["with warm regards", "With warm regards", true],
  ["with regards", "With regards", true],
  ["best regards", "Best regards", true],
  ["kind regards", "Kind regards", true],
  ["warm regards", "Warm regards", true],
  ["regards", "Regards", true],
  ["best wishes", "Best wishes", true],
  ["warm wishes", "Warm wishes", true],
  ["sincerely yours", "Sincerely yours", true],
  ["yours sincerely", "Yours sincerely", true],
  ["yours faithfully", "Yours faithfully", true],
  ["yours truly", "Yours truly", true],
  ["yours respectfully", "Yours respectfully", true],
  ["respectfully", "Respectfully", true],
  ["sincerely", "Sincerely", true],
  ["cheers", "Cheers", true],
  ["cordially", "Cordially", true],
  ["thanking you", "Thanking you", false],
  ["many thanks", "Many thanks", false],
  ["thanks again", "Thanks again", false],
  ["thank you very much", "Thank you very much", false],
  ["thank you", "Thank you", false],
  ["thanks", "Thanks", false],
  ["all the best", "All the best", false],
  ["take care", "Take care", false],
  ["talk soon", "Talk soon", false],
  ["best", "Best", false],
  ["love", "Love", false],
];

function plainName(w: string): boolean {
  const k = keyOf(w);
  return k !== "" && /^[\p{L}'-]+$/u.test(k) && !STOP.has(k) && !CLOSINGS.some((c) => c[0] === k);
}

function nameCase(w: string): string {
  let t = w.replace(/^[^\p{L}\p{N}']+|[^\p{L}\p{N}']+$/gu, "");
  if (t.length > 2) t = t.replace(/\.+$/, "");
  return /\p{Lu}/u.test(t) ? t : cap(t);
}

/** "hi dana" / "dear mr. rao" / "respected sir": [greeting line, words used]. */
function greeting(ws: string[]): [string, number] | undefined {
  if (ws.length < 2) return undefined;
  const sal = keyOf(ws[0] as string);
  if (!SALUTATIONS.includes(sal)) return undefined;
  const formal = sal === "dear" || sal === "respected";
  const w1 = ws[1] as string;
  const k1 = keyOf(w1);
  const name: string[] = [];
  let used = 1;
  if (Object.hasOwn(TITLES, k1)) {
    // "dear mr rao": the title and the name after it
    name.push(TITLES[k1] as string);
    used = 2;
    if (!w1.endsWith(",") && ws[2] !== undefined && plainName(ws[2])) {
      name.push(nameCase(ws[2]));
      used = 3;
    }
  } else if (GROUPS.has(k1)) {
    const titleLike = ["sir", "madam", "maam", "customer", "manager", "recipient"].includes(k1);
    name.push(k1 === "maam" ? "Madam" : formal || titleLike ? cap(k1) : k1);
    used = 2;
    if (k1 === "sir" && ws[2] !== undefined && keyOf(ws[2]) === "or" && ws[3] !== undefined && ["madam", "maam"].includes(keyOf(ws[3]))) {
      name.push("or", "Madam");
      used = 4;
    }
  } else if (plainName(w1) && (!STARTERS.has(k1) || w1.endsWith(","))) {
    name.push(nameCase(w1));
    used = 2;
    // "Hi Priya Sharma, ..." from a punctuating recogniser: a second name word before the comma
    if (!endsWithAny(w1, ",!") && ws[2] !== undefined && ws[2].endsWith(",") && plainName(ws[2])) {
      name.push(nameCase(ws[2]));
      used = 3;
    }
  }
  const sw = cap(sal);
  return [name.length === 0 ? `${sw},` : `${sw} ${name.join(" ")},`, used];
}

/** A determiner before a weak closing makes it an ordinary word ("the best thing", "my love"). */
const DETERMINERS = new Set(["the", "a", "an", "my", "your", "our", "his", "her", "their", "this", "that", "very", "of", "for", "with", "in", "on", "at", "by"]);

/** The closing at the end of `ws`: [phrase as written, name, index where the closing starts]. */
function closing(ws: string[], hasGreeting: boolean): [string, string | undefined, number] | undefined {
  for (let names = 0; names <= 3; names++) {
    if (ws.length <= names) break;
    const end = ws.length - names; // exclusive: the closing phrase ends here
    const nameWords = ws.slice(end);
    if (!nameWords.every(plainName)) continue;
    for (const [phrase, written, strong] of CLOSINGS) {
      const n = phrase.split(" ").length;
      if (end < n || !(strong || hasGreeting)) continue;
      if (ws.slice(end - n, end).map(keyOf).join(" ") !== phrase) continue;
      if (!strong && end > n && DETERMINERS.has(keyOf(ws[end - n - 1] as string))) continue;
      return [written, nameWords.length ? nameWords.map(nameCase).join(" ") : undefined, end - n];
    }
  }
  return undefined;
}

/** Finds greeting, body and closing in what was said. Undefined when there is neither a greeting nor a closing. */
export function splitEmail(raw: string): EmailParts | undefined {
  const ws = words(raw);
  let start = 0;
  const parts: EmailParts = { body: "" };
  const g = greeting(ws);
  if (g) {
    parts.greeting = g[0];
    start = g[1];
  }
  const rest = ws.slice(start);
  let end = rest.length;
  const c = closing(rest, parts.greeting !== undefined);
  // a closing cannot be the whole message when there is no greeting
  if (c && (parts.greeting !== undefined || c[2] >= 3)) {
    parts.closing = { phrase: c[0], name: c[1] };
    end = c[2];
  }
  if (parts.greeting === undefined && parts.closing === undefined) return undefined;
  parts.body = rest.slice(0, end).join(" ").replace(/[,;:]+$/, "");
  return parts;
}

/** True when the dictation is an email with at least a greeting and a closing, plus a few words between. */
export function looksLikeEmail(raw: string): boolean {
  const p = splitEmail(raw);
  return !!p && p.greeting !== undefined && p.closing !== undefined && words(p.body).length >= 3;
}

/** Puts the cleaned body back between greeting and closing. */
export function assembleEmail(parts: EmailParts, body: string): string {
  const out: string[] = [];
  if (parts.greeting !== undefined) out.push(parts.greeting);
  const b = body.trim();
  if (b) out.push(b);
  if (parts.closing) out.push(parts.closing.name !== undefined ? `${parts.closing.phrase},\n${parts.closing.name}` : `${parts.closing.phrase},`);
  return out.join("\n\n");
}
