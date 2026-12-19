// Voicio Dictation: a floating pill at the bottom of the desktop shows what Voicio is doing, and the
// text is typed into the focused field through GNOME's own input method (the path the on-screen
// keyboard uses). All speech processing happens in the local voicio daemon over D-Bus; nothing
// here touches the network.

import Cairo from 'cairo';
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Graphene from 'gi://Graphene';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

import {keyvals, route} from './delivery.js';
import {VoicioIndicator} from './indicator.js';

const BUS_NAME = 'io.github.voicio.Engine';
const OBJECT_PATH = '/io/github/voicio/Engine';
const HOLD_MS = 400; // held longer than this = push-to-talk; shorter = tap to toggle
const MESSAGE_MS = 3500;

const EngineProxy = Gio.DBusProxy.makeProxyWrapper(`
<node>
  <interface name="io.github.voicio.Engine">
    <method name="Start"/>
    <method name="Stop"/>
    <method name="Cancel"/>
    <method name="OpenSettings"/>
    <method name="Attach"/>
    <method name="Attach2"><arg type="b" direction="out"/></method>
    <method name="Attach3"><arg type="b" direction="out"/></method>
    <method name="PillShown"><arg type="b" direction="in"/></method>
    <method name="ShortcutBound"><arg type="b" direction="out"/></method>
    <method name="Shortcut"><arg type="s" direction="out"/></method>
    <method name="FallbackBound"><arg type="b" direction="in"/></method>
    <signal name="ShortcutChanged"><arg type="s"/></signal>
    <method name="Detach"/>
    <method name="TypingFailed"><arg type="s" direction="in"/></method>
    <method name="Status">
      <arg type="s" direction="out"/><arg type="d" direction="out"/>
      <arg type="d" direction="out"/><arg type="s" direction="out"/>
    </method>
    <signal name="Preview"><arg type="s"/></signal>
    <signal name="Done"><arg type="s"/></signal>
    <signal name="StateChanged"><arg type="s"/></signal>
    <signal name="Level"><arg type="d"/></signal>
    <signal name="Error"><arg type="s"/></signal>
    <method name="GetTheme"><arg type="s" direction="out"/></method>
    <signal name="ThemeChanged"><arg type="s"/></signal>
    <signal name="ThemePreview"/>
    <!-- the panel indicator's menu (agents from before it lack these; calls then fail and are ignored) -->
    <method name="Recent"><arg type="u" direction="in"/><arg type="as" direction="out"/></method>
    <method name="CopyRecent"><arg type="u" direction="in"/></method>
    <method name="MenuInfo">
      <arg type="b" direction="out"/><arg type="b" direction="out"/><arg type="s" direction="out"/>
      <arg type="s" direction="out"/><arg type="s" direction="out"/>
    </method>
    <method name="SetPaused"><arg type="b" direction="in"/></method>
    <method name="ToggleMeeting"/>
    <method name="MeetingActive"><arg type="b" direction="out"/></method>
    <method name="CheckUpdates"/>
    <method name="OpenPage"><arg type="s" direction="in"/></method>
    <method name="OpenReleaseNotes"/>
    <method name="Quit"/>
  </interface>
</node>`);

// The floating capsule (Capsule.dc.html) with honeycomb v2 (Honeycomb2.dc.html): an ink capsule,
// 40 px tall, with 37 soft pointy-top hexagons in rings of 1, 6, 12 and 18 (each cell bevelled from
// the top-left, an orange core) and the live words beside it. The same look as the app's own
// overlay: the voice lifts the rings from the centre out (60 ms apart, easing in ~200 ms), room
// noise turns the rim slate, working is an amber sweep on the rim, typed is a lime tick, a problem is
// calm coral. Nothing flashes or shakes. Never reactive and added without grabbing input, so it
// cannot steal focus from the text field being dictated into.
const COMB = 32;                    // the comb's box in px
const S = 92 / 11.6 * 0.32;         // the design's spacing unit at this size
const HEX = 0.9;                    // cell radius in units of S (0.82 in the spec; fuller at 32 px)
const TICK_MS = 16; // 60 fps, only while the capsule is shown (the timer stops when it hides)
const TICK = new Set(['-1,-1', '-1,0', '-1,1', '0,0', '1,-1', '2,-2', '3,-3']);
const DONE_MS = 1200; // the tick holds, then the capsule slips away
// the small-size variant of Honeycomb2 (a 32 px comb): brighter rest, a clear orange core, inner
// rings that swell and warm with the voice, a gentle bevel (the same numbers as the app's painter)
const REST = [1, 0.86, 0.68, 0.5];
const VOICE = [1, 1, 0.97, 0.9];
const REST_K = [1.12, 0.9, 0.86, 0.84];
const VOICE_K = [1.3, 1.1, 1.06, 1.02];
// Reactivity (the same numbers as pill/model.rs): the voice is levelled against the room, attacks in
// ~8 ms, and a ripple leaves the core: ring g follows RING_DELAY later, each cell a little off-beat.
const RING_DELAY = 0.035;
const LIFT_UP = 0.018, LIFT_DOWN = 0.09;
// A live word's look `age` seconds after it appeared: [opacity, rise in px, dim 0..bright 1]; the same
// curves as pill/overlay.rs `word_look`.
const wordLook = (age, revised) => {
    const t = Math.max(0, Math.min(1, age / 0.34)), e = 1 - Math.pow(1 - t, 3);
    const bright = Math.max(0, Math.min(1, age / 1.1));
    return revised ? [0.4 + 0.6 * e, 0, bright] : [e, 4 * (1 - e), bright];
};
const MODE_BLEND = 0.22; // seconds to cross-fade between two looks (no pops)
const rgb = h => [(h >> 16 & 255) / 255, (h >> 8 & 255) / 255, (h & 255) / 255];
const mixc = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
const bevel = c => [mixc(c, [1, 1, 1], 0.4), c, mixc(c, [0, 0, 0], 0.25)];
const flat = st => [mixc(st[1], st[0], 0.5), st[1], mixc(st[1], st[2], 0.45)];

// The pill's colours (the agent's pill/theme.rs, sent as JSON by GetTheme / ThemeChanged). Ember until the
// agent says otherwise: older agents never do, so they keep this.
const EMBER = {light: false, ink: '#16130f', rim: '#f0e8d6', rimAlpha: 0.16, cream: ['#ffffff', '#f1eadb', '#cdbfa7'],
    core: ['#ffc9aa', '#ff7a45', '#b8380b'], glow: '#f2541b', hush: '#9fb0c2', amber: '#ffc24b', lime: '#b8f06a',
    coral: '#ff6b5b', text: '#efe7d7', hint: '#b3b0a8', amberText: '#ffc24b', limeText: '#b8f06a', coralText: '#ffb3a8'};
const hx = s => rgb(parseInt(s.slice(1), 16));
const ints = s => hx(s).map(v => Math.round(v * 255)).join(', ');

// A rounded pointy-top hexagon of radius R at (x, y), corners cut back by 28 % of R.
const hexPath = (cr, x, y, R) => {
    const pts = [];
    for (let i = 0; i < 6; i++) {
        const a = Math.PI / 180 * (60 * i - 90);
        pts.push([x + R * Math.cos(a), y + R * Math.sin(a)]);
    }
    for (let i = 0; i < 6; i++) {
        const p = pts[i], prev = pts[(i + 5) % 6], next = pts[(i + 1) % 6];
        const a = [p[0] + (prev[0] - p[0]) * 0.28, p[1] + (prev[1] - p[1]) * 0.28];
        const b = [p[0] + (next[0] - p[0]) * 0.28, p[1] + (next[1] - p[1]) * 0.28];
        if (i === 0) cr.moveTo(a[0], a[1]); else cr.lineTo(a[0], a[1]);
        // a quadratic corner as a cubic
        cr.curveTo(a[0] + (p[0] - a[0]) * 2 / 3, a[1] + (p[1] - a[1]) * 2 / 3, b[0] + (p[0] - b[0]) * 2 / 3, b[1] + (p[1] - b[1]) * 2 / 3, b[0], b[1]);
    }
    cr.closePath();
};

