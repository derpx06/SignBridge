// Content script: finds the focused field, shows the field mic and the pill (Shadow DOM, so the page's CSS can't touch it),
// runs the shortcut state machine (hold / toggle / hold-or-tap) and inserts the recognised text at the caret.
// It never runs on password or credit-card fields, and never types into a field other than the one dictation started in.
import { createRoot } from "react-dom/client";
import { createElement } from "react";
import { isForbiddenField, loadSettings, type Settings, type Snapshot, type ToContent } from "@voicio/core";
import tokens from "@voicio/ui/tokens.css?inline";
import components from "@voicio/ui/components.css?inline";
import pillUiCss from "@voicio/ui/pill.css?inline";
import pillCss from "./pill.css?inline";
import { copyText, insertText, pressEnter, undoLast } from "./insert";
import { isEditable, deepActive, type Field } from "./fields";
import { App, Guard, type Bridge, type Notice } from "./App";
import { Trigger, comboDown, comboUp, modifierLost, parseCombo, type Action, type Combo, type Dictation } from "./trigger";
import type { KeyMsg } from "../shared/keys";
import { isGoogleEditor } from "../shared/errors";
import { t } from "../shared/strings";

declare global { interface Window { __voicio?: boolean } }

if (!window.__voicio) {
  window.__voicio = true;
  boot();
}

