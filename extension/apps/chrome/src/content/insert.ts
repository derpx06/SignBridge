import type { Field } from "./fields";

/* Putting the dictated text into the page.
   Order of attempts: the page's own paste handler (paste mode) -> real editing commands (works with React, Gmail, Notion,
   Slack, any contenteditable and raises the page's normal input events, so undo works) -> for plain inputs, the native value
   setter plus an input event (works with React/Vue controlled inputs). Every attempt is verified by reading the field back, so
   a field that silently ignores the text is reported as blocked instead of "typed". */

export type InsertOutcome = { ok: true } | { ok: false; reason: "blocked" };

let lastUndo: { el: Field; before: string; after: string } | null = null;

const readValue = (el: Field) => (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement ? el.value : el.textContent ?? "");

/** A contenteditable whose caret is somewhere else on the page would type into the wrong place: put the caret at its end. */
function ensureCaret(el: Field) {
  if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) return;
  const sel = (el.getRootNode() as unknown as { getSelection?: () => Selection | null }).getSelection?.() ?? getSelection();
  if (sel && sel.rangeCount && el.contains(sel.getRangeAt(0).commonAncestorContainer)) return;
  const r = document.createRange();
  r.selectNodeContents(el); r.collapse(false);
  sel?.removeAllRanges(); sel?.addRange(r);
}

export function insertText(el: Field, text: string, mode: "type" | "paste"): InsertOutcome {
  el.focus({ preventScroll: true });
  ensureCaret(el);
  const before = readValue(el);
  const done = () => { lastUndo = { el, before, after: readValue(el) }; return { ok: true } as const; };
  if (mode === "paste" && dispatchPaste(el, text)) return done(); // the page handled the paste event itself
  if (execInsert(el, text) && readValue(el) !== before) return done();
  if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) {
    // Last resort for fields that ignore editing commands: set the value and tell the page's framework.
    const start = el.selectionStart ?? el.value.length;
    const end = el.selectionEnd ?? start;
    const t = el instanceof HTMLInputElement ? text.replace(/\s*\n+\s*/g, " ") : text;
    const value = el.value.slice(0, start) + t + el.value.slice(end);
    const setter = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), "value")?.set; // bypasses a framework's own value tracking
    setter ? setter.call(el, value) : (el.value = value);
    el.setSelectionRange(start + t.length, start + t.length);
    el.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "insertText", data: t }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
    return el.value === value ? done() : { ok: false, reason: "blocked" };
  }
  return readValue(el) !== before ? done() : { ok: false, reason: "blocked" };
}

function execInsert(el: Field, text: string): boolean {
  // A single-line <input> has no line breaks: join the lines with a space instead of gluing words together.
  const lines = el instanceof HTMLInputElement ? [text.replace(/\s*\n+\s*/g, " ")] : text.split("\n");
  let ok = true;
  lines.forEach((line, i) => {
    if (i > 0) ok = (el instanceof HTMLInputElement ? false : document.execCommand("insertLineBreak")) || ok;
    if (line) ok = document.execCommand("insertText", false, line) && ok;
  });
  return ok;
}

function dispatchPaste(el: Field, text: string): boolean {
  try {
    const dt = new DataTransfer();
    dt.setData("text/plain", text);
    const ev = new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true });
    el.dispatchEvent(ev);
    return ev.defaultPrevented; // the page handled it itself
  } catch { return false; }
}

/** Undo the last insert: the page's own undo first (keeps its history intact), then a direct restore for plain inputs. */
export function undoLast(): boolean {
  const u = lastUndo; lastUndo = null;
  if (!u || !u.el.isConnected) return false;
  u.el.focus({ preventScroll: true });
  document.execCommand("undo");
  if (readValue(u.el) === u.before) return true;
  if ((u.el instanceof HTMLInputElement || u.el instanceof HTMLTextAreaElement) && u.el.value === u.after) {
    const setter = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(u.el), "value")?.set;
    setter?.call(u.el, u.before);
    u.el.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "historyUndo" }));
    return true;
  }
  return false;
}

/** Copy without stealing the user's focus or caret. Works with the clipboardWrite permission even when the page is not focused. */
export async function copyText(text: string): Promise<boolean> {
  try { await navigator.clipboard.writeText(text); return true; } catch { /* page not focused or blocked: use the legacy path */ }
  const keep = document.activeElement as HTMLElement | null;
  const ta = document.createElement("textarea");
  ta.value = text; ta.setAttribute("readonly", ""); ta.style.cssText = "position:fixed;left:-9999px;top:0;opacity:0";
  (document.body ?? document.documentElement).append(ta);
  ta.select();
  let ok = false;
  try { ok = document.execCommand("copy"); } catch { /* ignore */ }
  ta.remove();
  keep?.focus?.({ preventScroll: true });
  return ok;
}

export function pressEnter(el: Field) {
  const init = { key: "Enter", code: "Enter", keyCode: 13, which: 13, bubbles: true, cancelable: true } as KeyboardEventInit;
  const down = new KeyboardEvent("keydown", init);
  el.dispatchEvent(down);
  el.dispatchEvent(new KeyboardEvent("keypress", init));
  if (!down.defaultPrevented && !(el instanceof HTMLInputElement)) document.execCommand("insertLineBreak");
  el.dispatchEvent(new KeyboardEvent("keyup", init));
}