// ---- Layout of the live words (a mirror of ui/overlay.rs `split_tokens` / `layout`) ------------------------
const BASE_H = 40, LINE_H = 20, MAX_LINES = 2; // the capsule with one line, what each further line adds
const SPACE_W = 4;                              // a space between words at 14 px
const TEXT_LEFT = 52;                           // the words start this far in from the capsule's left edge
const ROOM = 36;                                // transparent room round the capsule for its light and shadow
const breaksAnywhere = c => {
    const u = c.codePointAt(0);
    return (u >= 0x2E80 && u <= 0x9FFF) || (u >= 0xAC00 && u <= 0xD7AF) || (u >= 0xF900 && u <= 0xFAFF) ||
        (u >= 0xFF00 && u <= 0xFFEF) || (u >= 0x0E01 && u <= 0x0E7F) || (u >= 0x20000 && u <= 0x2FFFF);
};
const isMark = c => {
    const u = c.codePointAt(0);
    return (u >= 0x300 && u <= 0x36F) || (u >= 0x3099 && u <= 0x309C) || u === 0x0E31 || (u >= 0x0E34 && u <= 0x0E3A) ||
        (u >= 0x0E47 && u <= 0x0E4E) || (u >= 0xFE00 && u <= 0xFE0F);
};
// Words, and pieces of words in scripts written without spaces (so a line of Japanese wraps like a Latin one).
const splitTokens = text => {
    const out = [];
    for (const chunk of text.split(/\s+/).filter(w => w)) {
        let run = '';
        const flush = () => { if (run) out.push({text: run, space: false}); run = ''; };
        for (const c of chunk) {
            if (breaksAnywhere(c)) {
                flush();
                out.push({text: c, space: false});
            } else if (isMark(c) && !run && out.length && !out[out.length - 1].space) {
                out[out.length - 1].text += c;
            } else {
                run += c;
                if ([...run].length >= 28)
                    flush();
            }
        }
        flush();
        if (out.length)
            out[out.length - 1].space = true;
    }
    return out;
};
const isRtl = text => {
    for (const c of text) {
        if (/\p{L}/u.test(c)) {
            const u = c.codePointAt(0);
            return (u >= 0x590 && u <= 0x8FF) || (u >= 0xFB1D && u <= 0xFDFF) || (u >= 0xFE70 && u <= 0xFEFF);
        }
    }
    return false;
};
// Where each word goes ([x, line]), how many lines, the widest line. Nothing is ever cut: a word wider
// than a line gets a line of its own. Right-to-left text keeps its words in reading order, right to left.
const layoutWords = (widths, spaces, maxW, rtl) => {
    const at = [];
    let x = 0, line = 0, widest = 0;
    for (let i = 0; i < widths.length; i++) {
        if (x > 0 && x + widths[i] > maxW + 0.01) {
            line++;
            x = 0;
        }
        at.push([x, line]);
        x += widths[i] + (spaces[i] ? SPACE_W : 0);
        widest = Math.max(widest, x - (spaces[i] ? SPACE_W : 0));
    }
    if (rtl)
        at.forEach((a, i) => { a[0] = widest - (a[0] + widths[i]); });
    return {at, lines: widths.length ? line + 1 : 0, widest};
};

