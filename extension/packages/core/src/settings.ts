import { z } from "zod";

export const SiteRule = z.object({ host: z.string().min(1), rule: z.enum(["allow", "never"]) });
export const DictionaryItem = z.object({ when: z.string(), write: z.string() });

export const Settings = z.object({
  mode: z.enum(["toggle", "hold", "hold-or-tap"]).default("hold-or-tap"), // the desktop Trigger modes (hold-to-talk, tap-to-toggle, or both)
  holdKey: z.string().max(40).default(""), // optional in-page key (e.g. "F9" or "Alt+Shift+V") handled by the content script with real key-down/up
  insertAs: z.enum(["type", "paste"]).default("type"),
  autostopSecs: z.union([z.literal(0), z.literal(3), z.literal(10)]).default(10), // 0 = off
  theme: z.enum(["system", "light", "dark"]).default("system"),
  pillPos: z.enum(["dock", "above-left", "above-right", "below-left", "below-right"]).default("dock"),
  pillOffset: z.object({ x: z.number(), y: z.number() }).default({ x: 0, y: 0 }), // where the user dragged or nudged the capsule
  intoFocusedField: z.boolean().default(true),
  contextMenu: z.boolean().default(true),
  fieldMic: z.boolean().default(true),
  micId: z.string().default(""), // "" = the system default microphone
  sites: z.array(SiteRule).default([]),
  dictionary: z.array(DictionaryItem).default([]),
  commands: z.record(z.string(), z.boolean()).default({}),
  /* writing style (Options -> Writing style); the text pipeline reads these */
  tone: z.enum(["casual", "semi-casual", "semi-formal", "formal"]).default("semi-formal"),
  spokenCommands: z.boolean().default(true), // "make it formal", "as a list", "new line"...
  alwaysLists: z.boolean().default(false),
  alwaysEmail: z.boolean().default(false),
  instructions: z.string().max(500).default(""), // custom instructions, 500 characters
  /* pill look (desktop Pill themes) and the local history of dictations (off by default) */
  pillTheme: z.enum(["ember", "midnight", "aurora", "sakura", "mono", "paper", "auto", "custom"]).default("ember"),
  pillHue: z.number().min(0).max(359).default(20),
  historyDays: z.number().int().min(0).max(365).default(0), // 0 = do not keep dictations
});
export type Settings = z.infer<typeof Settings>;

export const defaultSettings = (): Settings => Settings.parse({});

/** Parse whatever storage returned; broken or missing values fall back to defaults field by field. */
export function loadSettings(stored: unknown): Settings {
  const r = Settings.safeParse(stored ?? {});
  if (r.success) return r.data;
  const obj = (stored ?? {}) as Record<string, unknown>;
  const clean: Record<string, unknown> = {};
  for (const [k, shape] of Object.entries(Settings.shape)) {
    if (shape.safeParse(obj[k]).success) clean[k] = obj[k];
  }
  return Settings.parse(clean);
}

export function siteRule(s: Settings, host: string): "allow" | "never" | undefined {
  return s.sites.find((x) => x.host === host)?.rule;
}
