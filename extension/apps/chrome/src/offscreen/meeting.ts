// Meeting notes in the offscreen document: the microphone ("You") and the meeting tab's sound ("Others"), each cut into
// utterances and decoded by the same on-device model as dictation. Nothing but the text leaves this page; no audio is kept.
import { Segmenter, micDominates, type Meeting, type MeetingLine, type ToBackground } from "@voicio/core";
import workletUrl from "./worklet.ts?worker&url";

const SR = 16000, CHUNK = SR / 10;
const MAX_SECS = 4 * 3600; // a forgotten meeting stops itself after 4 hours

interface Deps { transcribe: (a: Float32Array) => Promise<string>; mic: () => Promise<MediaStream>; send: (m: ToBackground) => void }
interface Track { who: "You" | "Others"; seg: Segmenter; db: number[]; audio: Float32Array[]; base: number }
interface Live { ctx: AudioContext; play?: AudioContext; streams: MediaStream[]; tracks: Track[]; lines: MeetingLine[]; jobs: Promise<unknown>; startedAt: number; title: string; tab: boolean; done: boolean; timer: number }

let live: Live | null = null;
export const meetingOn = () => !!live;

const rmsDb = (a: Float32Array) => { let s = 0; for (const v of a) s += v * v; return 10 * Math.log10(s / a.length + 1e-12); };

export async function startMeeting(d: Deps, streamId: string | undefined, title: string) {
  if (live) return;
  // The tab's sound first (its stream id expires within seconds); Chrome mutes a captured tab, so it is played back below.
  let tab: MediaStream | undefined, mic: MediaStream | undefined, why = "";
  if (streamId) tab = await navigator.mediaDevices.getUserMedia({ audio: { mandatory: { chromeMediaSource: "tab", chromeMediaSourceId: streamId } } as never, video: false }).catch((e) => { why = `the tab's sound: ${(e as Error).message ?? e}`; return undefined; });
  mic = await d.mic().catch((e) => { why = `the microphone: ${(e as Error).message ?? e}`; return undefined; });
  // A webinar with no microphone is still worth writing down; with neither there is nothing to hear.
  if (!mic && !tab) { d.send({ t: "off-meeting", on: false, error: `Could not open ${why}` }); return; }
  if (why) d.send({ t: "off-log", msg: `meeting without ${why}` });
  const streams = [mic, tab];
  const ctx = new AudioContext({ sampleRate: SR });
  await ctx.audioWorklet.addModule(workletUrl);
  let play: AudioContext | undefined;
  if (tab) { play = new AudioContext(); play.createMediaStreamSource(tab).connect(play.destination); }
  const m: Live = { ctx, play, streams: streams.filter((s): s is MediaStream => !!s), tracks: [], lines: [], jobs: Promise.resolve(), startedAt: Date.now(), title, tab: !!tab, done: false, timer: 0 };
  streams.forEach((s, i) => {
    if (!s) return;
    const t: Track = { who: i === 0 ? "You" : "Others", seg: new Segmenter(), db: [], audio: [], base: 0 };
    m.tracks.push(t);
    const node = new AudioWorkletNode(ctx, "voicio-capture", { numberOfInputs: 1, numberOfOutputs: 0 });
    ctx.createMediaStreamSource(s).connect(node);
    node.port.onmessage = (e: MessageEvent<Float32Array>) => { if (!m.done) onChunk(d, m, t, e.data); };
    s.getAudioTracks()[0]?.addEventListener("ended", () => void stopMeeting(d)); // tab closed or mic unplugged: save what was said
  });
  live = m;
  m.timer = window.setInterval(() => { status(d, m); if ((Date.now() - m.startedAt) / 1000 > MAX_SECS) void stopMeeting(d); }, 1000);
  status(d, m);
}

function onChunk(d: Deps, m: Live, t: Track, a: Float32Array) {
  t.db.push(rmsDb(a));
  t.audio.push(a);
  const cut = t.seg.push(t.db[t.db.length - 1]!);
  if (cut) decode(d, m, t, cut);
  // keep only what an utterance still needs: chunks before the open one are never read again
  if (!cut && t.audio.length > 400) { const drop = t.audio.length - 300; t.audio.splice(0, drop); t.base += drop; }
}

function decode(d: Deps, m: Live, t: Track, [a, b]: [number, number]) {
  const parts = t.audio.slice(Math.max(0, a - t.base), b - t.base);
  t.audio.splice(0, Math.max(0, b - t.base)); t.base = Math.max(t.base, b);
  const other = m.tracks.find((x) => x !== t);
  // the mic heard the tab through the speakers: those words are already on the tab track
  if (t.who === "You" && other && !micDominates(t.db, other.db, a, b)) return;
  const audio = new Float32Array(parts.length * CHUNK);
  parts.forEach((p, i) => audio.set(p, i * CHUNK));
  m.jobs = m.jobs.then(async () => {
    const text = (await d.transcribe(audio).catch(() => "")).trim();
    if (text) { m.lines.push({ who: t.who, startMs: a * 100, endMs: b * 100, text }); status(d, m, text); }
  });
}

function status(d: Deps, m: Live, last?: string) {
  d.send({ t: "off-meeting", on: !m.done, secs: Math.round((Date.now() - m.startedAt) / 1000), last, tab: m.tab });
}

export async function stopMeeting(d: Deps) {
  const m = live;
  if (!m || m.done) return;
  m.done = true;
  live = null;
  clearInterval(m.timer);
  m.streams.forEach((s) => s.getTracks().forEach((t) => t.stop())); // the mic light goes off at once
  for (const t of m.tracks) { const cut = t.seg.flush(); if (cut) decode(d, m, t, cut); }
  void m.ctx.close(); void m.play?.close();
  d.send({ t: "off-meeting", on: false, saving: true });
  await m.jobs;
  const meeting: Meeting = { id: crypto.randomUUID(), t: m.startedAt, title: m.title, secs: Math.round((Date.now() - m.startedAt) / 1000), lines: m.lines.sort((x, y) => x.startMs - y.startMs) };
  d.send({ t: "off-meeting", on: false, meeting });
}
