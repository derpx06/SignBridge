// Small string helpers shared by the text rules. Unicode-aware, no Node APIs.

const ALNUM = /[\p{L}\p{N}]/u;
export const isAlnum = (c: string): boolean => ALNUM.test(c);

/** Words as the rules compare them: letters, digits and apostrophes only, lower case. */
export const normalize = (w: string): string => w.replace(/[^\p{L}\p{N}']/gu, "").toLowerCase();

/** Lower-cased word with everything but letters, digits and apostrophes trimmed off both ends. */
export const keyOf = (w: string): string => w.replace(/^[^\p{L}\p{N}']+|[^\p{L}\p{N}']+$/gu, "").toLowerCase();

/** Same without keeping apostrophes. */
export const keyPlain = (w: string): string => w.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, "").toLowerCase();

export const words = (s: string): string[] => s.split(/\s+/).filter(Boolean);

/** First character upper-cased. */
export function cap(w: string): string {
  const first = w.codePointAt(0);
  if (first === undefined) return "";
  const n = first > 0xffff ? 2 : 1;
  return w.slice(0, n).toUpperCase() + w.slice(n);
}

export const isLower = (c: string): boolean => c !== "" && c === c.toLowerCase() && c !== c.toUpperCase();
export const isUpper = (c: string): boolean => c !== "" && c === c.toUpperCase() && c !== c.toLowerCase();

/** Capitalises the first letter of the first word when it is lower case. */
export function capFirst(text: string): string {
  const first = text.codePointAt(0);
  if (first === undefined) return text;
  const c = String.fromCodePoint(first);
  return isLower(c) ? cap(text) : text;
}

export const endsWithAny = (s: string, chars: string): boolean => s !== "" && chars.includes(s[s.length - 1] as string);

/** Splits `token` into [leading non-alphanumerics, core, trailing non-alphanumerics]; `apos` keeps apostrophes in the core. */
export function edges(token: string, apos = false): [string, string, string] {
  const re = apos ? /^([^\p{L}\p{N}']*)([\s\S]*?)([^\p{L}\p{N}']*)$/u : /^([^\p{L}\p{N}]*)([\s\S]*?)([^\p{L}\p{N}]*)$/u;
  const m = re.exec(token);
  return m ? [m[1] as string, m[2] as string, m[3] as string] : ["", token, ""];
}

/** Rust-style `lines()`: no empty last line, CRLF tolerated. */
export function lines(text: string): string[] {
  const l = text.split("\n").map((x) => (x.endsWith("\r") ? x.slice(0, -1) : x));
  if (l.length && l[l.length - 1] === "") l.pop();
  return l;
}

/** Index of the last element satisfying `pred`, or -1. */
export function findLast<T>(a: readonly T[], pred: (x: T) => boolean, before = a.length): number {
  for (let i = Math.min(before, a.length) - 1; i >= 0; i--) if (pred(a[i] as T)) return i;
  return -1;
}
