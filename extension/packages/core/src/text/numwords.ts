// Inverse text normalisation for the rules path: "twenty three thousand dollars" -> "$23,000", times, dates,
// versions, percentages, phone-style digit runs, e-mail addresses and web links. Anything not recognised is left as spoken.

import { cap, edges } from "./util";

type Kind = "unit" | "teen" | "tens" | "hundred" | "scale";

const UNITS = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
const TEENS = ["ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
const TENS = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const SCALES: Record<string, number> = { thousand: 1e3, million: 1e6, billion: 1e9 };

function token(w: string): [Kind, number] | undefined {
  let i = UNITS.indexOf(w);
  if (i >= 0) return ["unit", i + 1];
  i = TEENS.indexOf(w);
  if (i >= 0) return ["teen", i + 10];
  i = TENS.indexOf(w);
  if (i >= 0) return ["tens", (i + 2) * 10];
  if (w === "hundred") return ["hundred", 100];
  if (Object.hasOwn(SCALES, w)) return ["scale", SCALES[w] as number];
  return undefined;
}

function digit(w: string): string | undefined {
  if (w === "zero" || w === "oh") return "0";
  const t = token(w);
  return t && t[0] === "unit" ? String(t[1]) : undefined;
}

const ORDINALS: Record<string, number> = {
  first: 1, second: 2, third: 3, fourth: 4, fifth: 5, sixth: 6, seventh: 7, eighth: 8, ninth: 9, tenth: 10, eleventh: 11, twelfth: 12,
  thirteenth: 13, fourteenth: 14, fifteenth: 15, sixteenth: 16, seventeenth: 17, eighteenth: 18, nineteenth: 19, twentieth: 20, thirtieth: 30,
};
const ordinalUnit = (w: string): number | undefined => (Object.hasOwn(ORDINALS, w) ? ORDINALS[w] : undefined);

const MONTHS = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
const isMonth = (w: string | undefined) => w !== undefined && MONTHS.includes(w);

/** One token split into leading punctuation, lower-case word, trailing punctuation. */
interface Tok {
  pre: string;
  word: string;
  post: string;
}

function tok(raw: string): Tok {
  const [pre, word, post] = edges(raw);
  return { pre, word: word.toLowerCase(), post };
}

/** Splits "twenty-five" into two words when both are number words. */
function splitHyphens(w: string): string[] {
  const low = w.toLowerCase();
  const [pre, core, post] = edges(low);
  const parts = core.split("-");
  if (parts.length === 2 && token(parts[0] as string) && (token(parts[1] as string) || ordinalUnit(parts[1] as string) !== undefined)) {
    return [pre + parts[0], parts[1] + post];
  }
  return [w];
}

/** A cardinal at `i` ("twenty three thousand four hundred and fifty"): [value, next index]. It starts with a unit, teen or tens word and never spans a word that carries punctuation. */
function cardinal(w: Tok[], i: number): [number, number] | undefined {
  const first = w[i] && token(w[i]!.word);
  if (!first || first[0] === "hundred" || first[0] === "scale") return undefined;
  let kind: Kind = first[0];
  let value = first[1];
  let total = 0;
  let cur = 0;
  let last: Kind = kind;
  let lastScale = Infinity;
  let j = i;
  for (;;) {
    const ok =
      j === i ||
      ((last === "hundred" || last === "scale") && (kind === "unit" || kind === "teen" || kind === "tens")) ||
      (last === "tens" && kind === "unit") ||
      ((last === "unit" || last === "teen" || last === "tens") && kind === "hundred" && cur < 100) ||
      ((last === "unit" || last === "teen" || last === "tens" || last === "hundred") && kind === "scale" && value < lastScale);
    if (!ok) break;
    if (kind === "unit" || kind === "teen" || kind === "tens") cur += value;
    else if (kind === "hundred") cur = Math.max(cur, 1) * 100;
    else {
      total += Math.max(cur, 1) * value;
      cur = 0;
      lastScale = value;
    }
    last = kind;
    j++;
    if ((w[j - 1] as Tok).post !== "") break;
    let k = j;
    const a = w[k];
    if (a && a.word === "and" && (last === "hundred" || last === "scale") && a.post === "" && a.pre === "") k++;
    const nt = w[k];
    const next = nt && nt.pre === "" ? token(nt.word) : undefined;
    if (!next) break;
    if (k > j && !(next[0] === "unit" || next[0] === "teen" || next[0] === "tens")) break;
    j = k;
    [kind, value] = next;
  }
  return [total + cur, j];
}

/** "first" .. "thirty first": [value, next index]. */
function ordinal(w: Tok[], i: number): [number, number] | undefined {
  const t = w[i];
  if (!t) return undefined;
  const n = ordinalUnit(t.word);
  if (n !== undefined) return [n, i + 1];
  const tens = t.word === "twenty" ? 20 : t.word === "thirty" ? 30 : 0;
  if (!tens || !w[i + 1]) return undefined;
  const unit = ordinalUnit((w[i + 1] as Tok).word);
  if (unit === undefined || unit < 1 || unit > 9) return undefined;
  return t.post === "" ? [tens + unit, i + 2] : undefined;
}

function suffix(n: number): string {
  const [a, b] = [n % 10, n % 100];
  if (b >= 11 && b <= 13) return "th";
  return a === 1 ? "st" : a === 2 ? "nd" : a === 3 ? "rd" : "th";
}

const grouped = (n: number): string => String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ",");

