/** Messages between the background and a tab's content script about the dictation key (Chrome's command gives presses only). */
export type KeyMsg =
  | { t: "press"; at: number } // the command fired and the page's script is already there: it runs the Trigger
  | { t: "held"; at: number }; // the command fired before the script existed: the dictation was started, the key may still be down
