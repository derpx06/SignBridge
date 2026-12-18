/* Every user-facing string of the on-page pill in one table, so translating the extension means filling this (or a
   _locales catalogue) and nothing else. Looked up through chrome.i18n first when a catalogue exists, English otherwise. */
const EN = {
  listening: "Listening", warming: "Warming up…", tidying: "Tidying…", typing: "Typing…", typed: "Typed", nothingHeard: "Nothing heard", micMuted: "Mic looks muted",
  copied: "Copied", modelMissing: "Model not installed", cancel: "Cancel dictation (Esc)", undo: "Undo", copy: "Copy", cloud: "Cloud", cloudTip: "This dictation is sent to your cloud speech provider",
  pillLabel: "Voicio dictation. Arrow keys move it.", hintHold: "Hold the key to talk", hintBusy: "Still finishing the last one",
  movedCopied: "Field changed: copied. Press Ctrl+V", blockedCopied: "Couldn't type here: copied. Press Ctrl+V", docsCopied: "Copied. Click in the document and press Ctrl+V",
  noField: "Click a text field first", undone: "Undone", dictate: "Dictate", dictateField: "Dictate into this field", openSettings: "Open settings", notNow: "Not now",
  downloadFirst: "Download a speech model first", downloadBody: "It's a one-time download and works offline once saved.", dismiss: "Dismiss",
  retry: "Try again", allow: "Allow microphone", unblock: "Fix it", chooseMic: "Choose microphone", restart: "Restart Chrome",
} as const;
export type StringId = keyof typeof EN;
export const t = (id: StringId): string => { try { return (typeof chrome !== "undefined" && chrome.i18n?.getMessage?.(id)) || EN[id]; } catch { return EN[id]; } };
export const wordsN = (n: number) => `${n} ${n === 1 ? "word" : "words"}`;
