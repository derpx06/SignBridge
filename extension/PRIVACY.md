# Voicio for Chrome: privacy policy

The full policy for all Voicio apps is at https://github.com/derpx06/voicio/blob/main/PRIVACY.md. This page covers the Chrome extension.

- Speech is recognised on your computer, inside Chrome, by default. Audio is recorded only while you are dictating, kept in memory and never stored.
- Audio goes to a cloud provider only if you add your own API key and turn that provider on (see below).
- Recognised text is inserted into the page you are on. Voicio does not read, store or send page content.
- With cloud off, the only network request is the one-time download of the speech model from huggingface.co (checked against a fixed SHA-256). No analytics, no accounts, no telemetry.
- Settings (shortcut mode, site rules, word list, capsule position and theme, writing style) are stored with Chrome sync storage. The last transcript is kept in session storage and is cleared when the browser closes.
- Password and credit-card fields are never dictated into. If you change fields while dictating, or a page refuses typed text, Voicio copies the text to your clipboard instead of typing it somewhere else.
- History is off by default. If you choose a retention (1, 7 or 30 days) the text of your dictations (never audio) is kept in `chrome.storage.local` on this computer only, is not synced, and is deleted when it ages out or when you press Delete. Turning history off deletes it.
- The optional in-page key, pill theme, tone and custom instructions are settings stored with Chrome sync storage; custom instructions are applied on your computer as text rules and are never sent anywhere.

Permissions: `storage` (settings), `contextMenus` ("Dictate here"), `offscreen` (microphone and model run in a hidden page), `activeTab` and `scripting` (show the capsule and insert text in the tab you act on), `clipboardWrite` (Copy button). Access to specific sites is requested per site, only when you choose "Allow" for a site or "Works on every website".

## Optional cloud speech (off by default)

If you turn on "Cloud (optional)" in Settings, each dictation's audio is sent to the provider you chose (one of 16: OpenAI `api.openai.com`, Groq `api.groq.com`, Google Gemini `generativelanguage.googleapis.com`, Deepgram `api.deepgram.com`, ElevenLabs `api.elevenlabs.io`, Mistral `api.mistral.ai`, AssemblyAI `api.assemblyai.com`, Azure Speech `<region>.api.cognitive.microsoft.com`, Sarvam `api.sarvam.ai`, Soniox `api.soniox.com`, Speechmatics `eu1.asr.api.speechmatics.com`, Together `api.together.ai`, Lemonfox `api.lemonfox.ai` / `eu-api.lemonfox.ai`, Cartesia `api.cartesia.ai`, OpenRouter `openrouter.ai`), using your own API key, under that provider's terms. You agree per provider, and Chrome asks for access to that one site. Saving a key sends one second of silence to the provider to check that it works. The key is kept in local extension storage only (not synced) and is never logged. Providers that stream ask for a short-lived token with your key and then receive the audio live over a secure WebSocket. If the provider fails, the on-device result is used. Dictation state (never your key) is kept in session storage while a recording is running. With cloud off, no audio leaves your computer.
