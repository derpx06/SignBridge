use super::*;

/// Which page of the app window to show.
#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Home,
    Models,
    /// First-run setup, from its first step.
    Onboarding,
    /// Opened from the tray menu.
    History,
    Settings,
    Meetings,
}

impl Page {
    fn index(self) -> i32 {
        match self {
            Page::Home | Page::Onboarding => 0,
            Page::Models => 2,
            Page::History => 1,
            Page::Settings => 3,
            Page::Meetings => 6,
        }
    }
}

pub fn open_window(config: Config, shortcut_hint: String, page: Page) {
    let _ = shortcut_hint; // the window shows the key itself
    let _ = slint::invoke_from_event_loop(move || {
        if let Err(e) = show_settings(config, page) {
            eprintln!("voicio: app window: {e}");
        }
    });
}

pub(super) fn show_settings(config: Config, page: Page) -> Result<(), slint::PlatformError> {
    use slint::ComponentHandle;
    let existing = UI.with(|ui| ui.borrow().settings.as_ref().map(|w| w.as_weak()));
    if let Some(window) = existing.and_then(|w| w.upgrade()) {
        if page != Page::Home {
            window.set_page(page.index());
        }
        if page == Page::Onboarding {
            window.set_onb_step(0);
            onboarding_enter(&window, 0);
        }
        return window.show(); // already open: bring it back
    }
    let window = SettingsWindow::new()?;
    window.set_page(page.index());
    bind_models(&window);
    load_settings(&window, &config);
    load_pill(&window, &config);
    wire(&window);
    refresh_history();
    refresh_dictionary(&config);
    refresh_models(&window);
    refresh_cloud(&window);
    UI.with(|ui| {
        let ui = ui.borrow();
        window.set_state(ui.state.as_str().into());
        window.set_models(ui.models.as_str().into());
        window.set_health_problem(ui.health.as_ref().map(|i| i.0.as_str()).unwrap_or("").into());
        window.set_health_fix(ui.health.as_ref().map(|i| i.1.as_str()).unwrap_or("").into());
        window.set_health_action(ui.health.as_ref().map(|i| i.2.as_str()).unwrap_or("").into());
    });
    if page == Page::Onboarding {
        window.set_onb_step(0);
        onboarding_enter(&window, 0);
    }
    window.window().on_close_requested(|| {
        close_settings();
        slint::CloseRequestResponse::HideWindow
    });
    window.show()?;
    UI.with(|ui| ui.borrow_mut().settings = Some(window));
    Ok(())
}

/// Hands the window the shared row models (they are updated in place from then on).
pub(super) fn bind_models(window: &SettingsWindow) {
    UI.with(|ui| {
        let ui = ui.borrow();
        window.set_history(ModelRc::from(ui.history_rows.clone()));
        window.set_recent(ModelRc::from(ui.recent_rows.clone()));
        window.set_dict_rows(ModelRc::from(ui.dict_rows.clone()));
        window.set_packs(ModelRc::from(ui.packs.clone()));
        window.set_lang_rows(ModelRc::from(ui.lang_rows.clone()));
        window.set_home_rows(ModelRc::from(ui.home_rows.clone()));
        window.set_switch_rows(ModelRc::from(ui.switch_rows.clone()));
        window.set_onb_langs(ModelRc::from(ui.onb_langs.clone()));
        window.set_dl_rows(ModelRc::from(ui.dl_rows.clone()));
        window.set_mic_bars(ModelRc::from(ui.mic_bars.clone()));
        window.set_cloud_rows(ModelRc::from(ui.cloud_rows.clone()));
    });
    window.set_version(env!("CARGO_PKG_VERSION").into());
    window.set_credits(ModelRc::new(VecModel::from(credits())));
    window.set_mem_note(memory_note().into());
    let rows = crate::meeting::default_dir().map(|d| crate::meeting::list(&d)).unwrap_or_default().iter().filter_map(|p| super::meetings::row(p)).collect();
    super::meetings::fill(window, rows, &crate::meeting::live());
    let mics = microphones();
    window.set_mic_names(ModelRc::new(VecModel::from(mics.iter().map(|m| SharedString::from(m.as_str())).collect::<Vec<_>>())));
}