// ---- Colour helpers for the capsule's light (the same recipe as pill/paint.rs) ---------------------------
const toHsl = ([r, g, b]) => {
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2, d = mx - mn;
    if (d < 1e-6)
        return [0, 0, l];
    const s = d / (1 - Math.abs(2 * l - 1));
    const h = mx === r ? ((g - b) / d + 6) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return [h * 60, s, l];
};
const fromHsl = (h, s, l) => {
    const hh = (((h % 360) + 360) % 360) / 60, c = (1 - Math.abs(2 * l - 1)) * s, x = c * (1 - Math.abs(hh % 2 - 1));
    const [r, g, b] = [[c, x, 0], [x, c, 0], [0, c, x], [0, x, c], [x, 0, c], [c, 0, x]][Math.floor(hh) % 6];
    const m = l - c / 2;
    return [r + m, g + m, b + m];
};
// a colour with its hue turned by `deg` and lightened toward white by `lift`
const shifted = (c, deg, lift) => {
    const [h, s, l] = toHsl(c);
    return mixc(fromHsl(h + deg, s, l), [1, 1, 1], lift);
};
const smooth = (a, b, x) => { const t = Math.max(0, Math.min(1, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
// a rounded rectangle path
const roundRect = (cr, x, y, w, h, r) => {
    r = Math.max(0, Math.min(r, w / 2, h / 2));
    cr.newSubPath();
    cr.arc(x + w - r, y + r, r, -Math.PI / 2, 0);
    cr.arc(x + w - r, y + h - r, r, 0, Math.PI / 2);
    cr.arc(x + r, y + h - r, r, Math.PI / 2, Math.PI);
    cr.arc(x + r, y + r, r, Math.PI, 1.5 * Math.PI);
    cr.closePath();
};

const Pill = GObject.registerClass(
class VoicioPill extends St.BoxLayout {
    _init() {
        super._init({style_class: 'voicio-pill', reactive: false, can_focus: false,
            track_hover: false, opacity: 0, visible: false});
        // The capsule's body, light and shadow are drawn by a second actor under this one, with room round it
        // (this one is transparent and only lays out the comb and the words).
        this._back = new St.DrawingArea({reactive: false, can_focus: false, opacity: 0, visible: false});
        this._back.set_pivot_point(0.5, 0.5);
        this._back.connect('repaint', area => this._drawBack(area));
        for (const n of ['opacity', 'visible', 'scale-x', 'scale-y'])
            this.connect(`notify::${n}`, () => this._syncBack());
        this._bw = this._bh = 0;
        this._ph = BASE_H;          // the capsule's eased height
        this._lines = 1;            // the most lines the words (or a message) have needed
        this._rings = [0, 0, 0, 0]; // how far each ring of the comb is lifted by the voice
        this._work = this._fail = this._warn = 0;
        this._ripples = [[9, 0], [9, 0], [9, 0]];
        this._kickPrev = 0;
        // reduced motion follows GNOME's animations switch: no ripples, orbit, drift or sweeps, and no fades
        this._settings = St.Settings.get();
        this._reduced = !this._settings.enable_animations;
        this._reducedId = this._settings.connect('notify::enable-animations', () => { this._reduced = !this._settings.enable_animations; });
        this._lattice = new St.DrawingArea({style_class: 'voicio-lattice', width: COMB, height: COMB, y_align: Clutter.ActorAlign.CENTER});
        this._lattice.connect('repaint', area => this._draw(area));
        this._cells = [];
        for (let r = -3; r <= 3; r++) {
            for (let q = -3; q <= 3; q++) {
                const ring = Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r));
                if (ring > 3)
                    continue;
                const x = S * Math.sqrt(3) * (q + r / 2), y = S * 1.5 * r;
                this._cells.push({x, y, ring, angle: Math.atan2(y, x), tick: TICK.has(`${q},${r}`)});
            }
        }
        this._lift = new Array(this._cells.length).fill(0);   // each cell's lift by the voice, 0..1
        this._cells.forEach((c, i) => { c.i = i; c.jit = ((i * 37) % 11) / 11 * 0.02; });
        this._hist = [];
        this._slow = 0;
        this._kick = 0;   // a loud onset, fading in ~150 ms
        this._prev = 'listening';
        this._mix = 1;
        this.add_child(this._lattice);
        // Live words: one label per word inside a clipped viewport, so each word can ease in, the line can
        // glide, and the caret can follow. Messages (captions, errors) use the plain label below.
        this._viewport = new St.Widget({clip_to_allocation: true, y_align: Clutter.ActorAlign.CENTER, height: 2 * LINE_H, width: 0, visible: false});
        this._row = new St.Widget({});
        this._viewport.add_child(this._row);
        this._caret = new St.Widget({style: 'background-color: #f2541b; border-radius: 1px;', width: 2, height: 15});
        this._viewport.add_child(this._caret);
        this._fade = new St.Widget({width: 22, height: 2 * LINE_H, visible: false,
            style: 'background-gradient-direction: horizontal; background-gradient-start: #16130f; background-gradient-end: rgba(22, 19, 15, 0);'});
        this._viewport.add_child(this._fade);
        this.add_child(this._viewport);
        this._words = [];      // {actor, text, born, revised, shade}
        this._vw = 0;          // the viewport's eased width
        this._scroll = 0;
        this._vscroll = 0;     // the block's eased scroll in lines (past two)
        this._caretX = 0;      // the caret's eased position
        this._caretY = 0;
        this._label = new St.Label({style_class: 'voicio-text', y_align: Clutter.ActorAlign.CENTER});
        this._label.clutter_text.set_ellipsize(3 /* Pango.EllipsizeMode.END: only a very long message is cut */);
        this.add_child(this._label);
        // An action is only ever a hint: the capsule never takes focus or clicks.
        this._hint = new St.Label({style_class: 'voicio-hint', y_align: Clutter.ActorAlign.CENTER, visible: false});
        this.add_child(this._hint);
        this._db = -50;
        this._have = false;
        this._live = 0;
        this._noise = 0;  // the room's loudness, smoothed, for the grey rim
        this._resetLevel();
        this._done = 0;
        this._mode = 'listening';
        this._phase = 0;
        this._timer = 0;
        this._hideTimer = 0;
        this._ackTimer = 0;
        this.onShown = null; // called with true when the capsule is really on screen (mapped, opacity > 0)
        this.setTheme(EMBER);
        this._paint();
    }

    // Recolours the capsule, its words and its cells (the cells read `_st` every frame).
    setTheme(pal) {
        this._pal = pal;
        this._st = {core: pal.core.map(hx), cream: flat(pal.cream.map(hx)), amber: bevel(hx(pal.amber)), lime: bevel(hx(pal.lime)),
            coral: bevel(hx(pal.coral)), slate: bevel(hx(pal.hush))};
        this._bright = hx(pal.text).map(v => v * 255);
        this._dim = mixc(hx(pal.text), hx(pal.ink), 0.3).map(v => v * 255);
        // the capsule's colours for the Cairo painter; the pill itself stays transparent (stylesheet.css)
        this._c = {ink: hx(pal.ink), rim: hx(pal.rim), glow: hx(pal.glow), amber: hx(pal.amber), lime: hx(pal.lime),
            coral: hx(pal.coral), shadow: hx(pal.light ? '#000000' : '#16130f')};
        this.set_style('');
        this._caret.set_style(`background-color: ${pal.glow}; border-radius: 1px;`);
        this._fade.set_style(`background-gradient-direction: horizontal; background-gradient-start: ${pal.ink}; background-gradient-end: rgba(${ints(pal.ink)}, 0);`);
        this._hint.set_style(`color: ${pal.hint};`);
        for (const w of this._words)
            w.shade = -1;
        this._tint();
        this._paint();
    }

    // The words' colour follows the look: calm text, amber while tidying, lime once typed, coral for a problem.
    _tint() {
        const p = this._pal, m = this._mode;
        const c = m === 'finishing' || m === 'warn' ? p.amberText : m === 'done' ? p.limeText : m === 'error' ? p.coralText : p.text;
        this._label.set_style(`color: ${c};`);
    }

    // Where the pill goes: bottom-centre of the monitor the user is working on, growing upward. Its size and
    // position are whole pixels (a fractional one would blur its edge and its text).
    _place() {
        // Anything that stacks above us (another extension's chrome, a window's shell overlay) would
        // hide the capsule, so every placement puts it back on top. Not on the lock screen.
        this.raise_();
        const monitor = Main.layoutManager.monitors[global.display.get_current_monitor()] ??
            Main.layoutManager.primaryMonitor;
        this.set_width(-1);
        const width = Math.ceil(this.get_preferred_width(-1)[1]);
        const height = Math.round(this._ph);
        this.set_size(width, height);
        const x = Math.round(monitor.x + (monitor.width - width) / 2);
        const y = Math.round(monitor.y + monitor.height - BASE_H - Math.max(64, monitor.height * 0.07) - (height - BASE_H));
        this.set_position(x, y);
        if (width !== this._bw || height !== this._bh) {
            this._bw = width;
            this._bh = height;
            this._back.set_size(width + 2 * ROOM, height + 2 * ROOM);
            this._back.queue_repaint();
        }
        this._back.set_position(x - ROOM, y - ROOM);
        this._syncBack();
    }

    // The body actor follows the pill's visibility, fade and scale (it is a separate actor under it).
    _syncBack() {
        const b = this._back;
        if (!b)
            return;
        b.visible = this.visible;
        b.opacity = this.opacity;
        b.set_scale(this.scale_x, this.scale_y);
    }

    raise_() {
        if (Main.sessionMode.isLocked)
            return;
        const parent = this.get_parent();
        parent?.set_child_above_sibling(this._back, null);
        parent?.set_child_above_sibling(this, null);
    }

    _setHint(text) {
        this._hint.text = text;
        this._hint.visible = !!text;
    }

    show_(mode, text, hint = '') {
        this._cancelHide();
        for (const c of ['listening', 'finishing', 'error', 'done', 'warn'])
            this.remove_style_pseudo_class(c);
        this.add_style_pseudo_class(mode);
        this._setMode(mode);
        this._label.text = text;
        this._label.visible = !!text;
        this._setHint(hint);
        // a message reads from its start; live words keep their newest end
        this._clearWords();
        this._fitLabel();
        this._startTimer();
        if (!this.visible) {
            this.visible = true;
            this.opacity = 0;
        }
        this._place();
        const w = global.display.focus_window;
        console.log(`Voicio pill: show ${mode} monitor ${global.display.get_current_monitor()}/${Main.layoutManager.monitors.length} ` +
            `at ${this.x},${this.y} size ${this.width}x${this.height} visible ${this.visible} ` +
            `app ${w?.get_wm_class()} fullscreen ${w?.is_fullscreen()} wayland ${w?.get_client_type() === 0}`);
        this.remove_all_transitions();
        if (this.opacity < 255 && !this._reduced) {
            // eases up on key-down: a gentle 200 ms arrival, no bounce
            this.set_pivot_point(0.5, 0.5);
            this.set_scale(0.88, 0.88);
        }
        this.ease({opacity: 255, scale_x: 1, scale_y: 1, duration: this._reduced ? 0 : 200, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            onComplete: () => { this.set_scale(1, 1); this._syncBack(); }}); // at rest exactly 1: no resampling, no blur; the body actor ends fully opaque too
        // Tell the agent it is visible (it draws its own pill or a notification if this never arrives).
        if (this._ackTimer)
            GLib.source_remove(this._ackTimer);
        this._ackTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 250, () => {
            this._ackTimer = 0;
            this.onShown?.(this.visible && this.mapped && this.opacity > 0 && !!this.get_stage());
            return GLib.SOURCE_REMOVE;
        });
    }

    setText(text) {
        if (this._mode === 'listening') {
            this._setWords(text);
            return;
        }
        this._label.text = text;
        this._label.visible = !!text;
        this._fitLabel();
        this._place();
    }

    // How wide the text may be: the capsule is at most ~70 % of the monitor wide.
    _maxText() {
        const monitor = Main.layoutManager.monitors[global.display.get_current_monitor()] ?? Main.layoutManager.primaryMonitor;
        return Math.max(120, Math.floor(monitor.width * 0.7) - TEXT_LEFT - 16);
    }

    _measure(actor) {
        const [, nat] = actor.get_preferred_width(-1);
        const [, h] = actor.get_preferred_height(-1);
        return [nat > 0 ? nat : 7.5 * actor.text.length, h || 17];
    }

    // Live words, diffed by index: only a new word animates in; a revised one cross-fades.
    _setWords(text) {
        this._label.visible = false;
        const list = splitTokens(text);
        const now = GLib.get_monotonic_time() / 1e6;
        while (this._words.length > list.length)
            this._words.pop().actor.destroy();
        list.forEach((w, i) => {
            const cur = this._words[i];
            if (cur) {
                cur.space = w.space;
                if (cur.text === w.text)
                    return;
                cur.text = w.text;
                cur.actor.text = w.text;
                [cur.w, cur.h] = this._measure(cur.actor);
                cur.meas = 0;
                cur.born = now;
                cur.revised = true;
                return;
            }
            const actor = new St.Label({text: w.text, style_class: 'voicio-text', opacity: 0});
            this._row.add_child(actor);
            const [width, h] = this._measure(actor);
            this._words.push({actor, text: w.text, space: w.space, w: width, h, meas: 0, born: now, revised: false, shade: -1});
        });
        this._viewport.visible = list.length > 0;
    }

    _clearWords() {
        for (const w of this._words)
            w.actor.destroy();
        this._words = [];
        this._viewport.visible = false;
        this._vw = this._scroll = this._caretX = this._caretY = this._vscroll = 0;
        this._lines = 1;
        this._viewport.set_width(0);
    }

    // A message (not live words): one line, or the whole width and a second line, elided only beyond that.
    _fitLabel() {
        const ct = this._label.clutter_text;
        this._label.set_width(-1);
        this._label.set_height(-1);
        ct.set_line_wrap(false);
        ct.set_ellipsize(0);
        if (!this._label.visible)
            return;
        const natural = this._label.get_preferred_width(-1)[1];
        const hint = this._hint.visible ? this._hint.get_preferred_width(-1)[1] + 10 : 0;
        const maxText = this._maxText();
        if (natural + hint <= maxText)
            return;
        this._hint.visible = false;   // a long message keeps the room: the hint is dropped rather than cut off
        ct.set_line_wrap(true);
        ct.set_line_wrap_mode(2);     // Pango.WrapMode.WORD_CHAR
        ct.set_ellipsize(3);          // END, only past the second line
        this._label.set_width(Math.min(natural, maxText));
        this._label.set_height(2 * LINE_H);
        this._lines = 2;
    }

    // One frame of the words: ease-in per word (340 ms, 4 px rise), dim to bright in 1.1 s, laid out and wrapped
    // to a second line (the capsule grows to hold it; past two lines the block scrolls up), a gliding caret, and a
    // capsule width that eases (rate 8/s). Every position is a whole pixel.
    _animateWords(now, dt) {
        if (!this._viewport.visible)
            return;
        // a label's size is only right once its style is applied: measure again for the first few frames
        for (const w of this._words) {
            if (w.meas < 4) {
                [w.w, w.h] = this._measure(w.actor);
                w.meas++;
            }
        }
        const maxText = this._maxText();
        const widths = this._words.map(w => w.w), spaces = this._words.map(w => w.space);
        const rtl = this._words.length > 0 && isRtl(this._words[0].text);
        const {at, lines, widest} = layoutWords(widths, spaces, maxText, rtl);
        this._lines = Math.max(this._lines, Math.min(MAX_LINES, lines));
        const frames = Math.min(6, dt * 60);
        this._vscroll += (Math.max(0, lines - MAX_LINES) - this._vscroll) * (1 - Math.pow(0.82, frames));
        const held = Math.max(1, Math.min(MAX_LINES, (this._ph - BASE_H) / LINE_H + 1));
        const lineY = line => (line - this._vscroll) * LINE_H + (MAX_LINES - held) * LINE_H / 2;
        this._words.forEach((w, i) => {
            const [alpha, dy, bright] = wordLook(now - w.born, w.revised);
            const gone = Math.max(0, Math.min(1, 1 + lineY(at[i][1]) / LINE_H));   // a line scrolling out dissolves
            w.actor.opacity = Math.round(alpha * gone * 255);
            w.actor.set_position(Math.round(at[i][0]), Math.round(lineY(at[i][1]) + (LINE_H - w.h) / 2));
            w.actor.translation_y = Math.round(dy);
            const q = Math.round(bright * 16);
            if (q !== w.shade) {
                w.shade = q;
                const c = mixc(this._dim, this._bright, q / 16).map(Math.round);
                w.actor.set_style(`color: rgb(${c[0]}, ${c[1]}, ${c[2]});`);
            }
        });
        const want = Math.min(maxText, Math.ceil(widest) + 6);
        const before = Math.round(this._vw);
        this._vw += (want - this._vw) * (1 - Math.exp(-dt * 8));
        const vw = Math.round(this._vw);
        if (vw !== before) {
            this._viewport.set_width(vw);
            this._place();
        }
        const last = this._words.length - 1;
        if (last >= 0) {
            const end = rtl ? at[last][0] - 2.5 : at[last][0] + widths[last] + 1.5;
            const k = 1 - Math.pow(0.65, frames);
            this._caretX += (end - this._caretX) * k;
            this._caretY += (lineY(at[last][1]) - this._caretY) * k;
        }
        this._caret.set_position(Math.round(this._caretX), Math.round(this._caretY + 2.5));
        this._caret.opacity = Math.round(255 * (0.25 + 0.75 * (0.5 + 0.5 * Math.sin(this._phase * 3.5))));
        this._fade.visible = false;
    }

    // Loudness 0..1. The tick below turns it into the core's swell.
    pushLevel(level) {
        // the agent sends -50 dBFS..-16 dBFS as 0..1, ~40 times a second; the tick levels it itself
        this._db = Math.max(0, Math.min(1, level)) * 34 - 50;
        this._have = true;
    }

    // dBFS -> 0..1 against the room and the recent peak (a mirror of pill/model.rs `Level`): quiet
    // speech still spans the range, loud noise cannot pin it at the top.
    _norm(db, dt) {
        if (!this._have)
            return 0;
        if (!this._started) {
            this._started = true;
            this._roomDb = db;
        }
        this._peak = db > this._peak ? db : this._peak - Math.max(0, this._peak - db) * (1 - Math.exp(-dt / 2.5));
        const d = db - this._roomDb;
        this._roomDb += d < 0 ? d * (1 - Math.exp(-dt / 0.3)) : d * (1 - Math.exp(-dt / 6)) * 0.2;
        this._peak = Math.max(this._peak, this._roomDb + 14, -46);
        const span = this._peak - this._roomDb - 4.5;
        return Math.pow(Math.max(0, Math.min(1, (db - this._roomDb - 4.5) / span)), 0.8);
    }

    // The drive `delay` seconds ago (history is newest first, [time, value]).
    _at(delay, now) {
        const want = now - delay;
        for (let i = 0; i < this._hist.length; i++) {
            if (this._hist[i][0] <= want) {
                const [t1, v1] = this._hist[i];
                if (i === 0)
                    return v1;
                const [t0, v0] = this._hist[i - 1];
                return v1 + (v0 - v1) * Math.min(1, (want - t1) / Math.max(1e-6, t0 - t1));
            }
        }
        return 0;
    }

    _setMode(mode) {
        if (mode !== this._mode) {
            this._prev = this._mode;
            this._mix = 0;
        }
        this._mode = mode;
        this._tint();
    }

    _resetLevel() {
        this._started = false;
        this._peak = -46;
        this._roomDb = -50;
        this._last = 0;
    }

    _startTimer() {
        if (this._timer)
            return;
        this._resetLevel();
        this._have = false;
        this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, TICK_MS, () => {
            const now = GLib.get_monotonic_time() / 1e6;
            const dt = this._last ? Math.min(0.1, now - this._last) : TICK_MS / 1000;
            this._last = now;
            const k = tau => 1 - Math.exp(-dt / tau);
            this._phase += dt * (this._reduced ? 0.15 : 1);
            this._animateWords(now, dt);
            this._mix = Math.min(1, this._mix + dt / MODE_BLEND);
            const listening = this._mode === 'listening';
            const voice = listening ? this._norm(this._db, dt) : 0;
            // ~8 ms attack, ~120 ms release; a quick rise over the slow average is an onset (a kick)
            this._live += (voice - this._live) * k(voice > this._live ? 0.008 : 0.12);
            this._slow += (this._live - this._slow) * k(0.12);
            this._kick = Math.max(this._kick * Math.exp(-dt / 0.15), Math.min(1, Math.max(0, this._live - this._slow) * 3));
            this._noise += ((listening ? Math.max(0, Math.min(1, (this._roomDb + 50) / 18)) : 0) - this._noise) * k(0.3);
            this._done += ((this._mode === 'done' ? 1 : 0) - this._done) * k(0.2);
            // the ripple: ring g follows the drive g x 35 ms later, each cell a little off-beat
            const drive = listening ? Math.min(1, 1.15 * (1 - Math.exp(-1.5 * (this._live + 0.35 * this._kick)))) : 0;
            this._hist.unshift([now, drive]);
            while (this._hist.length > 2 && this._hist[this._hist.length - 2][0] < now - 0.25)
                this._hist.pop();
            for (const c of this._cells) {
                const target = this._at(c.ring * RING_DELAY + c.jit, now);
                this._lift[c.i] += (target - this._lift[c.i]) * k(target > this._lift[c.i] ? LIFT_UP : LIFT_DOWN);
            }
            if (!listening)
                this._have = false;
            // state weights, the comb's ring lifts, and the ripple rings that leave the border on voice onsets
            this._work += ((this._mode === 'finishing' ? 1 : 0) - this._work) * k(0.11);
            this._fail += ((this._mode === 'error' ? 1 : 0) - this._fail) * k(0.07);
            this._warn += ((this._mode === 'warn' ? 1 : 0) - this._warn) * k(0.07);
            for (let g = 0; g < 4; g++) {
                let sum = 0, n = 0;
                for (const c of this._cells) {
                    if (c.ring === g) {
                        sum += this._lift[c.i];
                        n++;
                    }
                }
                this._rings[g] = sum / n;
            }
            for (const r of this._ripples)
                r[0] += dt;
            if (listening && this._kick > 0.3 && this._kickPrev <= 0.3) {
                let oldest = 0;
                this._ripples.forEach((r, i) => { if (r[0] > this._ripples[oldest][0]) oldest = i; });
                this._ripples[oldest] = [0, Math.min(1, this._kick)];
            }
            this._kickPrev = this._kick;
            // a second line eases the capsule's height up
            const ph = this._ph + (BASE_H + (this._lines - 1) * LINE_H - this._ph) * k(1 / 12);
            const grew = Math.round(ph) !== Math.round(this._ph);
            this._ph = ph;
            if (grew)
                this._place();
            this._paint();
            return GLib.SOURCE_CONTINUE;
        });
    }

    _stopTimer() {
        if (this._timer)
            GLib.source_remove(this._timer);
        this._timer = 0;
    }

    _paint() {
        this._lattice.queue_repaint();
        this._back.queue_repaint();
    }

    // The look of one cell: the previous look fades into the current one (no pops between states).
    _look(cell) {
        if (this._mix >= 1)
            return this._lookOf(this._mode, cell);
        const e = this._mix * this._mix * (3 - 2 * this._mix);
        const [k0, a0, s0] = this._lookOf(this._prev, cell), [k1, a1, s1] = this._lookOf(this._mode, cell);
        return [k0 + (k1 - k0) * e, a0 + (a1 - a0) * e, s0.map((c, i) => mixc(c, s1[i], e))];
    }

    // The look of one cell for one mode (scale, opacity, bevel stops), as in Honeycomb2.dc.html.
    // Same curves as pill/paint.rs `look`.
    _lookOf(mode, cell) {
        const g = cell.ring, t = this._phase;
        switch (mode) {
        case 'finishing': {
            // Tidying: an amber spiral turns around the comb while the core beats
            const w = Math.pow((Math.cos(cell.angle + 0.9 - t * 4 + g * 0.75) + 1) / 2, 1.5);
            if (g === 0) {
                const s = Math.sin(t * 5);
                return [0.92 + 0.06 * s, 0.8 + 0.2 * s, this._st.amber];
            }
            return [0.82 + 0.2 * w, 0.14 + 0.86 * w, this._st.amber];
        }
        case 'done': {
            // the tick resolves from the core outward with a small settle; the rest step back
            const d = Math.max(0, Math.min(1, this._done * 1.5 - g * 0.12));
            const pop = 0.12 * Math.sin(Math.PI * d);
            return cell.tick ? [0.88 + 0.16 * d + pop, 0.28 + 0.72 * d, this._st.lime] : [0.88 - 0.04 * pop, 0.28, this._st.cream];
        }
        case 'error':
            return [0.92 + 0.02 * Math.sin(t * 3), (g >= 2 ? 0.6 : 0.95) * (0.9 + 0.1 * Math.sin(t * 3 - g * 0.5)), this._st.coral];
        case 'warn':
            return [0.9, 0.6 * (0.88 + 0.12 * Math.sin(t * 2.4 - g * 0.6)), this._st.amber];
        default: {
            const v = this._lift[cell.i];
            // idle breathing: a slow wave from the core outward, so it is never still
            const wave = Math.sin(2 * Math.PI * t / 2.4 - g * 0.9 - cell.jit * 40);
            let k = (REST_K[g] + (VOICE_K[g] - REST_K[g]) * v) * (1 + 0.035 * wave * (1 - v));
            let a = REST[g] + (VOICE[g] - REST[g]) * v + 0.06 * wave * (1 - v);
            const warm = g === 1 ? 0.3 + 0.55 * v : g === 2 ? 0.45 * v : g === 3 ? 0.35 * v : 0;
            let stops = g === 0 ? this._st.core : this._st.cream.map((c, i) => mixc(c, this._st.core[i], warm));
            if (g === 3) {
                // room noise: the rim turns slate, heard and ignored
                const hush = Math.max(0, Math.min(1, (this._noise - 0.2) / 0.4)) * Math.pow(1 - Math.max(v, this._lift[0]), 2);
                k += (0.92 - k) * hush;
                a += (0.8 - a) * hush;
                stops = stops.map((c, i) => mixc(c, this._st.slate[i], hush));
            }
            return [k, Math.min(1, a), stops];
        }
        }
    }

    _draw(area) {
        const cr = area.get_context();
        const [w, h] = area.get_surface_size();
        cr.translate(w / 2, h / 2);
        for (const cell of this._cells) {
            const [k, alpha, stops] = this._look(cell);
            const R = S * HEX * k;
            const grad = new Cairo.LinearGradient(cell.x - R * 0.87, cell.y - R, cell.x + R * 0.87, cell.y + R);
            grad.addColorStopRGBA(0, ...stops[0], alpha);
            grad.addColorStopRGBA(0.55, ...stops[1], alpha);
            grad.addColorStopRGBA(1, ...stops[2], alpha);
            hexPath(cr, cell.x, cell.y, R);
            cr.setSource(grad);
            cr.fill();
        }
        cr.$dispose();
    }

    // The capsule itself, drawn with Cairo under the words and the comb (a mirror of pill/paint.rs): a drop shadow,
    // the border light (three layers of one light, each a little off the next in hue, an orbiting rim highlight and
    // thin ripples on voice onsets), an ink body with lacquer, soft drifting colour blobs, a lattice texture lit by the
    // comb's rings, a faint level line and a bottom activity track. All geometry is whole pixels, so edges are crisp.
    _drawBack(area) {
        const cr = area.get_context();
        const bw = this._bw, bh = this._bh;
        if (!bw || !bh || !this._c) {
            cr.$dispose();
            return;
        }
        const c = this._c, pal = this._pal;
        const R = Math.min(bh / 2, BASE_H / 2), hw = bw / 2, hh = bh / 2;
        const t = this._reduced ? 0 : this._phase;
        const live = this._live, calm = (1 - this._work) * (1 - this._done) * (1 - this._fail) * (1 - this._warn);
        const lv = Math.max(0, Math.min(1, live * 2.5 + 0.4 * this._kick));
        const lvx = Math.min(1, calm * lv + this._work * 0.45 * (0.8 + 0.2 * Math.sin(t * 3)) + this._done * 0.5 +
            this._fail * 0.35 * (0.7 + 0.3 * Math.sin(t * 3)) + this._warn * 0.25);
        let hue = c.glow;
        hue = mixc(hue, c.amber, Math.max(this._work, this._warn));
        hue = mixc(hue, c.lime, this._done);
        hue = mixc(hue, c.coral, this._fail);
        const lEdge = shifted(hue, 7, 0.38), lBloom = shifted(hue, -16, 0.10);
        const idle = this._reduced ? 0.5 : 0.5 + 0.5 * Math.sin(2 * Math.PI * t / 3.6);
        const e = 0.07 * idle * calm + lvx;
        const orbit = this._reduced ? -1 : t * (0.8 + 1.6 * this._work) + live * 2;
        const rgba = (col, a) => cr.setSourceRGBA(col[0], col[1], col[2], Math.max(0, Math.min(1, a)));
        cr.translate(ROOM, ROOM);   // the capsule's top-left corner, on a whole pixel

        // 1. the drop shadow (0 8px 20px): stacked, growing rounded rectangles
        const sa = pal.light ? 0.14 : 0.30;
        for (let s = 16; s >= 0; s -= 1) {
            roundRect(cr, -s + 2, 6 - s, bw + 2 * s - 4, bh + 2 * s - 2, R + s);
            rgba(c.shadow, sa * 0.11 * (1 - s / 20));
            cr.fill();
        }

        // 2. the border light: rings out from the outline, each ring's three layers composited, drawn in a
        // group with SOURCE so neighbouring rings never double up
        cr.pushGroup();
        cr.setOperator(Cairo.Operator.SOURCE);
        const bs = 6.5 + 11 * e, ms = 2 + 3.4 * e;
        for (let d = 30; d >= 0.5; d -= d > 8 ? 2 : 1) {
            const step = d > 8 ? 2 : 1;
            const layers = [[lBloom, (0.010 + 0.20 * e) * Math.exp(-Math.pow(d / bs, 2))],
                [hue, (0.05 + 0.34 * e) * Math.exp(-Math.pow(d / ms, 2))],
                [lEdge, (0.12 + 0.56 * e) * (1 - smooth(0, 1.1 + 0.9 * e, d))]];
            let a = 0, rgb = [0, 0, 0];
            for (const [col, al] of layers) {
                rgb = rgb.map((v, i) => col[i] * al + v * (1 - al));
                a = al + a * (1 - al);
            }
            if (a < 0.004)
                continue;
            roundRect(cr, -d, -d, bw + 2 * d, bh + 2 * d, R + d);
            cr.setSourceRGBA(rgb[0] / a, rgb[1] / a, rgb[2] / a, a);
            cr.setLineWidth(step + 0.8);
            cr.stroke();
        }
        cr.popGroupToSource();
        cr.paint();
        cr.setOperator(Cairo.Operator.OVER);
        if (this._done > 0.05) {
            for (let d = 14; d >= 0.5; d -= 1) {
                roundRect(cr, -d, -d, bw + 2 * d, bh + 2 * d, R + d);
                rgba(c.lime, 0.2 * this._done * Math.exp(-Math.pow(d / 4, 2)) * 0.35);
                cr.setLineWidth(1.4);
                cr.stroke();
            }
        }
        // thin ripples leave the border on voice onsets
        if (!this._reduced) {
            for (const r of this._ripples) {
                if (r[1] > 0 && r[0] < 0.8) {
                    const d = r[0] * 24;
                    roundRect(cr, -d, -d, bw + 2 * d, bh + 2 * d, R + d);
                    rgba(lBloom, 0.34 * r[1] * Math.pow(1 - r[0] / 0.8, 2));
                    cr.setLineWidth(1.2);
                    cr.stroke();
                }
            }
        }
        // the rim highlight orbits the outline and brightens with the voice
        {
            const straight = Math.max(0, bw - 2 * R), L = 2 * straight + 2 * Math.PI * R, N = 96;
            const point = s => {   // a point on the outline `s` along it from the top-middle, going clockwise
                s = ((s % L) + L) % L;
                const half = straight / 2;
                if (s < half) return [s, -hh];
                s -= half;
                if (s < Math.PI * R) { const a = -Math.PI / 2 + s / R; return [half + R * Math.cos(a), R * Math.sin(a)]; }
                s -= Math.PI * R;
                if (s < straight) return [half - s, hh];
                s -= straight;
                if (s < Math.PI * R) { const a = Math.PI / 2 + s / R; return [-half + R * Math.cos(a), R * Math.sin(a)]; }
                s -= Math.PI * R;
                return [-half + s, -hh];
            };
            cr.save();
            cr.translate(hw, hh);
            cr.setLineWidth(2.2);
            for (let i = 0; i < N; i++) {
                const p0 = point(L * i / N), p1 = point(L * (i + 1) / N);
                const mx = (p0[0] + p1[0]) / 2, my = (p0[1] + p1[1]) / 2;
                const lobe = Math.pow(0.5 + 0.5 * Math.cos(Math.atan2(my, mx * hh / Math.max(1, hw)) - orbit), 8);
                const a = (0.05 + 0.6 * e) * lobe;
                if (a < 0.01)
                    continue;
                // pushed 1 px out of the outline along its normal (approximated from the centre)
                const len = Math.hypot(p1[0] - p0[0], p1[1] - p0[1]) || 1, nx = (p1[1] - p0[1]) / len, ny = -(p1[0] - p0[0]) / len;
                const out = (nx * mx + ny * my) >= 0 ? 1 : -1;
                rgba(lEdge, a * 0.8);
                cr.moveTo(p0[0] + out * nx * 1.1, p0[1] + out * ny * 1.1);
                cr.lineTo(p1[0] + out * nx * 1.1, p1[1] + out * ny * 1.1);
                cr.stroke();
            }
            cr.restore();
        }

        // 3. the body: ink, then its interior (clipped to the capsule)
        roundRect(cr, 0, 0, bw, bh, R);
        rgba(c.ink, 1);
        cr.fillPreserve();
        cr.save();
        cr.clip();
        // soft colour blobs, drifting slowly: at most 6 % each, never a wash
        const blob = (cx, cy, rad, col, a) => {
            const g = new Cairo.RadialGradient(cx, cy, 0, cx, cy, rad);
            g.addColorStopRGBA(0, col[0], col[1], col[2], a);
            g.addColorStopRGBA(0.5, col[0], col[1], col[2], a * 0.56);
            g.addColorStopRGBA(1, col[0], col[1], col[2], 0);
            cr.setSource(g);
            cr.paint();
        };
        const ba = 0.04 + 0.02 * lv;
        blob(hw + Math.sin(0.23 * t + 1) * hw * 0.55, hh + Math.sin(0.31 * t) * hh * 0.45, hw * 0.6 + 16, hue, ba);
        blob(hw + Math.sin(0.17 * t + 4) * hw * 0.55, hh + Math.cos(0.27 * t) * hh * 0.5, hw * 0.5 + 12, lBloom, ba);
        // a calm bloom behind the comb, never across the words
        const bloomOn = calm * (0.025 * idle + 0.07 * lv);
        if (bloomOn > 0.002)
            blob(26, hh, 24, hue, bloomOn);
        // the lattice continues outward from the comb, lit by the rings
        {
            const ringAct = g => {
                const gi = Math.min(3, g);
                let a = this._rings[gi] * (g > 3 ? Math.exp(-0.5 * (g - 3)) : 1);
                a += this._work * (0.5 + 0.5 * Math.sin(g * 0.5 - t * 4)) * Math.exp(-0.25 * Math.max(0, g - 3)) * 0.6;
                a += (1 - this._done) * this._done * 3 * Math.exp(-Math.pow((g - this._done * 16) / 3, 2));
                return Math.max(0, Math.min(1, a));
            };
            const buckets = [[], [], [], [], [], []];
            const cx0 = 26, s = S, sq3 = Math.sqrt(3);
            const rMax = Math.ceil(hh / (1.5 * s)) + 1;
            for (let r = -rMax; r <= rMax; r++) {
                for (let q = Math.floor(-r / 2); q <= Math.ceil((bw - cx0) / (sq3 * s) - r / 2); q++) {
                    if (((q + 2 * r) % 3 + 3) % 3 !== 0)
                        continue;
                    const g = Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r));
                    if (g <= 3)
                        continue;
                    const x = cx0 + s * sq3 * (q + r / 2), y = hh + s * 1.5 * r;
                    if (x < cx0 + 14 || x > bw - 4 || y < 2 || y > bh - 2)
                        continue;
                    const a = Math.min(0.14, 0.03 * Math.exp(-0.15 * g) + 0.16 * ringAct(g));
                    if (a < 0.008)
                        continue;
                    buckets[Math.min(5, Math.floor(a / 0.14 * 6))].push([x, y]);
                }
            }
            buckets.forEach((list, i) => {
                if (!list.length)
                    return;
                rgba(hue, (i + 0.5) / 6 * 0.14);
                for (const [x, y] of list) {
                    cr.newSubPath();
                    cr.arc(x, y, 0.75, 0, 2 * Math.PI);
                }
                cr.fill();
            });
        }
        // a faint level line behind the words, wavering with the voice
        const sonar = calm * smooth(0.04, 0.2, lv);
        if (sonar > 0.01) {
            const x0 = TEXT_LEFT - 8, amp = 0.8 + 5.5 * Math.min(live, 0.6) / 0.6;
            const g = new Cairo.LinearGradient(x0, 0, bw - 10, 0);
            const edge = Math.max(0.001, Math.min(0.4, 24 / Math.max(1, bw - 10 - x0)));
            g.addColorStopRGBA(0, lEdge[0], lEdge[1], lEdge[2], 0);
            g.addColorStopRGBA(edge, lEdge[0], lEdge[1], lEdge[2], 0.12 * sonar);
            g.addColorStopRGBA(1 - edge * 1.2, lEdge[0], lEdge[1], lEdge[2], 0.12 * sonar);
            g.addColorStopRGBA(1, lEdge[0], lEdge[1], lEdge[2], 0);
            cr.setSource(g);
            cr.setLineWidth(0.9);
            for (let x = x0; x <= bw - 10; x += 2) {
                const env = smooth(x0, x0 + 24, x) * (1 - smooth(bw - 30, bw - 10, x));
                const y = hh + amp * env * (0.7 * Math.sin((x - hw) * 0.11 - t * 4.5) + 0.3 * Math.sin((x - hw) * 0.27 + t * 2.3));
                if (x === x0) cr.moveTo(x, y); else cr.lineTo(x, y);
            }
            cr.stroke();
        }
        // a sheen sweeps across while the text is tidied
        if (this._work > 0.01) {
            const head = ((t * 0.7) % 2.4) * hw - 0.2 * hw, wd = hw * 0.25 + 8;
            const g = new Cairo.LinearGradient(head - wd, 0, head + wd, 0);
            g.addColorStopRGBA(0, lEdge[0], lEdge[1], lEdge[2], 0);
            g.addColorStopRGBA(0.5, lEdge[0], lEdge[1], lEdge[2], 0.05 * this._work);
            g.addColorStopRGBA(1, lEdge[0], lEdge[1], lEdge[2], 0);
            cr.setSource(g);
            cr.paint();
        }
        // lacquer: a soft top highlight, a glint along the top edge, a bottom inner shadow
        {
            const top = new Cairo.LinearGradient(0, 0, 0, 4);
            top.addColorStopRGBA(0, 1, 0.96, 0.9, 0.07);
            top.addColorStopRGBA(1, 1, 0.96, 0.9, 0);
            cr.setSource(top);
            cr.rectangle(0, 0, bw, 4);
            cr.fill();
            const glint = new Cairo.LinearGradient(0, 0, bw, 0);
            glint.addColorStopRGBA(0, 1, 1, 1, 0);
            glint.addColorStopRGBA(0.5, 1, 1, 1, 0.10);
            glint.addColorStopRGBA(1, 1, 1, 1, 0);
            cr.setSource(glint);
            cr.rectangle(0, 1, bw, 1);
            cr.fill();
            const low = new Cairo.LinearGradient(0, bh - 4.5, 0, bh);
            low.addColorStopRGBA(0, 0, 0, 0, 0);
            low.addColorStopRGBA(1, 0, 0, 0, 0.28);
            cr.setSource(low);
            cr.rectangle(0, bh - 4.5, bw, 4.5);
            cr.fill();
        }
        // the activity track along the bottom edge while the text is tidied
        if (this._work > 0.02) {
            const tc = c.amber, head = ((this._reduced ? 0 : this._phase) * 0.9) % 1;
            rgba(tc, 0.10 * this._work);
            cr.rectangle(0, bh - 4.5, bw, 2);
            cr.fill();
            const g = new Cairo.LinearGradient((head - 0.16) * bw, 0, (head + 0.16) * bw, 0);
            g.addColorStopRGBA(0, tc[0], tc[1], tc[2], 0);
            g.addColorStopRGBA(0.5, tc[0], tc[1], tc[2], 0.75 * this._work);
            g.addColorStopRGBA(1, tc[0], tc[1], tc[2], 0);
            cr.setSource(g);
            cr.rectangle(0, bh - 4.5, bw, 2);
            cr.fill();
        }
        cr.restore();
        // the 1 px inner stroke, about 8 % of the rim colour
        roundRect(cr, 0.5, 0.5, bw - 1, bh - 1, R - 0.5);
        rgba(c.rim, pal.rimAlpha * 0.5);
        cr.setLineWidth(1);
        cr.stroke();
        cr.$dispose();
    }

    // The text went in: the cells fold into a tick, then the capsule leaves.
    done(words) {
        this._cancelHide();
        for (const c of ['listening', 'finishing', 'error', 'warn'])
            this.remove_style_pseudo_class(c);
        this.add_style_pseudo_class('done');
        this._setMode('done');
        this._clearWords();
        this._done = 0;
        this._label.text = words > 0 ? `Typed · ${words} ${words === 1 ? 'word' : 'words'}` : 'Typed';
        this._label.visible = true;
        this._setHint(words > 0 ? 'Ctrl+Z to undo' : '');
        this._fitLabel();
        this._place();
        this.hide_(DONE_MS);
    }

    hide_(delay = 0) {
        this._cancelHide();
        this._hideTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, delay, () => {
            this._hideTimer = 0;
            this.ease({opacity: 0, scale_x: this._reduced ? 1 : 0.94, scale_y: this._reduced ? 1 : 0.94, duration: this._reduced ? 0 : 240, mode: Clutter.AnimationMode.EASE_IN_QUAD,
                onComplete: () => {
                    this.visible = false;
                    this._stopTimer();
                    this._live = this._kick = 0;
                }});
            return GLib.SOURCE_REMOVE;
        });
    }

    _cancelHide() {
        if (this._hideTimer)
            GLib.source_remove(this._hideTimer);
        this._hideTimer = 0;
    }

    vfunc_destroy() {
        this._cancelHide();
        this._stopTimer();
        if (this._ackTimer)
            GLib.source_remove(this._ackTimer);
        this._ackTimer = 0;
        this.onShown = null;
        if (this._reducedId)
            this._settings.disconnect(this._reducedId);
        this._reducedId = 0;
        this._back?.destroy();
        this._back = null;
        super.vfunc_destroy();
    }
});

