use super::*;

pub(super) fn set_download_state(text: &str, error: &str, done: bool) {
    UI.with(|ui| {
        if let Some(window) = &ui.borrow().settings {
            window.set_dl_left(text.into());
            window.set_dl_error(error.into());
            window.set_dl_done(done);
        }
    });
}

/// What setup's Pack step will fetch: the pack's missing files plus the added language models.
pub(super) fn onb_targets(window: &SettingsWindow) -> Vec<&'static voicio_models::Model> {
    let dir = Config::load().models_dir();
    let tier = voicio_models::Tier::ALL[window.get_onb_pack().clamp(0, 2) as usize];
    let mut targets = voicio_models::missing(&dir, tier);
    for id in UI.with(|ui| ui.borrow().onb_added.clone()) {
        if let Some(m) = voicio_models::model(&id).filter(|m| voicio_models::status(&dir, m) != voicio_models::Status::Installed) {
            targets.push(m);
        }
    }
    targets
}

pub(super) fn onb_total(window: &SettingsWindow) -> String {
    let total: u64 = onb_targets(window).iter().map(|m| m.download_bytes()).sum();
    if total == 0 { String::new() } else { bytes(total) }
}

pub(super) fn summary_pack(window: &SettingsWindow) -> String {
    let tier = voicio_models::Tier::ALL[window.get_onb_pack().clamp(0, 2) as usize];
    let added: Vec<String> = UI.with(|ui| ui.borrow().onb_added.clone())
        .iter()
        .filter_map(|id| voicio_models::model(id))
        .map(|m| m.languages.split([':', ',']).next().unwrap_or(m.name).trim().to_string())
        .collect();
    let label = UI.with(|ui| ui.borrow().packs.row_data(window.get_onb_pack().clamp(0, 2) as usize)).map_or(tier.label().into(), |p| p.short.to_string());
    if added.is_empty() { label } else { format!("{label} + {}", added.join(", ")) }
}

/// Wires the setup's callbacks.
pub(super) fn setup_onboarding(window: &SettingsWindow) {
    let weak = window.as_weak();
    window.on_onb_enter(move |step| {
        if let Some(w) = weak.upgrade() {
            onboarding_enter(&w, step);
        }
    });
    let weak = window.as_weak();
    window.on_onb_lang_toggle(move |id| {
        let Some(w) = weak.upgrade() else { return };
        UI.with(|ui| {
            let mut ui = ui.borrow_mut();
            match ui.onb_added.iter().position(|a| a == id.as_str()) {
                Some(i) => drop(ui.onb_added.remove(i)),
                None => ui.onb_added.push(id.to_string()),
            }
        });
        refresh_models(&w);
    });
    let weak = window.as_weak();
    window.on_dl_pause(move || {
        UI.with(|ui| ui.borrow_mut().install_paused = true);
        cancel_install();
        if let Some(w) = weak.upgrade() {
            w.set_dl_paused(true);
        }
    });
    let weak = window.as_weak();
    window.on_onb_finish(move || {
        let Some(w) = weak.upgrade() else { return };
        onboarding_leave(-1);
        let mut config = Config::load();
        config.onboarded = true;
        save_and_reload(config, "the setup");
        if w.get_onb_step() == 5 && w.get_onb_login() != autostart::enabled() {
            if let Err(e) = autostart::set(w.get_onb_login()) {
                notify("Could not change start at login", &e);
            }
            w.set_launch_at_login(autostart::enabled());
        }
        w.set_onb_step(-1);
        w.set_page(0);
    });
}

/// Stops the microphone check, and the download only when going back to before it.
pub(super) fn onboarding_leave(next: i32) {
    UI.with(|ui| ui.borrow_mut().mic = None);
    if (0..4).contains(&next) {
        cancel_install();
    }
}

