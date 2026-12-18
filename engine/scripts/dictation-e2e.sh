#!/usr/bin/env bash
# End-to-end dictation in an isolated, invisible agent (xvfb, own HOME and instance): a Tk text box has focus, the clip
# is the microphone, `voicio start`/`stop` stand in for the shortcut, and the text the agent types into the box is printed.
#   engine/scripts/dictation-e2e.sh SPEECH.wav [speech_pack]      (needs the release build and the models)
set -euo pipefail
WAV=$(realpath "$1"); PACK=${2:-parakeet-v3}
BIN=$(cd "$(dirname "$0")/.." && pwd)/target/release/voicio
T=$(mktemp -d); PID=
trap '[ -n "$PID" ] && kill -- -"$PID" 2>/dev/null; rm -rf "$T"' EXIT
mkdir -p "$T/home/.config/voicio"
printf 'onboarded = true\ntier = "lite"\nspeech_pack = "%s"\ncleanup = false\ncheck_updates = false\n' "$PACK" > "$T/home/.config/voicio/config.toml"
cat > "$T/box.py" <<'PY'
import tkinter as t, sys
r = t.Tk(); r.geometry("500x120+10+10"); e = t.Entry(r, width=60); e.pack(); e.focus_force()
def poll():
    open(sys.argv[1], "w").write(e.get()); r.after(100, poll)
poll(); r.mainloop()
PY
E=(env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u XDG_CURRENT_DESKTOP -u XDG_SESSION_TYPE HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" XDG_DATA_HOME="$T/home/.local/share" VOICIO_INSTANCE="dict-e2e-$$")
setsid dbus-run-session -- xvfb-run -a bash -c '
  echo "$DISPLAY" > "$0/display"; python3 -I "$0/box.py" "$0/typed.txt" & sleep 1; WID=$(xdotool search --sync --name "" 2>/dev/null | tail -1); xdotool windowfocus "$WID" 2>&1 | head -2; xdotool getwindowfocus 2>&1
  exec "${@}"' "$T" "${E[@]}" VOICIO_MODELS="${VOICIO_MODELS:-$HOME/.cache/voicio}" "$BIN" run --input-wav "$WAV" > "$T/agent.log" 2>&1 &
PID=$!
for _ in $(seq 100); do "${E[@]}" "$BIN" status >/dev/null 2>&1 && break; sleep 0.2; done
"${E[@]}" "$BIN" start >/dev/null
sleep "$(python3 -c "import wave,sys;w=wave.open(sys.argv[1]);print(w.getnframes()/w.getframerate()+1)" "$WAV")"
echo "focus before stop: $(DISPLAY=$(cat "$T/display" 2>/dev/null) xdotool getwindowfocus getwindowname 2>&1)"
"${E[@]}" "$BIN" stop >/dev/null
for _ in $(seq 300); do [ -s "$T/typed.txt" ] && break; sleep 0.2; done; sleep 1
echo "typed: $(cat "$T/typed.txt" 2>/dev/null)"
echo "--- agent log"; grep -v xkbcommon "$T/agent.log" | tail -8
[ -s "$T/typed.txt" ] || { grep -v xkbcommon "$T/agent.log" | tail -20; exit 1; }
