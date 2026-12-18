use super::*;

/// Developer tool (`voicio ui-snapshot PAGE out.ppm`): draws the app window on the chosen page and
/// saves a picture, so the design can be checked without a human screenshot. Pages: 0 Home,
/// 1 History, 2 Models, 3 Settings, 4 About, 5 Dictionary, 10..15 the six setup steps.
/// Fixtures stand in for history and the dictionary; packs, models and cloud providers are the real
/// catalogue. Env: VOICIO_SNAP_SIZE=WxH, VOICIO_SNAP_MENU=sidebar|chip, VOICIO_SNAP_MIC=ok|quiet|none|waiting,
/// VOICIO_SNAP_DL=0.46, VOICIO_SNAP_EMPTY=1 (fresh install), VOICIO_SNAP_HEALTH=1 (a health banner), VOICIO_SNAP_LANGNOTE=1 (the non-English note),
/// VOICIO_SNAP_CLOUD=N (open provider N; VOICIO_SNAP_LIVE=1 turns its Live switch on), VOICIO_SNAP_CAPTURE=1 (the key waiting for a press), VOICIO_SNAP_INSTR=1 (sample custom instructions).
pub fn snapshot(page: i32, path: std::path::PathBuf, dark: bool) -> Result<(), String> {
    select_backend().map_err(|e| e.to_string())?;
    let window = SettingsWindow::new().map_err(|e| e.to_string())?;
    window.global::<Theme>().set_force(if dark { 2 } else { 1 });
    let config = Config::load();
    bind_models(&window);
    load_settings(&window, &config);
    load_pill(&window, &config);
    refresh_models(&window);
    refresh_cloud(&window);
    window.set_page(if page >= 10 { 0 } else { page });
    window.set_models("Models loaded · 182 MB".into());
    let env = |k: &str| std::env::var(k).ok();
    // VOICIO_SNAP_TAB=1: the Models page tab (0 voice, 1 clean-up, 2 detection)
    if let Some(t) = env("VOICIO_SNAP_TAB").and_then(|v| v.parse::<i32>().ok()) {
        window.set_models_tab(t);
        refresh_models(&window);
    }
    // VOICIO_SNAP_STAB=0|1|2: the Settings tab
    if let Some(t) = env("VOICIO_SNAP_STAB").and_then(|v| v.parse::<i32>().ok()) { window.set_settings_tab(t); }
    // VOICIO_SNAP_INSTR=1: sample custom instructions in the Writing card
    if env("VOICIO_SNAP_INSTR").is_some() { window.set_cleanup_instructions("Use British spelling. Sign emails as Manas. Never use exclamation marks.\nProduct names: Voicio, Parakeet.".into()); }
    // VOICIO_SNAP_CLOUDMODE=1: cloud switched on (with VOICIO_SNAP_CLOUD for the provider)
    if let Some(m) = env("VOICIO_SNAP_CLOUDMODE").and_then(|v| v.parse::<i32>().ok()) { window.set_cloud_mode(m); window.set_cloud_default_title("Groq".into()); }
    // VOICIO_SNAP_LANGNOTE=1: the "speech model is not English" note on Home
    if env("VOICIO_SNAP_LANGNOTE").is_some() { window.set_speech_lang_note("This model is for Hindi. English clean-up is off. Switch to Parakeet for English.".into()); }
    // VOICIO_SNAP_OPEN=N: the Models row N shows its card
    if let Some(n) = env("VOICIO_SNAP_OPEN").and_then(|v| v.parse::<i32>().ok()) { window.set_snap_open(n); }
    let empty = env("VOICIO_SNAP_EMPTY").is_some();
    if env("VOICIO_SNAP_HEALTH").is_some() {
        window.set_health_problem("Voicio is not allowed to type for you yet.".into());
        window.set_health_fix("Press the button and choose Allow when the desktop asks.".into());
        window.set_health_action("Allow typing".into());
    }
    if !empty {
        let now = crate::history::now();
        let mut history = crate::history::History::in_memory();
        // fixtures: our own sample sentences, at fixed offsets from now
        for (ago, text) in [
            (26 * 3600, "Move the release review to Monday and ask Sam for the final screenshots."),
            (3 * 3600, "Hi Dana,\nThe draft looks good. I left two comments on the pricing section.\nThanks, Alex"),
            (40 * 60, "• Bread\n• Coffee beans\n• Batteries for the remote"),
            (120, "Please send the report to Priya before noon, and remind her about the Thursday review."),
        ] {
            history.add_at(text, now - ago);
        }
        // VOICIO_SNAP_LONG=1: a Hindi entry, an unbroken long word and a very long model name
        if env("VOICIO_SNAP_LONG").is_some() {
            history.add_at("कृपया रिपोर्ट को प्रिया को दोपहर से पहले भेजें और गुरुवार की समीक्षा के बारे में याद दिलाएं।", now - 60);
            history.add_at("https://example.com/a/very/long/path/with/no/spaces/that/keeps/going/and/going/and/going/until/it/must/be/clipped/or/wrapped/somewhere?query=1234567890", now - 30);
            UI.with(|ui| { let ui = ui.borrow(); if let Some(mut r) = ui.lang_rows.row_data(0) { r.name = "Parakeet TDT 0.6B v3 multilingual streaming experimental int8 build".into(); ui.lang_rows.set_row_data(0, r); } });
        }
        let found = history.search("");
        let offset = local_offset();
        UI.with(|ui| {
            let ui = ui.borrow();
            ui.history_rows.set_vec(history_rows(&found, 0, now, offset));
            ui.recent_rows.set_vec(history_rows(&found[..3], 0, now, offset));
            ui.dict_rows.set_vec(vec![
                DictRow { phrase: "voysio".into(), output: "Voicio".into() },
                DictRow { phrase: "my email".into(), output: "alex@example.com".into() },
                DictRow { phrase: "cube cuttle".into(), output: "kubectl".into() },
                DictRow { phrase: "jay son".into(), output: "JSON".into() },
                DictRow { phrase: "post gress".into(), output: "Postgres".into() },
            ]);
        });
        window.set_history_total(found.len() as i32);
    } else {
        window.set_history_total(0);
    }
    // VOICIO_SNAP_MODELDL=0.46: the second model downloading (and a language model "Paused"); VOICIO_SNAP_HAVE=1: models
    // installed (In use / Use); VOICIO_SNAP_MSG=text: the Models page error line
    if let Some(f) = env("VOICIO_SNAP_MODELDL").and_then(|v| v.parse::<f32>().ok()) {
        UI.with(|ui| {
            let ui = ui.borrow();
            if let Some(mut r) = ui.packs.row_data(1) { r.busy = true; r.progress = f; ui.packs.set_row_data(1, r); }
            if let Some(mut r) = ui.lang_rows.row_data(1) { r.busy = true; r.progress = f / 2.0; r.status = "Paused".into(); ui.lang_rows.set_row_data(1, r); }
        });
        window.set_models_busy(true);
    }
    if env("VOICIO_SNAP_HAVE").is_some() {
        UI.with(|ui| {
            let ui = ui.borrow();
            for i in 0..ui.packs.row_count() { if let Some(mut r) = ui.packs.row_data(i) { r.have = i != 2; ui.packs.set_row_data(i, r); } }
            for i in 0..3 { if let Some(mut r) = ui.lang_rows.row_data(i) { r.installed = true; r.in_use = i == 0; ui.lang_rows.set_row_data(i, r); } }
            ui.home_rows.set_vec((0..3).filter_map(|i| ui.lang_rows.row_data(i)).collect::<Vec<_>>());
        });
    }
    if let Some(m) = env("VOICIO_SNAP_MSG") { window.set_models_message(m.into()); }
    match env("VOICIO_SNAP_MENU").as_deref() {
        Some("sidebar") => window.set_menu_open(true),
        Some("chip") => window.set_chip_open(true),
        _ => {}
    }
    if env("VOICIO_SNAP_CAPTURE").is_some() {
        window.set_capturing(true);
    }
    if let Some(i) = env("VOICIO_SNAP_CLOUD").and_then(|v| v.parse::<i32>().ok()) {
        window.set_cloud_index(i);
        window.set_cloud_mode(1);
        // VOICIO_SNAP_LIVE=1: that provider's Live switch on
        if env("VOICIO_SNAP_LIVE").is_some() {
            UI.with(|ui| {
                let ui = ui.borrow();
                if let Some(mut row) = ui.cloud_rows.row_data(i.max(0) as usize) {
                    row.live_on = true;
                    ui.cloud_rows.set_row_data(i as usize, row);
                }
            });
        }
    }
    if page >= 10 {
        let step = page - 10;
        window.set_onb_step(step);
        window.set_onb_pack(1);
        let mic = env("VOICIO_SNAP_MIC").unwrap_or_else(|| "ok".into());
        window.set_mic_state(mic.as_str().into());
        let level = if mic == "ok" { 0.75 } else if mic == "quiet" { 0.18 } else { 0.0 };
        window.set_mic_level(level);
        let bars: Vec<f32> = (0..24).map(|i| if mic == "none" { 0.0 } else { level * (0.35 + 0.65 * ((i as f32 * 0.7).sin() * (i as f32 * 0.23).cos()).abs()) }).collect();
        UI.with(|ui| ui.borrow().mic_bars.set_vec(bars));
        UI.with(|ui| ui.borrow_mut().onb_added = vec!["indic-hi".into()]);
        refresh_models(&window);
        let fraction: f32 = env("VOICIO_SNAP_DL").and_then(|v| v.parse().ok()).unwrap_or(0.46);
        let tier = voicio_models::Tier::ALL[1];
        let mut targets: Vec<&voicio_models::Model> = tier.models().collect();
        targets.extend(voicio_models::model("indic-hi"));
        let total: u64 = targets.iter().map(|m| m.download_bytes()).sum();
        let mut before = 0u64;
        let rows: Vec<DlRow> = targets
            .iter()
            .map(|m| {
                let start = before as f32 / total as f32;
                before += m.download_bytes();
                let end = before as f32 / total as f32;
                let p = ((fraction - start) / (end - start)).clamp(0.0, 1.0);
                DlRow { progress: p, state: if p >= 1.0 { "Done".into() } else if p > 0.0 { format!("{:.0}%", p * 100.0).into() } else { "Waiting".into() }, ..dl_row(m) }
            })
            .collect();
        UI.with(|ui| ui.borrow().dl_rows.set_vec(rows));
        window.set_dl_fraction(fraction);
        window.set_dl_done(fraction >= 1.0);
        window.set_dl_left("About 40 seconds left".into());
        window.set_summary_mic("System default".into());
        window.set_summary_pack(summary_pack(&window).into());
    }
    window.show().map_err(|e| e.to_string())?;
    if env("VOICIO_SNAP_DIALOG").is_some() {
        window.set_cloud_dialog(true);
    }
    if let Some((w, h)) = env("VOICIO_SNAP_SIZE").and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))) {
        window.window().set_size(slint::LogicalSize::new(w, h));
    }
    let weak = window.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(900), move || {
        if let Some(window) = weak.upgrade() {
            if let Some(y) = std::env::var("VOICIO_SNAP_SCROLLY").ok().and_then(|v| v.parse::<f32>().ok()) {
                window.set_page_y(-y);
            }
            if env_scroll_report() {
                eprintln!("scroll-report page={} content={} view={}", window.get_page(), window.get_page_content_h(), window.get_page_view_h());
            }
            match window.window().take_snapshot() {
                Ok(buffer) => {
                    let mut out = format!("P6\n{} {}\n255\n", buffer.width(), buffer.height()).into_bytes();
                    for pixel in buffer.as_slice() {
                        out.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
                    }
                    if let Err(e) = std::fs::write(&path, out) {
                        eprintln!("voicio: snapshot write failed: {e}");
                    }
                }
                Err(e) => eprintln!("voicio: snapshot failed: {e}"),
            }
        }
        let _ = slint::quit_event_loop();
    });
    slint::run_event_loop().map_err(|e| e.to_string())
}

