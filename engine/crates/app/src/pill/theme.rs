//! The pill's colours: seven curated themes plus one derived from an accent colour. One `Palette`
//! drives every pill (the Slint overlay's painter, the settings previews and, as JSON over D-Bus, the
//! GNOME extension), so a theme looks the same everywhere. Pure data and maths, unit-tested: every
//! theme must keep its words readable (WCAG >= 4.5 on the capsule) and its cells clearly visible.

use std::sync::RwLock;

pub type Rgb = [f32; 3];

pub const fn hex(v: u32) -> Rgb {
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Everything the pill is coloured with. Cells keep their bevel (light top-left to shade bottom-right).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// A light capsule (dark words and cells) for light desktops.
    pub light: bool,
    /// The capsule.
    pub ink: Rgb,
    /// The hairline just inside its edge, and how strong it is.
    pub rim: Rgb,
    pub rim_alpha: f32,
    /// The three bevel stops of an ordinary cell and of the core.
    pub cream: [Rgb; 3],
    pub core: [Rgb; 3],
    /// The halo behind the core and around the capsule while you speak: the theme's accent.
    pub glow: Rgb,
    /// Room noise.
    pub hush: Rgb,
    /// Working / low memory, typed, problem: the meaning stays the same in every theme.
    pub amber: Rgb,
    pub lime: Rgb,
    pub coral: Rgb,
    /// Words (settled), the caret, and a quiet hint; the state captions in text-safe shades.
    pub text: Rgb,
    pub hint: Rgb,
    pub amber_text: Rgb,
    pub lime_text: Rgb,
    pub coral_text: Rgb,
}

impl Palette {
    /// Words that are still arriving, a step quieter than settled ones.
    pub fn text_dim(&self) -> Rgb {
        mix(self.text, self.ink, 0.3)
    }
}

/// (id, name, one line) of the themes shown in Settings, in order.
pub const THEMES: [(&str, &str, &str); 8] = [
    ("ember", "Ember", "Warm ink, orange core"),
    ("midnight", "Midnight", "Deep navy, blue core"),
    ("aurora", "Aurora", "Green-black, teal core"),
    ("sakura", "Sakura", "Plum ink, pink core"),
    ("mono", "Mono", "Greyscale"),
    ("paper", "Paper", "Light, with dark words"),
    ("auto", "Auto", "Ember dark, Paper light"),
    ("custom", "Custom", "Your own accent colour"),
];

pub const DEFAULT_ACCENT: &str = "#FF7A45";

/// A theme id from the config; anything unknown is Ember.
pub fn normalize(id: &str) -> &'static str {
    THEMES.iter().find(|t| t.0 == id.trim().to_ascii_lowercase()).map_or("ember", |t| t.0)
}

/// "#RRGGBB" or "RRGGBB".
pub fn parse_hex(text: &str) -> Option<Rgb> {
    let t = text.trim().trim_start_matches('#');
    (t.len() == 6 && t.is_ascii()).then(|| u32::from_str_radix(t, 16).ok()).flatten().map(hex)
}

/// A colour as "#rrggbb".
pub fn to_hex(c: Rgb) -> String {
    let b = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{:02x}{:02x}{:02x}", b[0], b[1], b[2])
}

/// A valid accent from the config, or the default.
pub fn accent_or_default(text: &str) -> Rgb {
    parse_hex(text).unwrap_or_else(|| parse_hex(DEFAULT_ACCENT).unwrap())
}

pub fn rgb8(c: Rgb) -> (u8, u8, u8) {
    let b = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    (b[0], b[1], b[2])
}

// ---- WCAG ------------------------------------------------------------------------------------------

pub fn luminance(c: Rgb) -> f32 {
    let lin = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// WCAG contrast ratio, 1 (identical) to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

// ---- HSL -------------------------------------------------------------------------------------------

/// Hue in degrees, saturation and lightness 0..1.
pub fn hsl(h: f32, s: f32, l: f32) -> Rgb {
    let (h, c) = (h.rem_euclid(360.0) / 60.0, (1.0 - (2.0 * l - 1.0).abs()) * s);
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [r + m, g + m, b + m]
}

pub fn to_hsl(c: Rgb) -> (f32, f32, f32) {
    let (mx, mn) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let (l, d) = ((mx + mn) / 2.0, mx - mn);
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if mx == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.0) } else if mx == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 };
    (h * 60.0, s, l)
}