let sharedKeyboard = null;

export default class VoicioExtension extends Extension {
    enable() {
        this._state = 'offline';
        this._preedit = false;
        this._lastText = '';
        // Delivery state of the current dictation: where it began, whether focus left that window,
        // whether its text was already delivered (a repeated Done must never type twice).
        this._startWindow = null;
        this._moved = false;
        this._delivered = false;
        this._pendingInsert = null;
        this._focusId = global.display.connect('notify::focus-window', () => this._onFocusChanged());
        // Kept for the extension's lifetime: mutter delivers its key events asynchronously, so
        // disposing it right after typing crashes the compositor (as GNOME's own OSK also avoids).
        const backend = global.stage.context?.get_backend?.() ?? Clutter.get_default_backend(); // 47+ / older
        const seat = backend.get_default_seat();
        // One device per shell session, reused across disable/enable: it is never disposed.
        sharedKeyboard ??= seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        this._keyboard = sharedKeyboard;

        this._pill = new Pill();
        this._scheme = new Gio.Settings({schema_id: 'org.gnome.desktop.interface'});
        this._schemeId = this._scheme.connect('changed::color-scheme', () => this._pickTheme());
        this._pill.onShown = visible => this._proxy?.PillShownRemote(visible, () => {});
        Main.layoutManager.addTopChrome(this._pill._back, {trackFullscreen: false});
        Main.layoutManager.addTopChrome(this._pill, {trackFullscreen: false});
        // The tray for GNOME: status, start/stop, recent dictations (click to copy), open, pause, updates.
        this._indicator = new VoicioIndicator(this.path);
        Main.panel.addToStatusArea('voicio', this._indicator);
        // The Overview is drawn in the same group; opening it mid-dictation would bury the capsule.
        this._overviewIds = ['showing', 'shown', 'hiding'].map(n => Main.overview.connect(n, () => this._pill?.raise_()));

        this._watch = Gio.bus_watch_name(Gio.BusType.SESSION, BUS_NAME, Gio.BusNameWatcherFlags.NONE,
            () => this._connect(), () => this._disconnect());

        // The agent owns the shortcut (the desktop's shortcut service gives it press AND release, which
        // is what hold-to-talk needs). This binding is only a fallback if that service is unavailable.
        this._bound = false;
    }

