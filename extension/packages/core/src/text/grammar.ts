// Deterministic polish for rule-only dictation: verb agreement, tense and contraction slips, capitals, end marks, run-on
// sentence breaks. Every rule is narrow on purpose: when unsure it changes nothing, because a wrong "fix" is worse than a miss.

import { cap, edges, endsWithAny, findLast, isUpper, keyOf, words } from "./util";

const CONJ = new Set(["and", "but", "because", "that", "when", "if", "so", "then", "or", "while", "since", "which", "where", "as", "after", "before", "once", "until", "how", "what", "though", "although"]);

/** Verbs whose third-person form is regular enough to build with -s/-es (he tell -> he tells). */
const BASE = [
  "tell", "go", "come", "want", "need", "like", "know", "think", "say", "take", "get", "make", "give", "work", "drain", "overheat", "meet", "send", "show", "look", "seem", "keep", "start", "stop", "run", "help", "use", "try", "ask", "call", "write", "read", "leave", "feel", "talk", "move", "live", "love", "hate", "wait", "play", "crash", "fail", "happen", "change", "turn", "open", "close", "return", "log", "load", "sound", "believe", "mean", "tend", "refuse", "forget", "decide", "prefer", "bring", "buy", "pay", "check", "update", "install",
];

/** Irregular verbs: base, past. */
const PAST: ReadonlyArray<readonly [string, string]> = [
  ["go", "went"], ["come", "came"], ["tell", "told"], ["take", "took"], ["buy", "bought"], ["send", "sent"], ["give", "gave"], ["meet", "met"], ["write", "wrote"], ["eat", "ate"], ["find", "found"], ["leave", "left"], ["make", "made"], ["get", "got"], ["bring", "brought"], ["see", "saw"],
];

const SUBJECTS = ["i", "you", "he", "she", "we", "they"];

/** Lower-cased word without edge punctuation (apostrophes kept). */
const core = keyOf;

/** Replaces the word inside a token, keeping its punctuation and a leading capital. */
function swap(token: string, next: string): string {
  const [pre, mid, post] = edges(token, true);
  if (mid === "") return next;
  const word = isUpper(String.fromCodePoint(mid.codePointAt(0) as number)) ? cap(next) : next;
  return pre + word + post;
}

function third(base: string): string {
  if (base === "go" || base === "do") return `${base}es`;
  if (/(ch|sh|s|x|z)$/.test(base)) return `${base}es`;
  if (base.endsWith("y") && !/(ay|ey|oy)$/.test(base)) return `${base.slice(0, -1)}ies`;
  return `${base}s`;
}

const THIRDS = new Map(BASE.map((b) => [third(b), b]));
const baseOfThird = (w: string): string | undefined => THIRDS.get(w);

const CONTRACTIONS = new Map<string, string>(
  Object.entries({
    dont: "don't", doesnt: "doesn't", didnt: "didn't", cant: "can't", isnt: "isn't", arent: "aren't", wasnt: "wasn't", werent: "weren't", havent: "haven't", hasnt: "hasn't", hadnt: "hadn't", shouldnt: "shouldn't", couldnt: "couldn't", wouldnt: "wouldn't", im: "I'm", ive: "I've", youre: "you're", theyre: "they're", weve: "we've", youve: "you've", theyve: "they've", thats: "that's", whats: "what's", lets: "let's", hes: "he's", shes: "she's", theres: "there's", heres: "here's", whos: "who's", hows: "how's", wouldve: "would've", couldve: "could've", shouldve: "should've", youll: "you'll", theyll: "they'll", itll: "it'll", thatll: "that'll", wont: "won't",
  }),
);

