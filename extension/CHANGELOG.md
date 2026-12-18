# Changelog

## 1.1.0

- The pill is the desktop pill: a honeycomb of 37 cells that ripples out from the core with your voice (attack about 8 ms, release about 120 ms), warming / listening / tidying / typed / notice / problem states, live words inside the capsule (each word eases in and settles; text wraps to a second line instead of being cut; Hindi, Arabic and CJK shape correctly), a loudness border glow with an orbiting rim light and onset ripple rings, crisp at any pixel ratio, `prefers-reduced-motion` respected, animation loop runs only while the pill is on screen.
- The pill sits in the browser's top layer (above modals and full-screen players), in its own shadow DOM, never takes focus, and always lives in the top frame even when the field is inside an iframe.
- Themes: Ember, Midnight, Aurora, Sakura, Mono, Paper, Auto and Custom (accent hue, lifted to 4.5:1 contrast), picked in Settings -> Pill with a live preview.
- Shortcut modes with the desktop Trigger rules: Hold to talk, Tap to toggle, Hold or tap. Key repeat is ignored, a release always stops, a lost release is healed on blur / tab switch / click. Optional in-page key.
- Settings now match the desktop app: General, Dictate, Writing style (tone, spoken commands, lists, email, custom instructions), Pill, History, Sites, Words, Models, Cloud, Privacy, About.
- History (off by default, local only, retention 1 / 7 / 30 days, copy and delete). Undo after a dictation.
- Safer insertion: the text goes only into the field dictation started in; if focus moved, or the page refuses typed text (Google Docs), it is copied to the clipboard with a notice. Never inserted twice. React / Vue controlled inputs, contenteditable, inputs in shadow DOM and iframes.
- Models card shows status and size and can re-download or delete a model.
- Crash guard around the pill; strings in one table for translation.
