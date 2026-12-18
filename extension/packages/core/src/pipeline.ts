// Text pipeline: ASR final -> dictionary -> layout commands -> the rules-only cleanup of the desktop engine (text/):
// spoken punctuation and corrections, numbers, fillers, grammar, tone, lists, email, custom instructions.
// Pure and synchronous so it runs in the offscreen document, the popup preview and tests.

import type { Settings } from "./settings";
import { BREAK_LINE, BREAK_PARA, cleanDictation } from "./text/cleanup";
import { defaultStyle, type CleanupStyle, type Styling } from "./text/style";
import { sanitizeInstructions } from "./text/instructions";

export interface DictionaryEntry {
  when: string; // what the recogniser hears, e.g. "kube control"
  write: string; // what to type, e.g. "kubectl"
}

export type CommandId = "newLine" | "newParagraph" | "scratchThat" | "pressEnter" | "stopListening";

export const COMMAND_PHRASES: Record<CommandId, string[]> = {
  newLine: ["new", "line"],
  newParagraph: ["new", "paragraph"],
  scratchThat: ["scratch", "that"],
  pressEnter: ["press", "enter"],
  stopListening: ["stop", "listening"],
};

export interface PipelineOptions {
  dictionary?: DictionaryEntry[];
  commands?: Partial<Record<CommandId, boolean>>; // default: all on
  removeFillers?: boolean; // default true
  finalPunctuation?: boolean; // add "." to a plain sentence, default true
  tone?: Styling; // default "semi-formal" (the desktop default)
  /** Obey spoken style commands ("as a list", "make it formal", "email mode") and write spoken punctuation, corrections and numbers out. Default true. */
  spokenCommands?: boolean;
  /** The user's free-text writing instructions (British spelling, sign-off, product names...), at most 500 characters. */
  customInstructions?: string;
  alwaysLists?: boolean; // lay every dictation out as a list when it has the shape of one
  alwaysEmail?: boolean; // lay every dictation out as an email (greeting, body, sign-off) when it has the shape of one
}

export interface PipelineResult {
  text: string; // ready to insert, may contain "\n"
  pressEnter: boolean; // a "press enter" command ended the text
  stop: boolean; // "stop listening" was said
}


const bare = (w: string) => w.toLowerCase().replace(/^[^\p{L}\p{N}']+|[^\p{L}\p{N}']+$/gu, "");

function matches(words: string[], at: number, phrase: string[]): boolean {
  return phrase.every((p, i) => bare(words[at + i] ?? "") === p);
}

function applyDictionary(words: string[], entries: DictionaryEntry[]): string[] {
  const rules = entries
    .map((e) => ({ when: e.when.toLowerCase().split(/\s+/).filter(Boolean), write: e.write }))
    .filter((r) => r.when.length > 0)
    .sort((a, b) => b.when.length - a.when.length); // longest phrase wins
  const out: string[] = [];
  for (let i = 0; i < words.length; ) {
    const rule = rules.find((r) => matches(words, i, r.when));
    if (rule) {
      const last = words[i + rule.when.length - 1] ?? "";
      const tail = last.match(/[^\p{L}\p{N}']+$/u)?.[0] ?? ""; // keep trailing "," "." from the recogniser
      out.push(rule.write + tail);
      i += rule.when.length;
    } else {
      out.push(words[i] as string);
      i++;
    }
  }
  return out;
}

export function runPipeline(raw: string, options: PipelineOptions = {}): PipelineResult {
  let words = raw.split(/\s+/).filter(Boolean);
  if (options.dictionary?.length) words = applyDictionary(words, options.dictionary);

  const enabled = (id: CommandId) => options.commands?.[id] !== false;
  const out: string[] = [];
  let pressEnter = false;
  let stop = false;

  for (let i = 0; i < words.length; ) {
    // "literally new line" types the words instead of running the command
    if (bare(words[i] as string) === "literally" && i + 1 < words.length) {
      const hit = (Object.keys(COMMAND_PHRASES) as CommandId[]).find((id) => matches(words, i + 1, COMMAND_PHRASES[id]));
      if (hit) {
        const n = COMMAND_PHRASES[hit].length;
        out.push(...words.slice(i + 1, i + 1 + n));
        i += 1 + n;
        continue;
      }
    }
    const hit = (Object.keys(COMMAND_PHRASES) as CommandId[]).find((id) => enabled(id) && matches(words, i, COMMAND_PHRASES[id]));
    if (!hit) {
      out.push(words[i] as string);
      i++;
      continue;
    }
    i += COMMAND_PHRASES[hit].length;
    if (hit === "newLine") out.push(BREAK_LINE);
    else if (hit === "newParagraph") out.push(BREAK_PARA);
    else if (hit === "scratchThat") {
      // drop the words back to the previous break or sentence end
      while (out.length && out[out.length - 1] !== BREAK_LINE && out[out.length - 1] !== BREAK_PARA && !/[.!?]$/.test(out[out.length - 1] as string)) out.pop();
    } else if (hit === "pressEnter") pressEnter = true;
    else if (hit === "stopListening") {
      stop = true;
      break;
    }
  }

  const style: CleanupStyle = {
    ...defaultStyle(),
    styling: options.tone ?? "semi-formal",
    structure: options.alwaysLists ? "lists" : "auto",
    context: options.alwaysEmail ? "email" : "general",
    ignoreVoice: options.spokenCommands === false,
    instructions: sanitizeInstructions(options.customInstructions ?? ""),
    spokenBreaks: false, // layout commands were turned into markers above, honouring the per-command switches
    // a short fragment ("yes", a search term) keeps no full stop, as before
    finalMinWords: 3,
    finalMark: options.finalPunctuation !== false,
    removeFillers: options.removeFillers !== false,
  };
  return { text: cleanDictation(out.join(" "), style).replace(/^\n+|\s+$/g, ""), pressEnter, stop };
}

/** The pipeline options a user's settings call for. */
export function pipelineOptionsFrom(s: Settings): PipelineOptions {
  return {
    dictionary: s.dictionary,
    commands: s.commands,
    tone: s.tone,
    spokenCommands: s.spokenCommands,
    customInstructions: s.instructions,
    alwaysLists: s.alwaysLists,
    alwaysEmail: s.alwaysEmail,
  };
}