const LETS_NEXT = new Set(["go", "do", "get", "see", "try", "make", "start", "move", "talk", "take", "look", "check", "just", "not", "be", "meet", "keep", "begin", "figure", "think", "say", "continue", "wait", "stop"]);
const ITS_NEXT = new Set(["a", "an", "the", "not", "been", "going", "ready", "done", "fine", "okay", "just", "so", "very", "really", "too", "also", "still", "always", "never", "late", "early", "possible", "true", "good", "bad", "great", "important", "like", "about", "my", "your", "our", "their", "his", "her"]);
const YOUR_NEXT = new Set(["welcome", "going", "not", "ready", "right", "doing", "being", "correct", "wrong", "late", "always", "never", "gonna"]);
const THAN_PREV = new Set(["more", "less", "better", "worse", "rather", "other", "bigger", "faster", "smaller", "higher", "lower", "greater", "larger", "easier", "harder", "longer", "slower"]);
const NOT_THEIR_ING = new Set(["building", "meeting", "feeling", "wedding", "training", "booking", "saving", "savings", "morning", "evening", "ceiling", "clothing", "string", "thing", "things", "something", "anything", "everything", "king", "ring", "spring", "wing"]);
const ME_AND_NEXT = new Set(["was", "were", "went", "are", "is", "have", "has", "goes", "go", "want", "wants", "need", "needs", "got", "had", "did", "does", "do", "will", "can", "could", "would", "like", "likes"]);
const FIXED_WORDS: Record<string, string> = {
  buyed: "bought", goed: "went", runned: "ran", comed: "came", teached: "taught", thinked: "thought", bringed: "brought", writed: "wrote", eated: "ate", taked: "took", gived: "gave", maked: "made", getted: "got", knowed: "knew", speaked: "spoke", catched: "caught", telled: "told", sended: "sent", alot: "a lot", irregardless: "regardless", supposably: "supposedly",
};
const SINGULAR_S = new Set(["news", "series", "status", "bus", "business", "process", "access", "address", "class", "lens", "analysis", "focus", "progress", "bonus", "canvas", "gas", "this", "its", "his", "was", "has", "does", "always", "perhaps", "less", "plus", "chaos", "success", "campus", "virus", "census", "corpus", "atlas", "alias", "bias", "stats", "mathematics", "physics", "ios", "os", "pass", "kubernetes", "aws", "wi-fi"]);

/** A noun that is surely plural: ends in -s but not in -ss/-us/-is/-ics/-ous and is not a known singular -s word. */
function isPlainPlural(w: string): boolean {
  return w.length > 3 && w.endsWith("s") && !/(ss|us|is|ics|ous)$/.test(w) && !SINGULAR_S.has(w) && /^[a-z]+$/.test(w);
}

const atClauseFor = (ws: string[], i: number) => i === 0 || CONJ.has(core(ws[i - 1] as string)) || endsWithAny(ws[i - 1] as string, ",;:.");

const endsSentence = (w: string) => endsWithAny(w, ".?!");
const isMeridiemEnd = (w: string) => /[ap]\.m\.$/i.test(w);