    disable() {
        if (this._focusId)
            global.display.disconnect(this._focusId);
        this._focusId = 0;
        this._startWindow = null;
        for (const id of this._overviewIds ?? [])
            Main.overview.disconnect(id);
        this._overviewIds = null;
        this._unbindFallback();
        if (this._fallbackTimer)
            GLib.source_remove(this._fallbackTimer);
        this._fallbackTimer = 0;
        this._stopHoldWatch();
        for (const id of this._modWait ?? [])
            GLib.source_remove(id);
        this._modWait = null;
        Gio.bus_unwatch_name(this._watch);
        this._disconnect();
        this._stopPreview();
        if (this._schemeId)
            this._scheme.disconnect(this._schemeId);
        this._schemeId = 0;
        this._scheme = null;
        this._indicator?.destroy();
        this._indicator = null;
        this._pill.destroy();
        this._pill = null;
        this._keyboard = null; // not disposed: that crashes the compositor
    }

    _message(text) {
        this._ui()?.show_('error', text, 'Open Voicio to fix');
        this._ui()?.hide_(MESSAGE_MS);
    }

    _connect() {
        this._proxy = new EngineProxy(Gio.DBus.session, BUS_NAME, OBJECT_PATH, (proxy, error) => {
            if (error || !this._pill) {
                if (error)
                    console.error(`Voicio: ${error.message}`);
                return;
            }
            this._indicator?.setProxy(proxy);
            // Tell the agent we type its text. Newer agents answer whether they draw the pill
            // themselves (then ours stays hidden); older ones do not know Attach2.
            // Attach3 = Attach2 + the agent expects PillShown acknowledgements.
            const onAttached = (result, attachError) => {
                if (attachError) {
                    proxy.AttachRemote();
                    return;
                }
                if (!this._pill)
                    return; // disabled while the reply was in flight
                this._agentDrawsPill = !!result[0];
                if (this._agentDrawsPill)
                    this._pill?.hide_();
                this._scheduleFallbackCheck();
                // the pill's colours; an agent from before themes has no GetTheme and the pill stays Ember
                proxy.GetThemeRemote((reply, themeError) => {
                    if (!themeError)
                        this._applyTheme(reply[0]);
                });
            };
            proxy.Attach3Remote((result, attachError) => {
                if (attachError)
                    proxy.Attach2Remote(onAttached);
                else
                    onAttached(result, null);
            });
            this.refreshStatus();
        });
        this._signals = [
            this._proxy.connectSignal('Preview', (_p, _s, [text]) => this._showPreview(text)),
            this._proxy.connectSignal('Done', (_p, _s, [text]) => this._insert(text)),
            this._proxy.connectSignal('StateChanged', (_p, _s, [state]) => this._setState(state)),
            this._proxy.connectSignal('Level', (_p, _s, [level]) => this._ui()?.pushLevel(level)),
            this._proxy.connectSignal('ThemeChanged', (_p, _s, [json]) => this._applyTheme(json)),
            this._proxy.connectSignal('ThemePreview', () => this._playPreview()),
            // The user picked another key in Voicio's settings: the fallback binding (if it is the one in use) follows.
            this._proxy.connectSignal('ShortcutChanged', (_p, _s, [accel]) => {
                this._setFallbackKey(accel);
                if (this._bound) {
                    this._unbindFallback();
                    this._addFallback();
                }
            }),
            this._proxy.connectSignal('Error', (_p, _s, [message]) => {
                console.warn(`Voicio: ${message}`);
                this._clearPreview(); // an error never leaves underlined words in the field
                this._message(message);
            }),
        ];
    }