/// Runs when a setup step opens: starts the microphone meter or the download, or refreshes data.
pub(super) fn onboarding_enter(window: &SettingsWindow, step: i32) {
    onboarding_leave(step);
    let config = Config::load();
    match step {
        0 => {
            window.set_onb_pack(tier_of(&config) as i32);
            window.set_onb_login(true);
            window.set_dl_error("".into());
            window.set_dl_done(false);
            window.set_dl_paused(false);
            UI.with(|ui| ui.borrow_mut().onb_added.clear());
            refresh_models(window);
        }
        1 => start_mic_check(window),
        2 => {
            window.set_key_note(match crate::hotkey::fallback() {
                Some(crate::hotkey::Fallback::Active { note: Some(note), .. }) => note,
                Some(crate::hotkey::Fallback::Failed(e)) => format!("The desktop refused this key ({e}). Pick another one."),
                _ => String::new(),
            }.into());
        }
        3 => refresh_models(window),
        4 => {
            let tier = voicio_models::Tier::ALL[window.get_onb_pack().clamp(0, 2) as usize];
            let mut config = config;
            if config.tier() != tier || config.tier == "auto" {
                config.tier = tier.name().to_lowercase();
                save_and_reload(config, "the model");
            }
            let targets = onb_targets(window);
            window.set_dl_error("".into());
            window.set_dl_paused(false);
            if targets.is_empty() {
                UI.with(|ui| ui.borrow().dl_rows.set_vec(tier.models().map(|m| DlRow { progress: 1.0, state: "Done".into(), ..dl_row(m) }).collect::<Vec<_>>()));
                window.set_dl_fraction(1.0);
                set_download_state("", "", true);
            } else {
                window.set_dl_fraction(0.0);
                set_download_state("Starting", "", false);
                // a pack picked while another download ran: the new one replaces it. The old one
                // winds down on its own and `start_install` queues the new one behind it.
                cancel_install();
                start_install(onb_targets(window), Some(window.get_onb_pack().clamp(0, 2) as usize));
            }
            refresh_models(window);
        }
        5 => {
            let mic = microphones().get(window.get_mic_index().max(0) as usize).cloned().unwrap_or_default();
            window.set_summary_mic(if window.get_mic_index() <= 0 { "System default".into() } else { mic.into() });
            window.set_summary_pack(summary_pack(window).into());
            window.set_onb_login(true);
        }
        _ => {}
    }
}

pub(super) fn start_mic_check(window: &SettingsWindow) {
    use crate::miclevel::{display_level, Guidance, Meter};
    use slint::{Timer, TimerMode};
    UI.with(|ui| ui.borrow_mut().mic = None); // close the previous stream first
    window.set_mic_state("waiting".into());
    window.set_mic_level(0.0);
    UI.with(|ui| ui.borrow().mic_bars.set_vec(vec![0.0f32; 24]));
    let timer = Timer::default();
    let weak = window.as_weak();
    let mut shown = 0.0f32;
    let mut tick = 0u32;
    timer.start(TimerMode::Repeated, Duration::from_millis(33), move || {
        let Some(w) = weak.upgrade() else { return };
        tick += 1;
        UI.with(|ui| {
            let mut ui = ui.borrow_mut();
            let Some((meter, guidance, _)) = ui.mic.as_mut() else { return };
            let peak = meter.take_peak();
            let state = guidance.push(peak, meter.error().is_some());
            let target = display_level(peak);
            shown = if target > shown { target } else { shown * 0.85 }; // quick attack, smooth fall
            w.set_mic_level(shown);
            w.set_mic_state(state.key().into());
            if tick.is_multiple_of(3) {
                // the bars scroll left: newest on the right
                let bars = &ui.mic_bars;
                for i in 0..bars.row_count().saturating_sub(1) {
                    bars.set_row_data(i, bars.row_data(i + 1).unwrap_or(0.0));
                }
                if bars.row_count() > 0 {
                    bars.set_row_data(bars.row_count() - 1, shown);
                }
            }
        });
    });
    let device = Config::load().input_device;
    UI.with(|ui| ui.borrow_mut().mic = Some((Meter::start(&device), Guidance::new(), timer)));
}
