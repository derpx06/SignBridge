#!/usr/bin/env bash
# End-to-end meeting notes in an isolated, invisible agent (xvfb, own HOME and instance): plays MIC.wav as
# the microphone and SYSTEM.wav as the call audio, records a meeting, stops it and prints the saved notes.
#   engine/scripts/meeting-e2e.sh MIC.wav SYSTEM.wav [seconds]      (needs release builds and the models)
set -euo pipefail
MIC=$(realpath "$1"); SYS=$(realpath "$2"); SECS=${3:-$(( $(stat -c %s "$1") / 32000 + 3 ))}
BIN=$(cd "$(dirname "$0")/.." && pwd)/target/release/voicio
MODELS=${VOICIO_MODELS:-$HOME/.cache/voicio}
T=$(mktemp -d); PID=
# The agent runs in its own process group (xvfb-run, Xvfb, agent, worker): cleanup ends all of them.
trap '[ -n "$PID" ] && kill -- -"$PID" 2>/dev/null; rm -rf "$T"' EXIT
mkdir -p "$T/home/.config/voicio" "$T/out"
printf 'onboarded = true\ntier = "lite"\nspeech_pack = "%s"\ncleanup = false\ncheck_updates = false\n' "${SPEECH_PACK:-parakeet-v3}" > "$T/home/.config/voicio/config.toml"
E=(env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u XDG_CURRENT_DESKTOP -u XDG_SESSION_TYPE HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" XDG_DATA_HOME="$T/home/.local/share" VOICIO_INSTANCE="meet-e2e-$$")
setsid "${E[@]}" VOICIO_MODELS="$MODELS" VOICIO_MEETINGS_DIR="$T/out" VOICIO_MEETING_SYSTEM_WAV="$SYS" dbus-run-session -- xvfb-run -a "$BIN" run --input-wav "$MIC" > "$T/agent.log" 2>&1 &
PID=$!
for _ in $(seq 50); do "${E[@]}" "$BIN" status >/dev/null 2>&1 && break; sleep 0.2; done
"${E[@]}" "$BIN" meeting >/dev/null
sleep "$SECS"
"${E[@]}" "$BIN" meeting >/dev/null
for _ in $(seq 300); do ls "$T"/out/*.md >/dev/null 2>&1 && break; sleep 0.2; done
cat "$T"/out/*.md || { echo "no notes saved"; grep -v xkbcommon "$T/agent.log"; exit 1; }