/** A run of digit words after "point": "four" -> "4", "four one" -> "41". */
function digitsAfter(w: Tok[], i: number): [string, number] | undefined {
  let d = "";
  for (;;) {
    const t = w[i];
    const c = t && t.pre === "" ? digit(t.word) : undefined;
    if (c === undefined) break;
    d += c;
    i++;
    if ((w[i - 1] as Tok).post !== "") break;
  }
  return d ? [d, i] : undefined;
}

const TLDS = ["com", "org", "net", "io", "dev", "in", "co", "edu", "gov", "app", "ai", "uk", "us", "info", "me", "tv"];
const NOT_LOCAL = new Set(["me", "you", "it", "us", "them", "him", "her", "home", "work", "noon", "night", "least", "once", "all", "this", "that", "here", "there", "school", "the", "a", "an", "my", "your", "our", "their", "his", "its", "and", "or", "but", "to", "for", "of", "in", "on", "by", "is", "was", "be", "are", "were", "am", "been", "will", "can", "have", "has", "do", "at", "as"]);

const isLabel = (w: string) => /^[A-Za-z0-9-]+$/.test(w);

/** "john dot smith at example dot com" / "example dot com slash help": [text, next index]. */
function address(w: Tok[], i: number): [string, number] | undefined {
  const plain = (j: number) => {
    const t = w[j];
    return t !== undefined && t.pre === "" && isLabel(t.word);
  };
  if (!plain(i)) return undefined;
  const dotted = (start: number): [string[], number] => {
    let j = start;
    const parts = [(w[j] as Tok).word];
    while ((w[j] as Tok).post === "" && w[j + 1] && w[j + 1]!.word === "dot" && w[j + 1]!.pre === "" && w[j + 1]!.post === "" && plain(j + 2)) {
      parts.push((w[j + 2] as Tok).word);
      j += 2;
    }
    return [parts, j + 1];
  };
  const [local, j] = dotted(i);
  const atTok = w[j];
  const at = atTok !== undefined && atTok.word === "at" && atTok.pre === "" && atTok.post === "" && (w[j - 1] as Tok).post === "";
  if (at && !(local.length === 1 && NOT_LOCAL.has(local[0] as string)) && plain(j + 1)) {
    const [dom, k] = dotted(j + 1);
    if (dom.length >= 2 && TLDS.includes(dom[dom.length - 1] as string) && !(w[k] && w[k]!.word === "slash")) {
      return [`${local.join(".")}@${dom.join(".")}`, k];
    }
  }
  // a bare web address needs a known ending ("amazon dot com"), then optional "slash word" parts
  const direct = local.length >= 2 && TLDS.includes(local[local.length - 1] as string);
  const single = local.length === 1 && w[i + 1] !== undefined && w[i + 1]!.word === "dot" && plain(i + 2) && TLDS.includes((w[i + 2] as Tok).word);
  if (direct || single) {
    let [parts, k]: [string[], number] = direct ? [local, j] : [[(w[i] as Tok).word, (w[i + 2] as Tok).word], i + 3];
    let text = parts.join(".");
    while ((w[k - 1] as Tok).post === "" && w[k] && w[k]!.word === "slash" && w[k]!.pre === "" && plain(k + 1)) {
      text += "/" + (w[k + 1] as Tok).word;
      k += 2;
    }
    return [text, k];
  }
  return undefined;
}

