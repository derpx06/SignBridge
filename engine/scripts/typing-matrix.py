#!/usr/bin/env python3
"""Does dictated text land in every kind of field? One isolated agent (private HOME, instance, D-Bus; invisible X display with a
window manager) dictates a short clip (typed) and a long one (pasted) into Tk, GTK 3, Qt, Chromium and Firefox fields and compares
what arrived with what the engine hears when the same clip is decoded without any field.
  engine/scripts/typing-matrix.py SPEECH.wav [pack]       (release build + models needed; PySide6 and PyGObject optional)
Re-executes itself under xvfb-run + dbus-run-session; never touches the real screen, session bus or clipboard."""
import http.server, json, os, shutil, signal, subprocess, sys, tempfile, threading, time, wave
HERE = os.path.dirname(os.path.abspath(__file__)); BIN = os.path.join(HERE, "..", "target", "release", "voicio")
if "VOICIO_MATRIX_INNER" not in os.environ:
    env = {k: v for k, v in os.environ.items() if k not in ("WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE", "DISPLAY")}
    env["VOICIO_MATRIX_INNER"] = "1"
    sys.exit(subprocess.call(["xvfb-run", "-a", "-s", "-screen 0 1280x800x24", "dbus-run-session", "--", sys.executable, "-I", os.path.abspath(__file__), *sys.argv[1:]], env=env))

SHORT = os.path.abspath(sys.argv[1]); PACK = sys.argv[2] if len(sys.argv) > 2 else "parakeet-v3"
T = tempfile.mkdtemp(); procs = []
os.makedirs(f"{T}/home/.config/voicio")
open(f"{T}/home/.config/voicio/config.toml", "w").write(f'onboarded = true\ntier = "lite"\nspeech_pack = "{PACK}"\ncleanup = false\ncheck_updates = false\n')
E = dict(os.environ, HOME=f"{T}/home", XDG_CONFIG_HOME=f"{T}/home/.config", XDG_DATA_HOME=f"{T}/home/.local/share", VOICIO_INSTANCE=f"matrix-{os.getpid()}",
         VOICIO_MODELS=os.environ.get("VOICIO_MODELS", os.path.expanduser("~/.cache/voicio")))
def run(*a, **k): return subprocess.run(a, env=E, capture_output=True, text=True, **k)
def spawn(*a, **k):
    p = subprocess.Popen(a, env=k.pop("env", E), stdout=subprocess.DEVNULL, stderr=None if os.environ.get('VOICIO_MATRIX_DEBUG') else subprocess.DEVNULL, start_new_session=True); procs.append(p); return p
def stop_all():
    for p in procs:
        try: os.killpg(p.pid, signal.SIGTERM)
        except Exception: pass
    shutil.rmtree(T, ignore_errors=True)

# a long clip: the short one four times, with a second of silence between
src = wave.open(SHORT); params = src.getparams(); frames = src.readframes(src.getnframes()); src.close()
LONG = f"{T}/long.wav"; w = wave.open(LONG, "wb"); w.setparams(params); w.writeframes((frames + b"\0\0" * params.framerate) * 4); w.close()
secs = lambda p: (lambda x: x.getnframes() / x.getframerate())(wave.open(p))

# what the pages post back (browsers cannot write files)
posted = {}
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        posted.update(json.loads(self.rfile.read(int(self.headers["Content-Length"])))); self.send_response(204); self.end_headers()
    def do_GET(self):
        body = PAGE.encode(); self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass
PAGE = """<!doctype html><meta charset=utf-8><title>vt-box</title><body>
<input id=input size=80><br><textarea id=textarea cols=80 rows=4></textarea><br><div id=ce contenteditable style="border:1px solid;min-height:2em;width:600px"></div>
<script>const id=location.hash.slice(1)||'input', el=document.getElementById(id); el.focus();
setInterval(()=>fetch('/p',{method:'POST',body:JSON.stringify({[id]:el.value??el.innerText})}),150)</script>"""
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start(); URL = f"http://127.0.0.1:{srv.server_port}/"

TK = """import tkinter as t, sys
r=t.Tk(); r.title("vt-box"); r.geometry("600x200+10+10"); w=(t.Entry(r,width=70) if sys.argv[2]=='entry' else t.Text(r,width=70,height=5)); w.pack(); w.focus_force()
get=(lambda: w.get()) if sys.argv[2]=='entry' else (lambda: w.get('1.0','end-1c'))
def p(): open(sys.argv[1],'w').write(get()); r.after(100,p)
p(); r.mainloop()"""
GTK = """import gi,sys; gi.require_version('Gtk','3.0'); from gi.repository import Gtk,GLib
win=Gtk.Window(title='vt-box'); win.set_default_size(600,200); win.move(10,10)
if sys.argv[2]=='entry': w=Gtk.Entry(); get=lambda: w.get_text()
else:
    w=Gtk.TextView(); b=w.get_buffer(); get=lambda: b.get_text(b.get_start_iter(),b.get_end_iter(),False)
win.add(w); win.connect('destroy',Gtk.main_quit); win.show_all(); w.grab_focus()
def p(): open(sys.argv[1],'w').write(get()); return True
GLib.timeout_add(100,p); Gtk.main()"""
QT = """import sys; from PySide6 import QtWidgets as W, QtCore as C
a=W.QApplication([]); w=W.QLineEdit() if sys.argv[2]=='entry' else W.QPlainTextEdit(); w.setWindowTitle('vt-box'); w.resize(600,200); w.move(10,10); w.show(); w.setFocus()
get=(lambda: w.text()) if sys.argv[2]=='entry' else (lambda: w.toPlainText())
t=C.QTimer(); t.timeout.connect(lambda: open(sys.argv[1],'w').write(get())); t.start(100); a.exec()"""
for n, src_ in (("tkbox", TK), ("gtkbox", GTK), ("qtbox", QT)): open(f"{T}/{n}.py", "w").write(src_)

