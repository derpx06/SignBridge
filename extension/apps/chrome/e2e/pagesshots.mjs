// Screenshots of popup, options sections and welcome (headless, no model or network needed).
// usage: VOICIO_E2E=1 VOICIO_OUT=dist-e2e pnpm exec vite build && VOICIO_OUT=dist-e2e node e2e/pagesshots.mjs OUTDIR
import { chromium } from "playwright";
import path from "node:path"; import os from "node:os"; import fs from "node:fs";
import { fileURLToPath } from "node:url";
const here = path.dirname(fileURLToPath(import.meta.url));
const ext = path.join(here, "..", process.env.VOICIO_OUT || "dist-e2e");
const out = process.argv[2] ?? path.join(os.tmpdir(), "voicio-pages");
fs.mkdirSync(out, { recursive: true });
const ctx = await chromium.launchPersistentContext(fs.mkdtempSync(path.join(os.tmpdir(), "voicio-pg-")), { executablePath: "/usr/bin/chromium", headless: false, args: [`--disable-extensions-except=${ext}`, `--load-extension=${ext}`, "--headless=new", "--no-sandbox"], viewport: { width: 1100, height: 800 } });
const installed = { state: "installed", bytes: 67e6, total: 67e6, speed: 0 };
const base = { rec: "ready", partial: [], final: "", secs: 0, model: installed, models: { "moonshine-base": installed }, activeModel: "moonshine-base", mic: "granted", into: "popup", wordCount: 0 };
const pin = (s) => `(() => { const s = ${JSON.stringify(s)}; const tq = chrome.tabs.query.bind(chrome.tabs);
  chrome.tabs.query = (q) => (q && q.active ? Promise.resolve([{ id: 1, url: "https://mail.example.com/compose" }]) : tq(q));
  const sm = chrome.runtime.sendMessage.bind(chrome.runtime); chrome.runtime.sendMessage = (m, ...a) => (m && m.t === "get" ? Promise.resolve(s) : sm(m, ...a));
  const add = chrome.runtime.onMessage.addListener.bind(chrome.runtime.onMessage); chrome.runtime.onMessage.addListener = (fn) => add((m, ...r) => (m && m.t === "snapshot" ? undefined : fn(m, ...r))); })()`;
try {
  let [sw] = ctx.serviceWorkers(); sw ??= await ctx.waitForEvent("serviceworker");
  const id = new URL(sw.url()).host;
  for (const p of ctx.pages()) if (p.url().includes("welcome")) await p.close().catch(() => {});
  await sw.evaluate(async () => {
    await chrome.storage.local.set({ history: [
      { id: "a", t: Date.now() - 6e5, text: "Please send the report to the whole team by Friday afternoon, and copy Priya.", host: "mail.google.com", words: 14 },
      { id: "b", t: Date.now() - 9e6, text: "Remind me to book the venue before the budget review on Monday.", host: "notion.so", words: 12 },
      { id: "c", t: Date.now() - 9e7, text: "कल की योजना यह है कि हम पिल को ठीक करें", host: "docs.example.com", words: 9 }] });
    const { settings } = await chrome.storage.sync.get("settings");
    await chrome.storage.sync.set({ settings: { ...settings, historyDays: 7, pillTheme: "midnight", instructions: "Use British spelling. No exclamation marks. Sign emails as Sam.", sites: [{ host: "mail.example.com", rule: "allow" }, { host: "bank.example.com", rule: "never" }] } });
  });
  const open = async (scheme, p, size, init) => { const pg = await ctx.newPage(); await pg.setViewportSize(size); await pg.emulateMedia({ colorScheme: scheme }); if (init) await pg.addInitScript(init); await pg.goto(`chrome-extension://${id}/${p}`); await pg.waitForTimeout(1500); return pg; };
  for (const scheme of ["light", "dark"]) {
    for (const [n, s] of Object.entries({ ready: base, listening: { ...base, rec: "listening", startedAt: Date.now(), partial: "please send the report to the whole team".split(" "), wordCount: 7 } })) {
      const pg = await open(scheme, "src/popup/index.html", { width: 360, height: 600 }, pin(s)); await pg.locator("#root").screenshot({ path: path.join(out, `${scheme}-popup-${n}.png`) }); await pg.close();
    }
    for (const sec of ["general", "style", "pill", "history", "model", "sites"]) {
      const pg = await open(scheme, `src/options/index.html#${sec}`, { width: 1100, height: 820 }, pin(base)); if (sec === "pill") await pg.waitForTimeout(4200); await pg.screenshot({ path: path.join(out, `${scheme}-options-${sec}.png`), fullPage: true }); await pg.close();
    }
    const pg = await open(scheme, "src/welcome/index.html", { width: 1100, height: 760 }); await pg.screenshot({ path: path.join(out, `${scheme}-welcome.png`) }); await pg.close();
  }
  console.log("screenshots in", out);
} finally { await ctx.close(); }