/** Fixes one sentence's worth of words in place. */
function fixSentence(ws: string[]): void {
  // contractions the speech model spelled without the apostrophe
  for (let i = 0; i < ws.length; i++) {
    const c = core(ws[i] as string);
    const to = CONTRACTIONS.get(c);
    if (to !== undefined) {
      if (c !== "lets") ws[i] = swap(ws[i] as string, to);
    } else if (c === "i") ws[i] = swap(ws[i] as string, "I");
  }
  // "lets go" -> "let's go"; "its not" -> "it's not" (only where the possessive cannot fit)
  for (let i = 0; i + 1 < ws.length; i++) {
    const [c, n] = [core(ws[i] as string), core(ws[i + 1] as string)];
    if (c === "lets" && LETS_NEXT.has(n)) ws[i] = swap(ws[i] as string, "let's");
    else if (c === "its" && ITS_NEXT.has(n)) ws[i] = swap(ws[i] as string, "it's");
  }
  // "should of" -> "should have"
  for (let i = 1; i < ws.length; i++) {
    if (core(ws[i] as string) === "of" && ["should", "could", "would", "must", "might"].includes(core(ws[i - 1] as string))) ws[i] = swap(ws[i] as string, "have");
  }
  // "your welcome" -> "you're welcome"; "more then" -> "more than"; "to much" -> "too much"
  for (let i = 0; i + 1 < ws.length; i++) {
    const [c, n] = [core(ws[i] as string), core(ws[i + 1] as string)];
    if (c === "your" && YOUR_NEXT.has(n)) ws[i] = swap(ws[i] as string, "you're");
    else if (c === "then" && i > 0 && THAN_PREV.has(core(ws[i - 1] as string))) ws[i] = swap(ws[i] as string, "than");
    else if (c === "to" && n === "much" && core(ws[i + 2] ?? "") !== "of") ws[i] = swap(ws[i] as string, "too");
  }
  // regularised past tenses and other common slips
  for (let i = 0; i < ws.length; i++) {
    const c = core(ws[i] as string);
    if (Object.hasOwn(FIXED_WORDS, c)) ws[i] = swap(ws[i] as string, FIXED_WORDS[c] as string);
  }
  // "their going" -> "they're going" (only before an -ing verb / "not" / "always", where a possessive cannot fit)
  for (let i = 0; i + 1 < ws.length; i++) {
    const [c, n] = [core(ws[i] as string), core(ws[i + 1] as string)];
    if (c === "their" && ((n.endsWith("ing") && !NOT_THEIR_ING.has(n)) || ["not", "always", "never", "here"].includes(n))) ws[i] = swap(ws[i] as string, "they're");
  }
  // "me and him was late" -> "he and I were late"
  for (let i = 0; i + 3 < ws.length; i++) {
    const starts = i === 0 || endsWithAny(ws[i - 1] as string, ".,;!?") || CONJ.has(core(ws[i - 1] as string));
    if (starts && core(ws[i] as string) === "me" && core(ws[i + 1] as string) === "and" && ["him", "her", "them"].includes(core(ws[i + 2] as string)) && ME_AND_NEXT.has(core(ws[i + 3] as string))) {
      const who = ({ him: "he", her: "she" } as Record<string, string>)[core(ws[i + 2] as string)] ?? "they";
      ws[i] = swap(ws[i] as string, who);
      ws[i + 2] = "I";
      const v = core(ws[i + 3] as string);
      const fix: Record<string, string> = { was: "were", is: "are", has: "have", goes: "go", wants: "want", needs: "need", does: "do", likes: "like" };
      if (Object.hasOwn(fix, v)) ws[i + 3] = swap(ws[i + 3] as string, fix[v] as string);
    }
  }
  const text = ws.map(core);
  const marker = text.includes("yesterday") || text.includes("ago") || text.some((w, k) => w === "last" && ["week", "night", "month", "year", "time", "monday", "tuesday", "wednesday", "thursday", "friday", "weekend"].includes(text[k + 1] ?? ""));
  const future = text.some((w) => ["tomorrow", "will", "would", "going", "gonna", "next", "should", "could", "can", "must"].includes(w));
  const pastMarker = marker && !future;
  let ifClause = false;
  let hadFix = false;
  for (let i = 0; i < ws.length; i++) {
    const cur = core(ws[i] as string);
    const prev = i === 0 ? "" : core(ws[i - 1] as string);
    const hasPrev = i > 0;
    // "their is" -> "there is"
    if (prev === "their" && ["is", "are", "was", "were", "has", "have", "had"].includes(cur) && (i === 1 || atClauseFor(ws, i - 1))) ws[i - 1] = swap(ws[i - 1] as string, "there");
    // "if I would have known" -> "if I had known"
    if (cur === "if") ifClause = true;
    if (ifClause && cur === "would" && i + 1 < ws.length && core(ws[i + 1] as string) === "have" && i > 0 && SUBJECTS.includes(prev)) {
      ws[i] = swap(ws[i] as string, "had");
      ws[i + 1] = "";
      hadFix = true;
    } else if (hadFix && cur === "will" && i + 1 < ws.length && core(ws[i + 1] as string) === "have") ws[i] = swap(ws[i] as string, "would");
    // "discuss about the budget" -> "discuss the budget"; "please to check" -> "please check"
    if (cur === "about" && ["discuss", "discussed", "discussing", "discusses"].includes(prev)) {
      ws[i] = "";
      continue;
    }
    if (cur === "to" && prev === "please") {
      ws[i] = "";
      continue;
    }
    // "the customers is" -> "the customers are" (only unambiguous plurals)
    if (i >= 2 && (cur === "is" || cur === "was") && core(ws[i - 2] as string) === "the" && isPlainPlural(prev) && !endsWithAny(ws[i - 1] as string, ",;")) {
      ws[i] = swap(ws[i] as string, cur === "is" ? "are" : "were");
      continue;
    }
    if (!hasPrev) continue;
    const subj = prev;
    const plural = subj === "we" || subj === "you" || subj === "they";
    const thirdP = subj === "he" || subj === "she" || (subj === "it" && i >= 2 && (CONJ.has(core(ws[i - 2] as string)) || endsWithAny(ws[i - 2] as string, ",;:")));
    const gate = i < 2 || CONJ.has(core(ws[i - 2] as string)) || endsWithAny(ws[i - 2] as string, ",;:.");
    if (cur === "was" && plural) ws[i] = swap(ws[i] as string, "were");
    else if (cur === "has" && (plural || subj === "i")) ws[i] = swap(ws[i] as string, "have");
    else if (cur === "is" && subj === "i") ws[i] = swap(ws[i] as string, "am");
    else if (cur === "is" && plural) ws[i] = swap(ws[i] as string, "are");
    else if (cur === "are" && (thirdP || subj === "i")) ws[i] = swap(ws[i] as string, subj === "i" ? "am" : "is");
    else if (cur === "have" && thirdP && gate) ws[i] = swap(ws[i] as string, "has");
    else if (cur === "don't" && thirdP) ws[i] = swap(ws[i] as string, "doesn't");
    else if (cur === "seen" && SUBJECTS.includes(subj)) ws[i] = swap(ws[i] as string, "saw");
    else if (plural || subj === "i") {
      // "we meets" -> "we meet"
      const b = baseOfThird(cur);
      if (SUBJECTS.includes(subj) && b !== undefined) ws[i] = swap(ws[i] as string, b);
    }
    // after the (possibly fixed) agreement: tense and 3rd-person -s
    const cur2 = core(ws[i] as string);
    if (SUBJECTS.includes(subj) && pastMarker) {
      const p = PAST.find(([b]) => b === cur2);
      if (p) {
        ws[i] = swap(ws[i] as string, p[1]);
        continue;
      }
      if (subj === "he" || subj === "she") {
        const b = baseOfThird(cur2);
        const past = b === undefined ? undefined : PAST.find(([pb]) => pb === b);
        if (past) {
          ws[i] = swap(ws[i] as string, past[1]);
          continue;
        }
      }
    }
    if (thirdP && gate && BASE.includes(cur2)) ws[i] = swap(ws[i] as string, third(cur2));
  }
}

