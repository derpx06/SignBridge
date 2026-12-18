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