pub(super) fn env_scroll_report() -> bool {
    std::env::var_os("VOICIO_SNAP_SCROLL").is_some()
}

/// Developer tool (`voicio overlay-snapshot out.ppm "words" [MODE]`): runs the real pill path
/// (events, meter, words, animation) and saves the overlay over the app's paper colour.
/// MODE: "" listening, "quiet" (no voice), "noise" (a noisy room), "working", "typed",
/// "warn:TEXT" (low memory), "error:TEXT" (a problem), "info:TEXT".
pub fn overlay_snapshot(path: std::path::PathBuf, words: String, mode: String) -> Result<(), String> {
    crate::pill::theme::select_from_env();
    select_backend().map_err(|e| e.to_string())?;
    let feed = slint::Timer::default();
    let mut tick = 0u32;
    let notice = mode.split_once(':').map(|(k, t)| (k.to_string(), t.to_string()));
    let (working, typed) = (mode == "working", mode == "typed");
    let (quiet, noise) = (mode == "quiet", mode == "noise");
    // more voices for the look of the border light: "silence", "loud" (steady), "burst" (onsets), "warming"
    let (silence, loud, burst, warming) = (mode == "silence", mode == "loud", mode == "burst", mode == "warming");
    {
        let (words, notice) = (words.clone(), notice.clone());
        slint::Timer::single_shot(Duration::from_millis(20), move || {
            let _ = update_overlay("listening", None);
            set_words(words);
            if warming {
                pill_handle(PillEvent::Warming(true));
            }
            if let Some((kind, text)) = notice {
                let kind = match kind.as_str() {
                    "error" => NoticeKind::Error,
                    "info" => NoticeKind::Info,
                    _ => NoticeKind::Warn,
                };
                with_pill(|p| {
                    p.notice = Some((kind, text));
                    p.state = "notice";
                });
                pill_handle(PillEvent::Notice(kind));
            }
        });
    }
    feed.start(slint::TimerMode::Repeated, Duration::from_millis(25), move || {
        tick += 1;
        let level = if silence {
            0.00002
        } else if loud {
            0.015 + 0.15 * (((tick as f32) * 0.45).sin() * ((tick as f32) * 0.13).cos()).abs()
        } else if burst {
            if tick % 12 < 3 { 0.3 } else { 0.012 }
        } else if quiet {
            0.0015
        } else if noise {
            0.03 * (1.0 + 0.05 * ((tick as f32) * 0.7).sin())
        } else {
            0.015 + 0.09 * (((tick as f32) * 0.37).sin() * ((tick as f32) * 0.11).cos()).abs()
        };
        pill_handle(PillEvent::Meter(Bands { level, low: level * 1.1, mid: level * 0.9, high: level * 0.5 }));
    });
    std::mem::forget(feed);
    let wait = if working { 1900 } else if typed { 2100 } else { 1500 };
    if working || typed {
        slint::Timer::single_shot(Duration::from_millis(1100), || {
            let _ = update_overlay("finishing", None);
        });
    }
    if typed {
        let words = words.clone();
        slint::Timer::single_shot(Duration::from_millis(1300), move || {
            with_pill(|p| p.typed = Some(words.split_whitespace().count()));
            pill_set_state("");
            pill_handle(PillEvent::Completed);
        });
    }
    slint::Timer::single_shot(Duration::from_millis(wait), move || {
        let overlay = UI.with(|ui| ui.borrow().overlay.as_ref().map(|o| o.clone_strong()));
        if let Some(overlay) = overlay {
            match overlay.window().take_snapshot() {
                Ok(buffer) => {
                    let mut out = format!("P6\n{} {}\n255\n", buffer.width(), buffer.height()).into_bytes();
                    for p in buffer.as_slice() {
                        // the snapshot is straight (not premultiplied) alpha
                        let a = p.a as f32 / 255.0;
                        let backdrop = [243.0, 239.0, 230.0]; // #F3EFE6
                        out.extend_from_slice(&[
                            (p.r as f32 * a + backdrop[0] * (1.0 - a)) as u8,
                            (p.g as f32 * a + backdrop[1] * (1.0 - a)) as u8,
                            (p.b as f32 * a + backdrop[2] * (1.0 - a)) as u8,
                        ]);
                    }
                    if let Err(e) = std::fs::write(&path, out) {
                        eprintln!("voicio: snapshot write failed: {e}");
                    }
                }
                Err(e) => eprintln!("voicio: snapshot failed: {e}"),
            }
        }
        let _ = slint::quit_event_loop();
    });
    slint::run_event_loop().map_err(|e| e.to_string())
}