/** "10am" / "3:30pm" -> "10 a.m." / "3:30 p.m." */
function meridiem(token: string): string | undefined {
  const lower = token.toLowerCase();
  const trimmed = lower.replace(/[.,;?!]+$/, "");
  const tail = lower.slice(trimmed.length);
  for (const [suffix, dotted] of [["am", "a.m."], ["pm", "p.m."]] as const) {
    if (trimmed.endsWith(suffix)) {
      const num = trimmed.slice(0, -suffix.length);
      if (/^[0-9][0-9:]*$/.test(num)) {
        // the sentence period is shared with the one in "p.m."
        return `${num} ${dotted}${tail.startsWith(".") ? tail.slice(1) : tail}`;
      }
    }
  }
  return undefined;
}

/** Splits a list marker ("- ", "1. ") from the line. */
function splitMarker(line: string): [string, string] {
  for (const m of ["- ", "* "]) if (line.startsWith(m)) return [m, line.slice(m.length)];
  const d = /^[0-9]+\. /.exec(line);
  return d ? [d[0], line.slice(d[0].length)] : ["", line];
}

/** Speech clutter: comma-set-off fillers ("yeah,", "like,", "you know,", "I mean,") and an immediately repeated phrase ("a like a like"). */
function declutter(body: string): string[] {
  const ws = words(body);
  const out: string[] = [];
  let i = 0;
  while (i < ws.length) {
    const c = core(ws[i] as string);
    const prev = out.length ? core(out[out.length - 1] as string) : "";
    const comma = (ws[i] as string).endsWith(",");
    const verbLike = ["i", "you", "we", "they", "would", "do", "dont", "don't", "did", "really", "might", "could", "will", "to"].includes(prev);
    if (comma && (c === "yeah" || (c === "like" && !verbLike))) {
      i++;
      continue;
    }
    const n1 = ws[i + 1];
    if (n1 !== undefined && n1.endsWith(",") && ((c === "you" && core(n1) === "know") || (c === "i" && core(n1) === "mean")) && i + 2 < ws.length) {
      i += 2;
      continue;
    }
    out.push(ws[i] as string);
    i++;
  }
  // an immediately repeated phrase of 2-6 words: keep the later copy (it carries the punctuation)
  for (let n = 6; n >= 2; n--) {
    let j = 0;
    while (j + 2 * n <= out.length) {
      const a = out.slice(j, j + n).map(core);
      const b = out.slice(j + n, j + 2 * n).map(core);
      if (a.every((x, k) => x === b[k]) && !a.every((x) => x === a[0]) && a.every((x) => x !== "")) out.splice(j, n);
      else j++;
    }
  }
  return out;
}

