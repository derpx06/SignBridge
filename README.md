# Voicio

Private, on-device dictation. Hold a key (desktop), the bubble (Android) or a shortcut (Chrome), speak, and cleaned-up
text is typed into whatever field you are in. Speech recognition and cleanup run on your own device; nothing leaves it
unless you add your own key for an optional cloud provider.

## Platforms

- **Linux desktop + GNOME extension** (`engine/`, `gnome-extension/`): F9 to talk, a small capsule shows what it hears.
  Install: download `voicio-<version>-linux-x86_64.tar.gz` from Releases, unpack, run `./install.sh`.
- **Android** (`app/`, `core/`): a floating bubble over any text field, or the Voicio Keyboard (no accessibility
  permission needed). Android 10+, arm64.
- **Chrome** (`extension/`): Alt+Shift+V in any text field; recognition runs inside the browser. See `extension/README.md`.
- Windows and macOS: in progress, see `RELEASING.md` for the current support status.

Meeting notes on every platform: the desktop app writes down your microphone as "You" and the call it plays with
speaker numbers; Chrome does the same for a call in a tab (Alt+Shift+M); Android writes down the room with times.
Only the text is kept.

Accuracy, measured on this laptop's CPU (`docs/benchmarks.md`): 1.97 % word error rate on clean speech and 3.08 %
averaged over real cafe, street, station and home noise down to 0 dB with the Quality pack; 2.37 % / 4.13 % with Lite,
which decodes a 5-second sentence in about 0.14 s.

## Build and test

Commands, architecture and invariants are in [`AGENTS.md`](AGENTS.md); release steps in [`RELEASING.md`](RELEASING.md).

```bash
cd engine && cargo test --release --workspace                      # desktop
./gradlew :core:test :app:testDebugUnitTest :app:assembleDebug      # Android (JDK 17)
cd extension && pnpm install && pnpm test && pnpm build            # Chrome
```

## Privacy and licence

[`PRIVACY.md`](PRIVACY.md): no accounts, analytics or telemetry; audio is never written to disk.
GPL-3.0-or-later ([`LICENSE`](LICENSE)); third-party notices in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