// ---- Presets ---------------------------------------------------------------------------------------

/// A dark preset: the parts every dark theme shares are filled in.
#[allow(clippy::too_many_arguments)]
fn dark(ink: u32, cream: [u32; 3], core: [u32; 3], glow: u32, hush: u32, text: u32, coral: u32, coral_text: u32) -> Palette {
    let (ink, text) = (hex(ink), hex(text));
    Palette {
        light: false,
        ink,
        rim: hex(0xF0E8D6),
        rim_alpha: 0.16,
        cream: cream.map(hex),
        core: core.map(hex),
        glow: hex(glow),
        hush: hex(hush),
        amber: hex(0xFFC24B),
        lime: hex(0xB8F06A),
        coral: hex(coral),
        text,
        hint: mix(ink, hex(0xF7F3EA), 0.7),
        amber_text: hex(0xFFC24B),
        lime_text: hex(0xB8F06A),
        coral_text: hex(coral_text),
    }
}

pub fn ember() -> Palette {
    dark(0x16130F, [0xFFFFFF, 0xF1EADB, 0xCDBFA7], [0xFFC9AA, 0xFF7A45, 0xB8380B], 0xF2541B, 0x9FB0C2, 0xEFE7D7, 0xFF6B5B, 0xFFB3A8)
}

pub fn midnight() -> Palette {
    dark(0x0D1220, [0xF4F8FF, 0xDCE6F7, 0xA9B9D6], [0xC4E0FF, 0x4C9AFF, 0x1B4DB8], 0x2F7BFF, 0x8A9BB5, 0xE6EEFB, 0xFF7B6E, 0xFFBAB2)
}

pub fn aurora() -> Palette {
    dark(0x0B1714, [0xF2FFFA, 0xD6F1E6, 0x9CC6B5], [0xB8FFE0, 0x2DD4A7, 0x0B7A5E], 0x14B88A, 0x8FB0A8, 0xE3F6EE, 0xFF7A6B, 0xFFB8AE)
}

pub fn sakura() -> Palette {
    dark(0x1C1014, [0xFFF6F8, 0xF6DDE4, 0xD2AEB9], [0xFFC2D6, 0xFF6FA1, 0xB8285E], 0xF2457F, 0xB7A3AD, 0xF7E6EB, 0xFF6A45, 0xFFBFA6)
}

pub fn mono() -> Palette {
    dark(0x121212, [0xE6E6E6, 0xCFCFCF, 0x9A9A9A], [0xFFFFFF, 0xF4F4F4, 0xBBBBBB], 0xD8D8D8, 0x8C8C8C, 0xEDEDED, 0xFF6B5B, 0xFFB3A8)
}

pub fn paper() -> Palette {
    let (ink, text) = (hex(0xF6F1E7), hex(0x1F1A14));
    Palette {
        light: true,
        ink,
        rim: hex(0x2B241B),
        rim_alpha: 0.24,
        cream: [hex(0x5A5244), hex(0x3F382E), hex(0x26211A)],
        core: [hex(0xFF9A6B), hex(0xE8501C), hex(0xA8300A)],
        glow: hex(0xD9470F),
        hush: hex(0x6E7B89),
        amber: hex(0xA86400),
        lime: hex(0x4F8A14),
        coral: hex(0xD9453A),
        text,
        hint: mix(ink, text, 0.72),
        amber_text: hex(0x7A5200),
        lime_text: hex(0x2F6B0B),
        coral_text: hex(0xA8281C),
    }
}

/// A dark capsule whose core follows `accent`: lightness and saturation are kept in a range where the
/// core and the words are clear whatever colour was chosen.
pub fn custom(accent: Rgb) -> Palette {
    let (h, s, l) = to_hsl(accent);
    let (s, l) = (s.max(0.5), l.clamp(0.52, 0.68));
    let mut p = ember();
    let ink = hsl(h, 0.30, 0.075);
    // dark hues (blue, violet) are lifted until the core stands clear of the capsule
    let mut l = l;
    while contrast(hsl(h, s, l), ink) < 4.5 && l < 0.9 {
        l += 0.02;
    }
    let base = hsl(h, s, l);
    p.ink = ink;
    p.rim = hsl(h, 0.35, 0.88);
    p.core = [hsl(h, s * 0.9, l.max(0.7) + 0.12), base, hsl(h, s, (l - 0.2).max(0.3))];
    p.glow = hsl(h, s, (l - 0.08).max(0.5));
    p.cream = [hsl(h, 0.2, 0.98), hsl(h, 0.28, 0.89), hsl(h, 0.22, 0.70)];
    p.hush = hsl(h, 0.15, 0.65);
    p.text = hsl(h, 0.25, 0.90);
    p.hint = mix(ink, hex(0xF7F3EA), 0.7);
    // keep the semantic states apart from the accent: a coral accent would make "problem" look normal
    let near = |c: Rgb| {
        let (ch, _, _) = to_hsl(c);
        let d = (ch - h).abs().min(360.0 - (ch - h).abs());
        d < 25.0
    };
    if near(p.coral) {
        p.coral = hex(0xFF8F7A);
    }
    p
}