function polishLines(text: string): string {
  return text
    .split("\n")
    .map((line) => {
      const [marker, body] = splitMarker(line);
      let sentence: string[] = [];
      const out: string[] = [];
      for (const w of declutter(body)) {
        sentence.push(meridiem(w) ?? w);
        if (endsSentence(w) && !isMeridiemEnd(w)) {
          fixSentence(sentence);
          out.push(...sentence);
          sentence = [];
        }
      }
      fixSentence(sentence);
      out.push(...sentence);
      return marker + out.filter((w) => w !== "").join(" ");
    })
    .join("\n");
}

// ---- agreement slips a small model leaves behind (each rule is narrow on purpose)

/** Singular nouns that take "is/was", never "are/were" ("the build were broken"). */
const SINGULAR_NOUNS = new Set(["build", "server", "website", "site", "page", "file", "system", "app", "project", "meeting", "report", "test", "code", "error", "issue", "problem", "network", "database", "service", "release", "deployment", "email", "message", "document"]);
/** Verbs that need an "s" after it/he/she ("it overheat"). */
const THIRD_PERSON = new Set(["overheat", "drain", "drop", "crash", "fail", "need", "want", "seem", "break", "stop", "start", "freeze", "lag", "load", "keep", "cost", "happen", "matter", "depend", "work", "run", "look", "show", "take", "make", "feel", "sound"]);
/** Words before "it/he/she" that make it the subject of the next verb. */
const SUBJECT_LEADS = new Set(["and", "but", "because", "since", "while", "so", "when", "if", "that", "then", "or"]);
const ITS_FOLLOWERS = new Set(["kinda", "not", "been", "gonna", "going", "just", "really", "very", "too", "still", "always", "never", "fine", "okay", "ok", "urgent", "important", "late", "ready", "done", "true", "a", "an", "so", "also"]);

const keepCase = (like: string, word: string) => (like !== "" && isUpper(String.fromCodePoint(like.codePointAt(0) as number)) ? cap(word) : word);

function thirdPerson(verb: string): string {
  if (/[sxz]$/.test(verb) || /(ch|sh)$/.test(verb)) return `${verb}es`;
  if (verb.endsWith("y") && verb.length > 2 && !/[aeou]$/.test(verb) && !/[aeiou]$/.test(verb.slice(0, -1))) return `${verb.slice(0, -1)}ies`;
  return `${verb}s`;
}

const itsFollows = (next: string) => ITS_FOLLOWERS.has(edges(next)[1].toLowerCase());

