/* Local history of dictations. Off by default (settings.historyDays = 0): nothing is kept unless the user chooses a retention.
   Stored in chrome.storage.local only (never synced, never sent anywhere), newest first, capped, pruned by age. */
import type { Settings } from "@voicio/core";

export interface HistoryEntry { id: string; t: number; text: string; host: string; words: number }
const KEY = "history", CAP = 200, DAY = 86_400_000;

export const getHistory = async (): Promise<HistoryEntry[]> => ((await chrome.storage.local.get(KEY))[KEY] as HistoryEntry[] | undefined) ?? [];
const put = (list: HistoryEntry[]) => chrome.storage.local.set({ [KEY]: list });

/** Drop entries older than `days` (0 = everything). */
export const prune = (list: HistoryEntry[], days: number, now = Date.now()) => (days <= 0 ? [] : list.filter((e) => now - e.t <= days * DAY)).slice(0, CAP);

export async function rememberDictation(s: Pick<Settings, "historyDays">, text: string, host: string) {
  const body = text.trim();
  if (!body || s.historyDays <= 0) return;
  const e: HistoryEntry = { id: crypto.randomUUID(), t: Date.now(), text: body, host, words: body.split(/\s+/).filter(Boolean).length };
  await put(prune([e, ...(await getHistory())], s.historyDays)).catch(() => {});
}
export async function deleteEntry(id: string) { await put((await getHistory()).filter((e) => e.id !== id)); }
export const clearHistory = () => chrome.storage.local.remove(KEY);
export async function applyRetention(days: number) { if (days <= 0) await clearHistory(); else await put(prune(await getHistory(), days)); }
