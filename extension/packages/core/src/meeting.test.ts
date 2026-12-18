import { describe, expect, it } from "vitest";
import { Segmenter, meetingMarkdown, micDominates } from "./meeting";

describe("meeting notes", () => {
  it("cuts a track into utterances at pauses and ignores clicks", () => {
    const s = new Segmenter();
    const db = [...Array(20).fill(-70), -20, ...Array(10).fill(-70), ...Array(15).fill(-20), ...Array(8).fill(-70), ...Array(5).fill(-20)];
    const cuts = db.map((d) => s.push(d)).filter(Boolean);
    expect(cuts).toEqual([[28, 53]]); // the lone click at 20 is no utterance; speech 31..45 plus 3 chunks of lead-in, cut after 7 quiet
    expect(s.flush()).toEqual([51, 59]); // the last burst (54..58), still open when the meeting ends
  });
  it("drops the mic when the tab was louder (echo) and keeps it when the person spoke", () => {
    expect(micDominates([-30, -30], [-50, -50], 0, 2)).toBe(true);
    expect(micDominates([-45, -45], [-25, -25], 0, 2)).toBe(false);
  });
  it("writes the same Markdown as the desktop", () => {
    const md = meetingMarkdown({ title: "Meeting notes, 2026-12-18 14:05", secs: 65, lines: [
      { who: "Others", startMs: 5000, endMs: 7000, text: "Yes." },
      { who: "You", startMs: 3000, endMs: 4000, text: "Shall we start?" },
      { who: "Others", startMs: 8000, endMs: 9000, text: "Go ahead." },
    ] });
    expect(md).toBe("# Meeting notes, 2026-12-18 14:05\n\nLength 00:01:05 · You, Others\n\n**You** (00:00:03): Shall we start?\n\n**Others** (00:00:05): Yes. Go ahead.\n");
  });
});
