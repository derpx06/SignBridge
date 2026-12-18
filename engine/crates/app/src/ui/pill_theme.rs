//! Settings > Pill: the theme tiles (mini pills painted with each real palette), the accent hue bar and
//! the Preview button. The theme itself is `pill::theme`; saving goes through `save_and_reload`, so the
//! running pill and the GNOME extension follow at once.
use super::*;
use crate::pill::model::Frame;
use crate::pill::theme::{self, Palette};

const TILE_W: f32 = 124.0;
const TILE_H: f32 = 64.0;
const TILE_SCALE: f32 = 2.0;
/// The sample word's width in points ("Hello" at 14 pt).
const WORD_W: f32 = 36.0;

thread_local! {
    static TILES: Rc<VecModel<ThemeTile>> = Rc::new(VecModel::default());
    static HUE_SAVE: slint::Timer = slint::Timer::default();
    static PREVIEW: RefCell<Vec<slint::Timer>> = const { RefCell::new(Vec::new()) };
}

/// A listening capsule a moment after it appeared, with a little voice in it.
fn sample_frame() -> Frame {
    let mut now = Instant::now();
    let mut model = PillModel::new(now);
    model.set_text_width(Some(WORD_W));
    model.handle(PillEvent::Started, now);
    let mut frame = model.step(now, 1.0 / 60.0);
    for i in 0..90 {
        now += Duration::from_micros(16_667);
        let level = 0.03 + 0.07 * ((i as f32 * 0.37).sin() * (i as f32 * 0.11).cos()).abs();
        model.handle(PillEvent::Meter(Bands { level, low: level * 1.1, mid: level * 0.9, high: level * 0.5 }), now);
        frame = model.step(now, 1.0 / 60.0);
    }
    frame.width = crate::pill::model::TEXT_LEFT + WORD_W + 16.0; // room for the sample word, whatever the model measured
    frame
}

fn paint_tile(frame: &Frame, pal: &Palette, dark: bool) -> Vec<u8> {
    let mut buffer = Vec::new();
    paint::paint_with(frame, &Target { width: TILE_W, height: TILE_H, scale: TILE_SCALE, top: paint::TOP, dark }, pal, &mut buffer);
    buffer
}

/// One tile; "auto" shows the dark and the light look split along a diagonal.
fn tile(id: &str, name: &str, blurb: &str, accent: theme::Rgb, frame: &Frame) -> ThemeTile {
    let (w, h) = ((TILE_W * TILE_SCALE) as usize, (TILE_H * TILE_SCALE) as usize);
    let pal = theme::resolve(id, accent, true);
    let mut buffer = paint_tile(frame, &pal, true);
    if id == "auto" {
        let light = paint_tile(frame, &theme::paper(), false);
        let (x0, x1) = ((TILE_W - frame.width) / 2.0 * TILE_SCALE, (TILE_W + frame.width) / 2.0 * TILE_SCALE);
        let (y0, y1) = (paint::TOP * TILE_SCALE, (paint::TOP + paint::CAPSULE_H) * TILE_SCALE);
        for y in 0..h {
            for x in 0..w {
                let (u, v) = ((x as f32 - x0) / (x1 - x0), (y as f32 - y0) / (y1 - y0));
                if u + v >= 1.0 {
                    buffer[(y * w + x) * 4..][..4].copy_from_slice(&light[(y * w + x) * 4..][..4]);
                }
            }
        }
    }
    let (r, g, b) = theme::rgb8(pal.text);
    ThemeTile {
        id: id.into(),
        name: name.into(),
        blurb: blurb.into(),
        img: slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::clone_from_slice(&buffer, w as u32, h as u32)),
        text: slint::Color::from_rgb_u8(r, g, b),
        cap_w: frame.width,
        show_text: id != "auto",
    }
}

fn accent_of(hue: f32) -> theme::Rgb {
    theme::hsl(hue, 0.85, 0.58)
}

/// The rainbow under the accent slider, with round ends.
fn hue_bar() -> slint::Image {
    let (w, h) = (360usize, 14usize);
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let r = h as f32 / 2.0;
            let cx = (x as f32 + 0.5).clamp(r, w as f32 - r);
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt();
            let cover = (r - d + 0.5).clamp(0.0, 1.0);
            let c = accent_of(x as f32 / w as f32 * 360.0);
            for k in 0..3 {
                px[(y * w + x) * 4 + k] = (c[k] * cover * 255.0) as u8;
            }
            px[(y * w + x) * 4 + 3] = (cover * 255.0) as u8;
        }
    }
    slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::clone_from_slice(&px, w as u32, h as u32))
}

