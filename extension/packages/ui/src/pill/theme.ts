/* Pill themes: the same palettes, ids and the Custom derivation as the desktop `pill/theme.rs` (and the GNOME extension).
   Pure (no DOM), so the content-script pill, the Options tiles and the tests all read one table. */

export type PillThemeId = "ember" | "midnight" | "aurora" | "sakura" | "mono" | "paper" | "auto" | "custom";
export const PILL_THEMES: readonly { id: PillThemeId; name: string }[] = [
  { id: "ember", name: "Ember" }, { id: "midnight", name: "Midnight" }, { id: "aurora", name: "Aurora" }, { id: "sakura", name: "Sakura" },
  { id: "mono", name: "Mono" }, { id: "paper", name: "Paper" }, { id: "auto", name: "Auto" }, { id: "custom", name: "Custom" },
];

type Tri = readonly [string, string, string];
export interface PillPalette {
  light: boolean; ink: string; rim: string; cream: Tri; core: Tri; glow: string; hush: string;
  amber: string; lime: string; coral: string; text: string; amberText: string; limeText: string; coralText: string;
}
export type RGB = [number, number, number]; // 0..1

const dk = (ink: string, cream: Tri, core: Tri, glow: string, hush: string, text: string, coral: string, coralText: string): PillPalette =>
  ({ light: false, ink, rim: "#f0e8d6", cream, core, glow, hush, amber: "#ffc24b", lime: "#b8f06a", coral, text, amberText: "#ffc24b", limeText: "#b8f06a", coralText });

export const PALETTES: Record<Exclude<PillThemeId, "auto" | "custom">, PillPalette> = {
  ember: dk("#16130f", ["#ffffff", "#f1eadb", "#cdbfa7"], ["#ffc9aa", "#ff7a45", "#b8380b"], "#f2541b", "#9fb0c2", "#efe7d7", "#ff6b5b", "#ffb3a8"),
  midnight: dk("#0d1220", ["#f4f8ff", "#dce6f7", "#a9b9d6"], ["#c4e0ff", "#4c9aff", "#1b4db8"], "#2f7bff", "#8a9bb5", "#e6eefb", "#ff7b6e", "#ffbab2"),
  aurora: dk("#0b1714", ["#f2fffa", "#d6f1e6", "#9cc6b5"], ["#b8ffe0", "#2dd4a7", "#0b7a5e"], "#14b88a", "#8fb0a8", "#e3f6ee", "#ff7a6b", "#ffb8ae"),
  sakura: dk("#1c1014", ["#fff6f8", "#f6dde4", "#d2aeb9"], ["#ffc2d6", "#ff6fa1", "#b8285e"], "#f2457f", "#b7a3ad", "#f7e6eb", "#ff6a45", "#ffbfa6"),
  mono: dk("#121212", ["#e6e6e6", "#cfcfcf", "#9a9a9a"], ["#ffffff", "#f4f4f4", "#bbbbbb"], "#d8d8d8", "#8c8c8c", "#ededed", "#ff6b5b", "#ffb3a8"),
  paper: {
    light: true, ink: "#f6f1e7", rim: "#2b241b", cream: ["#5a5244", "#3f382e", "#26211a"], core: ["#ff9a6b", "#e8501c", "#a8300a"], glow: "#d9470f", hush: "#6e7b89",
    amber: "#a86400", lime: "#4f8a14", coral: "#d9453a", text: "#1f1a14", amberText: "#7a5200", limeText: "#2f6b0b", coralText: "#a8281c",
  },
};

export const hexRgb = (s: string): RGB => { const v = parseInt(s.slice(1), 16); return [(v >> 16 & 255) / 255, (v >> 8 & 255) / 255, (v & 255) / 255]; };
export const rgbHex = (c: readonly number[]): string => "#" + c.map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, "0")).join("");

export function hsl(h: number, s: number, l: number): RGB {
  const hh = (((h % 360) + 360) % 360) / 60, c = (1 - Math.abs(2 * l - 1)) * s, x = c * (1 - Math.abs(hh % 2 - 1)), m = l - c / 2;
  const t: RGB[] = [[c, x, 0], [x, c, 0], [0, c, x], [0, x, c], [x, 0, c], [c, 0, x]];
  const [r, g, b] = t[Math.floor(hh) % 6]!;
  return [r + m, g + m, b + m];
}
const lum = (c: readonly number[]) => { const f = (v: number) => (v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)); return 0.2126 * f(c[0]!) + 0.7152 * f(c[1]!) + 0.0722 * f(c[2]!); };
/** WCAG contrast ratio between two colours (0..1 channels). */
export const contrast = (a: readonly number[], b: readonly number[]): number => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };

/** The Custom theme: an ink capsule tinted by `hue`, with an accent lifted until it reads at 4.5:1 on that ink. */
export function customPalette(hue: number): PillPalette {
  const h = ((hue % 360) + 360) % 360;
  const ink = hsl(h, 0.3, 0.075);
  let l = 0.58;
  while (contrast(hsl(h, 0.85, l), ink) < 4.5 && l < 0.9) l += 0.02;
  const base = hsl(h, 0.85, l);
  const p: PillPalette = { ...PALETTES.ember };
  p.ink = rgbHex(ink); p.rim = rgbHex(hsl(h, 0.35, 0.88));
  p.core = [rgbHex(hsl(h, 0.765, Math.max(l, 0.7) + 0.12)), rgbHex(base), rgbHex(hsl(h, 0.85, Math.max(l - 0.2, 0.3)))];
  p.glow = rgbHex(hsl(h, 0.85, Math.max(l - 0.08, 0.5)));
  p.cream = [rgbHex(hsl(h, 0.2, 0.98)), rgbHex(hsl(h, 0.28, 0.89)), rgbHex(hsl(h, 0.22, 0.7))];
  p.hush = rgbHex(hsl(h, 0.15, 0.65)); p.text = rgbHex(hsl(h, 0.25, 0.9));
  const d = Math.abs(5.85 - h);
  if (Math.min(d, 360 - d) < 25) p.coral = "#ff8f7a"; // a red accent must not be confused with the problem colour
  return p;
}

export function resolvePalette(id: PillThemeId, hue: number, systemDark: boolean): PillPalette {
  if (id === "custom") return customPalette(hue);
  if (id === "auto") return systemDark ? PALETTES.ember : PALETTES.paper;
  return PALETTES[id] ?? PALETTES.ember;
}