/// Settings from `config.toml` into the window.
pub(super) fn load_settings(window: &SettingsWindow, config: &Config) {
    window.set_key_label(key_label(&config.shortcut).into());
    window.set_key_mode(match config.shortcut_mode.as_str() { "toggle" => 1, "hold" => 2, _ => 0 });
    // The GNOME keybinding fallback runs `voicio toggle` (no key release): tap only, on the key it got.
    if let Some(crate::hotkey::Fallback::Active { key, .. }) = crate::hotkey::fallback() {
        window.set_bound_label(key_label(&key).into());
        window.set_bound_mode(1);
    }
    window.set_live_text(config.live_text);
    window.set_cleanup(config.cleanup);
    window.set_voice_commands(config.voice_commands);
    window.set_noise_reduction(config.noise_reduction);
    window.set_lists_on(config.cleanup_structure != "prose");
    window.set_email_on(config.cleanup_context == "email");
    window.set_cleanup_instructions(config.cleanup_instructions.as_str().into());
    window.set_styling_index(match config.cleanup_styling.as_str() { "casual" => 0, "semi-casual" => 1, "formal" => 3, _ => 2 });
    window.set_cpu_index(match config.cpu_mode.as_str() { "low" => 0, "fast" => 2, _ => 1 });
    window.set_history_days(config.history_days as i32);
    window.set_history_subtitle(history_subtitle(config.history_days as i32).into());
    window.set_launch_at_login(autostart::enabled());
    window.set_pause_media(config.pause_media);
    window.set_check_updates(config.check_updates);
    let mics = microphones();
    window.set_mic_index(mics.iter().position(|m| *m == config.input_device).unwrap_or(0) as i32);
    window.set_cloud_mode(match config.cloud_mode.as_str() { "always" => 1, "fallback" => 2, _ => 0 });
    window.set_cloud_region(config.cloud_region.as_str().into());
}

const INSTRUCTIONS_MAX: usize = 500;
thread_local! {
    static INSTRUCTIONS_TIMER: slint::Timer = slint::Timer::default();
}

