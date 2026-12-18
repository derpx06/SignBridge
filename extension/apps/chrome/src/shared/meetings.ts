/* Saved meeting notes: text only, in chrome.storage.local (never synced, never sent anywhere), newest first. */
import type { Meeting } from "@voicio/core";

const KEY = "meetings", CAP = 100;
export interface MeetingLive { on: boolean; secs?: number; last?: string; tab?: boolean; saving?: boolean; error?: string; savedId?: string }

export const getMeetings = async (): Promise<Meeting[]> => ((await chrome.storage.local.get(KEY))[KEY] as Meeting[] | undefined) ?? [];
export async function saveMeeting(m: Meeting) { await chrome.storage.local.set({ [KEY]: [m, ...(await getMeetings())].slice(0, CAP) }); }
export async function deleteMeeting(id: string) { await chrome.storage.local.set({ [KEY]: (await getMeetings()).filter((m) => m.id !== id) }); }
export const getMeetingLive = async (): Promise<MeetingLive> => ((await chrome.storage.session.get("meetingLive")).meetingLive as MeetingLive | undefined) ?? { on: false };
export const meetingTitle = (t = new Date()) => `Meeting notes, ${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, "0")}-${String(t.getDate()).padStart(2, "0")} ${String(t.getHours()).padStart(2, "0")}:${String(t.getMinutes()).padStart(2, "0")}`;