/// The palette for a config choice. `dark` is the desktop's scheme (only "auto" looks at it).
pub fn resolve(id: &str, accent: Rgb, dark: bool) -> Palette {
    match normalize(id) {
        "midnight" => midnight(),
        "aurora" => aurora(),
        "sakura" => sakura(),
        "mono" => mono(),
        "paper" => paper(),
        "auto" if !dark => paper(),
        "custom" => custom(accent),
        _ => ember(),
    }
}

// ---- The theme in use ------------------------------------------------------------------------------

struct Selected {
    id: &'static str,
    accent: Rgb,
}

static SELECTED: RwLock<Option<Selected>> = RwLock::new(None);

/// Switches every pill to this theme from the next frame on (a config reload).
pub fn select(id: &str, accent: &str) {
    *SELECTED.write().unwrap_or_else(|e| e.into_inner()) = Some(Selected { id: normalize(id), accent: accent_or_default(accent) });
}

/// Developer tools (`overlay-snapshot`, `pill-snapshot`): `VOICIO_PILL_THEME` / `VOICIO_PILL_ACCENT`.
pub fn select_from_env() {
    if let Ok(id) = std::env::var("VOICIO_PILL_THEME") {
        select(&id, &std::env::var("VOICIO_PILL_ACCENT").unwrap_or_default());
    }
}

/// The palette now in use; `dark` is the desktop's colour scheme.
pub fn active(dark: bool) -> Palette {
    match &*SELECTED.read().unwrap_or_else(|e| e.into_inner()) {
        Some(s) => resolve(s.id, s.accent, dark),
        None => ember(),
    }
}