/// Every callback of the app window.
pub(super) fn wire(window: &SettingsWindow) {
    let weak = window.as_weak();
    window.on_apply(move || {
        if let Some(w) = weak.upgrade() {
            apply(&w);
        }
    });
    // Typing saves a moment after the last keystroke, not on every letter.
    let weak = window.as_weak();
    window.on_instructions_edited(move || {
        let Some(w) = weak.upgrade() else { return };
        let text = w.get_cleanup_instructions().to_string();
        if text.chars().count() > INSTRUCTIONS_MAX {
            w.set_cleanup_instructions(text.chars().take(INSTRUCTIONS_MAX).collect::<String>().into());
        }
        let weak = weak.clone();
        INSTRUCTIONS_TIMER.with(|t| {
            t.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(700), move || {
                if let Some(w) = weak.upgrade() {
                    apply(&w);
                }
            })
        });
    });
    window.on_toggle(|| command(Cmd::Toggle));
    window.on_health_act(health_act);
    window.on_health_check(|| {
        UI.with(|ui| ui.borrow_mut().health_asked = true);
        command(Cmd::Recheck);
    });
    window.on_copy(|text| {
        let result = UI.with(|ui| ui.borrow_mut().injector.copy(&text));
        if let Err(e) = result {
            notify("Could not copy", &e);
        }
    });
    window.on_open_url(|url| open_url(&url));
    super::meetings::wire(&window);
    // history
    window.on_clear_history(|| {
        UI.with(|ui| ui.borrow_mut().history.clear());
        refresh_history();
    });
    window.on_history_search(|query| {
        UI.with(|ui| ui.borrow_mut().history_query = query.to_string());
        refresh_history();
    });
    window.on_history_filter_changed(|filter| {
        UI.with(|ui| ui.borrow_mut().history_filter = filter);
        refresh_history();
    });
    window.on_history_delete(|index| {
        UI.with(|ui| ui.borrow_mut().history.remove(index.max(0) as usize));
        refresh_history();
    });
    // dictionary
    window.on_dict_add(|phrase, output| {
        let mut config = Config::load();
        let phrase = phrase.trim().to_string();
        if phrase.is_empty() {
            return;
        }
        // adding an existing phrase replaces its output
        config.replacements.retain(|r| !r.matched_phrase.eq_ignore_ascii_case(&phrase));
        config.replacements.insert(0, crate::replacements::TextReplacement { matched_phrase: phrase, output: output.trim().to_string() });
        save_and_reload(config.clone(), "the dictionary");
        refresh_dictionary(&config);
    });
    window.on_dict_remove(|index| {
        let mut config = Config::load();
        if (index as usize) < config.replacements.len() {
            config.replacements.remove(index as usize);
        }
        save_and_reload(config.clone(), "the dictionary");
        refresh_dictionary(&config);
    });
    // packs and models
    window.on_pick_pack(|index| pick_pack(index.clamp(0, 2) as usize));
    window.on_install(|id| {
        if let Some(model) = voicio_models::model(&id) {
            start_install(vec![model], None);
        }
    });
    window.on_cancel_install(cancel_install);
    window.on_remove(|id| remove_model(&id));
    window.on_tab_changed(refresh_open_window);
    window.on_lang_use(|id| use_language_model(&id));
    // the talk key
    let weak = window.as_weak();
    window.on_key_captured(move |text, ctrl, alt, shift, meta| {
        let Some(w) = weak.upgrade() else { return };
        match shortcut_from_key(&text, ctrl, alt, shift, meta) {
            KeyCapture::Ignore => {}
            KeyCapture::Cancel => w.set_capturing(false),
            KeyCapture::Shortcut(s) => {
                w.set_capturing(false);
                rebind(&w, &s);
            }
        }
    });
    let weak = window.as_weak();
    window.on_key_set(move |shortcut| {
        if let Some(w) = weak.upgrade() {
            rebind(&w, &shortcut);
        }
    });
    window.on_mic_picked(|index| {
        let mut config = Config::load();
        config.input_device = microphones().get(index.max(0) as usize).filter(|_| index > 0).cloned().unwrap_or_default();
        save_and_reload(config, "the microphone");
        UI.with(|ui| {
            let ui = ui.borrow();
            if ui.mic.is_some() {
                if let Some(w) = &ui.settings {
                    let w = w.clone_strong();
                    drop(ui);
                    start_mic_check(&w); // the setup's meter follows the new microphone
                }
            }
        });
    });
    setup_cloud(window);
    setup_onboarding(window);
    setup_pill(window);
}

pub fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    let opened = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let opened = std::process::Command::new("open").arg(url).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let opened = std::process::Command::new("xdg-open").arg(url).spawn();
    match opened {
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())), // reap it: the agent runs for days
        Err(e) => notify("Could not open the browser", &format!("{url} ({e})")),
    }
}

pub(super) fn save_and_reload(config: Config, what: &str) {
    match config.save() {
        Ok(()) => command(Cmd::ReloadConfig(config)),
        Err(e) => notify(&format!("Could not save {what}"), &e.to_string()),
    }
}