/// The saved pill settings into the window.
pub(super) fn load_pill(window: &SettingsWindow, config: &Config) {
    let accent = theme::accent_or_default(&config.pill_accent);
    let frame = sample_frame();
    TILES.with(|tiles| {
        tiles.set_vec(theme::THEMES.iter().map(|t| tile(t.0, t.1, t.2, accent, &frame)).collect::<Vec<_>>());
        window.set_pill_tiles(ModelRc::from(tiles.clone()));
    });
    window.set_pill_theme(config.pill_theme_id().into());
    window.set_pill_hue(theme::to_hsl(accent).0);
    window.set_hue_bar(hue_bar());
    let (r, g, b) = theme::rgb8(accent);
    window.set_accent_now(slint::Color::from_rgb_u8(r, g, b));
}

fn save_theme(id: &str, accent: Option<&str>) {
    let mut config = Config::load();
    config.pill_theme = id.into();
    if let Some(a) = accent {
        config.pill_accent = a.into();
    }
    theme::select(&config.pill_theme, &config.pill_accent); // this process's pill follows at once
    save_and_reload(config, "the pill theme");
}

pub(super) fn setup_pill(window: &SettingsWindow) {
    let weak = window.as_weak();
    window.on_pill_picked(move |id| {
        let Some(w) = weak.upgrade() else { return };
        w.set_pill_theme(id.clone());
        save_theme(&id, None);
    });
    let weak = window.as_weak();
    window.on_pill_hue_set(move |hue| {
        let Some(w) = weak.upgrade() else { return };
        let accent = accent_of(hue);
        let hex = theme::to_hex(accent);
        let (r, g, b) = theme::rgb8(accent);
        w.set_accent_now(slint::Color::from_rgb_u8(r, g, b));
        w.set_pill_theme("custom".into());
        // the Custom tile follows the slider; the file is written a moment after the last move
        let frame = sample_frame();
        TILES.with(|tiles| {
            if let Some(i) = theme::THEMES.iter().position(|t| t.0 == "custom") {
                let t = theme::THEMES[i];
                tiles.set_row_data(i, tile(t.0, t.1, t.2, accent, &frame));
            }
        });
        theme::select("custom", &hex);
        HUE_SAVE.with(|timer| timer.start(slint::TimerMode::SingleShot, Duration::from_millis(250), move || save_theme("custom", Some(&hex))));
    });
    window.on_pill_preview(|| command(Cmd::PreviewPill));
}

/// Plays listening (live words), tidying and typed on the app's own pill, so the theme can be judged.
pub fn preview_pill() {
    let _ = slint::invoke_from_event_loop(|| {
        if matches!(with_pill(|p| p.state), "listening" | "finishing") {
            return; // a real dictation is on
        }
        if let Err(e) = ensure_overlay() {
            eprintln!("voicio: overlay: {e}");
            return;
        }
        let _ = update_overlay("listening", None);
        set_words("Here is how your pill will look".into());
        let feed = slint::Timer::default();
        let mut tick = 0u32;
        feed.start(slint::TimerMode::Repeated, Duration::from_millis(25), move || {
            tick += 1;
            let level = 0.015 + 0.09 * ((tick as f32 * 0.37).sin() * (tick as f32 * 0.11).cos()).abs();
            pill_handle(PillEvent::Meter(Bands { level, low: level * 1.1, mid: level * 0.9, high: level * 0.5 }));
        });
        let tidy = slint::Timer::default();
        tidy.start(slint::TimerMode::SingleShot, Duration::from_millis(1900), || {
            let _ = update_overlay("finishing", None);
        });
        let typed = slint::Timer::default();
        typed.start(slint::TimerMode::SingleShot, Duration::from_millis(3000), || {
            with_pill(|p| p.typed = Some(7));
            pill_set_state("");
            pill_handle(PillEvent::Completed);
        });
        PREVIEW.with(|t| *t.borrow_mut() = vec![feed, tidy, typed]);
        slint::Timer::single_shot(Duration::from_millis(1900), || PREVIEW.with(|t| t.borrow_mut().remove(0).stop()));
    });
}
