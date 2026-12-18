slint::slint! {
    import { ScrollView, Palette } from "std-widgets.slint";
    import "../../ui/fonts/Inter-Regular.ttf";
    import "../../ui/fonts/Inter-Medium.ttf";
    import "../../ui/fonts/Inter-SemiBold.ttf";
    import "../../ui/fonts/Inter-Bold.ttf";
    import "../../ui/fonts/BricolageGrotesque-ExtraBold.ttf";

    // One dictation on History / Home.
    export struct MeetingRow {
        path: string, // the saved Markdown file
        title: string, // "Meeting, 2026-12-18 14:05"
        meta: string, // "Length 00:42:10 · You, Speaker 1"
        preview: string, // the first words said
    }

    export struct HistoryRow {
        text: string,
        when: string, // "10:42" or "2 min ago"
        day: string, // group heading: TODAY, YESTERDAY, 12 NOV
        line: string, // the text on one line (Home's recent list)
        first: bool, // first row of its day: draws the heading
        kind: string, // Note | List | Email
        meta: string, // "10:42 · 19 words"
        index: int,
    }

    export struct DictRow {
        phrase: string,
        output: string,
    }

    // One of the three packs (from models::Tier).
    export struct PartRow {
        name: string,
        size: string,
    }

    export struct PackRow {
        name: string, // "Parakeet 110M + smart clean-up"
        short: string, // sidebar and chips
        sub: string, // "English · fast, good accuracy · 1.2 GB · 740 MB memory"
        speech-id: string,
        mark: string,
        tint: color,
        active: bool, // this tier's own speech model is the one in use
        line: string,
        menu-sub: string, // sidebar menu: "Fastest · 315 MB memory"
        chip-sub: string, // setup chip menu: "Fastest · 137 MB download"
        download: string,
        memory: string,
        facts: string, // "137 MB · 315 MB memory"
        parts: [PartRow],
        acc: int,
        spd: int,
        have: bool, // every file is installed
        get: string, // "Get 1.2 GB" when files are missing
        busy: bool,
        progress: float,
    }

    // One speech model in the "Language models" list (model first).
    export struct Fact {
        label: string,
        value: string,
    }

    export struct LangRow {
        role: string, // card badge: Speech | Clean-up | Voice detection | Language pack
        blurb: string, // the longer description on the card
        note: string, // caveat, "" for none
        facts: [Fact],
        id: string,
        mark: string,
        tint: color,
        name: string,
        sub: string, // "Hindi · by AI4Bharat"
        size: string,
        experimental: bool,
        installed: bool,
        in-use: bool,
        builtin: bool, // included in every pack
        busy: bool,
        progress: float,
        status: string,
        added: bool, // setup: chosen to download
        kind: string, // voice | clean | vad
        short: string, // download size only: "103 MB"
        rec: bool, // the recommended model for this computer
        stats: string, // card line: "142 MB download", "about 315 MB memory", "Runs on CPU", licence
        chips: [string], // language chips
    }

    // One file being fetched in setup's Download step.
    export struct DlRow {
        id: string,
        name: string,
        detail: string,
        glyph: string,
        tint: color,
        progress: float,
        state: string,
    }

    export struct CreditRow {
        name: string,
        detail: string,
    }

    // One optional cloud transcription provider.
    // One theme in Settings > Pill: its name and a mini pill painted with the real palette.
    export struct ThemeTile {
        id: string,
        name: string,
        blurb: string,
        img: image,
        text: color,
        cap-w: length,
        show-text: bool,
    }

    export struct CloudRow {
        id: string,
        title: string, // the provider (company) first: "Groq", "Google Gemini"
        name: string,
        maker: string,
        mark: string,
        tint: color,
        price: string,
        speed: string,
        speed-short: string, // the speed note up to its first colon (fits a card)
        host: string,
        models: [string],
        model-index: int,
        needs-region: bool,
        has-key: bool,
        slow: bool,
        live-supported: bool, // words can stream in while speaking
        live-experimental: bool,
        live-on: bool,
        custom: bool, // the user's own OpenAI-compatible server: address and model are typed, the key is optional
    }

    // The tray menu is built by `tray_menu::build`; Rust splits it at its separators into up to six groups
    // (a Slint menu cannot choose between an item and a separator per row). `id` is the row's index in the
    // flat list, `info` rows are plain text.
    export struct TrayItem {
        id: int,
        title: string,
        enabled: bool,
    }

    export component Tray inherits SystemTrayIcon {
        in property <string> state: "idle"; // idle | listening | finishing | problem
        in property <string> tip: "Voicio: ready";
        in property <[TrayItem]> g0;
        in property <[TrayItem]> g1;
        in property <[TrayItem]> g2;
        in property <[TrayItem]> g3;
        in property <[TrayItem]> g4;
        in property <[TrayItem]> g5;
        callback toggle();
        callback pick(int);
        icon: state == "listening" ? @image-url("../../ui/mic-listening.svg")
            : state == "finishing" ? @image-url("../../ui/mic-finishing.svg")
            : state == "problem" ? @image-url("../../ui/mic-problem.svg")
            : @image-url("../../ui/mic-idle.svg");
        title: "Voicio";
        tooltip: root.tip;
        clicked => { root.toggle(); }
        Menu {
            for it in root.g0 : MenuItem { title: it.title; enabled: it.enabled; activated => { root.pick(it.id); } }
            if root.g1.length > 0 : MenuSeparator { }
            for it in root.g1 : MenuItem { title: it.title; enabled: it.enabled; activated => { root.pick(it.id); } }
            if root.g2.length > 0 : MenuSeparator { }
            for it in root.g2 : MenuItem { title: it.title; enabled: it.enabled; activated => { root.pick(it.id); } }
            if root.g3.length > 0 : MenuSeparator { }
            for it in root.g3 : MenuItem { title: it.title; enabled: it.enabled; activated => { root.pick(it.id); } }
            if root.g4.length > 0 : MenuSeparator { }
            for it in root.g4 : MenuItem { title: it.title; enabled: it.enabled; activated => { root.pick(it.id); } }
            if root.g5.length > 0 : MenuSeparator { }
            for it in root.g5 : MenuItem { title: it.title; enabled: it.enabled; activated => { root.pick(it.id); } }
        }
    }

    // One live word: it eases in (rise and fade) and settles from dim to bright. `x` and `y` are its
    // place in the text block (the overlay wraps the words itself, so a long dictation takes a second line).
    export struct WordItem {
        text: string,
        alpha: float,
        dy: length,
        bright: float,
        x: length,
        y: length,
    }

    // The floating capsule (Capsule.dc.html). `pill::paint` draws the ink capsule, its border light and the
    // comb into `frame` (a bitmap exactly as many physical pixels as it covers: never resampled); the words sit
    // inside it, 52 pt from its left edge. Settled words are bright, the last few fade in; a caret blinks while
    // it listens. The window is wide (about 70 % of the monitor) and transparent, so the glow is never clipped.
    export component Overlay inherits Window {
        in property <image> frame;
        in property <string> settled;
        in property <string> fresh;
        in property <float> fresh-opacity: 1.0;
        in property <[WordItem]> word-items;
        in property <length> caret-x: 0px;
        in property <length> caret-y: 0px;
        in property <string> caption; // "Tidying…", "Typed · 14 words", "Warming up"
        in property <color> caption-color: #EFE7D7;
        // the pill theme (pill/theme.rs): words, a quiet hint, the capsule's own colour
        in property <color> text-color: #EFE7D7;
        in property <color> hint-color: #F7F3EA.with-alpha(0.7);
        in property <color> ink-color: #16130F;
        in property <color> word-dim: #CDBFA7;
        in property <color> word-bright: #F1EADB;
        in property <color> caret-color: #F2541B;
        in property <string> hint; // "Ctrl+Z to undo" / "Open Voicio to fix"
        // geometry in points, all snapped to whole device pixels by the host
        in property <length> win-w: 600px;
        in property <length> win-h: 126px;
        in property <length> img-x: 0px;
        in property <length> img-w: 600px;
        in property <length> img-h: 126px;
        in property <length> region-x: 0px;
        in property <length> region-y: 0px;
        in property <length> region-w: 0px;
        in property <string> notice-text;
        in property <color> notice-color: #FFC24B;
        out property <length> notice-width: notice-label.preferred-width + hint-label.preferred-width + (root.hint != "" ? 14px : 0px) + 4px;
        out property <length> caption-width: caption-label.preferred-width + hint-label.preferred-width + (root.hint != "" ? 14px : 0px) + 4px;
        in property <bool> show-words: false;
        in property <bool> show-caret: false;
        in property <float> caret-phase: 1.0;
        out property <bool> dark: Palette.color-scheme == ColorScheme.dark;
        // a word's width, reported when it first appears (the host lays the words out and wraps them)
        callback measured(string, length);
        no-frame: true;
        always-on-top: true;
        background: transparent;
        default-font-family: "Inter";
        preferred-width: root.win-w;
        preferred-height: root.win-h;
        title: "Voicio";
        Image {
            source: root.frame;
            image-fit: fill;
            image-rendering: pixelated;
            x: root.img-x;
            y: 0px;
            width: root.img-w;
            height: root.img-h;
        }
        // The text block inside the capsule: right of the comb, left of the padding, two lines high and
        // centred on the capsule, so one line sits in the middle and a second grows the capsule.
        Rectangle {
            x: root.region-x;
            y: root.region-y;
            width: root.region-w;
            height: 40px;
            clip: true;
            notice-label := Text {
                visible: root.notice-text != "";
                x: 0px;
                y: 0px;
                width: parent.width;
                height: 40px;
                text: root.notice-text;
                color: root.notice-color;
                font-size: 13px;
                font-weight: 500;
                vertical-alignment: center;
                wrap: word-wrap;
                overflow: elide;
            }
            caption-label := Text {
                visible: !root.show-words && root.notice-text == "";
                x: 0px;
                y: 0px;
                height: 40px;
                text: root.caption;
                color: root.caption-color;
                font-size: 13px;
                font-weight: 600;
                vertical-alignment: center;
            }
            hint-label := Text {
                // a long message keeps the room: the hint is dropped rather than cut off
                visible: root.hint != "" && !root.show-words && self.x + self.preferred-width <= parent.width;
                x: (root.notice-text != "" ? notice-label.preferred-width : caption-label.preferred-width) + 14px;
                y: 0px;
                text: root.hint;
                color: root.hint-color;
                font-size: 13px;
                font-weight: 600;
                vertical-alignment: center;
                height: 40px;
            }
            // live words: each eases in; the host places them, wrapping to a second line
            for w[i] in root.word-items: Text {
                visible: root.show-words && root.notice-text == "";
                x: w.x;
                y: w.y + w.dy;
                height: 20px;
                text: w.text;
                color: root.word-dim.mix(root.word-bright, w.bright);
                opacity: w.alpha;
                font-size: 14px;
                font-weight: 500;
                vertical-alignment: center;
                init => { root.measured(self.text, self.preferred-width); }
            }
            // the caret glides to the end of the text and blinks softly
            Rectangle {
                visible: root.show-caret;
                x: root.caret-x;
                y: root.caret-y + 2.5px;
                width: 1.6px;
                height: 15px;
                border-radius: 0.8px;
                background: root.caret-color;
                opacity: root.caret-phase;
            }
        }
    }

    // ---- "Paper & Ink" design tokens (light and dark) ---------------------------------------------
    export global Theme {
        // Follows the desktop's light/dark setting; `force` (0 system, 1 light, 2 dark) is for screenshots.
        in-out property <int> force: 0;
        out property <bool> dark: root.force == 2 || (root.force == 0 && Palette.color-scheme == ColorScheme.dark);
        out property <color> page: dark ? rgb(20, 18, 16) : rgb(243, 239, 230);
        out property <color> card: dark ? rgb(32, 29, 25) : rgb(255, 255, 255);
        out property <color> soft: dark ? rgb(42, 38, 33) : rgb(247, 243, 234);
        out property <color> hover: dark ? rgb(42, 38, 33) : rgb(251, 248, 242);
        out property <color> hover2: dark ? rgb(51, 46, 40) : rgb(245, 241, 232);
        out property <color> ink: dark ? rgb(243, 238, 227) : rgb(22, 19, 15);
        out property <color> on-ink: dark ? rgb(22, 19, 15) : rgb(255, 255, 255);
        out property <color> ink-hover: dark ? rgb(255, 255, 255) : rgb(42, 37, 30);
        out property <color> ink-press: dark ? rgb(255, 255, 255) : rgb(0, 0, 0);
        out property <color> on-pastel: rgb(22, 19, 15);
        out property <color> muted: dark ? rgb(176, 168, 154) : rgb(94, 87, 75);
        out property <color> body: dark ? rgb(216, 209, 194) : rgb(61, 55, 46);
        out property <color> line: dark ? rgb(46, 42, 36) : rgb(239, 233, 221);
        out property <color> line2: dark ? rgb(57, 52, 45) : rgb(232, 226, 214);
        out property <color> track: dark ? rgb(58, 53, 46) : rgb(227, 221, 208);
        out property <color> accent: dark ? rgb(255, 106, 51) : rgb(242, 84, 27);
        out property <color> link: dark ? rgb(255, 148, 102) : rgb(184, 58, 14);
        out property <color> link-deep: dark ? rgb(255, 176, 138) : rgb(138, 42, 8);
        out property <color> peach-wash: dark ? rgb(46, 33, 26) : rgb(255, 241, 232);
        out property <color> peach-edge: dark ? rgb(74, 49, 37) : rgb(255, 215, 192);
        out property <color> peach-edge2: dark ? rgb(90, 58, 42) : rgb(255, 220, 200);
        out property <color> placeholder: dark ? rgb(150, 142, 128) : rgb(110, 103, 91);
        out property <color> green: dark ? rgb(120, 190, 60) : rgb(78, 154, 19);
        out property <color> green-soft: dark ? rgb(35, 50, 26) : rgb(234, 248, 210);
        out property <color> green-ink: dark ? rgb(182, 226, 126) : rgb(47, 91, 11);
        out property <color> blue-soft: dark ? rgb(29, 43, 60) : rgb(226, 240, 255);
        out property <color> blue-ink: dark ? rgb(142, 193, 255) : rgb(31, 78, 140);
        out property <color> peach-soft: dark ? rgb(58, 38, 27) : rgb(255, 227, 211);
        out property <color> yellow-soft: dark ? rgb(58, 50, 22) : rgb(255, 240, 184);
        out property <color> yellow-ink: dark ? rgb(240, 210, 107) : rgb(107, 78, 0);
        out property <color> danger: dark ? rgb(255, 138, 122) : rgb(180, 35, 24);
        out property <color> danger-soft: dark ? rgb(60, 31, 27) : rgb(255, 228, 222);
        out property <color> warn: dark ? rgb(240, 180, 60) : rgb(201, 138, 0);
        out property <color> warn-soft: dark ? rgb(58, 47, 20) : rgb(255, 243, 214);
        out property <color> warn-ink: dark ? rgb(244, 208, 120) : rgb(107, 78, 0);
        out property <color> edge: dark ? rgb(96, 89, 78) : rgb(201, 193, 178);
        // the floating capsule is always ink, whatever the scheme
        out property <color> capsule: rgb(22, 19, 15);
        out property <color> capsule-text: rgb(247, 243, 234);
        // tinted icon squares: pastel on paper, deep and quiet on dark
        out property <color> t-peach: dark ? rgb(78, 52, 38) : rgb(255, 216, 194);
        out property <color> t-blue: dark ? rgb(38, 55, 76) : rgb(217, 236, 255);
        out property <color> t-lime: dark ? rgb(48, 64, 33) : rgb(230, 247, 196);
        out property <color> t-yellow: dark ? rgb(76, 64, 28) : rgb(255, 231, 168);
        out property <color> t-violet: dark ? rgb(57, 48, 82) : rgb(235, 228, 255);
        out property <color> t-sand: dark ? rgb(62, 57, 49) : rgb(232, 226, 214);
        out property <color> tile-ink: dark ? rgb(243, 238, 227) : rgb(22, 19, 15);
        out property <string> head: "Bricolage Grotesque";
    }

    // 24x24 line icon; pass SVG path data.
    component Glyph inherits Path {
        in property <string> d;
        in property <color> tint: Theme.ink;
        in property <length> size: 15px;
        in property <length> weight: 2.2px;
        commands: root.d;
        stroke: root.tint;
        stroke-width: root.weight;
        stroke-line-cap: round;
        stroke-line-join: round;
        fill: transparent;
        width: root.size;
        height: root.size;
        viewbox-width: 24;
        viewbox-height: 24;
    }

    // The honeycomb v2 (Honeycomb2.dc.html): 37 soft pointy-top hexagons in rings of 1, 6, 12 and
    // 18, so the whole mark is a hexagon. `size` is the comb's box. `look`: 0 brand (orange core,
    // cream cells fading outward), 1 microphone (green, the inner rings swell with `level`),
    // 2 home hero (orange / peach / ink), 3 download (cells light up to `fill`), 4 tick (lime).
    component Comb inherits Rectangle {
        in property <length> size: 32px;
        in property <int> look: 0;
        in property <float> level: 0;
        in property <float> fill: 0;
        property <length> s: root.size / 11.6;
        width: root.size;
        height: root.size;
        for i in 37: Path {
            property <int> r: i < 4 ? -3 : i < 9 ? -2 : i < 15 ? -1 : i < 22 ? 0 : i < 28 ? 1 : i < 33 ? 2 : 3;
            property <int> start: r == -3 ? 0 : r == -2 ? 4 : r == -1 ? 9 : r == 0 ? 15 : r == 1 ? 22 : r == 2 ? 28 : 33;
            property <int> q: Math.max(-3, -3 - r) + (i - start);
            property <int> g: Math.max(Math.abs(q), Math.max(Math.abs(r), Math.abs(q + r)));
            property <bool> on-tick: (q == -1 && r == -1) || (q == -1 && r == 0) || (q == -1 && r == 1) || (q == 0 && r == 0) || (q == 1 && r == -1) || (q == 2 && r == -2) || (q == 3 && r == -3);
            property <float> k: root.look == 1 && g <= 1 ? 0.92 + 0.2 * root.level : root.look == 4 ? (on-tick ? 1.04 : 0.88) : 1;
            property <length> rad: root.s * 0.82 * k;
            commands: "M-0.242 -0.860 Q0.000 -1.000 0.242 -0.860 L0.624 -0.640 Q0.866 -0.500 0.866 -0.220 L0.866 0.220 Q0.866 0.500 0.624 0.640 L0.242 0.860 Q0.000 1.000 -0.242 0.860 L-0.624 0.640 Q-0.866 0.500 -0.866 0.220 L-0.866 -0.220 Q-0.866 -0.500 -0.624 -0.640 Z";
            viewbox-x: -1;
            viewbox-y: -1;
            viewbox-width: 2;
            viewbox-height: 2;
            width: 2 * rad;
            height: 2 * rad;
            x: root.size / 2 + root.s * 1.7320508 * (q + r / 2) - rad;
            y: root.size / 2 + root.s * 1.5 * r - rad;
            stroke-width: 0px;
            fill: root.look == 0 ? (g == 0 ? @linear-gradient(135deg, #FFC9AA 0%, #FF7A45 45%, #B8380B 100%) : @linear-gradient(135deg, #FFFFFF 0%, #F1EADB 55%, #CDBFA7 100%))
                : root.look == 1 ? (g == 0 ? #4E9A13 : g <= 2 ? #8BCB45 : #16130F)
                : root.look == 2 ? (g == 0 ? #F2541B : g <= 2 ? #FF9466 : #16130F)
                : root.look == 3 ? (i / 37 < root.fill ? #F2541B : #16130F)
                : (on-tick ? #B8F06A : #F7F3EA);
            opacity: root.look == 0 ? (g == 0 ? 1 : g == 1 ? 0.92 : g == 2 ? 0.62 : 0.32)
                : root.look == 1 ? (g <= 1 ? 1 : g == 2 ? 0.6 : 0.15)
                : root.look == 2 ? (g <= 1 ? 1 : g == 2 ? 0.55 : 0.18)
                : root.look == 3 ? (i / 37 < root.fill ? 1 : 0.1)
                : (on-tick ? 1 : 0.22);
        }
    }

    // The app mark: the comb on an ink tile.
    component Mark inherits Rectangle {
        in property <length> size: 40px;
        width: root.size;
        height: root.size;
        Image { source: @image-url("../../ui/voicio.svg"); width: root.size; height: root.size; }
    }

    // The keyboard focus ring (Tab): an accent outline just outside its parent. Never shown for mouse clicks.
    component Ring inherits Rectangle {
        in property <bool> on;
        in property <length> r: 14px;
        in property <length> w;
        in property <length> h;
        x: -3px; y: -3px;
        width: root.w + 6px;
        height: root.h + 6px;
        visible: root.on;
        border-radius: root.r + 3px;
        border-width: 2px;
        border-color: Theme.accent;
        background: transparent;
    }

    // A button. Primary = ink, otherwise the given fill.
    component Btn inherits Rectangle {
        in property <string> text;
        in property <bool> primary: false;
        in property <bool> enabled: true;
        in property <string> icon;
        in property <color> fill: Theme.soft;
        in property <color> ink: Theme.ink;
        in property <length> h: 48px;
        in property <length> r: 16px;
        in property <length> pad: 20px;
        in property <length> fs: 15px;
        in property <int> fw: 600;
        callback clicked();
        height: root.h;
        min-width: label.preferred-width;
        horizontal-stretch: 0;
        border-radius: root.r;
        opacity: root.enabled ? 1.0 : 0.45;
        accessible-role: button;
        accessible-label: root.text;
        accessible-enabled: root.enabled;
        accessible-action-default => { if root.enabled { root.clicked(); } }
        background: root.primary ? (ta.pressed ? Theme.ink-press : ta.has-hover && root.enabled ? Theme.ink-hover : Theme.ink)
            : (ta.pressed ? root.fill.darker(0.08) : ta.has-hover && root.enabled ? root.fill.darker(0.04) : root.fill);
        animate background { duration: 120ms; }
        label := HorizontalLayout {
            padding-left: root.pad;
            padding-right: root.pad;
            spacing: 8px;
            alignment: center;
            if root.icon != "": Glyph { d: root.icon; tint: root.primary ? Theme.on-ink : root.ink; size: 16px; weight: 2.4px; y: (parent.height - self.height) / 2; }
            Text {
                text: root.text;
                vertical-alignment: center;
                font-size: root.fs;
                font-weight: root.primary ? 700 : root.fw;
                color: root.primary ? Theme.on-ink : root.ink;
            }
        }
        ta := TouchArea {
            enabled: root.enabled;
            mouse-cursor: root.enabled ? MouseCursor.pointer : MouseCursor.default;
            clicked => { root.clicked(); }
        }
        fs := FocusScope { enabled: root.enabled; focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.clicked(); accept } else { reject } } }
        Ring { on: fs.has-focus; r: root.r; w: parent.width; h: parent.height; }
    }

    // A square icon button (copy, delete, remove).
    component IconBtn inherits Rectangle {
        in property <string> icon;
        in property <color> tint: Theme.ink;
        in property <length> size: 40px;
        in property <string> label;
        callback clicked();
        width: root.size;
        height: root.size;
        border-radius: root.size * 0.3;
        accessible-role: button;
        accessible-label: root.label;
        accessible-action-default => { root.clicked(); }
        background: ta.has-hover ? Theme.line : Theme.card;
        animate background { duration: 120ms; }
        Glyph { d: root.icon; tint: root.tint; size: root.size * 0.4; weight: 2px; x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2; }
        ta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.clicked(); } }
        fs := FocusScope { focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.clicked(); accept } else { reject } } }
        Ring { on: fs.has-focus; r: root.size * 0.3; w: parent.width; h: parent.height; }
    }

    component Chip inherits Rectangle {
        in property <string> text;
        in property <color> fg: Theme.ink;
        in property <color> bg: Theme.card;
        in property <length> fs: 13px;
        in property <length> padx: 11px;
        in property <length> h: 24px;
        height: root.h;
        border-radius: root.h / 2;
        background: root.bg;
        horizontal-stretch: 0;
        min-width: t.preferred-width + 2 * root.padx;
        t := Text { x: root.padx; text: root.text; font-size: root.fs; font-weight: 700; color: root.fg; vertical-alignment: center; height: parent.height; }
    }

    // A keyboard key: white face, ink ring and an ink "drop" below it.
    component KeyCap inherits Rectangle {
        in property <string> label;
        in property <length> fs: 18px;
        in property <length> ring: 2px;
        in property <length> drop: 4px;
        in property <length> r: 14px;
        in property <length> padx: 14px;
        in property <bool> capturing: false;
        callback clicked();
        min-width: t.preferred-width + 2 * root.padx;
        horizontal-stretch: 0;
        Rectangle { y: root.drop; width: parent.width + 2 * root.ring; x: -root.ring; height: parent.height + root.ring; border-radius: root.r + root.ring; background: Theme.ink; }
        Rectangle {
            x: -root.ring; y: -root.ring; width: parent.width + 2 * root.ring; height: parent.height + 2 * root.ring;
            border-radius: root.r + root.ring; background: Theme.ink;
            Rectangle { x: root.ring; y: root.ring; width: parent.width - 2 * root.ring; height: parent.height - 2 * root.ring; border-radius: root.r; background: root.capturing ? Theme.peach-wash : ta.has-hover ? Theme.hover : Theme.card; }
        }
        t := Text {
            text: root.capturing ? "Press a key…" : root.label;
            font-family: root.capturing ? "Inter" : Theme.head;
            font-size: root.capturing ? max(13px, root.fs * 0.32) : root.fs;
            font-weight: 800;
            letter-spacing: root.capturing ? 0px : -root.fs * 0.03;
            color: Theme.ink;
            horizontal-alignment: center;
            vertical-alignment: center;
            width: parent.width;
            height: parent.height;
        }
        ta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.clicked(); } }
        fs := FocusScope { focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.clicked(); accept } else { reject } } }
        Ring { on: fs.has-focus; r: root.r + root.ring; w: parent.width; h: parent.height; }
    }

    // On/off switch, 52 x 30 (Settings.dc.html).
    component Toggle inherits Rectangle {
        in-out property <bool> checked;
        callback toggled(bool);
        width: 52px;
        height: 30px;
        border-radius: 15px;
        horizontal-stretch: 0;
        accessible-role: switch;
        accessible-checkable: true;
        accessible-checked: root.checked;
        accessible-action-default => { root.checked = !root.checked; root.toggled(root.checked); }
        background: root.checked ? Theme.accent : Theme.track;
        animate background { duration: 160ms; }
        Rectangle {
            x: root.checked ? 25px : 3px;
            y: 3px;
            width: 24px;
            height: 24px;
            border-radius: 12px;
            background: Theme.card;
            drop-shadow-blur: 3px;
            drop-shadow-offset-y: 1px;
            drop-shadow-color: rgba(0, 0, 0, 0.2);
            animate x { duration: 180ms; easing: cubic-bezier(0.3, 1.4, 0.5, 1); }
        }
        TouchArea { y: -4px; height: parent.height + 8px; mouse-cursor: MouseCursor.pointer; clicked => { root.checked = !root.checked; root.toggled(root.checked); } }
        fs := FocusScope { focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.checked = !root.checked; root.toggled(root.checked); accept } else { reject } } }
        Ring { on: fs.has-focus; r: 15px; w: parent.width; h: parent.height; }
    }

    // Segmented choice (Settings.dc.html): a sand track, the choice on a white thumb.
    component Seg inherits Rectangle {
        in property <[string]> options;
        in-out property <int> index;
        callback picked(int);
        height: 48px;
        border-radius: 14px;
        background: Theme.page;
        property <length> seg: (self.width - 8px - (root.options.length - 1) * 4px) / root.options.length;
        for o[i] in root.options: Rectangle {
            x: 4px + i * (root.seg + 4px);
            y: 4px;
            width: root.seg;
            height: parent.height - 8px;
            border-radius: 11px;
            background: root.index == i ? (Theme.dark ? Theme.hover2 : Theme.card) : sg.has-hover ? Theme.card.with-alpha(0.5) : transparent;
            border-width: root.index == i && Theme.dark ? 1px : 0px;
            border-color: Theme.line2;
            animate background { duration: 120ms; }
            accessible-role: radio-button;
            accessible-label: o;
            accessible-checkable: true;
            accessible-checked: root.index == i;
            drop-shadow-blur: root.index == i ? 6px : 0px;
            drop-shadow-offset-y: 2px;
            drop-shadow-color: rgba(60, 40, 10, 0.12);
            Text { text: o; horizontal-alignment: center; vertical-alignment: center; font-size: 14px; font-weight: 700; color: root.index == i ? Theme.ink : Theme.body; width: parent.width; height: parent.height; }
            sg := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.index = i; root.picked(i); } }
            sf := FocusScope {
                focus-on-click: false;
                key-pressed(e) => {
                    if e.text == " " || e.text == Key.Return { root.index = i; root.picked(i); accept }
                    else if e.text == Key.RightArrow && i + 1 < root.options.length { root.index = i + 1; root.picked(i + 1); accept }
                    else if e.text == Key.LeftArrow && i > 0 { root.index = i - 1; root.picked(i - 1); accept }
                    else { reject }
                }
            }
            Ring { on: sf.has-focus; r: 11px; w: parent.width; h: parent.height; }
        }
    }

    // A text field: white box, 2px sand border (ink while typing), placeholder.
    component Field inherits Rectangle {
        in property <string> placeholder;
        in-out property <string> text <=> input.text;
        in property <bool> multiline: false;
        in property <bool> password: false;
        in property <bool> search: false;
        in property <length> fs: 15px;
        callback edited(string);
        callback accepted(string);
        min-height: 48px;
        border-radius: root.search ? 16px : 14px;
        background: root.search ? Theme.soft : Theme.card;
        border-width: root.search ? 0px : 2px;
        border-color: input.has-focus ? Theme.accent : Theme.line2;
        animate border-color { duration: 120ms; }
        if root.search: Glyph { x: 16px; y: (parent.height - self.height) / 2; d: "M11 4a7 7 0 1 1 0 14 7 7 0 0 1 0-14z M20 20l-4-4"; tint: Theme.muted; size: 16px; weight: 2.4px; }
        property <length> left: root.search ? 42px : 14px;
        Text {
            x: root.left;
            y: root.multiline ? 16px : 0px;
            width: parent.width - root.left - 14px;
            height: root.multiline ? self.preferred-height : parent.height;
            visible: input.text == "";
            text: root.placeholder;
            color: Theme.placeholder;
            font-size: root.fs;
            wrap: word-wrap;
            vertical-alignment: root.multiline ? top : center;
        }
        input := TextInput {
            x: root.left;
            y: root.multiline ? 16px : 0px;
            width: parent.width - root.left - 14px;
            height: root.multiline ? parent.height - 32px : parent.height;
            single-line: !root.multiline;
            wrap: root.multiline ? word-wrap : no-wrap;
            input-type: root.password ? InputType.password : InputType.text;
            font-size: root.fs;
            color: Theme.ink;
            selection-background-color: Theme.peach-edge;
            vertical-alignment: root.multiline ? top : center;
            edited => { root.edited(self.text); }
            accepted => { root.accepted(self.text); }
        }
    }


    component H1 inherits Text {
        font-family: Theme.head;
        font-size: 44px;
        font-weight: 800;
        letter-spacing: -1.4px;
        color: Theme.ink;
        wrap: word-wrap;
    }

    component H2 inherits Text {
        font-family: Theme.head;
        font-size: 24px;
        font-weight: 800;
        letter-spacing: -0.4px;
        color: Theme.ink;
    }

    component Link inherits Text {
        callback clicked();
        font-size: 14px; min-height: 40px; vertical-alignment: center;
        font-weight: 600;
        color: lta.has-hover ? Theme.link-deep : Theme.link;
        lta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.clicked(); } }
    }

    // Eyebrow over a setup title: "STEP 2 · MICROPHONE".
    component Eyebrow inherits Text {
        font-size: 13px;
        font-weight: 700;
        letter-spacing: 1.2px;
        color: Theme.link;
    }

    // A small tinted icon square (sidebar, setup points, settings groups).
    component Tile inherits Rectangle {
        in property <string> icon;
        in property <length> size: 28px;
        in property <length> glyph: 15px;
        in property <color> tint: Theme.tile-ink;
        width: root.size;
        height: root.size;
        border-radius: root.size * 0.32;
        Glyph { d: root.icon; size: root.glyph; tint: root.tint; x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2; }
    }

    // A badge with two letters (language models, cloud providers).
    component Badge inherits Rectangle {
        in property <string> mark;
        in property <length> size: 46px;
        width: root.size;
        height: root.size;
        border-radius: 14px;
        Text { text: root.mark; font-size: 16px; font-weight: 800; color: Theme.on-pastel; horizontal-alignment: center; vertical-alignment: center; width: parent.width; height: parent.height; }
    }

    component Bar inherits Rectangle {
        in property <float> value;
        in property <color> fill: Theme.accent;
        height: 6px;
        border-radius: 3px;
        background: Theme.line2;
        clip: true;
        Rectangle { x: 0px; width: parent.width * Math.max(0, Math.min(1, root.value)); height: parent.height; border-radius: 3px; background: root.fill; animate width { duration: 200ms; } }
    }

    // The sidebar (Sidebar.dc.html): mark, six pages with tinted icon squares, and the pack switcher.
    component Sidebar inherits Rectangle {
        in-out property <int> page;
        in property <[PackRow]> packs;
        in property <int> pack-index;
        in property <string> pack-sub;
        in property <string> speech-name;
        in property <[LangRow]> voice-rows;
        callback use-model(string);
        callback get-model(string);
        in-out property <bool> menu-open;
        callback pick-pack(int);
        width: 248px;
        background: Theme.page;
        VerticalLayout {
            padding-top: 24px;
            padding-left: 16px;
            padding-right: 16px;
            padding-bottom: 18px;
            spacing: 4px;
            HorizontalLayout {
                padding-left: 8px;
                padding-bottom: 28px;
                spacing: 10px;
                alignment: start;
                Mark { size: 40px; }
                Text { text: "voicio"; font-family: Theme.head; font-weight: 800; font-size: 25px; letter-spacing: -0.8px; color: Theme.ink; vertical-alignment: center; }
            }
            for item[i] in [
                { id: 0, label: "Home", tint: Theme.t-peach, d: "M3 11l9-7 9 7 M5 10v10h14V10" },
                { id: 1, label: "History", tint: Theme.t-blue, d: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18z M12 7v5l3 2" },
                { id: 6, label: "Meetings", tint: Theme.t-violet, d: "M9 4a3 3 0 1 1 0 6 3 3 0 0 1 0-6z M3 20v-1a6 6 0 0 1 12 0v1 M16 5a3 3 0 0 1 0 6 M18 14a5 5 0 0 1 3 5v1" },
                { id: 5, label: "Dictionary", tint: Theme.t-lime, d: "M5 4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3z M5 17a3 3 0 0 1 3-3h11" },
                { id: 2, label: "Models", tint: Theme.t-yellow, d: "M12 3l8 4.5v9L12 21l-8-4.5v-9z M4 7.5l8 4.5 8-4.5 M12 12v9" },
                { id: 3, label: "Settings", tint: Theme.t-violet, d: "M4 7h10 M18 7h2 M4 17h4 M12 17h8 M16 5v4 M10 15v4" },
                { id: 4, label: "About", tint: Theme.t-sand, d: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18z M12 11v6 M12 7.5v.5" },
            ]: Rectangle {
                height: 46px;
                border-radius: 14px;
                background: root.page == item.id ? Theme.card : nta.has-hover ? Theme.card.with-alpha(0.5) : transparent;
                animate background { duration: 120ms; }
                accessible-role: tab;
                accessible-label: item.label;
                accessible-checkable: true;
                accessible-checked: root.page == item.id;
                drop-shadow-blur: root.page == item.id ? 14px : 0px;
                drop-shadow-offset-y: 4px;
                drop-shadow-color: rgba(60, 40, 10, 0.08);
                HorizontalLayout {
                    padding-left: 10px;
                    spacing: 12px;
                    alignment: start;
                    Tile { icon: item.d; background: item.tint; y: (parent.height - self.height) / 2; }
                    Text { text: item.label; font-size: 15px; font-weight: root.page == item.id ? 700 : 500; color: Theme.ink; vertical-alignment: center; }
                }
                nta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.page = item.id; root.menu-open = false; } }
                nf := FocusScope { focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.page = item.id; root.menu-open = false; accept } else if e.text == Key.Escape && root.menu-open { root.menu-open = false; accept } else { reject } } }
                Ring { on: nf.has-focus; r: 14px; w: parent.width; h: parent.height; }
            }
            Rectangle { vertical-stretch: 1; min-height: 24px; }
            switcher := Rectangle {
                height: 78px;
                border-radius: 18px;
                background: sta.has-hover ? Theme.hover : Theme.card;
                animate background { duration: 120ms; }
                accessible-role: button;
                accessible-label: "Switch speech model";
                accessible-expandable: true;
                accessible-expanded: root.menu-open;
                drop-shadow-blur: 14px;
                drop-shadow-offset-y: 4px;
                drop-shadow-color: rgba(60, 40, 10, 0.08);
                HorizontalLayout {
                    padding-left: 12px;
                    padding-right: 12px;
                    spacing: 10px;
                    Rectangle {
                        width: 36px; height: 36px; y: (parent.height - self.height) / 2; border-radius: 11px;
                        background: Theme.t-peach;
                        Glyph { d: "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0 M12 18v3"; size: 16px; weight: 2.4px; tint: Theme.tile-ink; x: 10px; y: 10px; }
                    }
                    VerticalLayout {
                        alignment: center;
                        spacing: 2px;
                        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                        Text { text: root.speech-name != "" ? root.speech-name : (root.packs.length > root.pack-index ? root.packs[root.pack-index].short : ""); font-size: 14px; font-weight: 700; color: Theme.ink; wrap: word-wrap; }
                        Text { text: root.pack-sub; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                    }
                    Glyph { d: root.menu-open ? "M7 10l5 5 5-5" : "M7 14l5-5 5 5"; size: 16px; weight: 2.4px; y: (parent.height - self.height) / 2; }
                }
                sta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.menu-open = !root.menu-open; } }
                sf := FocusScope {
                    focus-on-click: false;
                    key-pressed(e) => {
                        if e.text == " " || e.text == Key.Return { root.menu-open = !root.menu-open; accept }
                        else if e.text == Key.Escape && root.menu-open { root.menu-open = false; accept }
                        else { reject }
                    }
                }
                Ring { on: sf.has-focus; r: 18px; w: parent.width; h: parent.height; }
            }
        }
        if root.menu-open: Rectangle {
            x: 16px;
            width: parent.width - 32px;
            height: menu.preferred-height;
            y: parent.height - 18px - 62px - 8px - self.height;
            border-radius: 18px;
            background: Theme.card;
            drop-shadow-blur: 34px;
            drop-shadow-offset-y: 14px;
            drop-shadow-color: rgba(60, 40, 10, 0.16);
            menu := VerticalLayout {
                padding: 6px;
                spacing: 2px;
                Text { text: "SWITCH MODEL"; font-size: 13px; font-weight: 700; letter-spacing: 1px; color: Theme.muted; height: 28px; vertical-alignment: center; x: 10px; }
                ScrollView {
                    height: min(root.voice-rows.length * 50px, 290px);
                    VerticalLayout {
                        spacing: 2px;
                    for l in root.voice-rows: Rectangle {
                        min-height: 48px;
                        border-radius: 12px;
                        background: l.in-use ? Theme.soft : mta.has-hover ? Theme.hover : transparent;
                        HorizontalLayout {
                            padding-left: 10px;
                            padding-right: 10px;
                            spacing: 10px;
                            Rectangle { width: 14px; height: 14px; y: (parent.height - self.height) / 2; border-radius: 5px; background: l.tint; }
                            VerticalLayout {
                                alignment: center;
                                spacing: 1px;
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                Text { text: l.name; font-size: 13px; font-weight: 700; color: Theme.ink; overflow: elide; }
                                Text { text: l.installed ? l.short + " · installed" : l.short + " · download"; font-size: 13px; color: Theme.muted; overflow: elide; }
                            }
                            Chip {
                                y: (parent.height - self.height) / 2;
                                h: 22px;
                                fs: 13px;
                                padx: 8px;
                                text: l.in-use ? "In use" : l.busy ? Math.round(l.progress * 100) + "%" : l.installed ? "Switch" : "Get";
                                bg: l.in-use ? Theme.ink : l.installed ? Theme.line : Theme.accent;
                                fg: l.in-use ? Theme.on-ink : l.installed ? Theme.body : #FFFFFF;
                            }
                        }
                        mta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.menu-open = false; if l.installed { root.use-model(l.id); } else { root.get-model(l.id); } } }
                        mf := FocusScope {
                            focus-on-click: false;
                            key-pressed(e) => {
                                if e.text == " " || e.text == Key.Return { root.menu-open = false; if l.installed { root.use-model(l.id); } else { root.get-model(l.id); } accept }
                                else if e.text == Key.Escape { root.menu-open = false; accept }
                                else { reject }
                            }
                        }
                        Ring { on: mf.has-focus; r: 12px; w: parent.width; h: parent.height; }
                    }
                    }
                }
                Rectangle {
                    height: 44px;
                    Rectangle { y: 4px; height: 1px; background: Theme.line; }
                    Text { x: 10px; y: 4px; height: 40px; text: "All models and languages"; font-size: 13px; font-weight: 700; color: Theme.link; vertical-alignment: center; }
                    TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.menu-open = false; root.page = 2; } }
                }
                Rectangle {
                    height: 36px;
                    Text { x: 10px; height: 36px; text: "Use a cloud provider"; font-size: 13px; font-weight: 600; color: Theme.body; vertical-alignment: center; }
                    TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.menu-open = false; root.page = 3; } }
                }
            }
        }
    }

    // One cell of Home's "current setup" strip: what it is, and a click goes to where it is changed.
    component SetupCell inherits Rectangle {
        in property <string> label;
        in property <string> value;
        in property <string> more; // detail appended by the page when the window is wide
        callback clicked();
        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
        height: 54px;
        border-radius: 14px;
        background: ta.has-hover ? Theme.card : Theme.card.with-alpha(0.72);
        animate background { duration: 120ms; }
        accessible-role: button;
        accessible-label: root.label + ": " + root.value + root.more;
        accessible-action-default => { root.clicked(); }
        VerticalLayout {
            padding-left: 14px; padding-right: 12px; padding-top: 8px; padding-bottom: 8px;
            spacing: 1px;
            alignment: center;
            Text { text: root.label; font-size: 13px; font-weight: 700; letter-spacing: 1px; color: Theme.muted; overflow: elide; }
            Text { text: root.value + root.more; font-size: 14px; font-weight: 700; color: Theme.ink; overflow: elide; }
        }
        ta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.clicked(); } }
        fs := FocusScope { focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.clicked(); accept } else { reject } } }
        Ring { on: fs.has-focus; r: 14px; w: parent.width; h: parent.height; }
    }

    // A white card on the soft surface: one setting per row (Settings.dc.html).
    component Group inherits Rectangle {
        in property <string> title;
        in property <string> note;
        in property <string> icon;
        in property <color> tint;
        border-radius: 24px;
        background: Theme.soft;
        VerticalLayout {
            padding: 8px;
            HorizontalLayout {
                padding-left: 16px;
                padding-top: 14px;
                padding-bottom: 8px;
                padding-right: 16px;
                spacing: 10px;
                alignment: start;
                Tile { icon: root.icon; background: root.tint; }
                Text { text: root.title; font-family: Theme.head; font-size: 20px; font-weight: 800; color: Theme.ink; vertical-alignment: center; }
                if root.note != "": Text { text: root.note; font-size: 13px; font-weight: 600; color: Theme.muted; vertical-alignment: center; }
            }
            Rectangle {
                background: Theme.card;
                border-radius: 18px;
                VerticalLayout { @children }
            }
        }
    }

    // One row of a Group: title and hint on the left, a control on the right.
    component Row inherits Rectangle {
        in property <string> title;
        in property <string> hint;
        in property <bool> last: false;
        min-height: 72px;
        HorizontalLayout {
            padding: 16px;
            spacing: 14px;
            VerticalLayout {
                alignment: center;
                spacing: 3px;
                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                Text { text: root.title; font-size: 15px; font-weight: 700; color: Theme.ink; wrap: word-wrap; }
                if root.hint != "": Text { text: root.hint; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
            }
            @children
        }
        if !root.last: Rectangle { y: parent.height - 1.5px; height: 1.5px; background: Theme.page; }
    }


    // A card with a gradient and an optional radial glow. Slint's software renderer fills gradients
    // as plain rectangles (no rounded corners), so the four corners are masked with quarter circles
    // in the colour the gradient has there, over the colour `behind` the card.
    component GradCard inherits Rectangle {
        in property <color> from;
        in property <color> to;
        in property <angle> angle: 150deg;
        in property <bool> has-glow: false;
        in property <color> glow;
        in property <float> gx: 0.5;
        in property <float> gy: 0.5;
        in property <float> gsize: 1.3;
        in property <length> r: 26px;
        in property <color> behind: Theme.card;
        in property <length> ring: 0px;
        in property <color> ring-color: transparent;
        clip: true;
        border-radius: Theme.dark ? root.r : 0px;
        background: Theme.dark ? Theme.soft : @linear-gradient(root.angle, root.from 0%, root.to 100%);
        if root.has-glow && !Theme.dark: Rectangle {
            width: parent.width * root.gsize;
            height: self.width;
            x: parent.width * root.gx - self.width / 2;
            y: parent.height * root.gy - self.height / 2;
            background: @radial-gradient(circle, Theme.dark ? root.glow.with-alpha(0.16) : root.glow 0%, root.glow.transparentize(1) 55%);
        }
        @children
        // a gradient does not follow border-radius on every renderer: mask each corner with an exact
        // quarter-circle cut-out in the surface colour instead, so the true gradient shows to the edge
        for k in (Theme.dark ? 0 : 4): Path {
            x: (k == 1 || k == 2) ? parent.width - root.r : 0px;
            y: k >= 2 ? parent.height - root.r : 0px;
            width: root.r;
            height: root.r;
            viewbox-width: root.r / 1px;
            viewbox-height: root.r / 1px;
            fill: root.behind;
            commands: k == 0 ? "M 0 0 L " + root.r / 1px + " 0 A " + root.r / 1px + " " + root.r / 1px + " 0 0 0 0 " + root.r / 1px + " Z"
                : k == 1 ? "M " + root.r / 1px + " 0 L 0 0 A " + root.r / 1px + " " + root.r / 1px + " 0 0 1 " + root.r / 1px + " " + root.r / 1px + " Z"
                : k == 2 ? "M " + root.r / 1px + " " + root.r / 1px + " L " + root.r / 1px + " 0 A " + root.r / 1px + " " + root.r / 1px + " 0 0 1 0 " + root.r / 1px + " Z"
                : "M 0 " + root.r / 1px + " L " + root.r / 1px + " " + root.r / 1px + " A " + root.r / 1px + " " + root.r / 1px + " 0 0 1 0 0 Z";
        }
        if root.ring > 0px: Rectangle {
            border-radius: root.r;
            border-width: root.ring;
            border-color: root.ring-color;
            background: transparent;
        }
    }

    // One speech model: badge, name, one plain line, and one button. state: 0 in use, 1 ready to use,
    // 2 needs downloading, 3 downloading.
    component ModelRow inherits Rectangle {
        in property <string> mark;
        in property <color> tint;
        in property <string> name;
        in property <string> sub;
        in property <string> chip;
        in property <color> chip-bg: Theme.green-soft;
        in property <color> chip-fg: Theme.green-ink;
        in property <int> state;
        in property <float> progress;
        in property <string> status;
        in property <bool> removable;
        in property <bool> disabled;
        in property <string> in-use-text: "In use";
        in property <string> use-text: "Use";
        // model card (shown by "Details"): role badge, longer text, caveat, fact table
        in property <string> role;
        in property <string> blurb;
        in property <string> note;
        in property <[Fact]> facts;
        in-out property <bool> open;
        callback act();
        callback remove();
        border-radius: 20px;
        background: Theme.soft;
        min-height: lr.preferred-height;
        lr := VerticalLayout {
            padding-top: 12px;
            padding-bottom: 12px;
            padding-left: 14px;
            padding-right: 14px;
            spacing: 8px;
            HorizontalLayout {
                spacing: 14px;
                Badge { mark: root.mark; background: root.tint; y: (parent.height - self.height) / 2; }
                VerticalLayout {
                    alignment: center;
                    spacing: 2px;
                    horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                    Text { text: root.name; font-size: 15px; font-weight: 700; color: Theme.ink; wrap: word-wrap; }
                    if root.chip != "": HorizontalLayout { alignment: start; Chip { text: root.chip; bg: root.chip-bg; fg: root.chip-fg; fs: 13px; h: 22px; padx: 9px; } }
                    Text { text: root.sub; font-size: 13px; color: Theme.body; wrap: word-wrap; }
                }
                if root.removable && root.state == 1: IconBtn { icon: "M4 7h16 M10 11v6 M14 11v6 M6 7l1 13h10l1-13 M9 7V4h6v3"; tint: Theme.danger; size: 42px; y: (parent.height - self.height) / 2; clicked => { root.remove(); } }
                Rectangle {
                    width: max(104px, lb.preferred-width + 32px);
                    height: 42px;
                    y: (parent.height - self.height) / 2;
                    border-radius: 13px;
                    background: root.state == 0 ? Theme.ink : root.state != 2 ? (lta.has-hover ? Theme.hover : Theme.card) : (lta.has-hover ? Theme.accent.darker(0.12) : Theme.accent);
                    opacity: root.state == 2 && root.disabled ? 0.5 : 1;
                    lb := Text { text: root.state == 0 ? root.in-use-text : root.state == 3 ? "Cancel" : root.state == 1 ? root.use-text : "Download"; font-size: 13px; font-weight: 700; color: root.state == 0 ? Theme.on-ink : Theme.ink; horizontal-alignment: center; vertical-alignment: center; width: parent.width; height: parent.height; }
                    lta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { if root.state != 0 { root.act(); } } }
                }
            }
            if root.state == 3: HorizontalLayout {
                padding-left: 60px;
                spacing: 12px;
                Bar { value: root.progress; horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; y: (parent.height - self.height) / 2; }
                Text { text: root.status; font-size: 13px; font-weight: 600; color: Theme.body; }
            }
            if root.facts.length > 0: HorizontalLayout {
                padding-left: 60px;
                alignment: start;
                Rectangle {
                    height: 32px;
                    width: dt.preferred-width + 8px;
                    accessible-role: button;
                    accessible-label: (root.open ? "Hide details of " : "Show details of ") + root.name;
                    accessible-action-default => { root.open = !root.open; }
                    dt := Text { text: root.open ? "Hide details" : "Details"; font-size: 13px; font-weight: 600; color: dta.has-hover ? Theme.link-deep : Theme.link; vertical-alignment: center; height: parent.height; }
                    dta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.open = !root.open; } }
                    df := FocusScope { focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.open = !root.open; accept } else { reject } } }
                    Ring { on: df.has-focus; r: 8px; w: parent.width; h: parent.height; }
                }
            }
            if root.open && root.facts.length > 0: Rectangle {
                background: Theme.card;
                border-radius: 14px;
                min-height: cd.preferred-height;
                cd := VerticalLayout {
                    padding: 14px;
                    spacing: 10px;
                    HorizontalLayout {
                        spacing: 8px;
                        alignment: start;
                        Chip { text: root.role; bg: Theme.ink; fg: Theme.on-ink; fs: 13px; h: 22px; padx: 9px; }
                        if root.chip != "": Chip { text: root.chip; bg: root.chip-bg; fg: root.chip-fg; fs: 13px; h: 22px; padx: 9px; }
                    }
                    Text { text: root.blurb; font-size: 14px; color: Theme.body; wrap: word-wrap; }
                    Rectangle { height: 1.5px; background: Theme.page; }
                    for f in root.facts: HorizontalLayout {
                        spacing: 12px;
                        Text { text: f.label; font-size: 13px; font-weight: 600; color: Theme.muted; width: 92px; vertical-alignment: top; }
                        Text { text: f.value; font-size: 14px; color: Theme.ink; wrap: word-wrap; horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                    }
                    if root.note != "": Rectangle {
                        background: Theme.yellow-soft;
                        border-radius: 10px;
                        min-height: nt.preferred-height + 16px;
                        nt := Text { x: 12px; y: 8px; width: parent.width - 24px; text: root.note; font-size: 13px; color: Theme.yellow-ink; wrap: word-wrap; }
                    }
                }
            }
        }
    }


    // The Models page card. Tap a row to preview it (nothing is activated); the button shows on the selected row only.
    // state: 0 in use, 1 installed, 2 not downloaded, 3 downloading.
    // Wrapped text that reports its real height at the width it is given (layouts size wrapped text at one line).
    component Wrap inherits Rectangle {
        in property <string> text;
        in property <length> size: 14px;
        in property <int> weight: 400;
        in property <color> ink: Theme.body;
        height: wt.preferred-height;
        wt := Text { width: parent.width; text: root.text; font-size: root.size; font-weight: root.weight; color: root.ink; wrap: word-wrap; }
    }

    component ModelCard inherits Rectangle {
        in property <string> mark;
        in property <color> tint;
        in property <string> name;
        in property <string> sub;
        in property <string> role;
        in property <string> blurb;
        in property <string> note;
        in property <string> chip;
        in property <bool> rec;
        in property <string> stats-line;
        in property <[string]> chips;
        in property <int> state;
        in property <float> progress;
        in property <string> status;
        in property <string> error;
        in property <bool> removable;
        in property <bool> disabled;
        in property <bool> selected;
        callback pick();
        callback act();
        callback remove();
        clip: true;
        border-radius: 20px;
        background: root.selected ? Theme.card : Theme.soft;
        border-width: 2px;
        border-color: cfs.has-focus ? Theme.accent : root.selected ? Theme.ink : root.state == 0 ? Theme.green : transparent;
        min-height: cl.preferred-height;
        accessible-role: button;
        accessible-label: root.name + ", " + (root.state == 0 ? "in use" : root.state == 1 ? "installed" : "not downloaded") + (root.rec ? ", recommended for this computer" : "");
        accessible-action-default => { root.pick(); }
        if !root.selected: TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.pick(); } }
        cfs := FocusScope { enabled: !root.selected; focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.pick(); accept } else { reject } } }
        cl := VerticalLayout {
            padding: 12px;
            padding-left: 14px;
            padding-right: 14px;
            spacing: 10px;
            HorizontalLayout {
                spacing: 14px;
                Badge { mark: root.mark; background: root.tint; y: (parent.height - self.height) / 2; }
                VerticalLayout {
                    alignment: center;
                    spacing: 2px;
                    horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                    Wrap { text: root.name; size: 15px; weight: 700; ink: Theme.ink; }
                    Wrap { text: root.sub; size: 13px; weight: 400; ink: Theme.body; }
                    HorizontalLayout {
                        alignment: start;
                        spacing: 6px;
                        Rectangle { width: 9px; height: 9px; y: (parent.height - self.height) / 2; border-radius: 5px; background: root.state == 0 ? Theme.green : root.state == 1 ? Theme.muted : root.state == 3 ? Theme.accent : transparent; border-width: root.state == 2 ? 1.5px : 0px; border-color: Theme.muted; }
                        Text { text: root.state == 0 ? "In use" : root.state == 1 ? "Installed" : root.state == 3 ? "Downloading" : "Not downloaded"; font-size: 13px; font-weight: 600; color: root.state == 0 ? Theme.green-ink : Theme.muted; vertical-alignment: center; }
                    }
                    if root.state == 3 && !root.selected: Bar { value: root.progress; }
                    if root.rec: HorizontalLayout { alignment: start; Chip { text: "Recommended for you"; bg: Theme.peach-soft; fg: Theme.link-deep; fs: 12px; h: 22px; padx: 9px; } }
                }
            }
            if root.selected: VerticalLayout {
                spacing: 10px;
                Rectangle { height: 1.5px; background: Theme.page; }
                Wrap { text: root.blurb; size: 14px; weight: 400; ink: Theme.body; }
                HorizontalLayout {
                    spacing: 6px;
                    alignment: start;
                    Chip { text: root.role; bg: Theme.ink; fg: Theme.on-ink; fs: 12px; h: 22px; padx: 9px; }
                    if root.chip != "": Chip { text: root.chip; bg: Theme.yellow-soft; fg: Theme.yellow-ink; fs: 12px; h: 22px; padx: 9px; }
                }
                Wrap { text: root.stats-line; size: 13px; weight: 600; ink: Theme.muted; }
                if root.chips.length > 0: HorizontalLayout {
                    spacing: 6px;
                    alignment: start;
                    for c in root.chips: Chip { text: c; bg: Theme.blue-soft; fg: Theme.blue-ink; fs: 12px; h: 22px; padx: 9px; }
                }
                if root.note != "": Rectangle {
                    background: Theme.yellow-soft;
                    border-radius: 10px;
                    min-height: nt.preferred-height + 16px;
                    nt := Text { x: 12px; y: 8px; width: parent.width - 24px; text: root.note; font-size: 13px; color: Theme.yellow-ink; wrap: word-wrap; }
                }
                if root.error != "" && root.state == 2: Wrap { text: root.error; size: 13px; weight: 600; ink: Theme.danger; }
                if root.state == 3: HorizontalLayout {
                    spacing: 12px;
                    Bar { value: root.progress; horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; y: (parent.height - self.height) / 2; }
                    Text { text: root.status; font-size: 13px; font-weight: 600; color: Theme.body; }
                }
                HorizontalLayout {
                    height: 42px;
                    spacing: 10px;
                    alignment: end;
                    if root.removable && root.state == 1: IconBtn { icon: "M4 7h16 M10 11v6 M14 11v6 M6 7l1 13h10l1-13 M9 7V4h6v3"; tint: Theme.danger; size: 42px; clicked => { root.remove(); } }
                    Rectangle {
                        width: max(120px, lb.preferred-width + 32px);
                        height: 42px;
                        border-radius: 13px;
                        background: root.state == 0 ? Theme.ink : root.state != 2 ? (lta.has-hover ? Theme.hover2 : Theme.soft) : (lta.has-hover ? Theme.accent.darker(0.12) : Theme.accent);
                        opacity: root.state == 2 && root.disabled ? 0.5 : 1;
                        accessible-role: button;
                        accessible-label: lb.text;
                        accessible-action-default => { if root.state != 0 { root.act(); } }
                        lb := Text { text: root.state == 0 ? "In use" : root.state == 3 ? "Cancel" : root.state == 1 ? "Use this model" : root.error != "" ? "Retry download" : "Download"; font-size: 13px; font-weight: 700; color: root.state == 0 ? Theme.on-ink : root.state == 2 ? white : Theme.ink; horizontal-alignment: center; vertical-alignment: center; width: parent.width; height: parent.height; }
                        lta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { if root.state != 0 { root.act(); } } }
                        afs := FocusScope { focus-on-click: false; key-pressed(e) => { if (e.text == " " || e.text == Key.Return) && root.state != 0 { root.act(); accept } else { reject } } }
                        Ring { on: afs.has-focus; r: 13px; w: parent.width; h: parent.height; }
                    }
                }
            }
        }
    }

    // A history / recent row's kind chip: Note, List or Email.
    component KindChip inherits Rectangle {
        in property <string> kind;
        in property <length> w: 66px;
        width: root.w;
        height: 26px;
        border-radius: 11px;
        background: root.kind == "List" ? Theme.yellow-soft : root.kind == "Email" ? Theme.peach-soft : Theme.blue-soft;
        Text { text: root.kind; font-size: 13px; font-weight: 700; color: root.kind == "List" ? Theme.yellow-ink : root.kind == "Email" ? Theme.link-deep : Theme.blue-ink; horizontal-alignment: center; vertical-alignment: center; width: parent.width; height: parent.height; }
    }


    // One provider in the Cloud manager's grid: badge, name; a dot for the default (orange) or a saved key (green).
    component ProviderTile inherits Rectangle {
        in property <[CloudRow]> rows;
        in property <int> n;
        in property <int> limit;
        in property <int> selected;
        in property <string> default;
        callback clicked();
        property <bool> real: root.n < root.limit;
        horizontal-stretch: 1;
        preferred-width: 100px;
        min-width: 0px;
        height: 64px;
        border-radius: 13px;
        background: root.n == root.selected ? Theme.soft : root.real ? (pta.has-hover ? Theme.hover : Theme.card) : transparent;
        animate background { duration: 120ms; }
        accessible-role: button;
        accessible-label: root.real ? root.rows[root.n].title : "";
        border-width: root.real ? 1.5px : 0px;
        border-color: root.n == root.selected ? Theme.ink : Theme.line;
        if root.real: HorizontalLayout {
            padding-left: 6px;
            padding-right: 8px;
            spacing: 8px;
            Badge { mark: root.rows[root.n].mark; background: root.rows[root.n].tint; size: 30px; border-radius: 9px; y: (parent.height - self.height) / 2; }
            VerticalLayout {
                alignment: center;
                horizontal-stretch: 1;
                preferred-width: 100px;
                min-width: 0px;
                Text { text: root.rows[root.n].title; font-size: 14px; font-weight: 700; color: Theme.ink; overflow: elide; }
                Text { text: root.rows[root.n].speed-short; font-size: 13px; color: Theme.muted; overflow: elide; }
                Text { text: root.rows[root.n].models.length > root.rows[root.n].model-index ? root.rows[root.n].models[root.rows[root.n].model-index] : ""; font-size: 13px; font-weight: 600; color: Theme.body; overflow: elide; }
            }
            if root.rows[root.n].id == root.default: Rectangle { width: 8px; height: 8px; y: (parent.height - self.height) / 2; border-radius: 4px; background: Theme.accent; }
            if root.rows[root.n].has-key && root.rows[root.n].id != root.default: Rectangle { width: 8px; height: 8px; y: (parent.height - self.height) / 2; border-radius: 4px; background: Theme.green; }
        }
        pta := TouchArea { enabled: root.real; mouse-cursor: MouseCursor.pointer; clicked => { root.clicked(); } }
        pf := FocusScope { enabled: root.real; focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.clicked(); accept } else { reject } } }
        Ring { on: pf.has-focus; r: 13px; w: parent.width; h: parent.height; }
    }

    // Settings › Cloud: provider first. Pick what the cloud is used for, then a provider: its model,
    // price and speed, the host audio goes to, a key that is tested before it is kept, and whether it
    // is the default.
    component CloudPanel inherits VerticalLayout {
        in property <[CloudRow]> rows;
        in-out property <int> index;
        in property <string> default;
        in-out property <int> mode;
        in-out property <bool> consent;
        in-out property <string> region;
        in-out property <string> custom-url;
        in-out property <string> custom-model;
        in property <string> status;
        in property <string> status-kind;
        in property <string> excluded;
        in property <int> featured: 10;
        in-out property <bool> more-open: false;
        callback pick(int);
        callback model(int, int);
        callback add-key(int, string, string);
        callback set-default(int);
        callback remove-key(int);
        callback mode-changed(int);
        callback live(int, bool);
        callback open-dialog();
        property <bool> has: root.rows.length > root.index;
        padding: 16px;
        spacing: 14px;
        VerticalLayout {
            spacing: 3px;
            Text { text: "Where speech is recognised"; font-size: 15px; font-weight: 700; color: Theme.ink; }
            Text {
                text: root.mode == 0 ? "On this computer only. Choose another option to use your own API key; audio then goes only to the provider you pick."
                    : root.mode == 1 ? "Every dictation goes to your default provider. If it fails, this computer does the work."
                    : "Only when the speech model is not downloaded yet.";
                font-size: 13px; color: Theme.muted; wrap: word-wrap;
            }
        }
        Seg { options: ["This computer", "Cloud, always", "Cloud, if no model"]; index <=> root.mode; picked(m) => { root.mode-changed(m); } }
        // the featured providers first, the rest under "More providers"
        for row[k] in (root.mode == 0 ? 0 : Math.ceil(Math.min(root.featured, root.rows.length) / 3)): HorizontalLayout {
            spacing: 6px;
            for j in 3: ProviderTile {
                rows: root.rows; n: k * 3 + j; limit: Math.min(root.featured, root.rows.length); selected: root.index; default: root.default;
                clicked => { root.index = self.n; root.consent = false; root.pick(self.n); }
            }
        }
        if root.mode != 0 && root.rows.length > root.featured: Rectangle {
            height: 36px;
            HorizontalLayout {
                spacing: 6px;
                alignment: start;
                Text { text: "More providers (" + (root.rows.length - root.featured) + ")"; font-size: 13px; font-weight: 700; letter-spacing: 0.6px; color: Theme.muted; vertical-alignment: center; }
                Glyph { d: root.more-open || root.index >= root.featured ? "M7 14l5-5 5 5" : "M7 10l5 5 5-5"; size: 14px; weight: 2.4px; tint: Theme.muted; y: (parent.height - self.height) / 2; }
            }
            TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.more-open = !root.more-open; } }
        }
        if root.mode != 0 && root.rows.length > root.featured && (root.more-open || root.index >= root.featured): VerticalLayout {
            spacing: 6px;
            for row[k] in Math.ceil(Math.max(0, root.rows.length - root.featured) / 3): HorizontalLayout {
                spacing: 6px;
                for j in 3: ProviderTile {
                    rows: root.rows; n: root.featured + k * 3 + j; limit: root.rows.length; selected: root.index; default: root.default;
                    clicked => { root.index = self.n; root.consent = false; root.pick(self.n); }
                }
            }
        }
        if root.has && root.mode != 0: Rectangle {
            border-radius: 18px;
            background: Theme.soft;
            min-height: pd.preferred-height;
            pd := VerticalLayout {
                padding: 16px;
                spacing: 12px;
                alignment: start;
                HorizontalLayout {
                    spacing: 12px;
                    Badge { mark: root.rows[root.index].mark; background: root.rows[root.index].tint; size: 44px; y: (parent.height - self.height) / 2; }
                    VerticalLayout {
                        alignment: center;
                        spacing: 2px;
                        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                        Text { text: root.rows[root.index].title; font-size: 16px; font-weight: 700; color: Theme.ink; }
                        Text { text: root.rows[root.index].name + " · " + root.rows[root.index].host; font-size: 13px; color: Theme.muted; overflow: elide; }
                    }
                    if root.rows[root.index].id == root.default: Chip { text: "Default"; bg: Theme.ink; fg: Theme.on-ink; y: (parent.height - self.height) / 2; }
                    if root.rows[root.index].has-key && root.rows[root.index].id != root.default: Chip { text: "Connected"; bg: Theme.green-soft; fg: Theme.green-ink; y: (parent.height - self.height) / 2; }
                }
                Text { text: root.rows[root.index].price + (root.rows[root.index].speed != "" ? " · " + root.rows[root.index].speed : ""); font-size: 13px; color: Theme.body; wrap: word-wrap; }
                if !root.rows[root.index].has-key: HorizontalLayout {
                    alignment: start;
                    Btn {
                        text: root.rows[root.index].custom ? "Set up server…" : "Set up " + root.rows[root.index].title + "…";
                        primary: true; h: 42px; r: 13px; pad: 16px; fs: 13px;
                        clicked => { root.open-dialog(); }
                    }
                }
                if root.rows[root.index].has-key: HorizontalLayout {
                    spacing: 10px;
                    alignment: start;
                    if root.rows[root.index].id != root.default: Btn { text: "Make default"; primary: true; h: 42px; r: 13px; pad: 16px; fs: 13px; clicked => { root.set-default(root.index); } }
                    Btn { text: "Settings…"; fill: Theme.card; h: 42px; r: 13px; pad: 16px; fs: 13px; clicked => { root.open-dialog(); } }
                    Btn { text: root.rows[root.index].custom ? "Disconnect" : "Remove key"; fill: Theme.card; ink: Theme.danger; h: 42px; r: 13px; pad: 16px; fs: 13px; clicked => { root.remove-key(root.index); } }
                }
                if root.rows[root.index].slow: Text { text: "Slower: results arrive a few seconds after you stop."; font-size: 13px; color: Theme.muted; }
                if root.status != "": Text {
                    text: root.status;
                    font-size: 13px;
                    font-weight: 700;
                    wrap: word-wrap;
                    color: root.status-kind == "error" ? Theme.danger : root.status-kind == "ok" ? Theme.green-ink : Theme.muted;
                }
            }
        }
        // a wrapped Text's height is not known through layouts, which inflated the scroll length: size it by length instead
        if root.excluded != "" && root.mode != 0: Rectangle {
            height: ceil(root.excluded.character-count / 70) * 18px + 4px;
            Text { width: parent.width; height: parent.height; text: root.excluded; font-size: 13px; color: Theme.muted; wrap: word-wrap; vertical-alignment: top; }
        }
    }

    // The setup's header (OnbHeader.dc.html): brand, six progress pills and the "Pack:" chip.
    component OnbHeader inherits Rectangle {
        in property <int> step; // 0..5
        in property <[PackRow]> packs;
        in-out property <int> pack;
        in property <int> recommended;
        in-out property <bool> open;
        callback picked(int);
        height: 84px;
        HorizontalLayout {
            padding-left: 28px;
            padding-right: 28px;
            Text { text: "voicio"; font-family: Theme.head; font-weight: 800; font-size: 24px; letter-spacing: -0.6px; color: Theme.ink; vertical-alignment: center; }
            Rectangle { horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
            HorizontalLayout {
                spacing: 6px;
                alignment: center;
                for label[i] in ["Welcome", "Microphone", "Shortcut", "Model", "Download", "Ready"]: Rectangle {
                    y: (parent.height - self.height) / 2;
                    height: 36px;
                    width: i == root.step ? 36px + lbl.preferred-width + 14px - 5px : 36px;
                    border-radius: 18px;
                    background: i == root.step ? Theme.ink : transparent;
                    Rectangle {
                        x: 5px; y: 5px; width: 26px; height: 26px; border-radius: 13px;
                        background: i == root.step ? Theme.accent : i < root.step ? Theme.ink : Theme.line2;
                        Text { text: i < root.step ? "✓" : (i + 1); font-size: 13px; font-weight: 800; color: i == root.step ? Theme.ink : i < root.step ? Theme.hover2 : Theme.muted; horizontal-alignment: center; vertical-alignment: center; width: parent.width; height: parent.height; }
                    }
                    lbl := Text { x: 39px; visible: i == root.step; text: label; font-size: 13px; font-weight: 700; color: Theme.hover2; vertical-alignment: center; height: parent.height; }
                }
            }
            Rectangle { horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
            chip := Rectangle {
                y: (parent.height - self.height) / 2;
                height: 44px;
                width: chip-row.preferred-width;
                border-radius: 22px;
                background: Theme.card;
                border-width: 1.5px;
                border-color: Theme.ink;
                chip-row := HorizontalLayout {
                    padding-left: 12px;
                    padding-right: 14px;
                    spacing: 8px;
                    Rectangle { width: 12px; height: 12px; y: (parent.height - self.height) / 2; border-radius: 4px; background: root.pack == 0 ? #B8E986 : root.pack == 1 ? #FF8A5B : rgb(142, 197, 255); }
                    Text { text: "Model: " + (root.packs.length > root.pack ? root.packs[root.pack].short : ""); font-size: 14px; font-weight: 600; color: Theme.ink; vertical-alignment: center; }
                    Glyph { d: "M7 10l5 5 5-5"; size: 14px; weight: 2.6px; y: (parent.height - self.height) / 2; }
                }
                TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.open = !root.open; } }
            }
        }
    }

    // The chip's menu; drawn by the window so it floats above the step's card.
    component PackMenu inherits Rectangle {
        in property <[PackRow]> packs;
        in property <int> pack;
        in property <int> recommended;
        callback picked(int);
        width: 280px;
        height: col.preferred-height;
        border-radius: 16px;
        background: Theme.card;
        border-width: 1.5px;
        border-color: Theme.ink;
        drop-shadow-blur: 40px;
        drop-shadow-offset-y: 18px;
        drop-shadow-color: rgba(0, 0, 0, 0.18);
        col := VerticalLayout {
            padding: 6px;
            spacing: 2px;
            for p[i] in root.packs: Rectangle {
                min-height: 52px;
                border-radius: 11px;
                background: i == root.pack ? Theme.hover2 : ta.has-hover ? Theme.hover : transparent;
                HorizontalLayout {
                    padding-left: 10px;
                    padding-right: 10px;
                    spacing: 10px;
                    Rectangle { width: 12px; height: 12px; y: (parent.height - self.height) / 2; border-radius: 4px; background: i == 0 ? #B8E986 : i == 1 ? #FF8A5B : rgb(142, 197, 255); }
                    VerticalLayout {
                        alignment: center;
                        spacing: 1px;
                        Text { text: p.name; font-size: 14px; font-weight: 700; color: Theme.ink; wrap: word-wrap; }
                        Text { text: p.chip-sub; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                    }
                }
                ta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.picked(i); } }
            }
            Rectangle {
                height: lbl.preferred-height + 16px;
                Rectangle { height: 1px; y: 0px; background: Theme.line2; }
                lbl := Text { x: 10px; y: 8px; width: parent.width - 20px; text: "You can change this at any step, and later in Models."; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
            }
        }
    }

    // The setup's white card with a text column and an illustration panel (Onb*.dc.html).
    component OnbCard inherits Rectangle {
        border-radius: 30px;
        background: Theme.card;
        drop-shadow-blur: 40px;
        drop-shadow-offset-y: 18px;
        drop-shadow-color: rgba(60, 40, 10, 0.06);
    }

    // An illustration panel: a soft gradient with a radial glow (the glow is drawn as a large
    // radial blob, since Slint's radial gradients are centred circles).
    component Panel inherits GradCard {
        r: 24px;
        angle: 160deg;
        has-glow: true;
        gy: 0.45;
    }

    // A "Back" / "Continue" footer.
    component Footer inherits HorizontalLayout {
        in property <bool> back: true;
        in property <string> next: "Continue";
        in property <bool> next-enabled: true;
        callback go-back();
        callback go-next();
        spacing: 12px;
        if root.back: Btn { text: "Back"; y: (parent.height - self.height) / 2; clicked => { root.go-back(); } }
        Rectangle { horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
        if root.next != "": Btn { text: root.next; primary: true; enabled: root.next-enabled; h: 52px; r: 18px; pad: 26px; fs: 16px; clicked => { root.go-next(); } }
    }

    // The app window.
    // The key / server form: a modal card over the whole window (scrim click does nothing, so a half-typed key is never lost).
    component CloudDialog inherits Rectangle {
        in property <[CloudRow]> rows;
        in property <int> index;
        in-out property <bool> consent;
        in-out property <string> region;
        in-out property <string> custom-url;
        in-out property <string> custom-model;
        in property <string> status;
        in property <string> status-kind;
        callback submit(string);
        callback cancel();
        callback model(int, int);
        callback live(int, bool);
        property <bool> custom: root.rows[root.index].custom;
        property <bool> editing: root.rows[root.index].has-key;
        background: rgba(0, 0, 0, 0.45);
        TouchArea { }
        // Esc closes the dialog; text fields pass the key up
        esc := FocusScope {
            init => { self.focus(); }
            key-pressed(e) => { if e.text == Key.Escape { key.text = ""; root.cancel(); accept } else { reject } }
        Rectangle {
            width: min(520px, parent.width - 48px);
            height: min(dlg.preferred-height + (root.custom ? 34px : 6px) + (root.status != "" ? 24px : 0px), parent.height - 48px);
            x: (parent.width - self.width) / 2;
            y: (parent.height - self.height) / 2;
            border-radius: 22px;
            background: Theme.card;
            border-width: 1px;
            border-color: Theme.line2;
            drop-shadow-blur: 40px;
            drop-shadow-offset-y: 16px;
            drop-shadow-color: rgba(0, 0, 0, 0.35);
            dlg := VerticalLayout {
                padding: 24px;
                spacing: 14px;
                alignment: start;
                HorizontalLayout {
                    spacing: 12px;
                    Badge { mark: root.rows[root.index].mark; background: root.rows[root.index].tint; size: 44px; y: (parent.height - self.height) / 2; }
                    VerticalLayout {
                        alignment: center;
                        spacing: 2px;
                        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                        Text { text: root.custom ? "Your own server" : (root.editing ? "Change " : "Add ") + root.rows[root.index].title + " key"; font-family: Theme.head; font-size: 22px; font-weight: 800; color: Theme.ink; wrap: word-wrap; }
                        Text { text: root.rows[root.index].name + " · " + root.rows[root.index].host; font-size: 13px; color: Theme.muted; overflow: elide; }
                    }
                }
                Text { text: root.rows[root.index].price + (root.rows[root.index].speed != "" ? " · " + root.rows[root.index].speed : ""); font-size: 13px; color: Theme.body; wrap: word-wrap; }
                if root.rows[root.index].models.length > 0 && !root.rows[root.index].custom: VerticalLayout {
                    spacing: 6px;
                    Text { text: "Model"; font-size: 13px; font-weight: 700; color: Theme.ink; }
                    for mrow[mk] in Math.ceil(root.rows[root.index].models.length / 2): HorizontalLayout {
                        spacing: 6px;
                        for mj in 2: Rectangle {
                            property <int> m: mk * 2 + mj;
                            horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                            height: 36px;
                            border-radius: 11px;
                            background: m == root.rows[root.index].model-index ? Theme.card : transparent;
                            border-width: m < root.rows[root.index].models.length ? 1.5px : 0px;
                            border-color: m == root.rows[root.index].model-index ? Theme.ink : Theme.line2;
                            if m < root.rows[root.index].models.length: Text { x: 10px; width: parent.width - 20px; height: parent.height; text: root.rows[root.index].models[m]; font-size: 13px; font-weight: 600; color: Theme.ink; vertical-alignment: center; overflow: elide; }
                            TouchArea { enabled: m < root.rows[root.index].models.length; mouse-cursor: MouseCursor.pointer; clicked => { root.model(root.index, m); } }
                        }
                    }
                }
                if root.rows[root.index].live-supported: HorizontalLayout {
                    spacing: 12px;
                    VerticalLayout {
                        alignment: center;
                        spacing: 2px;
                        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                        HorizontalLayout {
                            spacing: 8px;
                            alignment: start;
                            Text { text: "Live"; font-size: 13px; font-weight: 700; color: Theme.ink; }
                            if root.rows[root.index].live-experimental: Chip { text: "Experimental"; bg: Theme.yellow-soft; fg: Theme.yellow-ink; fs: 13px; h: 20px; padx: 8px; }
                        }
                        Text { text: "Words appear while you speak (streams audio to " + root.rows[root.index].host + ")"; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                    }
                    Toggle {
                        checked: root.rows[root.index].live-on;
                        y: (parent.height - self.height) / 2;
                        toggled(on) => { root.live(root.index, on); }
                    }
                }
                if root.rows[root.index].needs-region: VerticalLayout {
                    spacing: 6px;
                    Text { text: "Region"; font-size: 13px; font-weight: 700; color: Theme.ink; }
                    Field { placeholder: "For example westeurope"; text <=> root.region; height: 44px; }
                }
                if root.custom: VerticalLayout {
                    spacing: 6px;
                    Text { text: "Server address"; font-size: 13px; font-weight: 700; color: Theme.ink; }
                    Field { placeholder: "For example http://localhost:8000/v1"; text <=> root.custom-url; height: 44px; }
                    Text { text: "Model name"; font-size: 13px; font-weight: 700; color: Theme.ink; }
                    Field { placeholder: "whisper-1 (what your server calls the model)"; text <=> root.custom-model; height: 44px; }
                    Text { text: "Any server that answers POST /v1/audio/transcriptions (whisper.cpp, faster-whisper, vLLM, LocalAI). Use https:// unless the server is on this computer or your network."; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                }
                VerticalLayout {
                    spacing: 6px;
                    Text { text: root.custom ? "API key (optional)" : "API key"; font-size: 13px; font-weight: 700; color: Theme.ink; }
                    key := Field { placeholder: "Paste it here. Kept only on this computer."; password: true; height: 44px; }
                }
                HorizontalLayout {
                    spacing: 10px;
                    Rectangle {
                        width: 36px; height: 36px;
                        accessible-role: checkbox;
                        accessible-label: "I agree that my recordings are sent to " + root.rows[root.index].host;
                        accessible-checked: root.consent;
                        accessible-checkable: true;
                        accessible-action-default => { root.consent = !root.consent; }
                        Rectangle {
                            x: 6px; y: 6px; width: 24px; height: 24px; border-radius: 7px;
                            background: root.consent ? Theme.ink : Theme.card;
                            border-width: 2px; border-color: Theme.ink;
                            if root.consent: Glyph { d: "M5 12l5 5 9-10"; tint: Theme.on-ink; size: 16px; weight: 3px; x: 2px; y: 2px; }
                        }
                        TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.consent = !root.consent; } }
                        cf := FocusScope { focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.consent = !root.consent; accept } else { reject } } }
                        Ring { on: cf.has-focus; r: 10px; w: parent.width; h: parent.height; }
                    }
                    Text { vertical-alignment: center; text: "I agree that my recordings are sent to " + root.rows[root.index].host + " when cloud is on."; font-size: 13px; color: Theme.ink; wrap: word-wrap; horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                }
                if root.status != "": Text {
                    text: root.status;
                    font-size: 13px;
                    font-weight: 700;
                    wrap: word-wrap;
                    color: root.status-kind == "error" ? Theme.danger : root.status-kind == "ok" ? Theme.green-ink : Theme.muted;
                }
                HorizontalLayout {
                    spacing: 10px;
                    alignment: end;
                    Btn { text: root.editing ? "Done" : "Cancel"; fill: Theme.card; h: 44px; r: 13px; pad: 18px; fs: 14px; clicked => { key.text = ""; root.cancel(); } }
                    Btn {
                        text: root.status-kind == "busy" ? "Testing…" : root.custom ? "Connect and test" : "Save and test";
                        primary: true; h: 44px; r: 13px; pad: 18px; fs: 14px;
                        enabled: (key.text != "" || (root.custom && root.custom-url != "")) && root.consent && root.status-kind != "busy" && (!root.rows[root.index].needs-region || root.region != "");
                        clicked => { root.submit(key.text); key.text = ""; }
                    }
                }
            }
        }
        }
    }

    export component SettingsWindow inherits Window {
        title: "Voicio";
        icon: @image-url("../../ui/voicio.png");
        preferred-width: 1100px;
        preferred-height: 760px;
        min-width: 820px;
        min-height: 520px;
        background: Theme.page;
        default-font-family: "Inter";
        in property <int> scheme: 0; // kept for `ui-snapshot`; the design is light only
        // ---- app state
        in-out property <int> page: 0;
        // read by the scroll regression test: the page's content height against the visible height
        out property <length> page-content-h: page-scroll.content-height;
        out property <length> page-view-h: page-scroll.height;
        in-out property <length> page-y <=> page-scroll.content-y;
        changed page => { root.page-y = 0px; }
        function scroll-by(d: length) {
            root.page-y = min(0px, max(-(page-scroll.content-height - page-scroll.height), root.page-y - d));
        }
        in property <string> state: "idle";
        in property <string> version;
        in property <string> models;
        in property <string> health-problem;
        in property <string> health-fix;
        in property <string> health-action;
        in property <string> health-note;
        callback health-act();
        callback health-check();
        // set from Rust: a gentle note when the chosen speech model is not English (clean-up is English only)
        in property <string> speech-lang-note;
        // what Home tells at a glance: the first thing in the way of dictating, and its one-click fix
        property <bool> no-model: root.home-rows.length == 0 && root.cloud-mode == 0;
        property <string> home-problem: root.health-problem != "" ? root.health-problem
            : root.no-model ? "No speech model is downloaded yet."
            : root.mic-state == "none" ? "The microphone sounded silent."
            : root.mic-state == "quiet" ? "The microphone is very quiet." : "";
        property <string> home-fix: root.health-problem != "" ? root.health-fix
            : root.no-model ? "Download one (about 100 MB) and Voicio works offline."
            : root.mic-state == "none" ? "Check it is plugged in and not muted, or pick another in Settings."
            : root.mic-state == "quiet" ? "Speak up, move closer, or raise the input volume." : "";
        property <string> home-action: root.health-problem != "" ? root.health-action
            : root.no-model ? "Choose a model" : root.home-problem != "" ? "Open Settings" : "";
        function home-act() {
            if root.health-problem != "" { root.health-act(); }
            else if root.no-model { root.page = 2; }
            else { root.page = 3; }
        }
        // ---- the talk key
        in property <string> key-label: "F9";
        in-out property <int> key-mode: 0; // 0 tap or hold, 1 tap, 2 hold
        // what the key really does now: the GNOME fallback binding can only toggle, maybe on another key
        in property <string> bound-label: root.key-label;
        in property <int> bound-mode: root.key-mode;
        in-out property <bool> capturing: false;
        in property <string> key-note;
        callback key-captured(string, bool, bool, bool, bool);
        callback key-set(string);
        callback toggle();
        // ---- packs
        in property <[PackRow]> packs;
        in property <int> pack-index;
        in property <string> pack-sub;
        in property <string> speech-name;
        in-out property <bool> menu-open;
        callback pick-pack(int);
        // ---- history
        in property <[HistoryRow]> history;
        in property <[HistoryRow]> recent;
        in property <int> history-total;
        in-out property <int> history-filter: 0;
        in property <string> history-subtitle;
        callback history-search(string);
        callback history-filter-changed(int);
        callback history-delete(int);
        callback clear-history();
        callback copy(string);
        // ---- meetings
        in property <[MeetingRow]> meetings;
        in property <bool> meeting-on;
        in property <string> meeting-live;
        in property <string> meeting-note;
        in property <string> meeting-time; // "12:03" while recording
        callback meeting-toggle();
        callback meeting-open(string);
        callback meeting-copy(string);
        callback meeting-delete(string);
        callback meeting-folder();
        // ---- dictionary
        in property <[DictRow]> dict-rows;
        callback dict-add(string, string);
        callback dict-remove(int);
        // ---- models
        in property <[LangRow]> lang-rows;
        in property <int> snap-open: -1; // snapshots only: the Models row that starts selected
        in-out property <string> model-sel; // Models page: the row whose card is showing ("" = the one in use)
        in property <[LangRow]> home-rows;
        in property <[LangRow]> switch-rows;
        in-out property <int> models-tab: 0;
        in property <bool> models-busy;
        in property <string> models-message;
        callback lang-use(string);
        callback install(string);
        callback cancel-install();
        callback remove(string);
        callback tab-changed();
        // ---- settings (each change applies at once)
        in-out property <bool> live-text;
        in-out property <bool> cleanup;
        in-out property <bool> voice-commands;
        in-out property <bool> noise-reduction;
        in-out property <bool> lists-on;
        in-out property <bool> email-on;
        in-out property <string> cleanup-instructions;
        callback instructions-edited();
        in-out property <bool> launch-at-login;
        in-out property <bool> pause-media;
        in-out property <bool> check-updates;
        in-out property <int> styling-index: 2;
        in-out property <int> cpu-index: 1; // 0 light, 1 balanced, 2 fast
        in-out property <int> history-days: 30;
        in property <[string]> mic-names;
        in-out property <int> mic-index: 0;
        callback mic-picked(int);
        callback apply();
        in-out property <string> pill-theme: "ember";
        in-out property <float> pill-hue: 20;
        in property <[ThemeTile]> pill-tiles;
        in property <image> hue-bar;
        in property <color> accent-now: #FF7A45;
        callback pill-picked(string);
        callback pill-hue-set(float);
        callback pill-preview();
        // ---- cloud
        in property <[CloudRow]> cloud-rows;
        in-out property <int> cloud-index: 0;
        in property <string> cloud-default; // provider id in use, "" = none
        in property <string> cloud-default-title; // its display name
        in-out property <int> settings-tab: 0; // 0 dictation, 1 computer, 2 cloud
        property <string> cloud-summary: root.cloud-mode == 0 ? "Off, your voice stays here" : root.cloud-default-title != "" ? "On · " + root.cloud-default-title : "On · add a key to start";
        in-out property <int> cloud-mode: 0; // 0 off, 1 all dictations, 2 only when the pack is missing
        in-out property <bool> cloud-consent: false;
        in-out property <bool> cloud-dialog: false;
        in-out property <string> cloud-region;
        in-out property <string> cloud-custom-url;
        in-out property <string> cloud-custom-model;
        in property <string> cloud-status;
        in property <string> cloud-status-kind; // "" | busy | ok | error
        in property <string> cloud-excluded;
        in property <int> cloud-featured: 10;
        callback cloud-pick(int);
        callback cloud-model(int, int);
        callback cloud-add-key(int, string, string);
        callback cloud-set-default(int);
        callback cloud-remove-key(int);
        callback cloud-mode-changed(int);
        callback cloud-live(int, bool);
        // ---- about
        in property <[CreditRow]> credits;
        callback open-url(string);
        // ---- first-run setup (onb-step -1 = closed; 0..5)
        in-out property <int> onb-step: -1;
        in-out property <int> onb-pack: 1;
        in property <int> recommended-pack: 1;
        in-out property <bool> chip-open: false;
        in property <string> mic-state: "waiting"; // waiting | none | quiet | ok
        in property <float> mic-level;
        in property <[float]> mic-bars;
        in property <string> mem-note;
        in property <[LangRow]> onb-langs;
        callback onb-lang-toggle(string);
        in property <string> onb-total;
        in property <[DlRow]> dl-rows;
        in property <float> dl-fraction;
        in property <string> dl-left;
        in property <string> dl-error;
        in property <bool> dl-done;
        in property <bool> dl-paused;
        callback dl-pause();
        in property <string> summary-mic;
        in property <string> summary-pack;
        in-out property <bool> onb-login: true;
        callback onb-enter(int);
        callback onb-finish();

        property <string> mode-text: root.key-mode == 0 ? "tap or hold" : root.key-mode == 1 ? "tap" : "hold";
        function go(n: int) {
            root.chip-open = false;
            root.onb-step = n;
            root.onb-enter(n);
        }

        // The key capture: while `capturing`, the next key press becomes the talk key.
        key-scope := FocusScope {
            enabled: root.capturing;
            key-pressed(event) => {
                if !root.capturing { return reject; }
                root.key-captured(event.text, event.modifiers.control, event.modifiers.alt, event.modifiers.shift, event.modifiers.meta);
                accept
            }
        }
        function capture() {
            root.capturing = true;
            key-scope.focus();
        }

        Rectangle {
            background: Theme.page; clip: true;
        HorizontalLayout {
            Sidebar {
                page <=> root.page;
                packs: root.packs;
                pack-index: root.pack-index;
                pack-sub: root.pack-sub;
                speech-name: root.speech-name;
                voice-rows: root.switch-rows;
                use-model(id) => { root.lang-use(id); }
                get-model(id) => { root.install(id); root.page = 2; }
                menu-open <=> root.menu-open;
                pick-pack(i) => { root.pick-pack(i); }
            }
            Rectangle {
                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                Rectangle {
                    x: 0px;
                    y: 12px;
                    width: parent.width - 12px;
                    height: parent.height - 24px;
                    border-radius: 28px;
                    background: Theme.card;
                    drop-shadow-blur: 40px;
                    drop-shadow-offset-y: 18px;
                    drop-shadow-color: rgba(60, 40, 10, 0.06);
                    clip: true;
                    // keyboard scrolling: PageUp/PageDown/arrows/Home/End move the page when no field is typing
                    page-keys := FocusScope {
                        width: parent.width;
                        height: parent.height;
                        init => { self.focus(); }
                        key-pressed(e) => {
                            if e.text == Key.Escape && root.menu-open { root.menu-open = false; return accept; }
                            if e.text == Key.PageDown { root.scroll-by(page-scroll.height * 0.9); return accept; }
                            if e.text == Key.PageUp { root.scroll-by(-page-scroll.height * 0.9); return accept; }
                            if e.text == Key.DownArrow { root.scroll-by(48px); return accept; }
                            if e.text == Key.UpArrow { root.scroll-by(-48px); return accept; }
                            if e.text == Key.Home { root.page-y = 0px; return accept; }
                            if e.text == Key.End { root.page-y = -(page-scroll.content-height - page-scroll.height); return accept; }
                            reject
                        }
                    page-scroll := ScrollView {
                        width: parent.width;
                        content-height: max(page-body.preferred-height, self.height);
                        content-width: self.width;
                        height: parent.height;
                        // one column holds the active page; the viewport is its height, so tall pages scroll
                        page-body := VerticalLayout {
                        width: page-scroll.width;
                        alignment: start;

                        // ---------------- Home (Main.dc.html)
                        if root.page == 0: VerticalLayout {
                            padding-top: 40px;
                            padding-left: 44px;
                            padding-right: 44px;
                            padding-bottom: 44px;
                            spacing: 30px;
                            alignment: start;
                            HorizontalLayout {
                                spacing: 16px;
                                VerticalLayout {
                                    spacing: 10px;
                                    horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                    HorizontalLayout {
                                        alignment: start;
                                        H1 { text: "Say it."; font-size: 46px; letter-spacing: -1.6px; wrap: no-wrap; }
                                        H1 { text: " It's typed."; font-size: 46px; letter-spacing: -1.6px; color: Theme.accent; wrap: no-wrap; }
                                    }
                                    Text { text: "Voicio works in every app on this computer, and keeps your voice on it."; font-size: 16px; color: Theme.muted; wrap: word-wrap; }
                                }
                                VerticalLayout {
                                    alignment: start;
                                    Rectangle {
                                        height: 34px;
                                        width: st.preferred-width + 30px + 16px;
                                        border-radius: 17px;
                                        background: root.state == "listening" ? Theme.peach-soft : root.state == "finishing" ? Theme.warn-soft : root.home-problem != "" ? Theme.danger-soft : Theme.green-soft;
                                        Rectangle { x: 14px; y: 13px; width: 8px; height: 8px; border-radius: 4px; background: root.state == "listening" ? Theme.accent : root.state == "finishing" ? Theme.warn : root.home-problem != "" ? Theme.danger : Theme.green; }
                                        st := Text { x: 30px; text: root.state == "listening" ? "Listening" : root.state == "finishing" ? "Writing it up" : root.home-problem != "" ? "Needs attention" : "Ready"; font-size: 13px; font-weight: 700; color: root.state == "listening" ? Theme.link-deep : root.state == "finishing" ? Theme.warn-ink : root.home-problem != "" ? Theme.danger : Theme.green-ink; vertical-alignment: center; height: parent.height; }
                                    }
                                }
                            }
                            // at a glance: will dictation work, and what is it set to
                            Rectangle {
                                border-radius: 22px;
                                background: root.home-problem != "" ? Theme.danger-soft : Theme.green-soft;
                                min-height: Math.ceil(sb.preferred-height / 1px) * 1px; max-height: self.min-height;
                                sb := VerticalLayout {
                                    padding: 16px;
                                    padding-left: 18px;
                                    spacing: 14px;
                                    HorizontalLayout {
                                        spacing: 14px;
                                        Rectangle {
                                            width: 40px; height: 40px; y: (parent.height - self.height) / 2; border-radius: 20px;
                                            background: root.home-problem != "" ? Theme.danger : Theme.green;
                                            Glyph { d: root.home-problem != "" ? "M12 7v6 M12 17v.5" : "M5 12l5 5 9-10"; tint: Theme.dark ? rgb(22, 19, 15) : rgb(255, 255, 255); size: 20px; weight: 3px; x: 10px; y: 10px; }
                                        }
                                        VerticalLayout {
                                            alignment: center;
                                            spacing: 3px;
                                            horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                            Text { text: root.home-problem != "" ? root.home-problem : root.state == "listening" ? "Listening to you now" : "Ready. Press " + root.bound-label + " and speak."; font-size: 16px; font-weight: 700; color: Theme.ink; wrap: word-wrap; }
                                            Text { text: root.home-problem != "" ? root.home-fix : "Everything it needs is in place."; font-size: 13px; color: Theme.body; wrap: word-wrap; }
                                        }
                                        if root.home-action != "": Btn { text: root.home-action; primary: true; h: 44px; r: 14px; pad: 18px; fs: 14px; y: (parent.height - self.height) / 2; clicked => { root.home-act(); } }
                                    }
                                    HorizontalLayout {
                                        spacing: 10px;
                                        SetupCell { label: "SPEECH"; value: root.no-model ? "None downloaded yet" : (root.speech-name != "" ? root.speech-name : "None yet"); more: root.no-model || root.width < 1300px ? "" : " · " + (root.pack-sub != "" ? root.pack-sub : "offline"); clicked => { root.page = 2; } }
                                        SetupCell { label: "TONE"; preferred-width: 60px; value: ["Casual", "Relaxed", "Standard", "Formal"][Math.max(0, Math.min(3, root.styling-index))]; clicked => { root.page = 3; } }
                                        SetupCell { label: "SHORTCUT"; preferred-width: 160px; value: root.bound-label; more: root.width < 1000px ? "" : " · " + root.mode-text; clicked => { root.page = 3; } }
                                    }
                                }
                            }
                            if root.speech-lang-note != "": Rectangle {
                                border-radius: 16px;
                                background: Theme.yellow-soft;
                                min-height: Math.ceil(nb.preferred-height / 1px) * 1px; max-height: self.min-height;
                                nb := HorizontalLayout {
                                    padding: 12px;
                                    padding-left: 16px;
                                    spacing: 12px;
                                    Text { text: root.speech-lang-note; font-size: 13px; color: Theme.yellow-ink; wrap: word-wrap; vertical-alignment: center; horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                                    Btn { text: "Models"; fill: Theme.card; h: 36px; r: 12px; pad: 14px; fs: 13px; y: (parent.height - self.height) / 2; clicked => { root.page = 2; } }
                                }
                            }
                            HorizontalLayout {
                                spacing: 18px;
                                height: 250px;
                                // the key card: peach gradient with the honeycomb
                                GradCard {
                                    horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                    r: 26px;
                                    angle: 140deg;
                                    from: #FFEDE2;
                                    to: rgb(255, 217, 195);
                                    has-glow: true;
                                    glow: #FFC6A2;
                                    gx: 0.85;
                                    gy: 0.2;
                                    gsize: 1.4;
                                    if (root.width - 354px) / 2 > 540px: Comb { look: 2; size: 150px; x: (root.width - 354px) / 2 - self.width - 14px; y: parent.height - self.height - 16px; }
                                    VerticalLayout {
                                        padding: 28px;
                                        spacing: 20px;
                                        VerticalLayout {
                                            spacing: 14px;
                                            Text { text: "YOUR KEY"; font-size: 13px; font-weight: 700; letter-spacing: 1.4px; color: Theme.link-deep; }
                                            VerticalLayout {
                                                spacing: 12px;
                                                alignment: start;
                                                HorizontalLayout { alignment: start; KeyCap { label: root.bound-label; fs: root.width < 1000px ? 17px : 24px; r: 16px; padx: root.width < 1000px ? 14px : 18px; height: root.width < 1000px ? 46px : 54px; drop: 6px; capturing: root.capturing; clicked => { root.capture(); } } }
                                                Text { text: root.bound-mode == 0 ? "Tap to start, tap again to stop. Or hold while you speak." : root.bound-mode == 1 ? "Tap to start. Tap again to stop." : "Hold while you speak. Let go to type."; font-size: 14px; color: Theme.body; vertical-alignment: center; wrap: word-wrap; horizontal-stretch: 1; min-width: 0px; }
                                            }
                                            if root.key-note != "": Text { text: root.key-note; font-size: 13px; color: Theme.link-deep; wrap: word-wrap; }
                                        }
                                        Rectangle { vertical-stretch: 1; }
                                        HorizontalLayout {
                                            spacing: 10px;
                                            alignment: start;
                                            Btn { primary: true; text: root.state == "listening" ? "Stop and type" : "Start talking"; icon: "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0 M12 18v3"; h: 48px; r: 16px; pad: 22px; fs: 15px; enabled: root.state != "finishing"; clicked => { root.toggle(); } }
                                            if (root.width - 354px) / 2 > 380px: Btn { text: "Change key"; fill: Theme.card; fs: 14px; pad: 18px; clicked => { root.page = 3; } }
                                        }
                                    }
                                }
                                Rectangle {
                                    horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                    border-radius: 26px;
                                    background: Theme.soft;
                                    VerticalLayout {
                                        padding: 24px;
                                        spacing: 10px;
                                        Text { text: "Try it here"; font-family: Theme.head; font-weight: 800; font-size: 21px; color: Theme.ink; }
                                        Field { multiline: true; vertical-stretch: 1; border-radius: 18px; placeholder: "Click here, press " + root.key-label + " and say: remind me to call the bank at four about my card."; }
                                        Text { text: "Just for practice. Nothing here is saved."; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                                    }
                                }
                            }
                            VerticalLayout {
                                spacing: 14px;
                                HorizontalLayout {
                                    H2 { text: "Speech model"; horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                                    Link { text: "All models"; clicked => { root.page = 2; } }
                                }
                                for l in root.home-rows: ModelRow {
                                                                        mark: l.mark; tint: l.tint; name: l.name;
                                    sub: l.sub + " · " + l.size;
                                    chip: l.experimental ? "Experimental" : "";
                                    chip-bg: Theme.yellow-soft; chip-fg: Theme.yellow-ink;
                                    role: l.role; blurb: l.blurb; note: l.note; facts: l.facts;
                                    state: l.in-use ? 0 : l.busy ? 3 : l.installed ? 1 : 2;
                                    progress: l.progress; status: l.status;
                                    removable: !l.builtin && l.role != "Voice detection"; disabled: root.models-busy;
                                    act => { if l.busy { root.cancel-install(); } else if l.installed { root.lang-use(l.id); } else if !root.models-busy { root.install(l.id); } }
                                    remove => { root.remove(l.id); }
                                }
                            }
                        }

                        // ---------------- History (History.dc.html)
                        if root.page == 1: VerticalLayout {
                            padding-top: 40px;
                            padding-left: 44px;
                            padding-right: 44px;
                            padding-bottom: 44px;
                            spacing: 22px;
                            alignment: start;
                            HorizontalLayout {
                                spacing: 16px;
                                VerticalLayout {
                                    spacing: 8px;
                                    horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                    H1 { text: "History"; }
                                    Text { text: root.history-subtitle; font-size: 15px; color: Theme.muted; wrap: word-wrap; }
                                }
                                VerticalLayout { alignment: end; hsearch := Field { search: true; width: 240px; height: 48px; placeholder: "Search what you said"; edited(t) => { root.history-search(t); } } }
                            }
                            HorizontalLayout {
                                spacing: 8px;
                                for f[i] in ["All", "Today", "Lists", "Emails"]: Rectangle {
                                    height: 40px;
                                    width: ft.preferred-width + 32px + 4px;
                                    border-radius: 20px;
                                    background: root.history-filter == i ? Theme.ink : hf.has-hover ? Theme.hover2 : Theme.card;
                                    animate background { duration: 120ms; }
                                    accessible-role: radio-button;
                                    accessible-label: f;
                                    accessible-checkable: true;
                                    accessible-checked: root.history-filter == i;
                                    border-width: 2px;
                                    border-color: root.history-filter == i ? Theme.ink : Theme.line;
                                    ft := Text { text: f; font-size: 14px; font-weight: 700; color: root.history-filter == i ? Theme.on-ink : Theme.ink; horizontal-alignment: center; vertical-alignment: center; width: parent.width; height: parent.height; }
                                    hf := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.history-filter = i; root.history-filter-changed(i); } }
                                }
                                Rectangle { horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                                if root.history-total > 0: Btn { text: "Clear all"; fill: Theme.soft; ink: Theme.muted; h: 40px; r: 20px; pad: 16px; fs: 14px; clicked => { root.clear-history(); } }
                            }
                            if root.history-total == 0: Rectangle {
                                border-radius: 20px;
                                background: Theme.soft;
                                min-height: he.preferred-height;
                                he := VerticalLayout {
                                    padding: 32px;
                                    spacing: 8px;
                                    alignment: center;
                                    HorizontalLayout { alignment: center; Tile { size: 48px; glyph: 24px; background: Theme.t-blue; icon: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18z M12 7v5l3 2"; } }
                                    Text { text: "No dictations yet"; font-size: 17px; font-weight: 700; color: Theme.ink; horizontal-alignment: center; }
                                    Text { text: "Everything you dictate shows up here, so you can copy it again. Press " + root.key-label + " and say something."; font-size: 14px; color: Theme.muted; horizontal-alignment: center; wrap: word-wrap; }
                                    HorizontalLayout { alignment: center; padding-top: 8px; Btn { text: "Try it on Home"; primary: true; h: 44px; r: 14px; pad: 20px; fs: 14px; clicked => { root.page = 0; } } }
                                }
                            }
                            if root.history-total > 0 && root.history.length == 0: Rectangle {
                                border-radius: 20px;
                                background: Theme.soft;
                                min-height: hn.preferred-height;
                                hn := VerticalLayout {
                                    padding: 28px;
                                    spacing: 8px;
                                    alignment: center;
                                    Text { text: "Nothing matches"; font-size: 16px; font-weight: 700; color: Theme.ink; horizontal-alignment: center; }
                                    Text { text: "Try a different word, or show everything again."; font-size: 14px; color: Theme.muted; horizontal-alignment: center; wrap: word-wrap; }
                                    HorizontalLayout { alignment: center; padding-top: 6px; Btn { text: "Show all"; h: 40px; r: 20px; pad: 18px; fs: 14px; fill: Theme.card; clicked => { hsearch.text = ""; root.history-search(""); root.history-filter = 0; root.history-filter-changed(0); } } }
                                }
                            }
                            VerticalLayout {
                            spacing: 10px;
                            for r[i] in root.history: VerticalLayout {
                                spacing: 10px;
                                padding-top: r.first && i > 0 ? 12px : 0px;
                                if r.first: Text { text: r.day; font-size: 13px; font-weight: 700; letter-spacing: 1px; color: Theme.muted; }
                                Rectangle {
                                    border-radius: 20px;
                                    background: rta.has-hover ? Theme.hover2 : Theme.soft;
                                    animate background { duration: 120ms; }
                                    rta := TouchArea { }
                                    min-height: art.preferred-height;
                                    art := HorizontalLayout {
                                        padding: 16px;
                                        spacing: 14px;
                                        VerticalLayout { alignment: start; KindChip { kind: r.kind; } }
                                        VerticalLayout {
                                            spacing: 6px;
                                            horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                            Text { text: r.text; font-size: 15px; color: Theme.ink; wrap: word-wrap; }
                                            Text { text: r.meta; font-size: 13px; color: Theme.muted; }
                                        }
                                        VerticalLayout {
                                            alignment: start;
                                            HorizontalLayout {
                                                spacing: 6px;
                                                IconBtn { label: "Copy"; icon: "M8 8h12v12H8z M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"; clicked => { root.copy(r.text); } }
                                                IconBtn { label: "Delete"; icon: "M4 7h16 M10 11v6 M14 11v6 M6 7l1 13h10l1-13 M9 7V4h6v3"; tint: Theme.danger; clicked => { root.history-delete(r.index); } }
                                            }
                                        }
                                    }
                                }
                            }
                            }
                        }

                        // ---------------- Meetings: notes of calls and in-room meetings, said by whom
                        if root.page == 6: VerticalLayout {
                            padding-top: 40px;
                            padding-left: 44px;
                            padding-right: 44px;
                            padding-bottom: 44px;
                            spacing: 22px;
                            alignment: start;
                            HorizontalLayout {
                                spacing: 16px;
                                VerticalLayout {
                                    spacing: 8px;
                                    horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                    H1 { text: "Meetings"; }
                                    Text { text: "Voicio writes down a call or a meeting on this computer: your microphone, and the other people through the speakers. No audio is kept, only the text."; font-size: 15px; color: Theme.muted; wrap: word-wrap; }
                                }
                                VerticalLayout { alignment: end; Btn { text: "Open folder"; h: 44px; r: 14px; pad: 18px; fs: 14px; fill: Theme.soft; clicked => { root.meeting-folder(); } } }
                            }
                            Rectangle {
                                border-radius: 20px;
                                background: root.meeting-on ? Theme.ink : Theme.soft;
                                animate background { duration: 160ms; }
                                min-height: mrec.preferred-height;
                                mrec := HorizontalLayout {
                                    padding: 20px;
                                    spacing: 16px;
                                    VerticalLayout { alignment: center; Tile { size: 48px; glyph: 24px; background: root.meeting-on ? Theme.accent : Theme.t-violet; icon: "M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0 M12 18v3"; } }
                                    VerticalLayout {
                                        spacing: 4px;
                                        alignment: center;
                                        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                        Text { text: root.meeting-on ? "Recording meeting notes · " + root.meeting-time : "Start meeting notes"; font-size: 17px; font-weight: 700; color: root.meeting-on ? Theme.on-ink : Theme.ink; }
                                        Text {
                                            text: root.meeting-on ? (root.meeting-live == "" ? "Listening…" : "“" + root.meeting-live + "”") : (root.meeting-note != "" ? root.meeting-note : "Start it when the call begins, stop it when it ends. The notes are saved here.");
                                            font-size: 14px; color: root.meeting-on ? Theme.on-ink.with-alpha(0.75) : Theme.muted; wrap: word-wrap; max-height: 60px; overflow: elide;
                                        }
                                    }
                                    VerticalLayout { alignment: center; Btn { text: root.meeting-on ? "Stop and save" : "Start"; primary: !root.meeting-on; h: 44px; r: 14px; pad: 22px; fs: 14px; fill: root.meeting-on ? Theme.accent : Theme.card; ink: root.meeting-on ? Theme.on-ink : Theme.ink; clicked => { root.meeting-toggle(); } } }
                                }
                            }
                            if root.meetings.length == 0: Rectangle {
                                border-radius: 20px;
                                background: Theme.soft;
                                min-height: me.preferred-height;
                                me := VerticalLayout {
                                    padding: 28px;
                                    spacing: 8px;
                                    alignment: center;
                                    Text { text: "No meeting notes yet"; font-size: 16px; font-weight: 700; color: Theme.ink; horizontal-alignment: center; }
                                    Text { text: "Notes say who spoke: You, and Speaker 1, 2… for the others. Install Speaker labels on the Models page to tell the others apart."; font-size: 14px; color: Theme.muted; horizontal-alignment: center; wrap: word-wrap; }
                                }
                            }
                            VerticalLayout {
                            spacing: 10px;
                            for m in root.meetings: Rectangle {
                                border-radius: 20px;
                                background: mta.has-hover ? Theme.hover2 : Theme.soft;
                                animate background { duration: 120ms; }
                                mta := TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.meeting-open(m.path); } }
                                min-height: mrow.preferred-height;
                                accessible-role: button;
                                accessible-label: m.title;
                                mrow := HorizontalLayout {
                                    padding: 16px;
                                    spacing: 14px;
                                    VerticalLayout {
                                        spacing: 6px;
                                        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                        Text { text: m.title; font-size: 15px; font-weight: 700; color: Theme.ink; }
                                        Text { text: m.preview; font-size: 14px; color: Theme.ink; wrap: word-wrap; max-height: 44px; overflow: elide; }
                                        Text { text: m.meta; font-size: 13px; color: Theme.muted; overflow: elide; }
                                    }
                                    VerticalLayout {
                                        alignment: start;
                                        HorizontalLayout {
                                            spacing: 6px;
                                            IconBtn { label: "Copy"; icon: "M8 8h12v12H8z M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"; clicked => { root.meeting-copy(m.path); } }
                                            IconBtn { label: "Delete"; icon: "M4 7h16 M10 11v6 M14 11v6 M6 7l1 13h10l1-13 M9 7V4h6v3"; tint: Theme.danger; clicked => { root.meeting-delete(m.path); } }
                                        }
                                    }
                                }
                            }
                            }
                        }

                        // ---------------- Dictionary (Dictionary.dc.html)
                        if root.page == 5: VerticalLayout {
                            padding-top: 40px;
                            padding-left: 44px;
                            padding-right: 44px;
                            padding-bottom: 44px;
                            spacing: 24px;
                            alignment: start;
                            VerticalLayout {
                                spacing: 8px;
                                H1 { text: "Dictionary"; }
                                Text { text: "Teach Voicio names and words it gets wrong. It fixes them every time."; font-size: 15px; color: Theme.muted; wrap: word-wrap; }
                            }
                            GradCard {
                                r: 22px;
                                from: Theme.soft;
                                to: Theme.soft;
                                has-glow: true;
                                glow: #FFE3D3;
                                gx: 0;
                                gy: 0;
                                gsize: 1.2;
                                height: 112px;
                                HorizontalLayout {
                                    padding: 16px;
                                    spacing: 10px;
                                    VerticalLayout {
                                        spacing: 6px;
                                        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                        Text { text: "When I say"; font-size: 13px; font-weight: 700; color: Theme.ink; }
                                        phrase := Field { placeholder: "e.g. voice io"; height: 48px; }
                                    }
                                    VerticalLayout { alignment: end; horizontal-stretch: 0; width: 20px; Rectangle { height: 48px; Glyph { d: "M5 12h14 M13 6l6 6-6 6"; size: 20px; weight: 2.4px; tint: Theme.muted; y: 14px; } } }
                                    VerticalLayout {
                                        spacing: 6px;
                                        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                        Text { text: "Type"; font-size: 13px; font-weight: 700; color: Theme.ink; }
                                        output := Field { placeholder: "e.g. Voicio"; height: 48px; accepted => { if phrase.text != "" { root.dict-add(phrase.text, output.text); phrase.text = ""; output.text = ""; } } }
                                    }
                                    VerticalLayout {
                                        alignment: end;
                                        Btn { text: "Add"; primary: true; h: 48px; r: 14px; pad: 20px; fs: 15px; clicked => { root.dict-add(phrase.text, output.text); phrase.text = ""; output.text = ""; } }
                                    }
                                }
                            }
                            if root.dict-rows.length == 0: Rectangle {
                                border-radius: 20px;
                                background: Theme.soft;
                                min-height: de.preferred-height;
                                de := VerticalLayout {
                                    padding: 28px;
                                    spacing: 8px;
                                    alignment: center;
                                    HorizontalLayout { alignment: center; Tile { size: 44px; glyph: 22px; background: Theme.t-lime; icon: "M5 4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3z M5 17a3 3 0 0 1 3-3h11"; } }
                                    Text { text: "No words yet"; font-size: 16px; font-weight: 700; color: Theme.ink; horizontal-alignment: center; }
                                    Text { text: "Add a name or word above, like “voysio” → Voicio. Voicio then types it your way every time."; font-size: 14px; color: Theme.muted; horizontal-alignment: center; wrap: word-wrap; }
                                }
                            }
                            VerticalLayout {
                                spacing: 8px;
                                for r[n] in root.dict-rows: Rectangle {
                                    height: 56px;
                                    border-radius: 16px;
                                    background: dr.has-hover ? Theme.hover2 : Theme.soft;
                                    animate background { duration: 120ms; }
                                    dr := TouchArea { }
                                    HorizontalLayout {
                                        padding-left: 18px;
                                        padding-right: 10px;
                                        spacing: 12px;
                                        Text { text: r.phrase; font-size: 15px; color: Theme.muted; vertical-alignment: center; overflow: elide; horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                                        Glyph { d: "M5 12h14 M13 6l6 6-6 6"; size: 16px; weight: 2.4px; tint: Theme.muted; y: (parent.height - self.height) / 2; }
                                        Rectangle {
                                            horizontal-stretch: 2; preferred-width: 100px; min-width: 0px;
                                            clip: true;
                                            HorizontalLayout {
                                                alignment: start;
                                                Chip {
                                                    text: r.output == "" ? "(nothing)" : r.output;
                                                    bg: Math.mod(n, 4) == 0 ? Theme.t-peach : Math.mod(n, 4) == 1 ? Theme.t-lime : Math.mod(n, 4) == 2 ? Theme.t-blue : Theme.t-yellow;
                                                    fs: 15px; padx: 12px; h: 30px; fg: Theme.tile-ink; y: (parent.height - self.height) / 2;
                                                }
                                            }
                                        }
                                        IconBtn { label: "Remove " + r.phrase; icon: "M6 6l12 12 M18 6L6 18"; size: 40px; tint: Theme.muted; y: (parent.height - self.height) / 2; clicked => { root.dict-remove(n); } }
                                    }
                                }
                            }
                            Rectangle {
                                border-radius: 20px;
                                background: Theme.blue-soft;
                                min-height: tip.preferred-height;
                                tip := HorizontalLayout {
                                    padding-top: 16px;
                                    padding-bottom: 16px;
                                    padding-left: 18px;
                                    padding-right: 18px;
                                    spacing: 14px;
                                    Tile { size: 40px; glyph: 18px; background: Theme.card; tint: Theme.blue-ink; icon: "M12 3l2.5 5.5L20 9l-4 4 1 6-5-3-5 3 1-6-4-4 5.5-.5z"; y: (parent.height - self.height) / 2; }
                                    Text { text: "Tip: write the left side the way Voicio mishears it, for example “pre ya” for Priya. Copy it straight from History."; font-size: 14px; color: Theme.ink; wrap: word-wrap; vertical-alignment: center; horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                                }
                            }
                        }

                        // ---------------- Models (Models.dc.html)
                        if root.page == 2: VerticalLayout {
                            padding-top: 40px;
                            padding-left: 44px;
                            padding-right: 44px;
                            padding-bottom: 44px;
                            spacing: 20px;
                            alignment: start;
                            VerticalLayout {
                                spacing: 8px;
                                H1 { text: "Models"; }
                                Text { text: "Pick the models to dictate with. Everything runs on this computer."; font-size: 15px; color: Theme.muted; wrap: word-wrap; }
                            }
                            if root.models-message != "": Rectangle {
                                background: Theme.danger-soft; border-radius: 14px; min-height: 52px;
                                Text { x: 16px; width: parent.width - 32px; height: parent.height; text: root.models-message; font-size: 14px; font-weight: 600; color: Theme.danger; wrap: word-wrap; vertical-alignment: center; }
                            }
                            Seg {
                                options: ["Voice models", "Clean-up models", "Detection & speakers"];
                                index <=> root.models-tab;
                                picked => { root.model-sel = ""; root.tab-changed(); }
                            }
                            Text {
                                text: root.models-tab == 0 ? "Turns your speech into words. Pick one to dictate with." : root.models-tab == 1 ? "Polishes the words: punctuation, fillers, numbers. Basic tidy-up needs no download." : "Finds where you are speaking, so silence is skipped (always on), and who is speaking in meeting notes (Speaker labels, optional).";
                                font-size: 14px; color: Theme.muted; wrap: word-wrap;
                            }
                            VerticalLayout {
                                spacing: 12px;
                                for l[i] in root.lang-rows: ModelCard {
                                    selected: root.snap-open >= 0 ? root.snap-open == i : root.model-sel == l.id || (root.model-sel == "" && l.in-use);
                                    mark: l.mark; tint: l.tint; name: l.name;
                                    sub: l.sub + " · " + l.size;
                                    role: l.role; blurb: l.blurb; note: l.note; rec: l.rec; stats-line: l.stats; chips: l.chips;
                                    chip: l.experimental ? "Experimental" : "";
                                    state: l.in-use ? 0 : l.busy ? 3 : l.installed ? 1 : 2;
                                    progress: l.progress; status: l.status; error: root.dl-error;
                                    removable: !l.builtin && l.role != "Voice detection"; disabled: root.models-busy;
                                    pick => { root.model-sel = l.id; }
                                    act => { if l.busy { root.cancel-install(); } else if l.installed { root.lang-use(l.id); } else if !root.models-busy { root.install(l.id); } }
                                    remove => { root.remove(l.id); }
                                }
                            }
                        }

                        // ---------------- Settings (Settings.dc.html): changes apply at once
                        if root.page == 3: VerticalLayout {
                            padding-top: 40px;
                            padding-left: 32px;
                            padding-right: 32px;
                            padding-bottom: 44px;
                            spacing: 26px;
                            alignment: start;
                            VerticalLayout {
                                spacing: 8px;
                                H1 { text: "Settings"; }
                                Text { text: "Changes apply right away."; font-size: 15px; color: Theme.muted; }
                            }
                            Seg { options: ["Dictation", "Computer", "Cloud " + (root.cloud-mode == 0 ? "· off" : "· on")]; index <=> root.settings-tab; }
                            // height-for-width does not travel up through layouts: size the row by its columns,
                            // or the page claims thousands of pixels of empty scroll
                            if root.settings-tab == 0: Rectangle {
                                // two columns; one column below 960px (the window is then too narrow for two)
                                property <bool> stack: root.width < 960px;
                                property <length> cw: self.stack ? self.width : (self.width - 18px) / 2;
                                height: self.stack ? col-a.preferred-height + 18px + col-b.preferred-height : max(col-a.preferred-height, col-b.preferred-height);
                                col-a := VerticalLayout {
                                    x: 0px; y: 0px; width: parent.cw; height: self.preferred-height;
                                    spacing: 18px;
                                    alignment: start;
                                    Group {
                                        title: "Shortcut";
                                        tint: Theme.t-blue;
                                        icon: "M3 7h18v11H3z M7 11h1 M11 11h1 M15 11h2 M7 14h10";
                                        Row {
                                            title: "Talk key";
                                            hint: root.key-note != "" ? root.key-note : "Click, then press a key.";
                                            KeyCap { label: root.key-label; height: 44px; fs: 15px; r: 13px; drop: 4px; padx: 12px; capturing: root.capturing; y: (parent.height - self.height) / 2 - 2px; clicked => { root.capture(); } }
                                        }
                                        VerticalLayout {
                                            padding: 16px;
                                            spacing: 10px;
                                            VerticalLayout {
                                                spacing: 3px;
                                                Text { text: "How it works"; font-size: 15px; font-weight: 700; color: Theme.ink; }
                                                Text { text: root.key-mode == 0 ? "Tap to start and stop, or hold while you speak." : root.key-mode == 1 ? "Tap once to start, again to stop." : "Listens only while the key is down."; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                                            }
                                            Seg { options: ["Tap or hold", "Tap", "Hold"]; index <=> root.key-mode; picked => { root.apply(); } }
                                        }
                                    }
                                    Group {
                                        title: "Pill";
                                        tint: Theme.t-violet;
                                        icon: "M7 8h10a4 4 0 0 1 0 8H7a4 4 0 0 1 0-8z M10 12h4";
                                        VerticalLayout {
                                            padding: 16px;
                                            spacing: 12px;
                                            VerticalLayout {
                                                spacing: 3px;
                                                Text { text: "Theme"; font-size: 15px; font-weight: 700; color: Theme.ink; }
                                                Text { text: "How the recording capsule looks, on this screen and in GNOME."; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                                            }
                                            GridLayout {
                                                spacing: 10px;
                                                for t[i] in root.pill-tiles: Rectangle {
                                                    row: Math.floor(i / 2);
                                                    col: Math.mod(i, 2);
                                                    height: 114px;
                                                    border-radius: 16px;
                                                    background: Theme.soft;
                                                    border-width: 2px;
                                                    border-color: root.pill-theme == t.id ? Theme.ink : Theme.line;
                                                    accessible-role: button;
                                                    accessible-label: t.name + " pill theme" + (root.pill-theme == t.id ? ", selected" : "");
                                                    Image { source: t.img; width: 124px; height: 64px; x: (parent.width - 124px) / 2; y: 4px; }
                                                    if t.show-text: Text {
                                                        text: "Hello";
                                                        x: (parent.width - 124px) / 2 + (124px - t.cap-w) / 2 + 52px;
                                                        y: 4px + 30px - 10px;
                                                        height: 20px;
                                                        font-size: 14px;
                                                        font-weight: 500;
                                                        color: t.text;
                                                        vertical-alignment: center;
                                                    }
                                                    Text { text: t.name; x: 12px; y: 72px; font-size: 14px; font-weight: 700; color: Theme.ink; }
                                                    Text { text: t.blurb; x: 12px; y: 91px; width: parent.width - 24px; font-size: 12px; color: Theme.muted; overflow: elide; }
                                                    TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.pill-picked(t.id); } }
                                                }
                                            }
                                            HorizontalLayout {
                                                spacing: 8px;
                                                Text { text: "Accent colour"; font-size: 15px; font-weight: 700; color: Theme.ink; vertical-alignment: center; horizontal-stretch: 1; }
                                                Rectangle { width: 20px; height: 20px; y: (parent.height - self.height) / 2; border-radius: 10px; background: root.accent-now; border-width: 2px; border-color: Theme.line2; }
                                            }
                                            Text { text: "Drag to pick a hue. It becomes the Custom theme, kept readable on the capsule."; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                                            Rectangle {
                                                height: 28px;
                                                Image { source: root.hue-bar; width: parent.width; height: 14px; y: 7px; image-fit: fill; }
                                                Rectangle {
                                                    width: 24px; height: 24px; border-radius: 12px;
                                                    x: min(max(0px, root.pill-hue / 360 * parent.width - 12px), parent.width - 24px);
                                                    y: 2px;
                                                    background: root.accent-now;
                                                    border-width: 3px;
                                                    border-color: Theme.card;
                                                    drop-shadow-blur: 4px;
                                                    drop-shadow-color: #00000055;
                                                }
                                                hue-ta := TouchArea {
                                                    mouse-cursor: MouseCursor.pointer;
                                                    pointer-event(e) => { if e.kind == PointerEventKind.down { root.pill-hue = Math.clamp(self.mouse-x / self.width * 360, 0, 360); root.pill-hue-set(root.pill-hue); } }
                                                    moved => { if self.pressed { root.pill-hue = Math.clamp(self.mouse-x / self.width * 360, 0, 360); root.pill-hue-set(root.pill-hue); } }
                                                }
                                            }
                                        }
                                        Rectangle { height: 1.5px; background: Theme.page; }
                                        Row {
                                            title: "Preview";
                                            hint: "Plays listening, tidying and typed on the pill.";
                                            last: true;
                                            Btn { text: "Preview"; h: 40px; r: 14px; pad: 18px; fs: 14px; y: (parent.height - self.height) / 2; clicked => { root.pill-preview(); } }
                                        }
                                    }
                                    Group {
                                        title: "Speed and memory";
                                        tint: Theme.t-lime;
                                        icon: "M13 3L5 14h6l-1 7 8-11h-6z";
                                        VerticalLayout {
                                            padding: 16px;
                                            spacing: 10px;
                                            VerticalLayout {
                                                spacing: 3px;
                                                Text { text: "Processor use"; font-size: 15px; font-weight: 700; color: Theme.ink; }
                                                Text { text: root.cpu-index == 0 ? "One core. Coolest and quietest." : root.cpu-index == 1 ? "Two cores. Quick with a light load. Recommended." : "All cores. Text appears soonest."; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                                            }
                                            Seg { options: ["Light", "Balanced", "Fast"]; index <=> root.cpu-index; picked => { root.apply(); } }
                                        }
                                        Rectangle { height: 1.5px; background: Theme.page; }
                                        Row {
                                            title: "When memory runs low";
                                            hint: "The capsule tells you, and Voicio skips clean-up instead of slowing your computer.";
                                            last: true;
                                            Chip { text: "Automatic"; bg: Theme.green-soft; fg: Theme.green-ink; h: 28px; padx: 12px; y: (parent.height - self.height) / 2; }
                                        }
                                    }
                                }
                                col-b := VerticalLayout {
                                    x: parent.stack ? 0px : parent.cw + 18px; y: parent.stack ? col-a.preferred-height + 18px : 0px; width: parent.cw; height: self.preferred-height;
                                    spacing: 18px;
                                    alignment: start;
                                    Group {
                                        title: "Writing";
                                        tint: Theme.t-peach;
                                        icon: "M4 7h16 M4 12h10 M4 17h13";
                                        Row { title: "Show words as I talk"; hint: "Live preview in the capsule. Off saves the most power."; Toggle { checked <=> root.live-text; y: (parent.height - self.height) / 2; toggled => { root.apply(); } } }
                                        Row { title: "Clean up my text"; hint: "Punctuation, fillers and numbers fixed when you finish."; Toggle { checked <=> root.cleanup; y: (parent.height - self.height) / 2; toggled => { root.apply(); } } }
                                        Row { title: "Spoken commands"; hint: "Start with “as a list”, “email mode” or “make it formal”."; Toggle { checked <=> root.voice-commands; y: (parent.height - self.height) / 2; toggled => { root.apply(); } } }
                                        Row { title: "Ignore background noise"; hint: "Fans, hum and hiss are filtered out."; Toggle { checked <=> root.noise-reduction; y: (parent.height - self.height) / 2; toggled => { root.apply(); } } }
                                        Row { title: "Pause music while I talk"; hint: "Pauses players that are playing, and resumes them when you finish."; Toggle { checked <=> root.pause-media; y: (parent.height - self.height) / 2; toggled => { root.apply(); } } }
                                        Row { title: "Check for updates"; hint: "Asks the project's release page once a day if a newer Voicio exists. Never downloads or installs anything. Off: no request is made."; Toggle { checked <=> root.check-updates; y: (parent.height - self.height) / 2; toggled => { root.apply(); } } }
                                        VerticalLayout {
                                            padding: 16px;
                                            spacing: 10px;
                                            VerticalLayout {
                                                spacing: 3px;
                                                Text { text: "Tone"; font-size: 15px; font-weight: 700; color: Theme.ink; }
                                                Text { text: root.styling-index == 0 ? "All lowercase, as you said it." : root.styling-index == 1 ? "Your phrasing; I and contractions capitalised." : root.styling-index == 2 ? "Standard written English." : "Full sentences, contractions written out."; font-size: 13px; color: Theme.muted; }
                                            }
                                            Seg { options: ["Casual", "Relaxed", "Standard", "Formal"]; index <=> root.styling-index; picked => { root.apply(); } }
                                        }
                                        Rectangle { height: 1.5px; background: Theme.page; }
                                        Row { title: "Always make lists"; hint: "Turn spoken lists into bullet points."; Toggle { checked <=> root.lists-on; y: (parent.height - self.height) / 2; toggled => { root.apply(); } } }
                                        Row { title: "Always write as an email"; hint: "Greeting, body and sign-off laid out."; Toggle { checked <=> root.email-on; y: (parent.height - self.height) / 2; toggled => { root.apply(); } } }
                                        VerticalLayout {
                                            padding: 16px;
                                            spacing: 8px;
                                            HorizontalLayout {
                                                spacing: 10px;
                                                Text { text: "Custom instructions"; font-size: 15px; font-weight: 700; color: Theme.ink; vertical-alignment: center; horizontal-stretch: 1; }
                                                Text { text: root.cleanup-instructions.character-count + " / 500"; font-size: 13px; font-weight: 600; color: root.cleanup-instructions.character-count >= 500 ? Theme.accent : Theme.muted; vertical-alignment: center; horizontal-alignment: right; accessible-label: "Characters used"; }
                                                if root.cleanup-instructions != "": Link {
                                                    text: "Clear";
                                                    min-height: 28px;
                                                    accessible-role: button;
                                                    accessible-label: "Clear the custom instructions";
                                                    clicked => { root.cleanup-instructions = ""; root.instructions-edited(); }
                                                }
                                            }
                                            Text { text: "Things to remember when your text is rewritten: spelling, names, how to sign off."; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                                            Field {
                                                multiline: true;
                                                height: 116px;
                                                fs: 14px;
                                                border-radius: 14px;
                                                placeholder: "e.g. Use British spelling. Sign emails as Manas. Never use exclamation marks. Product names: Voicio, Parakeet.";
                                                accessible-role: text-input;
                                                accessible-label: "Custom instructions for how your text is written";
                                                text <=> root.cleanup-instructions;
                                                edited(t) => { root.instructions-edited(); }
                                            }
                                            Text { text: "Works fully with the general clean-up models; with S1-mini it applies spelling, names, sign-off and punctuation preferences."; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                                        }
                                    }
                                }
                            }
                            if root.settings-tab == 1: Rectangle {
                                // two columns; one column below 960px (the window is then too narrow for two)
                                property <bool> stack: root.width < 960px;
                                property <length> cw: self.stack ? self.width : (self.width - 18px) / 2;
                                height: self.stack ? col-c.preferred-height + 18px + col-d.preferred-height : max(col-c.preferred-height, col-d.preferred-height);
                                col-c := VerticalLayout {
                                    x: 0px; y: 0px; width: parent.cw; height: self.preferred-height;
                                    spacing: 18px;
                                    alignment: start;
                                    Group {
                                        title: "Microphone";
                                        tint: Theme.t-yellow;
                                        icon: "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0 M12 18v3";
                                        VerticalLayout {
                                            padding: 16px;
                                            spacing: 10px;
                                            Text { text: "Input device"; font-size: 15px; font-weight: 700; color: Theme.ink; }
                                            for m[i] in root.mic-names: Rectangle {
                                                height: 44px;
                                                border-radius: 12px;
                                                accessible-role: radio-button;
                                                accessible-label: m;
                                                accessible-checkable: true;
                                                accessible-checked: root.mic-index == i;
                                                background: root.mic-index == i ? Theme.soft : transparent;
                                                border-width: 2px;
                                                border-color: root.mic-index == i ? Theme.ink : Theme.line;
                                                HorizontalLayout {
                                                    padding-left: 12px;
                                                    padding-right: 12px;
                                                    spacing: 10px;
                                                    Rectangle {
                                                        width: 18px; height: 18px; y: (parent.height - self.height) / 2; border-radius: 9px;
                                                        border-width: 2px; border-color: root.mic-index == i ? Theme.ink : Theme.edge;
                                                        Rectangle { x: 4px; y: 4px; width: 6px; height: 6px; border-radius: 3px; background: root.mic-index == i ? Theme.accent : transparent; }
                                                    }
                                                    Text { text: m; font-size: 14px; font-weight: 600; color: Theme.ink; vertical-alignment: center; overflow: elide; horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                                                }
                                                TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.mic-index = i; root.mic-picked(i); } }
                                                mfs := FocusScope { focus-on-click: false; key-pressed(e) => { if e.text == " " || e.text == Key.Return { root.mic-index = i; root.mic-picked(i); accept } else { reject } } }
                                                Ring { on: mfs.has-focus; r: 12px; w: parent.width; h: parent.height; }
                                            }
                                        }
                                    }
                                }
                                col-d := VerticalLayout {
                                    x: parent.stack ? 0px : parent.cw + 18px; y: parent.stack ? col-c.preferred-height + 18px : 0px; width: parent.cw; height: self.preferred-height;
                                    spacing: 18px;
                                    alignment: start;
                                    Group {
                                        title: "History and startup";
                                        tint: Theme.t-lime;
                                        icon: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18z M12 7v5l3 2";
                                        VerticalLayout {
                                            padding: 16px;
                                            spacing: 10px;
                                            VerticalLayout {
                                                spacing: 3px;
                                                Text { text: "Keep history"; font-size: 15px; font-weight: 700; color: Theme.ink; }
                                                Text { text: root.history-days == 0 ? "Nothing is written to disk." : "Text only, never audio, for " + root.history-days + " days."; font-size: 13px; color: Theme.muted; wrap: word-wrap; }
                                            }
                                            Seg {
                                                options: ["Off", "7 days", "30 days", "90 days"];
                                                index: root.history-days == 0 ? 0 : root.history-days == 7 ? 1 : root.history-days == 30 ? 2 : 3;
                                                picked(i) => { root.history-days = i == 0 ? 0 : i == 1 ? 7 : i == 2 ? 30 : 90; root.apply(); }
                                            }
                                        }
                                        Rectangle { height: 1.5px; background: Theme.page; }
                                        Row {
                                            title: "Start Voicio when I log in";
                                            hint: "So your key works right after you sign in.";
                                            last: true;
                                            Toggle { checked <=> root.launch-at-login; y: (parent.height - self.height) / 2; toggled => { root.apply(); } }
                                        }
                                    }
                                }
                            }
                            if root.settings-tab == 2: VerticalLayout {
                                                            Group {
                                                                title: "Cloud";
                                                                note: root.cloud-summary;
                                                                tint: Theme.t-violet;
                                                                icon: "M7 18a5 5 0 0 1-.6-9.96A6 6 0 0 1 18 9a4.5 4.5 0 0 1-.5 9z";
                                                                CloudPanel {
                                rows: root.cloud-rows;
                                index <=> root.cloud-index;
                                default: root.cloud-default;
                                mode <=> root.cloud-mode;
                                consent <=> root.cloud-consent;
                                region <=> root.cloud-region;
                                custom-url <=> root.cloud-custom-url;
                                custom-model <=> root.cloud-custom-model;
                                status: root.cloud-status;
                                status-kind: root.cloud-status-kind;
                                excluded: root.cloud-excluded;
                                featured: root.cloud-featured;
                                pick(i) => { root.cloud-pick(i); }
                                model(i, m) => { root.cloud-model(i, m); }
                                add-key(i, k, r) => { root.cloud-add-key(i, k, r); }
                                set-default(i) => { root.cloud-set-default(i); }
                                remove-key(i) => { root.cloud-remove-key(i); }
                                mode-changed(m) => { root.cloud-mode-changed(m); }
                                live(i, on) => { root.cloud-live(i, on); }
                                open-dialog() => { root.cloud-consent = root.cloud-rows[root.cloud-index].has-key; root.cloud-dialog = true; }
                                                                }
                                                            }
                            }
                        }

                        // ---------------- About (About.dc.html)
                        if root.page == 4: VerticalLayout {
                            padding-top: 40px;
                            padding-left: 44px;
                            padding-right: 44px;
                            padding-bottom: 44px;
                            spacing: 22px;
                            alignment: start;
                            GradCard {
                                r: 26px;
                                from: Theme.soft;
                                to: Theme.soft;
                                has-glow: true;
                                glow: Theme.peach-edge;
                                gx: 1;
                                gy: 0;
                                gsize: 1.2;
                                height: 190px;
                                HorizontalLayout {
                                    padding: 28px;
                                    spacing: 26px;
                                    Image { source: @image-url("../../ui/voicio.svg"); width: 120px; height: 120px; y: (parent.height - self.height) / 2; }
                                    VerticalLayout {
                                        alignment: center;
                                        spacing: 6px;
                                        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                        H1 { text: "voicio"; font-size: 40px; wrap: no-wrap; }
                                        Text { text: "Version " + root.version + " · beta"; font-size: 15px; font-weight: 600; color: Theme.ink; }
                                        Text { text: "Free and open source (GPL-3.0)"; font-size: 14px; color: Theme.body; }
                                        HorizontalLayout {
                                            spacing: 10px;
                                            alignment: start;
                                            padding-top: 8px;
                                            Btn { text: "Run setup again"; primary: true; h: 44px; r: 14px; pad: 18px; fs: 14px; clicked => { root.go(0); } }
                                            Btn { text: "Privacy policy"; fill: Theme.card; h: 44px; r: 14px; pad: 18px; fs: 14px; clicked => { root.open-url("https://github.com/derpx06/voicio/blob/main/PRIVACY.md"); } }
                                        }
                                    }
                                }
                            }
                            HorizontalLayout {
                                spacing: 14px;
                                Rectangle {
                                    horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                    border-radius: 22px;
                                    background: Theme.green-soft;
                                    min-height: pv.preferred-height;
                                    pv := VerticalLayout {
                                        padding: 22px;
                                        spacing: 10px;
                                        alignment: start;
                                        Text { text: "Your privacy"; font-family: Theme.head; font-size: 20px; font-weight: 800; color: Theme.ink; }
                                        Text { text: "Speech is turned into text on this computer. No account, no analytics. Audio only leaves if you switch on a cloud provider yourself."; font-size: 14px; color: Theme.body; wrap: word-wrap; }
                                    }
                                }
                                Rectangle {
                                    horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                    border-radius: 22px;
                                    background: Theme.blue-soft;
                                    min-height: hc.preferred-height;
                                    hc := VerticalLayout {
                                        padding: 22px;
                                        spacing: 10px;
                                        alignment: start;
                                        Text { text: "Something not working?"; font-family: Theme.head; font-size: 20px; font-weight: 800; color: Theme.ink; wrap: word-wrap; }
                                        Text { text: "A health check looks at your microphone, shortcut, typing and models, and tells you what to fix."; font-size: 14px; color: Theme.body; wrap: word-wrap; }
                                        if root.health-note != "": Text { text: root.health-note; font-size: 14px; font-weight: 700; color: root.health-problem != "" ? Theme.danger : Theme.green-ink; wrap: word-wrap; }
                                        HorizontalLayout {
                                            alignment: start;
                                            spacing: 10px;
                                            Btn { text: "Run health check"; fill: Theme.card; h: 42px; r: 13px; pad: 16px; fs: 13px; fw: 700; clicked => { root.health-check(); } }
                                            if root.health-action != "": Btn { text: root.health-action; primary: true; h: 42px; r: 13px; pad: 16px; fs: 13px; clicked => { root.health-act(); } }
                                        }
                                    }
                                }
                            }
                            Rectangle {
                                border-radius: 22px;
                                background: Theme.soft;
                                min-height: cr.preferred-height;
                                cr := VerticalLayout {
                                    padding: 22px;
                                    spacing: 12px;
                                    Text { text: "Built on"; font-family: Theme.head; font-size: 20px; font-weight: 800; color: Theme.ink; }
                                    for row[k] in Math.ceil(root.credits.length / 3): HorizontalLayout {
                                        spacing: 8px;
                                        for j in 3: Rectangle {
                                            property <int> n: k * 3 + j;
                                            horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                            height: 58px;
                                            border-radius: 16px;
                                            background: n < root.credits.length ? Theme.card : transparent;
                                            if n < root.credits.length: VerticalLayout {
                                                padding-left: 14px;
                                                padding-right: 14px;
                                                alignment: center;
                                                spacing: 2px;
                                                Text { text: root.credits[n].name; font-size: 14px; font-weight: 700; color: Theme.ink; overflow: elide; }
                                                Text { text: root.credits[n].detail; font-size: 13px; color: Theme.muted; overflow: elide; }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        }
                    }
                    }
                }
            }
        }

        // ---------------- First-run setup (Onb1..Onb6): a full-window layer, six steps
        if root.onb-step >= 0: Rectangle {
            width: parent.width;
            height: parent.height;
            background: Theme.page;
            TouchArea { } // nothing below reacts while setup is open
            VerticalLayout {
                OnbHeader {
                    step: root.onb-step;
                    packs: root.packs;
                    pack: root.onb-pack;
                    recommended: root.recommended-pack;
                    open <=> root.chip-open;
                }
                HorizontalLayout {
                    alignment: center;
                    vertical-stretch: 1;
                    padding-top: 8px;
                    padding-left: 24px;
                    padding-right: 24px;
                    padding-bottom: 24px;
                    OnbCard {
                        width: min(1072px, parent.width - 48px);
                        // ---- 1 Welcome
                        if root.onb-step == 0: HorizontalLayout {
                            padding: 18px;
                            spacing: 18px;
                            VerticalLayout {
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                padding-top: 38px;
                                padding-left: 30px;
                                padding-right: 30px;
                                padding-bottom: 26px;
                                spacing: 22px;
                                VerticalLayout {
                                    H1 { text: "Hi. Let's get you"; font-size: 52px; letter-spacing: -1.8px; }
                                    H1 { text: "talking."; font-size: 52px; letter-spacing: -1.8px; color: Theme.accent; }
                                }
                                Text { text: "Press one key, say what you mean, and Voicio types it into whatever app you're in. Setup takes about two minutes."; font-size: 17px; color: Theme.body; wrap: word-wrap; }
                                for p in [
                                    { t: "Works in every app", x: "Email, chat, docs, code: anywhere you can type.", d: "M4 6h16v12H4z M4 10h16", c: Theme.t-peach },
                                    { t: "Stays on this computer", x: "Speech is recognised here. No account, no upload.", d: "M6 11h12v9H6z M9 11V8a3 3 0 0 1 6 0v3", c: Theme.t-lime },
                                    { t: "Writes it up nicely", x: "Punctuation, no “um”s, and lists when you ask.", d: "M4 7h16 M4 12h10 M4 17h13", c: Theme.t-blue },
                                ]: HorizontalLayout {
                                    spacing: 14px;
                                    Tile { size: 40px; glyph: 18px; icon: p.d; background: p.c; y: (parent.height - self.height) / 2; }
                                    VerticalLayout {
                                        alignment: center;
                                        spacing: 2px;
                                        Text { text: p.t; font-size: 15px; font-weight: 700; color: Theme.ink; }
                                        Text { text: p.x; font-size: 14px; color: Theme.muted; }
                                    }
                                }
                                Rectangle { vertical-stretch: 1; }
                                HorizontalLayout {
                                    spacing: 14px;
                                    alignment: start;
                                    Btn { text: "Let's go"; primary: true; h: 52px; r: 18px; pad: 26px; fs: 16px; icon: "M5 12h14 M13 6l6 6-6 6"; clicked => { root.go(1); } }
                                    Text { text: "Free and open source."; font-size: 13px; color: Theme.muted; vertical-alignment: center; }
                                    Rectangle { horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                                    Link { text: "Skip setup"; font-size: 13px; vertical-alignment: center; clicked => { root.onb-finish(); } }
                                }
                            }
                            Panel {
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                from: Theme.peach-wash; to: Theme.peach-edge2; glow: #FFC6A2; gx: 0.7; gy: 0.3;
                                // a mock window with the capsule underneath
                                Rectangle {
                                    x: (parent.width - self.width) / 2;
                                    y: parent.height / 2 - 110px;
                                    width: min(420px, parent.width - 60px);
                                    height: 150px;
                                    border-radius: 20px;
                                    background: Theme.card;
                                    clip: true;
                                    drop-shadow-blur: 50px;
                                    drop-shadow-offset-y: 24px;
                                    drop-shadow-color: rgba(120, 50, 10, 0.18);
                                    Rectangle {
                                        height: 34px; y: 0px; background: Theme.soft; border-top-left-radius: 20px; border-top-right-radius: 20px;
                                        HorizontalLayout { padding-left: 14px; spacing: 6px; alignment: start; for i in 3: Rectangle { width: 10px; height: 10px; y: 12px; border-radius: 5px; background: Theme.line2; } }
                                    }
                                    VerticalLayout {
                                        y: 34px;
                                        height: parent.height - 34px;
                                        padding-left: 22px;
                                        padding-right: 22px;
                                        padding-top: 20px;
                                        spacing: 10px;
                                        alignment: start;
                                        Text { text: "Note to self"; font-size: 13px; font-weight: 700; color: Theme.muted; }
                                        Text { text: "Pick up the parcel, then call the plumber about Thursday."; font-size: 16px; color: Theme.ink; wrap: word-wrap; }
                                    }
                                }
                                Rectangle {
                                    x: (parent.width - self.width) / 2;
                                    y: parent.height - 52px - 42px;
                                    width: cap-row.preferred-width;
                                    height: 42px;
                                    border-radius: 21px;
                                    background: Theme.capsule;
                                    drop-shadow-blur: 30px;
                                    drop-shadow-offset-y: 14px;
                                    drop-shadow-color: rgba(40, 20, 0, 0.3);
                                    cap-row := HorizontalLayout {
                                        padding-left: 12px;
                                        padding-right: 16px;
                                        spacing: 10px;
                                        Comb { size: 30px; y: (parent.height - self.height) / 2; }
                                        Text { text: "then call the plumber"; font-size: 13px; font-weight: 500; color: Theme.capsule-text; vertical-alignment: center; }
                                    }
                                }
                            }
                        }

                        // ---- 2 Microphone
                        if root.onb-step == 1: HorizontalLayout {
                            padding: 18px;
                            spacing: 18px;
                            VerticalLayout {
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                padding-top: 38px;
                                padding-left: 30px;
                                padding-right: 30px;
                                padding-bottom: 26px;
                                spacing: 22px;
                                VerticalLayout {
                                    vertical-stretch: 0;
                                    alignment: start;
                                    Eyebrow { text: "STEP 2 · MICROPHONE"; }
                                    Rectangle { height: 10px; }
                                    H1 { text: "Say hello."; }
                                    Rectangle { height: 12px; }
                                    Text { text: "Talk the way you normally would. We'll check that Voicio hears you clearly."; font-size: 16px; color: Theme.body; wrap: word-wrap; }
                                }
                                VerticalLayout {
                                    spacing: 8px;
                                    Text { text: "Microphone"; font-size: 14px; font-weight: 700; color: Theme.ink; }
                                    Rectangle {
                                        height: 48px;
                                        border-radius: 14px;
                                        border-width: 2px;
                                        border-color: Theme.line2;
                                        background: Theme.card;
                                        HorizontalLayout {
                                            padding-left: 14px;
                                            padding-right: 14px;
                                            Text { text: root.mic-names.length > root.mic-index ? root.mic-names[root.mic-index] : "System default"; font-size: 15px; color: Theme.ink; vertical-alignment: center; overflow: elide; horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                                            if root.mic-names.length > 1: Glyph { d: "M7 10l5 5 5-5"; size: 16px; weight: 2.4px; y: (parent.height - self.height) / 2; }
                                        }
                                        TouchArea {
                                            enabled: root.mic-names.length > 1;
                                            mouse-cursor: self.enabled ? MouseCursor.pointer : MouseCursor.default;
                                            clicked => { root.mic-index = Math.mod(root.mic-index + 1, root.mic-names.length); root.mic-picked(root.mic-index); }
                                        }
                                    }
                                }
                                Rectangle {
                                    border-radius: 18px;
                                    background: root.mic-state == "ok" ? Theme.green-soft : root.mic-state == "quiet" ? Theme.warn-soft : root.mic-state == "none" ? Theme.danger-soft : Theme.soft;
                                    height: 78px;
                                    HorizontalLayout {
                                        padding-left: 18px;
                                        padding-right: 18px;
                                        spacing: 14px;
                                        Rectangle {
                                            width: 38px; height: 38px; y: (parent.height - self.height) / 2; border-radius: 19px;
                                            background: root.mic-state == "ok" ? Theme.green : root.mic-state == "quiet" ? Theme.warn : root.mic-state == "none" ? Theme.danger : Theme.muted;
                                            Glyph {
                                                d: root.mic-state == "ok" ? "M5 12l5 5 9-10" : root.mic-state == "waiting" ? "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0" : "M12 7v6 M12 17v.5";
                                                tint: Theme.on-ink; size: 18px; weight: 3px; x: 10px; y: 10px;
                                            }
                                        }
                                        VerticalLayout {
                                            alignment: center;
                                            spacing: 2px;
                                            horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                            Text {
                                                text: root.mic-state == "ok" ? "Loud and clear" : root.mic-state == "quiet" ? "Too quiet" : root.mic-state == "none" ? "No sound yet" : "Listening for you";
                                                font-size: 15px; font-weight: 700;
                                                color: root.mic-state == "ok" ? Theme.green-ink : root.mic-state == "quiet" ? Theme.warn-ink : root.mic-state == "none" ? Theme.danger : Theme.ink;
                                            }
                                            Text {
                                                text: root.mic-state == "ok" ? "Your voice is well above the room noise." : root.mic-state == "quiet" ? "Speak up or move closer, or raise the input volume." : root.mic-state == "none" ? "Check the microphone is plugged in and not muted." : "Say a few words. The bars should move.";
                                                font-size: 14px;
                                                color: root.mic-state == "ok" ? Theme.green-ink : Theme.body;
                                                wrap: word-wrap;
                                            }
                                        }
                                    }
                                }
                                Text { text: "If it says “too quiet” or nothing happens: pick another microphone above, or raise the input volume in your system's sound settings. If you use a headset, check its mute switch."; font-size: 14px; color: Theme.body; wrap: word-wrap; }
                                Rectangle { vertical-stretch: 1; }
                                Footer { go-back => { root.go(0); } go-next => { root.go(2); } }
                            }
                            Panel {
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                from: #F6FDEB; to: #E3F6C6; glow: #D7F5A8; gx: 0.5; gy: 0.45;
                                VerticalLayout {
                                    alignment: center;
                                    spacing: 26px;
                                    HorizontalLayout { alignment: center; Comb { look: 1; size: 230px; level: root.mic-level; } }
                                    HorizontalLayout {
                                        alignment: center;
                                        spacing: 5px;
                                        height: 40px;
                                        for v in root.mic-bars: Rectangle {
                                            width: 6px;
                                            Rectangle {
                                                height: 6px + v * 34px;
                                                y: parent.height - self.height;
                                                border-radius: 3px;
                                                background: v > 0.6 ? Theme.green : Theme.green.with-alpha(0.55);
                                            }
                                        }
                                    }
                                    Text { text: root.mic-state == "ok" ? "Listening…" : root.mic-state == "none" ? "Waiting for sound" : "Listening…"; font-size: 15px; font-weight: 600; color: Theme.green-ink; horizontal-alignment: center; }
                                }
                            }
                        }

                        // ---- 3 Shortcut
                        if root.onb-step == 2: HorizontalLayout {
                            padding: 18px;
                            spacing: 18px;
                            VerticalLayout {
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                padding-top: 38px;
                                padding-left: 30px;
                                padding-right: 30px;
                                padding-bottom: 26px;
                                spacing: 22px;
                                VerticalLayout {
                                    vertical-stretch: 0;
                                    alignment: start;
                                    Eyebrow { text: "STEP 3 · SHORTCUT"; }
                                    Rectangle { height: 10px; }
                                    H1 { text: "Your talk key."; }
                                    Rectangle { height: 12px; }
                                    Text { text: root.key-note != "" ? root.key-note : root.key-label + " is your talk key. Click it on the right and press a different key to change it."; font-size: 16px; color: Theme.body; wrap: word-wrap; }
                                }
                                for m[i] in [
                                    { t: "Tap or hold", x: "Tap to start and stop, or hold while you speak. Recommended." },
                                    { t: "Tap only", x: "Tap once to start, tap again to stop." },
                                    { t: "Hold only", x: "Voicio listens only while the key is down." },
                                ]: Rectangle {
                                    min-height: i == 0 ? 86px : 70px;
                                    border-radius: 18px;
                                    border-width: 2.5px;
                                    border-color: root.key-mode == i ? Theme.ink : Theme.line;
                                    background: root.key-mode == i ? Theme.soft : Theme.card;
                                    HorizontalLayout {
                                        padding-left: 16px;
                                        padding-right: 16px;
                                        padding-top: 12px;
                                        padding-bottom: 12px;
                                        spacing: 14px;
                                        Rectangle {
                                            width: 22px; height: 22px; y: (parent.height - self.height) / 2; border-radius: 11px;
                                            border-width: 2px; border-color: root.key-mode == i ? Theme.ink : Theme.edge;
                                            Rectangle { x: 6px; y: 6px; width: 10px; height: 10px; border-radius: 5px; background: root.key-mode == i ? Theme.accent : transparent; }
                                        }
                                        VerticalLayout {
                                            alignment: center;
                                            spacing: 2px;
                                            Text { text: m.t; font-size: 15px; font-weight: 700; color: Theme.ink; }
                                            Text { text: m.x; font-size: 14px; color: Theme.muted; wrap: word-wrap; }
                                        }
                                    }
                                    TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.key-mode = i; root.apply(); } }
                                }
                                Rectangle { vertical-stretch: 1; }
                                Footer { go-back => { root.go(1); } go-next => { root.go(3); } }
                            }
                            Panel {
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                from: #F2F8FF; to: #DCECFF; glow: #CFE5FF; gx: 0.5; gy: 0.4;
                                VerticalLayout {
                                    alignment: center;
                                    spacing: 22px;
                                    padding: 30px;
                                    HorizontalLayout {
                                        alignment: center;
                                        KeyCap { label: root.key-label; fs: 72px; ring: 3px; drop: 12px; r: 34px; padx: 30px; min-width: 168px; height: 150px; capturing: root.capturing; clicked => { root.capture(); } }
                                    }
                                    Text { text: "Click the key, then press another to change it"; font-size: 14px; font-weight: 600; color: Theme.blue-ink; horizontal-alignment: center; }
                                    HorizontalLayout {
                                        alignment: center;
                                        spacing: 8px;
                                        for a in ["F8", "F10", "Super+Space"]: Rectangle {
                                            height: 40px;
                                            width: at.preferred-width + 28px;
                                            border-radius: 12px;
                                            background: Theme.card;
                                            border-width: 1.5px;
                                            border-color: Theme.blue-ink.with-alpha(0.45);
                                            at := Text { text: a; font-size: 13px; font-weight: 700; color: Theme.ink; horizontal-alignment: center; vertical-alignment: center; width: parent.width; height: parent.height; }
                                            TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.key-set(a); } }
                                        }
                                    }
                                }
                            }
                        }

                        // ---- 4 Pack
                        if root.onb-step == 3: VerticalLayout {
                            padding-top: 36px;
                            padding-left: 40px;
                            padding-right: 40px;
                            padding-bottom: 28px;
                            spacing: 18px;
                            HorizontalLayout {
                                spacing: 16px;
                                VerticalLayout {
                                    horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                    alignment: end;
                                    Eyebrow { text: "STEP 4 · SPEECH MODEL"; }
                                    Rectangle { height: 10px; }
                                    H1 { text: "Pick your model."; }
                                }
                                VerticalLayout {
                                    alignment: end;
                                    Text { text: root.mem-note; width: 360px; font-size: 15px; color: Theme.body; wrap: word-wrap; }
                                }
                            }
                            VerticalLayout {
                                spacing: 10px;
                                for p[i] in root.packs: ModelRow {
                                    mark: p.mark; tint: p.tint; name: p.name; sub: p.sub;
                                    chip: i == root.recommended-pack ? "Recommended" : "";
                                    state: i == root.onb-pack ? 0 : 1;
                                    in-use-text: "Selected"; use-text: "Select";
                                    act => { root.onb-pack = i; root.onb-enter(3); }
                                }
                            }
                            VerticalLayout {
                                spacing: 10px;
                                HorizontalLayout {
                                    spacing: 16px;
                                    VerticalLayout {
                                        spacing: 2px;
                                        horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                        Text { text: "Need another language?"; font-size: 15px; font-weight: 700; color: Theme.ink; }
                                        Text { text: "Hindi, German and more are one click away in Models, any time."; font-size: 14px; color: Theme.muted; wrap: word-wrap; }
                                    }
                                    VerticalLayout { alignment: end; Link { text: "Or use a cloud provider"; clicked => { root.onb-finish(); root.page = 3; } } }
                                }
                            }
                            Rectangle { vertical-stretch: 1; }
                            Footer { next: root.onb-total == "" ? "Continue" : "Download " + root.onb-total; go-back => { root.go(2); } go-next => { root.go(4); } }
                        }

                        // ---- 5 Download
                        if root.onb-step == 4: HorizontalLayout {
                            padding: 18px;
                            spacing: 18px;
                            VerticalLayout {
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                padding-top: 30px;
                                padding-left: 30px;
                                padding-right: 30px;
                                padding-bottom: 26px;
                                spacing: 16px;
                                VerticalLayout {
                                    vertical-stretch: 0;
                                    alignment: start;
                                    Eyebrow { text: "STEP 5 · DOWNLOAD"; }
                                    Rectangle { height: 10px; }
                                    H1 { font-size: 40px; letter-spacing: -1.2px; text: root.dl-done ? "Your model is ready." : "Getting your model."; }
                                    Rectangle { height: 12px; }
                                    Text { text: "This happens once. After that, Voicio works with Wi-Fi off. Each file is checked before it's used."; font-size: 16px; color: Theme.body; wrap: word-wrap; }
                                }
                                VerticalLayout {
                                spacing: 8px;
                                for f in root.dl-rows: Rectangle {
                                    height: 64px;
                                    border-radius: 16px;
                                    background: Theme.soft;
                                    VerticalLayout {
                                        padding-top: 9px;
                                        padding-bottom: 10px;
                                        padding-left: 16px;
                                        padding-right: 16px;
                                        spacing: 6px;
                                        HorizontalLayout {
                                            spacing: 12px;
                                            Rectangle {
                                                width: 32px; height: 32px; border-radius: 11px; background: f.tint; y: (parent.height - self.height) / 2;
                                                Text { text: f.progress >= 1 ? "✓" : f.glyph; font-size: 14px; font-weight: 800; color: Theme.on-pastel; horizontal-alignment: center; vertical-alignment: center; width: parent.width; height: parent.height; }
                                            }
                                            VerticalLayout {
                                                alignment: center;
                                                spacing: 1px;
                                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                                Text { text: f.name; font-size: 14px; font-weight: 700; color: Theme.ink; }
                                                Text { text: f.detail; font-size: 13px; color: Theme.muted; }
                                            }
                                            Text { text: f.state; font-size: 13px; font-weight: 700; color: Theme.ink; vertical-alignment: center; }
                                        }
                                        Bar { value: f.progress; fill: f.progress >= 1 ? Theme.green : Theme.accent; }
                                    }
                                }
                                }
                                if root.dl-error != "": Text { text: root.dl-error; font-size: 14px; color: Theme.danger; wrap: word-wrap; }
                                Rectangle { vertical-stretch: 1; }
                                HorizontalLayout {
                                    spacing: 12px;
                                    if root.dl-done: Btn { text: "Back"; clicked => { root.go(3); } }
                                    if !root.dl-done: Btn { text: root.dl-paused || root.dl-error != "" ? "Resume" : "Pause"; clicked => { if root.dl-paused || root.dl-error != "" { root.go(4); } else { root.dl-pause(); } } }
                                    Rectangle { horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                                    Btn { text: root.dl-done ? "Continue" : "Continue meanwhile"; primary: true; h: 52px; r: 18px; pad: 26px; fs: 16px; clicked => { root.go(5); } }
                                }
                            }
                            Panel {
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                from: Theme.peach-wash; to: Theme.peach-edge2; glow: #FFC6A2; gx: 0.5; gy: 0.4;
                                VerticalLayout {
                                    alignment: center;
                                    spacing: 22px;
                                    HorizontalLayout { alignment: center; Comb { look: 3; size: 230px; fill: root.dl-done ? 1 : root.dl-fraction; } }
                                    Text { text: Math.round((root.dl-done ? 1 : root.dl-fraction) * 100) + "%"; font-family: Theme.head; font-size: 64px; font-weight: 800; letter-spacing: -2px; color: Theme.ink; horizontal-alignment: center; }
                                    Text { text: root.dl-done ? "All files checked" : root.dl-paused ? "Paused" : root.dl-left; font-size: 15px; font-weight: 600; color: Theme.link-deep; horizontal-alignment: center; }
                                }
                            }
                        }

                        // ---- 6 Ready
                        if root.onb-step == 5: HorizontalLayout {
                            padding: 18px;
                            spacing: 18px;
                            VerticalLayout {
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                padding-top: 38px;
                                padding-left: 30px;
                                padding-right: 30px;
                                padding-bottom: 26px;
                                spacing: 20px;
                                VerticalLayout {
                                    vertical-stretch: 0;
                                    alignment: start;
                                    Eyebrow { text: "ALL SET"; color: rgb(78, 122, 18); }
                                    Rectangle { height: 10px; }
                                    H1 { text: "Now say something."; font-size: 48px; letter-spacing: -1.6px; }
                                    Rectangle { height: 12px; }
                                    HorizontalLayout {
                                        spacing: 6px;
                                        alignment: start;
                                        Text { text: "Click the box, press"; font-size: 16px; color: Theme.body; vertical-alignment: center; }
                                        KeyCap { label: root.key-label; fs: 14px; ring: 1.5px; drop: 2px; r: 7px; padx: 8px; height: 24px; }
                                        Text { text: root.key-mode == 2 ? "and talk while you hold it." : "and talk. Press it again when you're done."; font-size: 16px; color: Theme.body; vertical-alignment: center; }
                                    }
                                }
                                Field { multiline: true; height: 120px; border-radius: 18px; border-width: 2.5px; border-color: Theme.ink; placeholder: "Try: “Note to self, as a list: book flights, renew passport, call mum.”"; }
                                HorizontalLayout {
                                    spacing: 8px;
                                    for s[i] in [
                                        { k: "MIC", v: root.summary-mic, c: Theme.t-lime, w: 1.1 },
                                        { k: "KEY", v: root.key-label + " · " + root.mode-text, c: Theme.t-blue, w: 0.9 },
                                        { k: "MODEL", v: root.summary-pack, c: Theme.t-peach, w: 1.6 },
                                    ]: Rectangle {
                                        horizontal-stretch: s.w; preferred-width: 100px; min-width: 0px;
                                        height: 92px;
                                        border-radius: 16px;
                                        background: s.c;
                                        VerticalLayout {
                                            padding-left: 14px;
                                            padding-right: 14px;
                                            alignment: center;
                                            spacing: 3px;
                                            Text { text: s.k; font-size: 13px; font-weight: 700; letter-spacing: 0.8px; color: Theme.body; }
                                            Text { text: s.v; font-size: 14px; font-weight: 700; color: Theme.ink; wrap: word-wrap; }
                                        }
                                    }
                                }
                                if !root.dl-done: Text { text: "Still downloading (" + Math.round(root.dl-fraction * 100) + "%). It keeps going in the background."; font-size: 13px; color: Theme.link-deep; }
                                Rectangle { vertical-stretch: 1; }
                                HorizontalLayout {
                                    spacing: 12px;
                                    HorizontalLayout {
                                        spacing: 10px;
                                        Rectangle {
                                            width: 20px; height: 20px; y: (parent.height - self.height) / 2; border-radius: 5px;
                                            background: root.onb-login ? Theme.ink : Theme.card;
                                            border-width: 2px; border-color: Theme.ink;
                                            if root.onb-login: Glyph { d: "M5 12l5 5 9-10"; tint: Theme.on-ink; size: 14px; weight: 3px; x: 1px; y: 1px; }
                                        }
                                        Text { text: "Start Voicio when I log in"; font-size: 14px; font-weight: 600; color: Theme.ink; vertical-alignment: center; }
                                        TouchArea { mouse-cursor: MouseCursor.pointer; clicked => { root.onb-login = !root.onb-login; } }
                                    }
                                    Rectangle { horizontal-stretch: 1; preferred-width: 100px; min-width: 0px; }
                                    Btn { text: "Open Voicio"; primary: true; h: 52px; r: 18px; pad: 26px; fs: 16px; clicked => { root.onb-finish(); } }
                                }
                            }
                            Panel {
                                horizontal-stretch: 1; preferred-width: 100px; min-width: 0px;
                                from: #F6FDEB; to: #E3F6C6; glow: #D7F5A8; gx: 0.5; gy: 0.42;
                                for c in [
                                    { x: 0.12, y: 0.14, c: #FF8A5B, s: 14px }, { x: 0.80, y: 0.10, c: rgb(142, 197, 255), s: 10px }, { x: 0.70, y: 0.78, c: #FFD35B, s: 16px },
                                    { x: 0.18, y: 0.72, c: Theme.ink, s: 8px }, { x: 0.88, y: 0.46, c: #FF8A5B, s: 9px }, { x: 0.08, y: 0.42, c: rgb(142, 197, 255), s: 12px },
                                    { x: 0.42, y: 0.08, c: #B8E986, s: 12px }, { x: 0.56, y: 0.88, c: Theme.ink, s: 7px }, { x: 0.30, y: 0.86, c: #FFD35B, s: 10px },
                                    { x: 0.90, y: 0.86, c: #B8E986, s: 12px }, { x: 0.62, y: 0.18, c: Theme.ink, s: 6px }, { x: 0.24, y: 0.30, c: #FFD35B, s: 7px },
                                    { x: 0.76, y: 0.62, c: #B8E986, s: 8px }, { x: 0.36, y: 0.60, c: rgb(142, 197, 255), s: 7px },
                                ]: Rectangle { x: parent.width * c.x; y: parent.height * c.y; width: c.s; height: c.s; border-radius: c.s / 2; background: c.c; }
                                Rectangle {
                                    x: (parent.width - self.width) / 2;
                                    y: (parent.height - self.height) / 2 - 3px + 3px * Math.sin(animation-tick() / 3.2s * 360deg);
                                    width: rd.preferred-width;
                                    height: 56px;
                                    border-radius: 28px;
                                    background: Theme.capsule;
                                    drop-shadow-blur: 40px;
                                    drop-shadow-offset-y: 20px;
                                    drop-shadow-color: rgba(40, 60, 0, 0.25);
                                    rd := HorizontalLayout {
                                        padding-left: 16px;
                                        padding-right: 22px;
                                        spacing: 12px;
                                        Comb { look: 4; size: 40px; y: (parent.height - self.height) / 2; }
                                        Text { text: "You're ready"; font-size: 16px; font-weight: 600; color: Theme.capsule-text; vertical-alignment: center; }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if root.chip-open: PackMenu {
                x: parent.width - 28px - self.width;
                y: 72px;
                packs: root.packs;
                pack: root.onb-pack;
                recommended: root.recommended-pack;
                picked(i) => {
                    root.chip-open = false;
                    root.onb-pack = i;
                    if root.onb-step >= 4 { root.go(4); } else { root.onb-enter(root.onb-step); }
                }
            }
        }
        if root.cloud-dialog: CloudDialog {
            x: 0px; y: 0px; width: root.width; height: root.height;
            rows: root.cloud-rows;
            index: root.cloud-index;
            consent <=> root.cloud-consent;
            region <=> root.cloud-region;
            custom-url <=> root.cloud-custom-url;
            custom-model <=> root.cloud-custom-model;
            status: root.cloud-status;
            status-kind: root.cloud-status-kind;
            submit(k) => { root.cloud-add-key(root.cloud-index, k, root.cloud-region); }
            cancel => { root.cloud-dialog = false; }
            model(i, mi) => { root.cloud-model(i, mi); }
            live(i, on) => { root.cloud-live(i, on); }
        }
        }
    }
}
