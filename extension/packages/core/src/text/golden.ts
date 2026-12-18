// Test helpers for the golden sets of the desktop engine (engine/eval/*.tsv): parsing and scoring, same rules as engine/src/bake.rs.

export interface GoldenCase {
  category: string;
  input: string;
  reference: string;
}

/** `category<TAB>input<TAB>reference`; '#' lines and blank lines are skipped; a literal \n in the reference is a line break. */
export function parseGolden(tsv: string): GoldenCase[] {
  const cases: GoldenCase[] = [];
  for (const line of tsv.split("\n")) {
    if (!line.trim() || line.startsWith("#")) continue;
    const [category, input, ...rest] = line.split("\t");
    if (category === undefined || input === undefined || rest.length === 0) continue;
    cases.push({ category, input, reference: rest.join("\t").replaceAll("\\n", "\n") });
  }
  return cases;
}

const asWords = (s: string): string[] =>
  s
    .toLowerCase()
    .replace(/[^\p{L}\p{N}']/gu, " ")
    .split(/\s+/)
    .filter(Boolean);

/** [word errors, reference words]: Levenshtein over words, ignoring case and punctuation (engine `word_errors`). */
export function wordErrors(reference: string, hypothesis: string): [number, number] {
  const [r, h] = [asWords(reference), asWords(hypothesis)];
  let row = Array.from({ length: h.length + 1 }, (_, j) => j);
  for (let i = 1; i <= r.length; i++) {
    let diagonal = row[0] as number;
    row[0] = i;
    for (let j = 1; j <= h.length; j++) {
      const above = row[j] as number;
      row[j] = Math.min(diagonal + (r[i - 1] === h[j - 1] ? 0 : 1), above + 1, (row[j - 1] as number) + 1);
      diagonal = above;
    }
  }
  return [row[h.length] as number, r.length];
}

export interface Tally {
  n: number;
  exact: number;
  errors: number;
  words: number;
}

export interface Report {
  byCategory: Map<string, Tally>;
  total: Tally;
}

/** Scores `run` over the cases: per category and in total. */
export function score(cases: GoldenCase[], run: (c: GoldenCase) => string, onMiss?: (c: GoldenCase, got: string) => void): Report {
  const byCategory = new Map<string, Tally>();
  const total: Tally = { n: 0, exact: 0, errors: 0, words: 0 };
  for (const c of cases) {
    const got = run(c);
    const [e, n] = wordErrors(c.reference, got);
    const exact = got.trim() === c.reference.trim();
    if (!exact) onMiss?.(c, got);
    const t = byCategory.get(c.category) ?? { n: 0, exact: 0, errors: 0, words: 0 };
    byCategory.set(c.category, t);
    for (const x of [t, total]) {
      x.n++;
      x.errors += e;
      x.words += n;
      x.exact += exact ? 1 : 0;
    }
  }
  return { byCategory, total };
}

export const wer = (t: Tally): number => (100 * t.errors) / Math.max(t.words, 1);
export const exactPct = (t: Tally): number => (100 * t.exact) / Math.max(t.n, 1);

export function formatReport(name: string, r: Report): string {
  const rows = [...r.byCategory].sort(([a], [b]) => (a < b ? -1 : 1)).map(([cat, t]) => `${cat.padEnd(14)} n ${String(t.n).padStart(3)}  exact ${exactPct(t).toFixed(1).padStart(5)}%  WER ${wer(t).toFixed(1).padStart(5)}%  (${t.errors}/${t.words})`);
  rows.push(`${"TOTAL".padEnd(14)} n ${String(r.total.n).padStart(3)}  exact ${exactPct(r.total).toFixed(1).padStart(5)}%  WER ${wer(r.total).toFixed(1).padStart(5)}%  (${r.total.errors}/${r.total.words})`);
  return `\n== ${name}\n${rows.join("\n")}`;
}