/// Settings apply as soon as they change: read the window, save, tell the agent.
pub(super) fn apply(w: &SettingsWindow) {
    let mut config = Config::load();
    config.cleanup = w.get_cleanup();
    config.live_text = w.get_live_text();
    config.voice_commands = w.get_voice_commands();
    config.noise_reduction = w.get_noise_reduction();
    config.pause_media = w.get_pause_media();
    config.check_updates = w.get_check_updates();
    config.cleanup_styling = ["casual", "semi-casual", "semi-formal", "formal"][w.get_styling_index().clamp(0, 3) as usize].into();
    config.cleanup_structure = if !w.get_lists_on() { "prose" } else if config.cleanup_structure == "lists" { "lists" } else { "auto" }.into();
    config.cleanup_context = if w.get_email_on() { "email" } else { "general" }.into();
    config.cleanup_instructions = w.get_cleanup_instructions().chars().filter(|c| !c.is_control() || *c == '\n').take(INSTRUCTIONS_MAX).collect::<String>().trim().to_string();
    config.shortcut_mode = ["hold-or-tap", "toggle", "hold"][w.get_key_mode().clamp(0, 2) as usize].into();
    config.cpu_mode = ["low", "balanced", "fast"][w.get_cpu_index().clamp(0, 2) as usize].into();
    config.history_days = w.get_history_days().max(0) as u32;
    let login = w.get_launch_at_login();
    if login != autostart::enabled() {
        if let Err(e) = autostart::set(login) {
            notify("Could not change start at login", &e);
        }
    }
    UI.with(|ui| ui.borrow_mut().history.set_keep_days(config.history_days));
    w.set_history_subtitle(history_subtitle(config.history_days as i32).into());
    save_and_reload(config, "settings");
}

// ---- The talk key ---------------------------------------------------------------------------------

/// Credits the licences ask for (About › Built on), from the catalogue.
pub(super) fn credits() -> Vec<CreditRow> {
    let mut rows: Vec<CreditRow> = voicio_models::CATALOG
        .iter()
        .map(|m| CreditRow { name: m.name.into(), detail: format!("{} · {}", m.maker, m.license).into() })
        .collect();
    rows.push(CreditRow { name: "sherpa-onnx".into(), detail: "k2-fsa · Apache-2.0".into() });
    rows.push(CreditRow { name: "llama.cpp".into(), detail: "ggml-org · MIT".into() });
    rows.push(CreditRow { name: "Slint".into(), detail: "SixtyFPS GmbH · royalty-free licence".into() });
    rows.push(CreditRow { name: "Inter and Bricolage Grotesque".into(), detail: "Fonts · SIL Open Font License".into() });
    rows
}

/// "This computer has 16 GB of memory, so any model fits." for the Model step.
pub(super) fn memory_note() -> String {
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    let gb = (system.total_memory() as f64 / 1_073_741_824.0).round() as u64;
    let fits = voicio_models::Tier::ALL.iter().filter(|t| (t.ram_mb() as u64) * 4 <= gb * 1024).count();
    match fits {
        3 => format!("This computer has {gb} GB of memory, so any model fits. Switch any time from the sidebar."),
        2 => format!("This computer has {gb} GB of memory: the two smaller models fit well. Switch any time from the sidebar."),
        _ => format!("This computer has {gb} GB of memory: the lightest model is the best fit. Switch any time from the sidebar."),
    }
}

/// Input devices for the microphone choice: "System default" first, then each device by name.
pub(super) fn microphones() -> Vec<String> {
    let mut names = vec!["System default".to_string()];
    names.extend(crate::audio::input_names());
    names
}

// ---- Cloud ----------------------------------------------------------------------------------------

/// Hides now, frees the window on the next loop turn (never drop a component inside its own callback).
pub(super) fn close_settings() {
    UI.with(|ui| {
        if let Some(window) = &ui.borrow().settings {
            let _ = window.hide();
        }
    });
    UI.with(|ui| ui.borrow_mut().mic = None);
    slint::Timer::single_shot(std::time::Duration::ZERO, || UI.with(|ui| drop(ui.borrow_mut().settings.take())));
}