function agreeLine(line: string): string {
  const ws = line.split(" ");
  if (ws.length > 1 && edges(ws[0] as string)[1].toLowerCase() === "its" && itsFollows(ws[1] as string)) {
    const [pre, original, suf] = edges(ws[0] as string);
    ws[0] = pre + keepCase(original, "it's") + suf;
  }
  for (let i = 1; i < ws.length; i++) {
    const [pre, orig, suf] = edges(ws[i] as string);
    const c = orig.toLowerCase();
    const prevEdges = edges(ws[i - 1] as string);
    const prevWord = prevEdges[1].toLowerCase();
    const prevPost = prevEdges[2];
    const before = i >= 2 ? edges(ws[i - 2] as string)[1].toLowerCase() : "";
    let replacement: string | undefined;
    if ((c === "are" || c === "were") && SINGULAR_NOUNS.has(prevWord) && ["the", "a", "this", "our", "my", "your"].includes(before)) replacement = c === "are" ? "is" : "was";
    else if (c === "its" && i + 1 < ws.length && itsFollows(ws[i + 1] as string)) replacement = "it's";
    else if (c === "there" && i + 1 < ws.length) {
      const next = edges(ws[i + 1] as string)[1].toLowerCase();
      if (["part", "own", "team", "turn", "idea", "opinion", "fault"].includes(next)) replacement = "their";
    } else if ((c === "question" || c === "issue" || c === "comment" || c === "concern") && prevWord === "any" && ["have", "has", "had", "got", "with"].includes(before)) replacement = `${c}s`;
    else if (THIRD_PERSON.has(c) && ["it", "he", "she"].includes(prevWord) && prevPost === "") {
      const leadOk = i < 2 || SUBJECT_LEADS.has(before) || endsWithAny(ws[i - 2] as string, ",.?!");
      if (leadOk) replacement = thirdPerson(c);
    }
    if (replacement !== undefined) ws[i] = pre + keepCase(orig, replacement) + suf;
  }
  // "Because ..." is never a sentence of its own after a real sentence: join it with a comma.
  let out = ws.join(" ");
  for (const sep of [". Because ", "? Because "]) {
    for (;;) {
      const pos = out.indexOf(sep);
      if (pos < 0) break;
      const before = out.slice(0, pos);
      const lastSentence = before.split(/[.?!]/).pop() ?? before;
      if (lastSentence.split(/\s+/).filter(Boolean).length < 4) break;
      out = `${before}, because ${out.slice(pos + sep.length)}`;
    }
  }
  return out;
}

/** Fixes the agreement slips above. Whole lines are processed word by word; punctuation stays where it is. */
export function agree(text: string): string {
  return text.split("\n").map(agreeLine).join("\n");
}

/** Polishes text line by line (lists and paragraphs keep their layout), then fixes a few agreement slips. */
export function polish(text: string): string {
  return agree(polishLines(text));
}

/** Capital letters at sentence starts and after list markers. */
export function capitalise(text: string): string {
  return text
    .split("\n")
    .map((line) => {
      const [marker, body] = splitMarker(line);
      let start = true;
      const ws = words(body).map((w) => {
        let t = w;
        if (start) t = upperFirstAlpha(t);
        const l = w.toLowerCase();
        start = endsSentence(w) && !/(a\.m\.|p\.m\.|e\.g\.|i\.e\.)$/.test(l);
        return t;
      });
      return marker + ws.join(" ");
    })
    .join("\n");
}

function upperFirstAlpha(t: string): string {
  const m = /\p{L}/u.exec(t);
  if (!m) return t;
  const i = m.index;
  const cp = t.codePointAt(i) as number;
  const n = cp > 0xffff ? 2 : 1;
  return t.slice(0, i) + t.slice(i, i + n).toUpperCase() + t.slice(i + n);
}

const OPENERS = ["okay", "ok", "yeah", "yes", "hello", "hi", "hey", "anyway", "however", "actually", "basically", "honestly", "alright"];
const AUX = ["can", "could", "would", "will", "do", "does", "did", "is", "are", "was", "were", "should", "am", "isn't", "aren't", "don't", "doesn't", "didn't", "can't", "won't", "wouldn't", "shouldn't", "couldn't", "wasn't", "weren't", "has", "have", "had"];
const WH = ["what", "when", "where", "who", "whom", "whose", "why", "how", "which"];
const PRONOUNS = ["i", "we", "you", "they", "he", "she", "it", "that", "this", "the", "there", "my", "your", "our"];

function isQuestion(seg: string[]): boolean {
  let lead = 0;
  while (lead < seg.length) {
    const c = core(seg[lead] as string);
    if (OPENERS.includes(c) || ["so", "and", "but", "well", "then", "please", "also", "now"].includes(c)) lead++;
    else break;
  }
  const c = seg.slice(lead, lead + 4).map(core);
  const first = c[0];
  if (first === undefined) return false;
  const aux = (i: number) => c[i] !== undefined && AUX.includes(c[i] as string);
  if (AUX.includes(first)) {
    const w1 = c[1] ?? "";
    // "do not forget", "do something", "have a great day": commands, not questions
    return w1 !== "not" && (PRONOUNS.includes(w1) || !(first === "do" || first === "have"));
  }
  if (WH.includes(first)) return aux(1) || (aux(2) && c[1] !== undefined && !PRONOUNS.includes(c[1]) && !["said", "got", "was", "is"].includes(c[1]));
  return false;
}