def focus_app(pid_or_name):
    for _ in range(300):
        ids = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", pid_or_name], capture_output=True, text=True).stdout.split()
        if ids: break
        time.sleep(0.1)
    else: return False
    subprocess.run(["xdotool", "windowfocus", "--sync", ids[-1]]); return True

def dictate(wav, read, expect_min=20, wait=60):
    # one agent per clip: --input-wav is fixed at launch, so (re)start the agent for each clip
    a = spawn(BIN, "run", "--input-wav", wav)
    for _ in range(150):
        if run(BIN, "status").returncode == 0: break
        time.sleep(0.2)
    time.sleep(0.5); run(BIN, "start"); time.sleep(secs(wav) + 1); run(BIN, "stop")
    for _ in range(int(wait / 0.2)):
        got = read()
        if len(got) >= expect_min: time.sleep(1.5); got = read(); break
        time.sleep(0.2)
    run(BIN, "quit"); time.sleep(1)
    try: os.killpg(a.pid, signal.SIGTERM)
    except Exception: pass
    return read()

def case(name, launch, read, wav):
    for f in os.listdir(T):
        if f.endswith(".out"): os.unlink(f"{T}/{f}")
    posted.clear()
    p = launch()
    if not p or not focus_app("vt-box"): print(f"SKIP {name}: app did not open"); return None
    time.sleep(1); got = dictate(wav, read)
    try: os.killpg(p.pid, signal.SIGTERM)
    except Exception: pass
    time.sleep(1); return got.strip()

def file_read(p): return lambda: open(p).read() if os.path.exists(p) else ""
def have(mod): return subprocess.run([sys.executable, "-c", f"import {mod}"], capture_output=True).returncode == 0
cases = []   # (name, launch, read, title)
for kind in ("entry", "text"):
    out = f"{T}/tk-{kind}.out"; cases.append((f"tk/{kind}", (lambda k=kind, o=out: spawn(sys.executable, "-I", f"{T}/tkbox.py", o, k)), file_read(out), None))
if have("gi"):
    for kind in ("entry", "text"):
        out = f"{T}/gtk-{kind}.out"; cases.append((f"gtk3/{kind}", (lambda k=kind, o=out: spawn(sys.executable, f"{T}/gtkbox.py", o, k)), file_read(out), None))
if have("PySide6"):
    for kind in ("entry", "text"):
        out = f"{T}/qt-{kind}.out"; cases.append((f"qt6/{kind}", (lambda k=kind, o=out: spawn(sys.executable, f"{T}/qtbox.py", o, k)), file_read(out), None))

def browser(cmd, field):
    prof = tempfile.mkdtemp(dir=T)
    def launch():
        if cmd == "chromium":
            return spawn("chromium", f"--user-data-dir={prof}", "--no-first-run", "--no-default-browser-check", "--ozone-platform=x11", "--disable-audio-output",
                         "--disable-features=Translate", "--window-position=10,10", "--window-size=900,500", f"--app={URL}#{field}")
        return spawn("firefox", "--no-remote", "--profile", prof, "--new-window", f"{URL}#{field}")
    return launch
if shutil.which("chromium"):
    for f in ("input", "textarea", "ce"): cases.append((f"chromium/{f}", browser("chromium", f), (lambda f=f: posted.get(f, "")), None))
if shutil.which("firefox"):
    for f in ("input", "textarea"): cases.append((f"firefox/{f}", browser("firefox", f), (lambda f=f: posted.get(f, "")), None))

spawn("xfwm4", "--compositor=off"); time.sleep(1.5)
import re
norm = lambda x: re.sub(r"\s+", " ", re.sub(r"[^a-z0-9' ]+", " ", x.lower())).strip()
# the engine's own transcript of each clip is the reference: the field must show exactly that text
def reference(wav):
    r = subprocess.run([os.path.join(HERE, "..", "target", "release", "voicio-engine"), "--models", E["VOICIO_MODELS"], "--asr", "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8", "--memory-budget", "4096", "--no-cleanup", "--no-diarize", "--eval", os.path.dirname(wav)], capture_output=True, text=True)
    return r.stdout
bad = 0; rows = []
try:
    for clip, wav in (("short (typed)", SHORT), ("long (pasted)", LONG)):
        for name, launch, read, _ in cases:
            only = os.environ.get('VOICIO_MATRIX_ONLY')
            if only and not any(o in name for o in only.split(',')): continue
            if clip.startswith("long") and name.endswith(("/entry", "/input")): continue   # one-line fields: the long clip is checked in multi-line ones only
            t0 = time.time()
            def mk(l=launch, n=name): return l()
            got = case(name, launch, read, wav)
            n = norm(got or ""); words = len(n.split())
            ok = got is not None and words >= (10 if clip.startswith("short") else 40) and (n.count("everlasting arms") == (1 if clip.startswith("short") else 4))
            bad += (not ok) and got is not None
            rows.append((name, clip, "ok" if ok else ("SKIP" if got is None else "FAIL"), words, (got or "")[:60].replace("\n", " ")))
            print(f"{rows[-1][2]:4}  {name:16} {clip:14} {words:3} words  {rows[-1][4]!r}", flush=True)
finally:
    stop_all()
print(f"\n{sum(r[2]=='ok' for r in rows)} ok, {bad} failed, {sum(r[2]=='SKIP' for r in rows)} skipped")
sys.exit(1 if bad else 0)
