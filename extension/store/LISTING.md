# Chrome Web Store listing

**Name:** Voicio for Chrome
**Summary (132 max):** Private voice dictation. Speak and it types into any text field. Recognises speech on your computer, works offline.

**Description**
Voicio turns your voice into text in any web page. Speech is recognised on your own computer by default.

- Press Alt+Shift+V in a text field, speak, and the words appear as you talk, live inside the pill: hold to talk, tap to toggle, or both
- Speech recognition runs inside Chrome on your own computer: no account, no analytics, no tracking
- Optional: use your own cloud speech provider (16 providers including OpenAI, Groq, Gemini, Deepgram, ElevenLabs, Mistral and AssemblyAI). Audio goes to that provider only if you add your own API key and turn it on
- Works with Wi-Fi off after a one-time model download (about 67 MB, starts by itself after install)
- Voice commands: "new line", "new paragraph", "scratch that", "press enter"
- Your own word list fixes names and jargon ("kube control" becomes "kubectl")
- Writing style: tone (Casual to Formal), lists, email layout and your own short rules, all applied on your computer
- Pill themes (Ember, Midnight, Aurora, Sakura, Mono, Paper, or your own accent colour) with a live preview
- Optional local history of what you dictated (off by default, stays in this browser, deleted after the time you choose)
- Never touches password or card fields, and never types into a different field than the one you started in
- Choose where it works: allow or block individual sites

**Single purpose:** dictate speech into text fields on web pages.

**Permission justifications**
- `offscreen`: record the microphone and run the speech model in a hidden page while dictating.
- `activeTab`, `scripting`: show the recording pill and insert text in the tab where the user pressed the shortcut or used the menu.
- `storage`: save settings, site rules, the word list and, only if the user turns it on, the local history of dictations.
- `contextMenus`: the right-click "Dictate here" item.
- `clipboardWrite`: the Copy button, and copying the text instead of typing it when the field changed mid-dictation or the page refuses typed text (for example Google Docs).
- optional host access (`<all_urls>` in `optional_host_permissions`): requested per site only when the user chooses "Allow" for a site or "Works on every website"; also requested for a single cloud provider origin (below) when the user turns that provider on.

**Remote hosts (CSP `connect-src` and optional host permissions)**
- `huggingface.co`, `*.huggingface.co`, `*.hf.co`: one-time download of the speech model files (Hugging Face serves them through its CDN); each file is checked against a fixed SHA-256. No user data is sent.
- the 16 provider hosts listed in PRIVACY.md (for example `api.openai.com`, `api.groq.com`, `generativelanguage.googleapis.com`): optional bring-your-own-key cloud speech-to-text. Off by default. Contacted only after the user picks that provider, accepts a notice that their audio will be sent to it, grants Chrome's permission for that one origin, and saves their own API key. Then each dictation's audio (16 kHz WAV) is sent to that provider's transcription endpoint with the user's key, and the provider returns text. Saving a key sends one second of silence to check it. No other host is contacted.

**Screenshots (1280x800, from `pnpm shots`):** 1. the pill listening on a web page; 2. text inserted into a field; 3. the toolbar popup; 4. Settings, Dictate tab; 5. Settings, Cloud card (off by default); 6. the welcome page with the model download.

**Data use:** the developer collects no personal data and runs no server. Audio is processed on the device; it is transferred only to the cloud speech provider the user turns on with their own key, solely to transcribe it. Not sold, not used for advertising or creditworthiness. Privacy policy: https://github.com/derpx06/voicio/blob/main/PRIVACY.md
