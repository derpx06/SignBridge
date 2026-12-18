// Screenshots of the on-page pill (every state, every theme, long / RTL / CJK text) and of the extension pages, headless.
// usage: VOICIO_E2E=1 VOICIO_OUT=dist-e2e pnpm exec vite build && VOICIO_OUT=dist-e2e node e2e/pillshots.mjs OUTDIR
import { chromium } from "playwright";
import http from "node:http";
import path from "node:path";
import os from "node:os";
import fs from "node:fs";
import { fileURLToPath } from "node:url";
const here = path.dirname(fileURLToPath(import.meta.url));
const ext = path.join(here, "..", process.env.VOICIO_OUT || "dist-e2e");
const out = process.argv[2] ?? path.join(os.tmpdir(), "voicio-pillshots");
fs.mkdirSync(out, { recursive: true });
const server = http.createServer((q, r) => { r.setHeader("content-type", "text/html"); r.end(`<body style="font:16px sans-serif;margin:0;padding:40px;background:#f4f1ea"><h2>Compose</h2><textarea id=ta rows=6 cols=60></textarea>`); }).listen(0);
const url = `http://127.0.0.1:${server.address().port}/`;
const model = { state: "installed", bytes: 0, total: 0, speed: 0 };
const base = { rec: "ready", partial: [], final: "", secs: 0, model, models: {}, activeModel: "moonshine-base", mic: "granted", into: "page", wordCount: 0 };
const W = (t) => t.split(" ");
const STATES = {
  warming: { rec: "listening", partial: [] },
  listening_empty: { rec: "listening", partial: [], level: true },
  listening_words: { rec: "listening", partial: W("so the plan for tomorrow is to ship"), level: true },
  listening_wrap: { rec: "listening", partial: W("and then we should also remember to email the whole team about the new release schedule before friday"), level: true },
  listening_long: { rec: "listening", partial: W("and then we should also remember to email the whole team about the new release schedule before friday because the customers are waiting and the budget review is on monday morning and nobody has the numbers yet"), level: true },
  listening_hindi: { rec: "listening", partial: W("कल की योजना यह है कि हम पिल को ठीक करें फिर हॉटकी का परीक्षण करें और शुक्रवार को भेज दें"), level: true },
  listening_arabic: { rec: "listening", partial: W("الخطة ليوم غد هي إصلاح الواجهة ثم اختبار الاختصار ثم الإرسال يوم الجمعة"), level: true },
  listening_cjk: { rec: "listening", partial: ["明天的计划", "是修复", "界面", "然后测试", "快捷键", "周五发布"], level: true },
  tidying: { rec: "processing", phase: "cleaning", partial: ["x"] },
  typed: { rec: "done", wordCount: 12, final: "hello" },
  nothing_heard: { rec: "error", error: "no-speech" },
  mic_muted: { rec: "error", error: "mic-silent" },
  problem: { rec: "error", error: "mic-blocked" },
  nomodel: { rec: "nomodel" },
};
const profile = fs.mkdtempSync(path.join(os.tmpdir(), "voicio-ps-"));
const ctx = await chromium.launchPersistentContext(profile, { executablePath: "/usr/bin/chromium", headless: false, args: [`--disable-extensions-except=${ext}`, `--load-extension=${ext}`, "--headless=new", "--no-sandbox"], viewport: { width: 760, height: 460 }, deviceScaleFactor: 2 });
try {
  let [sw] = ctx.serviceWorkers(); sw ??= await ctx.waitForEvent("serviceworker");
  const id = new URL(sw.url()).host;
  for (const p of ctx.pages()) if (p.url().includes("welcome")) await p.close();
  const page = await ctx.newPage();
  await page.goto(url);
  const tabId = await sw.evaluate(async (u) => (await chrome.tabs.query({ url: u + "*" }))[0].id, url);
  const loader = fs.readdirSync(path.join(ext, "assets")).find((f) => /^index\.ts-loader/.test(f));
  await sw.evaluate(([i, f]) => chrome.scripting.executeScript({ target: { tabId: i }, files: [f] }), [tabId, `assets/${loader}`]);
  await page.focus("#ta");
  const setSettings = (patch) => sw.evaluate(async (p) => { const { settings } = await chrome.storage.sync.get("settings"); await chrome.storage.sync.set({ settings: { ...settings, ...p } }); }, patch);
  // The background keeps publishing its own (ready) state while it checks models; stop that so the pinned state stays.
  await sw.evaluate(() => chrome.offscreen.closeDocument().catch(() => {}));
  await page.waitForTimeout(500);
  const publish = (s) => sw.evaluate(([i, snap]) => chrome.tabs.sendMessage(i, { t: "snapshot", snap }), [tabId, { ...base, ...s, at: Date.now(), startedAt: Date.now() - 3000 }]);
  const levels = async (n, loud = 0.8) => sw.evaluate(async ([i, n, loud]) => { for (let k = 0; k < n; k++) { chrome.tabs.sendMessage(i, { t: "level", v: Math.min(1, 0.1 + loud * Math.abs(Math.sin(k * 0.9))) }); await new Promise((r) => setTimeout(r, 25)); } }, [tabId, n, loud]);
  const shot = (name) => page.screenshot({ path: path.join(out, name + ".png"), clip: { x: 130, y: 250, width: 500, height: 210 } });
  const run = async (prefix, states) => { for (const name of states) { const s = STATES[name]; await publish(s); await page.waitForTimeout(450); if (s.level) await levels(36); else await page.waitForTimeout(700); await shot(`${prefix}${name}`); } };

  await setSettings({ pillTheme: "ember", theme: "dark" });
  await page.emulateMedia({ colorScheme: "dark" });
  await run("ember-", Object.keys(STATES));
  for (const th of ["midnight", "aurora", "sakura", "mono", "paper", "auto", "custom"]) { await setSettings({ pillTheme: th, pillHue: 200 }); await run(`${th}-`, ["listening_words", "typed", "problem"]); }
  await setSettings({ pillTheme: "ember" });
  await page.emulateMedia({ colorScheme: "dark", reducedMotion: "reduce" });
  await run("reduced-", ["listening_words", "typed"]);
  console.log("screenshots in", out);
} finally { await ctx.close(); server.close(); }