/** The clock reading at `i`: "ten thirty a m", "three p m", "nine thirty" (after "at"): [text, next index]. */
function clock(w: Tok[], i: number): [string, number] | undefined {
  const t0 = w[i] as Tok;
  const h = token(t0.word);
  if (!h || (h[0] !== "unit" && h[0] !== "teen") || h[1] < 1 || h[1] > 12) return undefined;
  const hour = h[1];
  if (t0.post !== "" && !t0.post.startsWith(".") && t0.post !== ",") return undefined;
  const after = (j: number, a: string) => w[j] !== undefined && w[j]!.word === a;
  // minutes: "thirty", "forty five", "oh five"
  let j = i + 1;
  let minutes: string | undefined;
  if (t0.post === "") {
    const d = w[j + 1] && digit(w[j + 1]!.word);
    if (after(j, "oh") && d !== undefined && d !== "") {
      minutes = "0" + d;
      j += 2;
    } else {
      const c = cardinal(w, j);
      if (c && c[0] >= 10 && c[0] <= 59) {
        minutes = String(c[0]);
        j = c[1];
      }
    }
  }
  const meridiem = (at: number): [string, number] | undefined => {
    const t = w[at];
    if (!t) return undefined;
    const flat = t.word.replace(/\./g, "");
    if (flat === "am") return ["a.m.", 1];
    if (flat === "pm") return ["p.m.", 1];
    if ((flat === "a" || flat === "p") && w[at + 1] && w[at + 1]!.word.replace(/\./g, "") === "m" && t.post === "") return [flat === "a" ? "a.m." : "p.m.", 2];
    return undefined;
  };
  const mer = meridiem(j);
  if (mer) {
    const end = j + mer[1];
    const tail = (w[end - 1] as Tok).post.replace(/^\.+/, "");
    return [minutes !== undefined ? `${hour}:${minutes} ${mer[0]}${tail}` : `${hour} ${mer[0]}${tail}`, end];
  }
  if (after(j, "o") && after(j + 1, "clock") && minutes === undefined) {
    return [`${t0.pre}${t0.word} o'clock${(w[j + 1] as Tok).post}`, j + 2];
  }
  // "at nine thirty": minutes with a clock-ish word before
  const p = w[i - 1];
  const prevOk = i > 0 && p !== undefined && ["at", "by", "from", "to", "until", "till", "around", "before", "after", "since"].includes(p.word) && p.post === "";
  return minutes !== undefined && prevOk ? [`${hour}:${minutes}${(w[j - 1] as Tok).post}`, j] : undefined;
}

const YEAR_LEADS = ["in", "of", "since", "by", "until", "from", "before", "after", "year"];

/**
 * Spoken numbers, dates, times, money, percentages, addresses and web links as written text. Numbers up to ten stay as
 * words unless they are a time, money, percent or digit run; ordinals become digits next to a month.
 */