// before these a new sentence cannot start: the word before joins or governs the next clause
const AFTER_NO = new Set([
  "and", "but", "so", "or", "if", "that", "whether", "how", "what", "why", "when", "where", "who", "because", "then", "me", "him", "her", "us", "them", "i", "we", "they", "you", "to", "not", "just", "also", "as", "kindly", "will", "can", "could", "would",
  "thank", "say", "please", "think", "know", "hope", "believe", "said", "feel", "guess", "see", "wish", "sure", "glad", "sorry", "tell", "told", "mean", "means", "like", "than", "while", "before", "after", "until", "since", "though", "although", "unless",
  "once", "is", "are", "was", "were", "am", "be", "been", "it", "he", "she", "do", "did", "does", "make", "makes", "let", "all", "both", "which", "afraid", "first", "second", "third", "finally", "lastly", "next", "today", "tomorrow", "yesterday", "tonight", "now", "later", "soon", "again", "always", "never", "still", "even", "only", "maybe", "certain", "hoping", "thought", "perhaps", "probably", "of", "for", "in", "on",
]);
const SUBORDINATE = ["if", "when", "after", "before", "although", "while", "since", "because", "as", "unless", "once", "whenever", "though"];

/** Unpunctuated speech runs sentences together: a period goes before a request or question opener that clearly starts a new sentence. */
function runOnBreaks(ws: string[]): void {
  for (let i = 3; i < ws.length; i++) {
    if (endsWithAny(ws[i - 1] as string, ".?!,;:")) continue;
    const last = findLast(ws.slice(0, i), (w) => endsSentence(w) && !isMeridiemEnd(w));
    const start = last + 1;
    const sentenceLen = i - start;
    // "If I had known earlier I would...": the opening clause of a subordinate sentence is not a sentence
    if (sentenceLen < 3 || SUBORDINATE.includes(core(ws[start] as string))) continue;
    const c = (k: number) => (ws[k] === undefined ? "" : core(ws[k] as string));
    const prev = c(i - 1);
    if (AFTER_NO.has(prev)) continue;
    let opens: boolean;
    switch (c(i)) {
      case "please":
      case "kindly":
        opens = true;
        break;
      case "let":
        opens = c(i + 1) === "me" && c(i + 2) === "know";
        break;
      case "can":
      case "could":
      case "would":
      case "will":
        opens = c(i + 1) === "you" || c(i + 1) === "we";
        break;
      case "do":
      case "are":
        opens = c(i + 1) === "you";
        break;
      case "sorry":
        opens = c(i + 1) === "for";
        break;
      // a new clause with its own subject, once the sentence is already a full one
      case "i":
        opens = sentenceLen >= 5 && ["will", "have", "really", "am", "would", "went", "look", "hope", "wanted", "need", "think", "can", "also", "just", "apologize", "appreciate"].includes(c(i + 1));
        break;
      case "we":
        opens = sentenceLen >= 5 && ["should", "are", "will", "have", "can", "apologize", "would", "need", "look", "also", "appreciate"].includes(c(i + 1));
        break;
      case "it":
        opens = sentenceLen >= 5 && ["will", "would", "should"].includes(c(i + 1));
        break;
      default:
        opens = false;
    }
    if (opens) ws[i - 1] += isQuestion(ws.slice(start, i)) ? "?" : ".";
  }
}