function boot() {
  let settings: Settings = loadSettings({});
  let field: Field | null = null; // last focused editable
  let locked: Field | null = null; // the field dictation started in: the only one text may go into
  let session = 0, insertedFor = -1; // never insert twice for one dictation
  let snap: Snapshot | null = null;
  let notice: Notice | null = null;
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;
  const dark = () => settings.theme === "dark" || (settings.theme === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  const bridge: Bridge = {
    get: () => ({ snap, field, settings, notice, dark: dark() }),
    listeners: new Set(),
    notify() { this.listeners.forEach((l) => l()); },
    send: (m) => void chrome.runtime.sendMessage(m).catch(() => {}),
    undo() { const ok = undoLast(); bridge.send({ t: "cmd", cmd: "cancel", from: "pill" }); if (ok) say("info", t("undone"), 1800); },
  };
  const say = (kind: Notice["kind"], text: string, ms = 4500) => {
    notice = { kind, text }; clearTimeout(noticeTimer); bridge.notify();
    noticeTimer = setTimeout(() => { notice = null; bridge.notify(); }, ms);
  };

  const host = document.createElement("voicio-root");
  // A popover lives in the browser's top layer: above every z-index, transform, fullscreen player and modal <dialog> of the page.
  host.style.cssText = "all:initial;position:fixed;inset:0;width:0;height:0;overflow:visible;border:0;padding:0;margin:0;background:none;pointer-events:none;z-index:2147483647";
  const shadow = host.attachShadow({ mode: "open" });
  // Constructable stylesheets are not subject to the page's CSP, unlike an inline <style> element.
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(`${tokens}\n${components}\n${pillUiCss}\n${pillCss}`);
  shadow.adoptedStyleSheets = [sheet];
  const mount = document.createElement("div");
  // Never the page-level "voicio" class: it paints a background, and this layer sits on top of the whole site.
  mount.className = "root";
  mount.style.cssText = "background:transparent;width:0;height:0";
  shadow.append(mount);
  const place = () => {
    const parent = (document.fullscreenElement && !/^(VIDEO|IFRAME|EMBED|OBJECT|IMG|CANVAS)$/.test(document.fullscreenElement.tagName) ? document.fullscreenElement : null) ?? document.documentElement ?? document.body;
    if (host.parentNode !== parent) parent.append(host);
  };
  place();
  const toTop = () => { try { host.setAttribute("popover", "manual"); host.hidePopover?.(); host.showPopover?.(); } catch { /* old Chrome or detached: z-index still applies */ } };
  toTop();
  document.addEventListener("fullscreenchange", () => { place(); toTop(); });
  const reactRoot = createRoot(mount);
  const render = () => reactRoot.render(createElement(Guard, { bridge, children: createElement(App, { bridge }) }));

  const theme = () => {
    const th = settings.theme;
    if (th === "system") mount.removeAttribute("data-theme"); else mount.setAttribute("data-theme", th);
    host.dataset.theme = th === "system" ? "" : th;
  };
  const loadAll = async () => {
    settings = loadSettings((await chrome.storage.sync.get("settings")).settings);
    afterSettings();
  };
  const afterSettings = () => { theme(); trigger.setMode(settings.mode); holdKey = settings.holdKey ? parseCombo(settings.holdKey) : null; bridge.notify(); };
  chrome.storage.onChanged.addListener((c, a) => { if (a === "sync" && c.settings) { settings = loadSettings(c.settings.newValue); afterSettings(); } });
  matchMedia("(prefers-color-scheme: dark)").addEventListener?.("change", () => bridge.notify());

  const siteNever = () => settings.sites.some((s) => s.host === location.hostname && s.rule === "never");

  /* focus tracking */
  const onFocus = () => {
    const el = deepActive();
    if (el && isEditable(el) && isForbiddenField(el as HTMLInputElement)) {
      field = null; // a password or card field is focused: never type anywhere else instead
    } else if (el && isEditable(el) && !siteNever()) {
      field = el;
      bridge.send({ t: "focus", editable: true, host: location.hostname });
    } else if (document.hasFocus() || !field?.isConnected) {
      // The user clicked somewhere else on the page: a field they left must not receive text later.
      // (When the window itself lost focus, e.g. to the popup, the field stays the target.)
      field = null;
    }
    bridge.notify();
  };
  document.addEventListener("focusin", onFocus, true);
  document.addEventListener("focusout", () => setTimeout(onFocus, 0), true);
  window.addEventListener("scroll", () => bridge.notify(), { capture: true, passive: true });
  window.addEventListener("resize", () => bridge.notify());

  /* ---- the shortcut: one Trigger shared with the desktop semantics ---- */
  const trigger = new Trigger(settings.mode);
  let holdKey: Combo | null = null; // an optional in-page key (settings.holdKey), handled with real key-down/up
  let cmdCombo: Combo | null = null; // Chrome's own command shortcut: Chrome delivers only the press, the page still sees the key-up
  const dictation = (): Dictation => (snap?.rec === "listening" ? "listening" : snap?.rec === "processing" ? "busy" : "idle");
  let timer: ReturnType<typeof setTimeout> | undefined;
  const act = (a: Action) => {
    if (a === "start") bridge.send({ t: "cmd", cmd: "start", from: "shortcut" });
    else if (a === "stop") bridge.send({ t: "cmd", cmd: "stop", from: "shortcut" });
    else if (a === "discard") { bridge.send({ t: "cmd", cmd: "cancel", from: "shortcut" }); say("warn", t("hintHold"), 2500); }
    else if (a === "busy") say("info", t("hintBusy"), 1800);
  };
  const arm = () => { clearTimeout(timer); const d = trigger.deadline(); if (d !== null) timer = setTimeout(() => { act(trigger.due(Date.now())); arm(); }, Math.max(0, d - Date.now()) + 2); };
  const press = (at = Date.now()) => { act(trigger.press(at, dictation())); };
  const release = () => { if (!trigger.isDown()) return; trigger.release(Date.now()); arm(); };
  // A lost key-up (focus moved, tab hidden, a click, the modifier is no longer down) must never leave the mic open.
  const heal = () => { if (trigger.holding()) release(); else trigger.forgetHold(); };
  window.addEventListener("blur", heal);
  document.addEventListener("visibilitychange", () => { if (document.hidden) heal(); });
  window.addEventListener("pointerdown", () => { if (trigger.holding()) heal(); }, true);
  void chrome.runtime.sendMessage({ t: "shortcut" }).then((r) => { if (typeof r === "string") cmdCombo = parseCombo(r); }).catch(() => {});

  const active = () => snap && (snap.rec === "listening" || snap.rec === "processing");
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && (active() || snap?.rec === "error" || snap?.rec === "nomodel" || snap?.rec === "done") && snap?.into === "page") { e.preventDefault(); e.stopPropagation(); bridge.send({ t: "cmd", cmd: "cancel", from: "pill" }); return; }
    if (holdKey && comboDown(holdKey, e) && !siteNever()) {
      e.preventDefault(); e.stopPropagation();
      if (e.repeat) { trigger.press(Date.now(), dictation()); return; } // auto-repeat is never a second press
      press();
      return;
    }
    if (trigger.holding()) for (const c of [holdKey, cmdCombo]) if (c && modifierLost(c, e) && e.key !== "Alt" && e.key !== "Shift") { release(); break; }
  }, true);
  window.addEventListener("keyup", (e) => {
    if (!trigger.isDown()) return;
    for (const c of [holdKey, cmdCombo]) if (c && comboUp(c, e)) { release(); break; }
  }, true);

  /* ---- messages from the background ---- */
  chrome.runtime.onMessage.addListener((m: ToContent | KeyMsg, _s, reply) => {
    if (m.t === "snapshot") take(m.snap, true);
    else if (m.t === "level") bridge.level?.(m.v);
    else if (m.t === "press") { press(m.at); reply?.(true); return false; } // Chrome's command: the press only
    else if (m.t === "held") { trigger.press(m.at, "idle"); reply?.(true); return false; } // the dictation was started by the command before this script existed
    else if (m.t === "insert") { void doInsert(m).then((r) => reply?.(r)); return true; }
    else if (m.t === "ping") { reply?.(true); return false; }
    else if (m.t === "remove-ui") { reactRoot.unmount(); host.remove(); window.__voicio = false; }
    reply?.(true);
    return false;
  });

  async function doInsert(m: Extract<ToContent, { t: "insert" }>): Promise<{ ok: boolean; reason?: string }> {
    const done = (ok: boolean, reason?: string) => { bridge.send({ t: "inserted", ok, reason }); return { ok, reason }; };
    if (snap?.rec === "processing" && insertedFor === session) return { ok: true }; // never twice for the same dictation
    const cur = deepActive();
    const usable = (e: Element | null): e is Field => !!e && e.isConnected && isEditable(e) && !isForbiddenField(e as HTMLInputElement);
    // The field dictation began in is the only target. If focus moved to another field (or off the field) meanwhile, the words go to
    // the clipboard instead of into somewhere the user did not mean.
    const origin = locked && locked.isConnected ? locked : null;
    const moved = !!origin && cur !== origin && (document.hasFocus() || !!(cur && cur !== document.body && cur !== document.documentElement));
    const el = origin ?? [field, cur].find(usable) ?? null;
    if (el && isForbiddenField(el as HTMLInputElement)) { return done(false, "no-field"); }
    const copyBack = async (why: "moved" | "blocked" | "docs") => {
      const ok = m.text ? await copyText(m.text) : false;
      say("warn", ok ? t(why === "docs" ? "docsCopied" : why === "moved" ? "movedCopied" : "blockedCopied") : t("noField"));
      insertedFor = session;
      return done(false, ok ? "copied" : why === "blocked" ? "blocked" : "no-field");
    };
    if (m.text && isGoogleEditor(location.hostname)) return copyBack("docs"); // a canvas editor: typed text is ignored, the clipboard is the way in
    if (!el || !usable(el)) return done(false, "no-field");
    if (moved) return copyBack("moved");
    let ok = true;
    if (m.text) ok = insertText(el, m.text, m.mode).ok;
    if (!ok) return copyBack("blocked");
    if (m.pressEnter) pressEnter(el);
    field = el; insertedFor = session;
    return done(true);
  }

  // Which tab and frame is this? Only the frame the background chose draws the bar.
  let me: { tabId: number; frameId: number } | null = null;
  let acked = false;
  let levelPort: chrome.runtime.Port | null = null;
  const openLevels = () => {
    if (levelPort) return;
    try { levelPort = chrome.runtime.connect({ name: "voicio-level" }); levelPort.onMessage.addListener((m: { v: number }) => bridge.level?.(m.v)); levelPort.onDisconnect.addListener(() => { levelPort = null; }); } catch { levelPort = null; }
  };
  const closeLevels = () => { levelPort?.disconnect(); levelPort = null; };
  const take = (s: Snapshot, direct = false) => {
    if (!direct && s.rec !== "ready" && s.at && Date.now() - s.at > 6000) return; // a leftover from a session that is no longer running
    const mine = direct || !s.target || (me && s.target.tabId === me.tabId && s.target.frameId === me.frameId);
    const prev = snap?.rec;
    snap = mine ? s : { ...s, into: "popup" };
    if (mine && s.rec === "listening" && prev !== "listening") { session++; locked = field && field.isConnected ? field : (() => { const a = deepActive(); return a && isEditable(a) && !isForbiddenField(a as HTMLInputElement) ? a : null; })(); toTop(); }
    if (prev && prev !== s.rec && (s.rec === "ready" || s.rec === "done" || s.rec === "error")) {
      trigger.reset();
      if (trigger.takeQueued(Date.now())) bridge.send({ t: "cmd", cmd: "start", from: "shortcut" });
    }
    bridge.notify();
    if (mine && s.into === "page" && s.rec !== "ready" && !acked) { acked = true; bridge.send({ t: "pill-ack" }); }
    if (s.rec === "ready") acked = false;
    // Audio levels come straight from the offscreen document over a port, only while this frame shows the bar and is listening.
    if (mine && s.into === "page" && s.rec === "listening") openLevels(); else closeLevels();
  };
  // The state is also read from storage, so a lost or early message can never leave the page without its bar.
  chrome.storage.onChanged.addListener((c, a) => { if (a === "session" && c.snap?.newValue) take(c.snap.newValue as Snapshot); });
  void chrome.runtime.sendMessage({ t: "whoami" }).then((r) => { me = r as typeof me; return chrome.storage.session.get("snap"); })
    .then((r) => { if (r.snap) take(r.snap as Snapshot); }).catch(() => {});

  void loadAll().then(onFocus);
  render();
}