    // If the desktop's shortcut service has not accepted the agent's shortcut a few seconds after we
    // connect, bind the key here instead (it can only toggle: GNOME gives extensions no key release).
    _scheduleFallbackCheck() {
        if (this._fallbackTimer)
            GLib.source_remove(this._fallbackTimer);
        this._fallbackTimer = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 8, () => {
            this._fallbackTimer = 0;
            this._proxy?.ShortcutBoundRemote((result, error) => {
                if (!error && !result[0])
                    this._bindFallback();
            });
            return GLib.SOURCE_REMOVE;
        });
    }

    // Take the user's key from the agent first: this setting used to stay on its F9 default, so a chosen key never worked here.
    _bindFallback() {
        if (this._bound)
            return;
        this._proxy?.ShortcutRemote((result, error) => {
            if (!error && result?.[0])
                this._setFallbackKey(result[0]);
            this._addFallback();
        });
    }

    _setFallbackKey(accel) {
        if (accel)
            this.getSettings().set_strv('dictate', [accel]);
    }

    _addFallback() {
        if (this._bound)
            return;
        const action = Main.wm.addKeybinding('dictate', this.getSettings(), Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
            Shell.ActionMode.NORMAL | Shell.ActionMode.POPUP | Shell.ActionMode.OVERVIEW, () => this._onShortcut());
        this._bound = action !== Meta.KeyBindingAction.NONE;
        if (!this._bound)
            this._message('The dictation shortcut is used by something else. Run `voicio toggle` instead.');
        else
            this._proxy?.FallbackBoundRemote(true, () => {});
    }

    _unbindFallback() {
        if (!this._bound)
            return;
        Main.wm.removeKeybinding('dictate');
        this._bound = false;
        this._proxy?.FallbackBoundRemote(false, () => {});
    }

    _applyTheme(json) {
        try {
            this._theme = JSON.parse(json);
        } catch (e) {
            console.warn(`Voicio: bad theme from the agent: ${e.message}`);
            return;
        }
        this._pickTheme();
    }

    // "auto" carries a light variant (alt): use it when the shell is not in its dark style.
    _pickTheme() {
        const t = this._theme;
        if (!t?.pal || !this._pill)
            return;
        const dark = this._scheme?.get_string('color-scheme') === 'prefer-dark';
        this._pill.setTheme(!dark && t.alt ? t.alt : t.pal);
    }

    // Settings' Preview: listening with words, tidying, typed. Visual only: nothing is typed.
    _playPreview() {
        const pill = this._ui();
        if (!pill || this._state === 'listening' || this._state === 'finishing')
            return;
        this._stopPreview();
        pill.show_('listening', '');
        pill.setText('Here is how your pill will look');
        // every source forgets its own id when it ends, so stopping never removes a finished one
        const add = (ms, f) => {
            const id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
                const again = f();
                if (!again)
                    this._previewIds.delete(id);
                return again ? GLib.SOURCE_CONTINUE : GLib.SOURCE_REMOVE;
            });
            this._previewIds.add(id);
        };
        let n = 0;
        add(40, () => {
            pill.pushLevel(0.45 + 0.4 * Math.abs(Math.sin(++n * 0.37) * Math.cos(n * 0.11)));
            return n < 47;
        });
        add(1900, () => { pill.show_('finishing', 'Tidying…'); return false; });
        add(3000, () => { pill.done(7); return false; });
    }

    _stopPreview() {
        for (const id of this._previewIds ?? [])
            GLib.source_remove(id);
        this._previewIds = new Set();
    }

    // The pill only exists when the agent is not drawing its own.
    _ui() {
        return this._agentDrawsPill ? null : this._pill;
    }

    _disconnect() {
        this._agentDrawsPill = false;
        this._unbindFallback();
        this._proxy?.DetachRemote();
        this._clearPreview();
        for (const id of this._signals ?? [])
            this._proxy.disconnectSignal(id);
        this._signals = null;
        this._proxy = null;
        this._state = 'offline';
        this._indicator?.setProxy(null);
        this._ui()?.hide_();
    }

    _setState(state) {
        const previous = this._state;
        this._state = state;
        this._indicator?.setState(state);
        if (state === 'listening') {
            // A new dictation: forget the last one's leftovers and remember the window it starts in.
            this._clearPreview();
            // The last dictation is still waiting for the shortcut's keys to come up: it must not
            // type into this new dictation's field later, so it goes to the clipboard now.
            if (this._pendingInsert) {
                St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, this._pendingInsert.text);
                this._pendingInsert = null;
                this._notice('The previous dictation is on the clipboard: press Ctrl+V.');
            }
            this._startWindow = global.display.focus_window;
            this._moved = false;
            this._delivered = false;
        } else if (state === 'idle') {
            this._clearPreview(); // cancel and failure paths end here without a Done
        }
        if (state === 'listening') {
            this._lastText = '';
            this._ui()?.show_('listening', ''); // a quiet room shows no text
        } else if (state === 'finishing') {
            this._ui()?.show_('finishing', 'Tidying…');
        } else if (state === 'idle' && previous !== 'idle') {
            // Done/Error just arrived and may be showing a message: let it linger, else fade out.
            if (!this._ui()?.has_style_pseudo_class('error')) {
                if (this._typed)
                    this._ui()?.done(this._typedWords ?? 0);
                else
                    this._ui()?.hide_(250);
            }
            this._typed = false;
        }
    }

    toggle() {
        if (!this._proxy) {
            this._message('Voicio is not running. Start it with: systemctl --user start voicio');
            return;
        }
        if (this._state === 'idle')
            this._proxy.StartRemote(() => {});
        else if (this._state === 'listening')
            this._proxy.StopRemote(() => {});
    }

    refreshStatus() {
        this._proxy?.StatusRemote((result, error) => {
            if (error)
                return;
            this._state = result[0];
        });
    }

    // Tap = toggle. Hold past HOLD_MS = push-to-talk: finish when the shortcut's modifiers are released.
    _onShortcut() {
        const wasIdle = this._state === 'idle';
        // Any press ends the previous hold's watch: a stale one would stop the NEXT dictation.
        this._stopHoldWatch();
        this.toggle();
        if (!wasIdle)
            return;
        const [, , mods] = global.get_pointer();
        const held = mods & (Clutter.ModifierType.MOD4_MASK | Clutter.ModifierType.MOD1_MASK |
            Clutter.ModifierType.CONTROL_MASK | Clutter.ModifierType.SHIFT_MASK | Clutter.ModifierType.SUPER_MASK);
        if (!held)
            return;
        const pressedAt = GLib.get_monotonic_time();
        this._stopHoldWatch();
        const watch = this._holdWatch = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 50, () => {
            const [, , now] = global.get_pointer();
            if ((now & held) !== 0)
                return GLib.SOURCE_CONTINUE;
            this._holdWatch = 0;
            if ((GLib.get_monotonic_time() - pressedAt) / 1000 > HOLD_MS && this._state === 'listening')
                this._proxy?.StopRemote(() => {});
            return GLib.SOURCE_REMOVE;
        });
        // Never watch forever (a lost mask change would otherwise leave this timer running).
        GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 130, () => {
            if (this._holdWatch === watch)
                this._stopHoldWatch();
            return GLib.SOURCE_REMOVE;
        });
    }

    _stopHoldWatch() {
        if (this._holdWatch)
            GLib.source_remove(this._holdWatch);
        this._holdWatch = 0;
    }

    _showPreview(text) {
        this._lastText = text;
        // The pill shows the live words even in apps that cannot display preedit text.
        if (this._state === 'listening')
            this._ui()?.setText(text);
        // No preedit after Done/idle, and none once focus left the starting window: the field that
        // would show it is not the one being dictated into (and apps may commit preedit on blur).
        if (this._delivered || this._moved || this._state === 'idle' || !Main.inputMethod.currentFocus)
            return;
        // Underlined, uncommitted text: the app shows it live but nothing is inserted yet.
        const length = [...text].length;
        Main.inputMethod.set_preedit_text(text, length, length, Clutter.PreeditResetMode.CLEAR);
        this._preedit = true;
    }

    _clearPreview() {
        if (this._preedit && Main.inputMethod.currentFocus)
            Main.inputMethod.set_preedit_text(null, 0, 0, Clutter.PreeditResetMode.CLEAR);
        this._preedit = false;
    }

    // Focus left the window the dictation began in: from now on only the clipboard or a real
    // input-method field may receive the text, never keystrokes.
    _onFocusChanged() {
        if (this._moved || !['listening', 'finishing'].includes(this._state))
            return;
        if (global.display.focus_window !== this._startWindow) {
            this._moved = true;
            this._clearPreview();
        }
    }

    _notice(text) {
        Main.notify('Voicio', text);
    }

    _insert(text) {
        this._clearPreview();
        const im = Main.inputMethod;
        const action = route({
            text,
            delivered: this._delivered,
            moved: this._moved,
            imFocus: !!im.currentFocus,
            sensitive: [Clutter.InputContentPurpose.PASSWORD, Clutter.InputContentPurpose.PIN].includes(im._purpose),
        });
        if (action === 'skip') {
            if (text && this._delivered)
                console.warn(`Voicio: ignoring a repeated Done (${text.length} chars)`);
            return;
        }
        this._delivered = true;
        this._typed = true;
        this._typedWords = text.split(/\s+/).filter(w => w).length;
        try {
            if (action === 'clipboard') {
                St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, text);
                this._notice(this._moved ? 'You switched windows while dictating. The text is on the clipboard: press Ctrl+V where you want it.'
                    : 'This field takes no dictated text. It is on the clipboard: press Ctrl+V.');
            } else if (action === 'im') {
                console.log(`Voicio: committing ${text.length} chars through the input method`);
                im.commit(text);
                if (this._moved)
                    this._notice('You switched windows while dictating. The text went into the field you are in now.');
            } else if (this._modifiersDown()) {
                // The shortcut's own keys (Alt/Super...) are often still down at release. Typed with
                // them held, every letter becomes a shortcut (and a space re-triggers dictation).
                const window = global.display.focus_window;
                const token = this._pendingInsert = {text};
                this._afterModifiersUp(() => {
                    if (this._pendingInsert !== token)
                        return; // a new dictation began and already put this text on the clipboard
                    this._pendingInsert = null;
                    if (global.display.focus_window === window) {
                        this._insertKeys(text);
                    } else { // focus moved while we waited: never type into the new window
                        St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, text);
                        this._notice('You switched windows while dictating. The text is on the clipboard: press Ctrl+V where you want it.');
                    }
                });
            } else {
                this._insertKeys(text);
            }
        } catch (e) {
            console.error(`Voicio: insertion failed: ${e}`);
            this._giveUp(text);
        }
    }

    _modifiersDown() {
        const [, , mods] = global.get_pointer();
        return (mods & (Clutter.ModifierType.MOD1_MASK | Clutter.ModifierType.MOD4_MASK | Clutter.ModifierType.SUPER_MASK |
            Clutter.ModifierType.CONTROL_MASK | Clutter.ModifierType.SHIFT_MASK)) !== 0;
    }

    // Waits for the modifiers to come up (at most 3 s), then a short settle, then runs `fn`.
    _afterModifiersUp(fn, started = GLib.get_monotonic_time()) {
        const id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 30, () => {
            this._modWait?.delete(id);
            if (this._modifiersDown() && (GLib.get_monotonic_time() - started) / 1000 < 3000) {
                this._afterModifiersUp(fn, started);
                return GLib.SOURCE_REMOVE;
            }
            const settle = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 60, () => {
                this._modWait?.delete(settle);
                fn();
                return GLib.SOURCE_REMOVE;
            });
            this._modWait.add(settle);
            return GLib.SOURCE_REMOVE;
        });
        (this._modWait ??= new Set()).add(id);
    }

    _insertKeys(text) {
        try {
            if (this._needsPaste(text) || !keyvals(text, ch => this._keyval(ch))) {
                console.log(`Voicio: no input-method focus; pasting ${text.length} chars`);
                this._paste(text);
            } else {
                console.log(`Voicio: no input-method focus; typing ${text.length} chars with the virtual keyboard`);
                this._typeWithVirtualKeyboard(text);
            }
        } catch (e) {
            console.error(`Voicio: insertion failed: ${e}`);
            this._giveUp(text);
        }
    }

    // Nothing worked here: the agent types it itself (its own keyboard path, then the clipboard).
    _giveUp(text) {
        try {
            this._proxy.TypingFailedRemote(text, (_r, error) => {
                if (error)
                    this._clipboardFallback(text);
            });
        } catch (e) {
            this._clipboardFallback(text);
        }
    }

    _clipboardFallback(text) {
        St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, text);
        this._message('Could not type the text. It is on the clipboard: press Ctrl+V.');
    }

    // Long text is slow and fragile key by key; anything that is not plain ASCII may have no key on
    // the current layout. Both go through the clipboard.
    _needsPaste(text) {
        return text.length > 200 || /[^\x20-\x7e\n\t]/.test(text);
    }

    _paste(text) {
        // The paste borrows the clipboard: the user's own text comes back afterwards, so a later
        // Ctrl+V never pastes this dictation again.
        const clip = St.Clipboard.get_default();
        clip.get_text(St.ClipboardType.CLIPBOARD, (_c, previous) => this._pasteWith(text, previous));
    }

    _pasteWith(text, previous) {
        const clip = St.Clipboard.get_default();
        clip.set_text(St.ClipboardType.CLIPBOARD, text);
        const terminal = /term|konsole|kitty|alacritty|wezterm|foot|tilix|ptyxis|console/i.test(global.display.focus_window?.get_wm_class() ?? '');
        // let the clipboard owner settle before the paste key arrives
        GLib.timeout_add(GLib.PRIORITY_DEFAULT, 60, () => {
            try {
                const keys = terminal ? [Clutter.KEY_Control_L, Clutter.KEY_Shift_L, Clutter.KEY_v] : [Clutter.KEY_Control_L, Clutter.KEY_v];
                let time = GLib.get_monotonic_time();
                for (const k of keys)
                    this._keyboard.notify_keyval(time++, k, Clutter.KeyState.PRESSED);
                for (const k of [...keys].reverse())
                    this._keyboard.notify_keyval(time++, k, Clutter.KeyState.RELEASED);
                if (previous !== null && previous !== undefined) {
                    GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1500, () => {
                        clip.get_text(St.ClipboardType.CLIPBOARD, (_c, now) => {
                            if (now === text)
                                clip.set_text(St.ClipboardType.CLIPBOARD, previous);
                        });
                        return GLib.SOURCE_REMOVE;
                    });
                }
            } catch (e) {
                console.error(`Voicio: paste failed: ${e}`);
                this._giveUp(text);
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    _keyval(ch) {
        return ch === '\n' ? Clutter.KEY_Return : ch === '\t' ? Clutter.KEY_Tab : Clutter.unicode_to_keysym(ch.codePointAt(0));
    }

    // Every key was resolved by `_insertKeys` first, so this cannot fail halfway and leave part of
    // the text typed (the fallback would then type all of it again).
    _typeWithVirtualKeyboard(text) {
        let time = GLib.get_monotonic_time();
        for (const keyval of keyvals(text, ch => this._keyval(ch))) {
            this._keyboard.notify_keyval(time++, keyval, Clutter.KeyState.PRESSED);
            this._keyboard.notify_keyval(time++, keyval, Clutter.KeyState.RELEASED);
        }
    }
}