const DAY_NAMES = new Set(["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "january", "february", "april", "june", "july", "august", "september", "october", "november", "december"]);

export interface PunctuateOptions {
  /** Commas and run-on breaks (off for "casual"). */
  commas: boolean;
  /** A line shorter than this many words gets no final mark (default 1: every line gets one). */
  finalMinWords?: number;
  /** false: never add a final mark. */
  finalMark?: boolean;
}

/**
 * Punctuation and capitals for text that has little or none: sentence capitals, a comma after an opener ("okay, ..."),
 * before "but", run-on sentence breaks and a final period or question mark. Existing punctuation is never removed or doubled.
 */
export function punctuate(text: string, opts: PunctuateOptions | boolean): string {
  const o: PunctuateOptions = typeof opts === "boolean" ? { commas: opts } : opts;
  const multiline = text.includes("\n");
  return text
    .split("\n")
    .map((line) => {
      const [marker, body] = splitMarker(line);
      const ws = words(body);
      if (ws.length === 0) return line;
      const n = ws.length;
      if (o.commas) {
        if (n >= 4 && OPENERS.includes(core(ws[0] as string)) && !ws.slice(1, 3).some(endsSentence) && !endsWithAny(ws[0] as string, ",.?!:;")) ws[0] += ",";
        for (let i = 3; i < n; i++) {
          const clauseStart = !endsWithAny(ws[i - 1] as string, ",.?!:;");
          if (clauseStart && core(ws[i] as string) === "but" && i + 1 < n) ws[i - 1] += ",";
        }
        runOnBreaks(ws);
      }
      // sentence capitals and "i'm"/"i'll"
      let start = true;
      for (let i = 0; i < ws.length; i++) {
        let w = ws[i] as string;
        if (w === "i" || w.startsWith("i,") || w.startsWith("i'")) w = "I" + w.slice(1);
        if (DAY_NAMES.has(core(w)) && !start) w = upperFirstAlpha(w);
        if (start) w = upperFirstAlpha(w);
        const l = w.toLowerCase();
        start = endsSentence(w) && !/(a\.m\.|p\.m\.|e\.g\.|i\.e\.|etc\.)$/.test(l);
        ws[i] = w;
      }
      // final mark, decided by the last sentence only
      const last = ws[ws.length - 1] as string;
      // list items, greetings and sign-offs ("Hi John,", "Best regards,") are not sentences
      const sentence = marker === "" && !last.endsWith(",") && (!multiline || n >= 4);
      if (o.finalMark !== false && n >= (o.finalMinWords ?? 1) && sentence && !endsWithAny(last, ".?!:;)\"…") && /[\p{L}\p{N}]/u.test(last)) {
        const segStart = findLast(ws, (w) => endsSentence(w) && !isMeridiemEnd(w)) + 1;
        const seg = ws.slice(Math.min(segStart, n - 1));
        const tag = seg.length > 2 && core(seg[seg.length - 1] as string) === "right" && (seg[seg.length - 2] as string).endsWith(",");
        ws[ws.length - 1] += isQuestion(seg) || tag ? "?" : ".";
      }
      return marker + ws.join(" ");
    })
    .join("\n");
}

const INFORMAL: Record<string, string> = { gonna: "going to", wanna: "want to", gotta: "have to", kinda: "kind of", sorta: "sort of", lemme: "let me", gimme: "give me", dunno: "do not know" };
const CONTRACTED: Record<string, string> = {
  "don't": "do not", "doesn't": "does not", "didn't": "did not", "can't": "cannot", "won't": "will not", "isn't": "is not", "aren't": "are not", "wasn't": "was not", "weren't": "were not", "haven't": "have not", "hasn't": "has not", "hadn't": "had not", "shouldn't": "should not", "couldn't": "could not", "wouldn't": "would not",
  "i'm": "I am", "i've": "I have", "i'll": "I will", "you're": "you are", "they're": "they are", "we're": "we are", "we've": "we have", "you've": "you have", "they've": "they have", "you'll": "you will", "we'll": "we will", "they'll": "they will",
};

/** Written-language forms for the formal registers: "gonna" -> "going to", and (formal only) no contractions. */
export function formalise(text: string, expandContractions: boolean): string {
  return text
    .split("\n")
    .map((line) =>
      line
        .split(" ")
        .map((tok) => {
          const c = core(tok);
          const to = (Object.hasOwn(INFORMAL, c) ? INFORMAL[c] : undefined) ?? (expandContractions && Object.hasOwn(CONTRACTED, c) ? CONTRACTED[c] : undefined);
          return to === undefined ? tok : swap(tok, to);
        })
        .join(" "),
    )
    .join("\n");
}