/// The palette as JSON for the GNOME extension (it draws with Cairo and St, so it gets plain colours).
/// "auto" adds `alt`, the light variant: the extension knows the shell's colour scheme, this process may not.
pub fn json(id: &str, accent: &str) -> String {
    let (id, accent) = (normalize(id), accent_or_default(accent));
    let one = |p: Palette| {
        let list = |v: [Rgb; 3]| format!("[\"{}\",\"{}\",\"{}\"]", to_hex(v[0]), to_hex(v[1]), to_hex(v[2]));
        format!(
            "{{\"light\":{},\"ink\":\"{}\",\"rim\":\"{}\",\"rimAlpha\":{:.2},\"cream\":{},\"core\":{},\"glow\":\"{}\",\"hush\":\"{}\",\"amber\":\"{}\",\"lime\":\"{}\",\"coral\":\"{}\",\"text\":\"{}\",\"hint\":\"{}\",\"amberText\":\"{}\",\"limeText\":\"{}\",\"coralText\":\"{}\"}}",
            p.light, to_hex(p.ink), to_hex(p.rim), p.rim_alpha, list(p.cream), list(p.core), to_hex(p.glow), to_hex(p.hush), to_hex(p.amber), to_hex(p.lime), to_hex(p.coral), to_hex(p.text), to_hex(p.hint), to_hex(p.amber_text), to_hex(p.lime_text), to_hex(p.coral_text)
        )
    };
    let alt = if id == "auto" { format!(",\"alt\":{}", one(paper())) } else { String::new() };
    format!("{{\"id\":\"{id}\",\"pal\":{}{alt}}}", one(resolve(id, accent, true)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<(String, Palette)> {
        let mut v: Vec<(String, Palette)> = THEMES.iter().map(|t| (t.0.to_string(), resolve(t.0, hex(0xFF7A45), true))).collect();
        v.push(("auto-light".into(), resolve("auto", hex(0xFF7A45), false)));
        for hue in (0..360).step_by(10) {
            for (s, l) in [(1.0, 0.5), (0.2, 0.9), (0.9, 0.2), (0.0, 0.5)] {
                v.push((format!("custom h{hue} s{s} l{l}"), custom(hsl(hue as f32, s, l))));
            }
        }
        v
    }

    /// What a cell, a core or a state looks like at its dimmest on the capsule.
    fn seen(p: &Palette, c: Rgb, alpha: f32) -> Rgb {
        mix(p.ink, c, alpha)
    }

    #[test]
    fn words_are_readable_on_every_capsule() {
        for (name, p) in all() {
            for (what, c) in [("text", p.text), ("hint", p.hint), ("fresh words", p.text_dim()), ("working", p.amber_text), ("typed", p.lime_text), ("problem", p.coral_text)] {
                let r = contrast(c, p.ink);
                assert!(r >= 4.5, "{name}: {what} is {r:.2}:1 on the capsule");
            }
        }
    }

    #[test]
    fn cells_stand_out_from_the_capsule() {
        for (name, p) in all() {
            // an outer-ring cell at rest (opacity 0.5), the middle bevel stop
            let rest = contrast(seen(&p, p.cream[1], 0.5), p.ink);
            assert!(rest >= 1.9, "{name}: a resting cell is {rest:.2}:1");
            let core = contrast(p.core[1], p.ink);
            assert!(core >= if name.starts_with("custom") { 4.5 } else { 3.0 }, "{name}: the core is {core:.2}:1");
            // states: the dimmest look of each (a problem's outer cells are 0.6)
            for (what, c) in [("working", p.amber), ("typed", p.lime), ("problem", p.coral)] {
                let r = contrast(seen(&p, c, 0.6), p.ink);
                assert!(r >= 2.0, "{name}: {what} cells are {r:.2}:1");
            }
            let hush = contrast(seen(&p, p.hush, 0.8), p.ink);
            assert!(hush >= 2.0, "{name}: the hush rim is {hush:.2}:1");
        }
    }

    #[test]
    fn the_states_stay_apart_in_every_theme() {
        for (name, p) in all() {
            for (a, b, what) in [(p.amber, p.lime, "working/typed"), (p.amber, p.coral, "working/problem"), (p.lime, p.coral, "typed/problem")] {
                let d: f32 = (0..3).map(|i| (a[i] - b[i]).abs()).sum();
                assert!(d > 0.35, "{name}: {what} look alike ({d:.2})");
            }
        }
    }

    #[test]
    fn light_themes_have_a_light_capsule_and_dark_ones_do_not() {
        for (name, p) in all() {
            assert_eq!(p.light, luminance(p.ink) > 0.5, "{name}");
        }
    }

    #[test]
    fn unknown_values_fall_back_and_auto_follows_the_desktop() {
        assert_eq!(normalize("nonsense"), "ember");
        assert_eq!(normalize(" Midnight "), "midnight");
        assert_eq!(resolve("auto", hex(0), true), ember());
        assert_eq!(resolve("auto", hex(0), false), paper());
        assert_eq!(accent_or_default("zzz"), parse_hex(DEFAULT_ACCENT).unwrap());
        assert_eq!(to_hex(accent_or_default("#12ab34")), "#12ab34");
        assert!(parse_hex("#12345").is_none() && parse_hex("ééééé").is_none());
    }

    #[test]
    fn hsl_round_trips() {
        for c in [hex(0xFF7A45), hex(0x2DD4A7), hex(0x4C9AFF), hex(0x808080)] {
            let (h, s, l) = to_hsl(c);
            let back = hsl(h, s, l);
            assert!((0..3).all(|i| (back[i] - c[i]).abs() < 0.01), "{c:?} -> {back:?}");
        }
    }

    #[test]
    fn json_is_valid_and_auto_carries_a_light_variant() {
        let v: serde_json::Value = serde_json::from_str(&json("ember", "")).unwrap();
        assert_eq!(v["pal"]["ink"], "#16130f");
        assert!(v.get("alt").is_none());
        let v: serde_json::Value = serde_json::from_str(&json("auto", "")).unwrap();
        assert_eq!(v["alt"]["light"], true);
        assert_eq!(v["pal"]["light"], false);
        let v: serde_json::Value = serde_json::from_str(&json("bogus", "nope")).unwrap();
        assert_eq!(v["id"], "ember");
    }
}
