// End-to-end meeting notes: real Chromium + the built extension. The fake microphone plays MIC.wav ("You"), a tab plays
// TAB.wav (the "Others" in the call). Checks who said what in the saved notes.
// The meeting is started with the real Alt+Shift+M key (a user gesture: only then does Chrome hand over a tab's sound),
// so it runs headed inside a virtual X server, never on your screen.
// usage: VOICIO_E2E=1 pnpm build && xvfb-run -a node e2e/meeting.mjs MIC.wav TAB.wav "mic words" "tab words"
import { chromium } from "playwright";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import fs from "node:fs";
import os from "node:os";
import { execFileSync } from "node:child_process";

const [micWav, tabWav, micWords = "alms", tabWords = "restless"] = process.argv.slice(2);
if (!process.env.DISPLAY) { console.error("run inside xvfb-run"); process.exit(2); }
if (!micWav || !tabWav) { console.error("usage: node e2e/meeting.mjs MIC.wav TAB.wav [mic words] [tab words]"); process.exit(2); }
const here = path.dirname(fileURLToPath(import.meta.url));
const ext = path.join(here, "..", process.env.VOICIO_OUT || "dist");
const profile = fs.mkdtempSync(path.join(os.tmpdir(), "voicio-meet-"));

const server = http.createServer((req, res) => {
  if (req.url === "/tab.wav") { res.setHeader("content-type", "audio/wav"); return fs.createReadStream(tabWav).pipe(res); }
  res.setHeader("content-type", "text/html");
  res.end(`<!doctype html><meta charset=utf-8><title>call</title><audio id=a src="/tab.wav" preload=auto></audio>`);
}).listen(0);
const base = `http://127.0.0.1:${server.address().port}/`;

let failed = 0;
const check = (name, ok, extra = "") => { console.log(`${ok ? "PASS" : "FAIL"}  ${name}${extra ? "  " + extra : ""}`); if (!ok) failed++; };
const ctx = await chromium.launchPersistentContext(profile, {
  executablePath: "/usr/bin/chromium",
  headless: false, viewport: null,
  args: [`--disable-extensions-except=${ext}`, `--load-extension=${ext}`, "--ozone-platform=x11", "--window-position=0,0", "--window-size=1280,800", "--autoplay-policy=no-user-gesture-required",
    // the call's sound goes to a null device: nothing plays on this computer's speakers
    "--alsa-input-device=null", "--alsa-output-device=null", "--use-fake-device-for-media-stream", `--use-file-for-fake-audio-capture=${path.resolve(micWav)}%noloop`, "--no-sandbox"],
  env: { ...process.env, PULSE_SERVER: "unix:/nonexistent", PIPEWIRE_REMOTE: "/nonexistent" },
});
try {
  let [sw] = ctx.serviceWorkers();
  sw ??= await ctx.waitForEvent("serviceworker");
  const id = new URL(sw.url()).host;
  const ui = await ctx.newPage();
  await ui.goto(`chrome-extension://${id}/src/options/index.html#meetings`);
  const send = (m) => ui.evaluate((m) => chrome.runtime.sendMessage(m), m);
  const until = async (fn, ms, what) => { const t = Date.now(); for (;;) { const v = await fn(); if (v) return v; if (Date.now() - t > ms) throw new Error("timeout: " + what); await new Promise((r) => setTimeout(r, 250)); } };
  const live = () => ui.evaluate(async () => (await chrome.storage.session.get("meetingLive")).meetingLive ?? { on: false });

  // the microphone is allowed up front: Chrome's fake-UI flag would also break tab capture
  await ctx.grantPermissions(["microphone"]);
  await until(async () => (await send({ t: "get" })).model.state === "installed", 600000, "model install (the welcome page starts it)");
  check("model installed", true);

  const call = await ctx.newPage();
  await call.goto(base);
  await call.bringToFront();
  console.log("shortcut:", JSON.stringify((await ui.evaluate(() => chrome.commands.getAll())).find((c) => c.name === "toggle-meeting")));
  await call.mouse.click(300, 300); // focus the page, as a person would
  await new Promise((r) => setTimeout(r, 800));
  execFileSync("python3", ["-I", path.join(here, "xkey.py"), "Alt_L+Shift_L+m"]); // the real shortcut on the call's tab
  const started = await until(async () => { const l = await live(); return (l.on || l.error) && l; }, 20000, "meeting starts");
  check("meeting starts", started.on, started.error ?? "");
  check("the tab's sound is captured", !!started.tab);
  const secs = await call.evaluate(() => new Promise((ok) => { const a = document.getElementById("a"); a.onended = () => ok(a.duration); void a.play(); }));
  await new Promise((r) => setTimeout(r, 3000));
  check("live words while recording", !!(await live()).last);
  execFileSync("python3", ["-I", path.join(here, "xkey.py"), "Alt_L+Shift_L+m"]);
  const done = await until(async () => { const l = await live(); return !l.on && !l.saving && (l.savedId || l.error) && l; }, 120000, "notes saved");
  check("notes saved", !!done.savedId, done.error ?? "");
  const [m] = await ui.evaluate(async () => (await chrome.storage.local.get("meetings")).meetings ?? []);
  const said = (who) => m?.lines.filter((l) => l.who === who).map((l) => l.text).join(" ").toLowerCase() ?? "";
  console.log(`tab audio ${secs.toFixed(0)} s; ${m?.lines.length ?? 0} lines`);
  for (const l of m?.lines ?? []) console.log(`  ${l.who} ${(l.startMs / 1000).toFixed(1)}s: ${l.text}`);
  check("You: the microphone's words", said("You").includes(micWords));
  check("Others: the tab's words", said("Others").includes(tabWords));
  check("no tab words under You", !said("You").includes(tabWords));
  check("the Meetings page lists the notes", await ui.getByText(m?.title.replace(/^Meeting notes, /, "Meeting, ") ?? "-").isVisible().catch(() => false));
} catch (e) {
  console.log("ERROR", e.message); failed++;
} finally {
  const pages = ctx.pages().filter((p) => p.url().startsWith("chrome-extension://"));
  if (failed && pages[0]) for (const d of await pages[0].evaluate(async () => (await chrome.storage.local.get("diag")).diag ?? []).catch(() => [])) console.log("  diag", JSON.stringify(d));
  if (failed && pages[0]) for (const l of await pages[0].evaluate(async () => (await chrome.storage.session.get("log")).log ?? []).catch(() => [])) console.log("  log", l);
  await ctx.close();
  server.close();
  fs.rmSync(profile, { recursive: true, force: true });
}
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
