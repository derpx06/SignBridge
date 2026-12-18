#!/usr/bin/env bash
# Builds ONE release archive of the whole Voicio pipeline for Linux:
#   dist/voicio-<version>-linux-x86_64.tar.gz  (+ .sha256)
# containing the agent, the model worker (voice detection + speech + cleanup), the GNOME extension,
# the launcher entry and an installer that needs no compiler. Models are checksum-pinned and either
# bundled (--with-models DIR, for offline installs) or downloaded by the installer.
#   package-release.sh [--with-models DIR]
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
WITH_MODELS=""
if [ "${1:-}" = "--with-models" ]; then WITH_MODELS=${2:?--with-models needs the models folder}; fi

for doc in LICENSE PRIVACY.md; do
  [ -f "$ROOT/$doc" ] || { echo "missing $ROOT/$doc: the release must ship it"; exit 1; }
done

VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$ROOT/engine/crates/app/Cargo.toml" | head -1)
# One version everywhere: workspace, app crate, GNOME extension, AppStream release.
EXT_DIR=$ROOT/gnome-extension/voicio@derpx06.github.io
V_WS=$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$ROOT/engine/Cargo.toml" | head -1)
V_EXT=$(sed -n 's/.*"version-name" *: *"\([^"]*\)".*/\1/p' "$EXT_DIR/metadata.json")
V_META=$(sed -n 's/.*<release version="\([^"]*\)".*/\1/p' "$ROOT/engine/crates/app/io.github.voicio.Voicio.metainfo.xml" | head -1)
if [ -z "$VERSION" ] || [ "$VERSION" != "$V_WS" ] || [ "$VERSION" != "$V_EXT" ] || [ "$VERSION" != "$V_META" ]; then
  echo "version mismatch: app crate=$VERSION workspace=$V_WS gnome-extension=$V_EXT metainfo=$V_META"; exit 1
fi
NAME=voicio-$VERSION-linux-$(uname -m)
OUT=$ROOT/dist/$NAME

(cd "$ROOT/engine" && cargo build --release --locked --workspace)

mkdir -p "$ROOT/dist"
rm -rf "$OUT" "$OUT.tar.gz" "$OUT.tar.gz.sha256" "$ROOT"/dist/voicio-0.1.0*
mkdir -p "$OUT/bin" "$OUT/share"
for bin in voicio voicio-engine; do
  install -m755 "$ROOT/engine/target/release/$bin" "$OUT/bin/$bin"
  strip --strip-unneeded "$OUT/bin/$bin" 2>/dev/null || true
done
cp "$ROOT/engine/crates/app/io.github.voicio.Voicio.desktop" "$OUT/share/"
cp "$ROOT/engine/crates/app/ui/voicio.svg" "$OUT/share/"
cp "$ROOT/engine/crates/app/io.github.voicio.Voicio.metainfo.xml" "$OUT/share/"
# Raster icons for launchers that ignore SVG.
if command -v rsvg-convert >/dev/null; then
  for n in 48 128 256 512; do
    mkdir -p "$OUT/share/icons/hicolor/${n}x${n}/apps"
    rsvg-convert -w $n -h $n "$ROOT/engine/crates/app/ui/voicio.svg" -o "$OUT/share/icons/hicolor/${n}x${n}/apps/io.github.voicio.Voicio.png"
  done
elif command -v magick >/dev/null; then
  for n in 48 128 256 512; do
    mkdir -p "$OUT/share/icons/hicolor/${n}x${n}/apps"
    magick -background none -density 384 "$ROOT/engine/crates/app/ui/voicio.svg" -resize ${n}x${n} "$OUT/share/icons/hicolor/${n}x${n}/apps/io.github.voicio.Voicio.png"
  done
else
  echo "note: no rsvg-convert or magick, shipping the SVG icon only"
fi
# Compile the extension's settings schema so the archive works without glib-compile-schemas.
if command -v glib-compile-schemas >/dev/null; then glib-compile-schemas "$EXT_DIR/schemas"; fi
[ -f "$EXT_DIR/schemas/gschemas.compiled" ] || { echo "missing gschemas.compiled"; exit 1; }
# A syntax error here silently disables the shortcut and typing at the next login, so refuse to ship one.
if command -v node >/dev/null; then
  cp "$ROOT/gnome-extension/voicio@derpx06.github.io/extension.js" "$OUT/extension-check.mjs"
  node --check "$OUT/extension-check.mjs" || { echo "extension.js has a syntax error"; exit 1; }
  rm -f "$OUT/extension-check.mjs"
fi
cp -r "$ROOT/gnome-extension/voicio@derpx06.github.io" "$OUT/share/"
cp "$ROOT/THIRD_PARTY_NOTICES.md" "$ROOT/LICENSE" "$ROOT/PRIVACY.md" "$OUT/"
install -m755 "$ROOT/engine/scripts/release/install.sh" "$OUT/install.sh"
cp "$ROOT/engine/scripts/release/README.txt" "$OUT/README.txt"
if [ -n "$WITH_MODELS" ]; then
  mkdir -p "$OUT/models"
  cp -r "$WITH_MODELS"/. "$OUT/models/"
fi

(cd "$ROOT/dist" && tar -czf "$NAME.tar.gz" "$NAME" && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
echo "built $ROOT/dist/$NAME.tar.gz ($(du -h "$ROOT/dist/$NAME.tar.gz" | cut -f1))"