export function itn(text: string): string {
  const raw = text.split(/\s+/).filter(Boolean).flatMap(splitHyphens);
  const w = raw.map(tok);
  const out: string[] = [];
  const prevWord = (i: number) => (out.length > 0 && i > 0 ? (w[i - 1] as Tok).word : "");
  let i = 0;
  while (i < w.length) {
    const t = w[i] as Tok;
    if (t.word === "") {
      out.push(raw[i] as string);
      i++;
      continue;
    }
    // addresses and links
    const addr = address(w, i);
    if (addr) {
      out.push(`${t.pre}${addr[0]}${(w[addr[1] - 1] as Tok).post}`);
      i = addr[1];
      continue;
    }
    // clock times
    const clk = clock(w, i);
    if (clk) {
      out.push(`${t.pre}${t.pre && clk[0].startsWith(t.pre) ? clk[0].slice(t.pre.length) : clk[0]}`);
      i = clk[1];
      continue;
    }
    // dates: "march third", "the twenty first of december", "december twelve"
    const monthBefore = i > 0 && isMonth((w[i - 1] as Tok).word) && (w[i - 1] as Tok).post === "";
    const ord = ordinal(w, i);
    if (ord) {
      const [n, j] = ord;
      const ofMonth = w[j]?.word === "of" && isMonth(w[j + 1]?.word);
      // "the fifteenth to the nineteenth of december": the first date of a range
      let range = false;
      if (w[j] && ["to", "through", "till", "until"].includes(w[j]!.word)) {
        const k = j + 1 + (w[j + 1]?.word === "the" ? 1 : 0);
        const o2 = ordinal(w, k);
        range = !!o2 && w[o2[1]]?.word === "of" && isMonth(w[o2[1] + 1]?.word);
      }
      const monthAfter = isMonth(w[j]?.word);
      if (monthBefore || ofMonth || range || monthAfter || n >= 20) {
        const l = out[out.length - 1];
        if (monthBefore && l !== undefined && isMonth(l.toLowerCase().replace(/^[^\p{L}]+|[^\p{L}]+$/gu, ""))) {
          out.pop();
          out.push(cap(l));
        }
        const num = monthBefore ? String(n) : `${n}${suffix(n)}`;
        if (monthAfter) {
          // "twelfth december" -> "12th December"
          out.push(`${t.pre}${num}`);
          out.push(`${cap((w[j] as Tok).word)}${(w[j] as Tok).post}`);
          i = j + 1;
          continue;
        }
        out.push(`${t.pre}${num}${(w[j - 1] as Tok).post}`);
        if (ofMonth) {
          out.push((w[j] as Tok).word);
          out.push(`${cap((w[j + 1] as Tok).word)}${(w[j + 1] as Tok).post}`);
          i = j + 2;
        } else i = j;
        continue;
      }
    }
    if (isMonth(t.word) && t.post === "" && t.word !== "may") {
      const c = cardinal(w, i + 1);
      if (c && c[0] >= 1 && c[0] <= 31 && c[1] === i + 2 && !["percent", "dollars", "people", "items", "minutes", "hours", "days"].includes(w[c[1]]?.word ?? "\0")) {
        out.push(`${t.pre}${cap(t.word)} ${c[0]}${(w[i + 1] as Tok).post}`);
        i += 2;
        continue;
      }
    }
    // years: "twenty twenty six", "nineteen ninety nine"
    if ((t.word === "nineteen" || t.word === "twenty") && t.post === "" && (isMonth(prevWord(i)) || YEAR_LEADS.includes(prevWord(i)))) {
      let second: [number, number] | undefined;
      if (w[i + 1]?.word === "oh") {
        const d = w[i + 2] && digit(w[i + 2]!.word);
        second = d ? [Number(d), i + 3] : undefined;
      } else second = cardinal(w, i + 1);
      if (second && second[0] < 100 && (second[0] >= 10 || w[i + 1]?.word === "oh")) {
        const year = (t.word === "nineteen" ? 1900 : 2000) + second[0];
        out.push(`${t.pre}${year}${(w[second[1] - 1] as Tok).post}`);
        i = second[1];
        continue;
      }
    }
    // numbers
    const card = cardinal(w, i);
    if (card) {
      const value = card[0];
      let j = card[1];
      let text = "";
      let decimal = false;
      // "twelve point five", "two point four point one"
      if (w[j]?.word === "point" && (w[j - 1] as Tok).post === "" && w[j]!.post === "") {
        const da = digitsAfter(w, j + 1);
        if (da) {
          text = `${value}.${da[0]}`;
          j = da[1];
          decimal = true;
          while (w[j]?.word === "point" && (w[j - 1] as Tok).post === "") {
            const more = digitsAfter(w, j + 1);
            if (!more) break;
            text += "." + more[0];
            j = more[1];
          }
        }
      }
      // "two point five million": a decimal with a scale word stays "2.5 million"
      let scale: string | undefined;
      if (decimal && w[j] && (w[j - 1] as Tok).post === "" && Object.hasOwn(SCALES, w[j]!.word)) {
        scale = w[j]!.word;
        j++;
      }
      const next = w[j]?.word ?? "";
      const glued = (w[j - 1] as Tok).post === "";
      let body = decimal ? text : value >= 1900 && value <= 2100 && ["in", "of", "since", "by", "year", "until"].includes(prevWord(i)) ? String(value) : grouped(value);
      if (scale) body = `${body} ${scale}`;
      let usedTo = j;
      let result: string | undefined;
      if (glued && (next === "percent" || (next === "per" && w[j + 1]?.word === "cent"))) {
        result = `${body}%`;
        usedTo = next === "percent" ? j + 1 : j + 2;
      } else if (glued && ["dollars", "dollar", "bucks", "usd"].includes(next)) {
        usedTo = j + 1;
        let money = `$${body}`;
        // "ninety nine dollars and fifty cents"
        if (!decimal && w[j]!.post === "" && w[j + 1]?.word === "and") {
          const c = cardinal(w, j + 2);
          if (c && c[0] < 100 && (w[c[1]]?.word === "cents" || w[c[1]]?.word === "cent")) {
            money = `$${body}.${String(c[0]).padStart(2, "0")}`;
            usedTo = c[1] + 1;
          }
        }
        result = money;
      } else if (glued && (next === "euros" || next === "euro")) {
        result = `€${body}`;
        usedTo = j + 1;
      }
      if (result !== undefined) {
        out.push(`${t.pre}${result}${(w[usedTo - 1] as Tok).post}`);
        i = usedTo;
        continue;
      }
      if (decimal || value >= 20) {
        out.push(`${t.pre}${body}${(w[j - 1] as Tok).post}`);
        i = j;
        continue;
      }
    }
    // phone numbers, codes: three or more digit words in a row
    if (digit(t.word) !== undefined) {
      let d = "";
      let j = i;
      for (;;) {
        const c = w[j] && digit(w[j]!.word);
        if (c === undefined || c === "" || !w[j]) break;
        d += c;
        j++;
        if ((w[j - 1] as Tok).post !== "") break;
      }
      const run = w.slice(i, j);
      if (d.length >= 3 && run.some((x) => x.word !== "oh" && x.word !== "zero") && run.every((x) => x.pre === "")) {
        out.push(`${t.pre}${d}${(w[j - 1] as Tok).post}`);
        i = j;
        continue;
      }
    }
    out.push(raw[i] as string);
    i++;
  }
  return out.join(" ");
}
