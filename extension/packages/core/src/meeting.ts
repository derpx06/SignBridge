/* Meeting notes (same rules and file as the desktop's crates/app/src/meeting.rs): two tracks, the microphone ("You")
   and the meeting tab ("Others"), each cut into utterances by a pause; a mic utterance during which the tab was
   louder is the tab's own sound coming back through the speakers, and is dropped. Text only, never audio. */

export interface MeetingLine { who: string; startMs: number; endMs: number; text: string }
export interface Meeting { id: string; t: number; title: string; secs: number; lines: MeetingLine[] }

const PAUSE_CHUNKS = 7; // 700 ms of quiet ends an utterance (chunks are 100 ms)
const MAX_CHUNKS = 250; // 25 s at most per utterance

/** Cuts one track into utterances from the loudness of each 100 ms chunk. `push` returns [start, end) chunk indexes to decode. */
export class Segmenter {
  private floor = -50;
  private from = -1; // first chunk of the open utterance, -1 when none
  private speech = 0;
  private quiet = 0;
  private n = 0;
  push(db: number): [number, number] | null {
    const i = this.n++;
    this.floor = db < this.floor ? db : this.floor + 0.05;
    const loud = db > Math.max(-48, this.floor + 9);
    if (loud) { if (this.from < 0) this.from = Math.max(0, i - 3); this.speech++; this.quiet = 0; }
    else if (this.from >= 0) this.quiet++;
    if (this.from >= 0 && ((this.speech > 2 && this.quiet >= PAUSE_CHUNKS) || i + 1 - this.from >= MAX_CHUNKS)) return this.cut(i + 1);
    if (this.from >= 0 && this.speech <= 2 && this.quiet >= PAUSE_CHUNKS) { this.from = -1; this.speech = 0; } // a click, not speech
    return null;
  }
  /** The open utterance at the end of the meeting, if it holds speech. */
  flush(): [number, number] | null { return this.from >= 0 && this.speech > 2 ? this.cut(this.n) : null; }
  private cut(end: number): [number, number] { const r: [number, number] = [this.from, end]; this.from = -1; this.speech = 0; this.quiet = 0; return r; }
}

/** True when the microphone, not the tab, was louder over chunks [a, b): the person at this computer spoke. */
export function micDominates(micDb: number[], tabDb: number[], a: number, b: number): boolean {
  const pow = (db: number | undefined) => (db === undefined ? 0 : 10 ** (db / 10));
  let m = 0, s = 0;
  for (let i = a; i < b; i++) { m += pow(micDb[i]); s += pow(tabDb[i]); }
  return m > s;
}

const clock = (ms: number) => { const s = Math.floor(ms / 1000); return [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60].map((v) => String(v).padStart(2, "0")).join(":"); };

/** The note as Markdown, laid out exactly like the desktop app's notes. */
export function meetingMarkdown(m: Pick<Meeting, "title" | "lines" | "secs">): string {
  const lines = [...m.lines].sort((a, b) => a.startMs - b.startMs);
  const people = [...new Set(lines.map((l) => l.who))];
  let md = `# ${m.title}\n\nLength ${clock(m.secs * 1000)} · ${people.length ? people.join(", ") : "nothing was heard"}`;
  let cur = "";
  for (const l of lines) {
    if (l.who !== cur) { md += `\n\n**${l.who}** (${clock(l.startMs)}): `; cur = l.who; } else md += " ";
    md += l.text;
  }
  return md + "\n";
}
