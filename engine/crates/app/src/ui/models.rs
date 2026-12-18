use super::*;

pub(super) fn tier_of(config: &Config) -> usize {
    let tier = config.tier();
    voicio_models::Tier::ALL.iter().position(|t| *t == tier).unwrap_or(1)
}

pub(super) fn bytes(n: u64) -> String {
    voicio_models::format_bytes(n)
}


/// The three packs as the window shows them (real sizes, memory and what is installed).
pub(super) fn pack_rows(dir: &std::path::Path, recommended: usize) -> Vec<PackRow> {
    use voicio_models::{Kind, Tier};
    const MENU: [&str; 3] = ["Fastest", "Smart clean-up", "Most accurate"];
    Tier::ALL
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let missing: u64 = voicio_models::missing(dir, *t).iter().map(|m| m.download_bytes()).sum();
            let ram = bytes(t.ram_mb() as u64 * 1_048_576);
            let download = bytes(t.download_bytes());
            let mut parts: Vec<PartRow> = t
                .models()
                .filter(|m| m.kind != Kind::VoiceDetection)
                .map(|m| PartRow {
                    name: if m.kind == Kind::Cleanup { format!("{} clean-up", m.name) } else { m.name.to_string() }.into(),
                    size: bytes(m.download_bytes()).into(),
                })
                .collect();
            if !t.cleanup() {
                parts.push(PartRow { name: "Rule-based tidy-up".into(), size: "built in".into() });
            }
            let (acc, spd) = t.scores();
            let needs_16 = *t == Tier::Quality;
            let (name, short, sub) = match t {
                Tier::Lite => ("Parakeet 110M · basic tidy-up", "Parakeet 110M", "English · fastest, basic accuracy"),
                Tier::Standard => ("Parakeet 110M + smart clean-up", "Parakeet 110M + clean-up", "English · fast, good accuracy"),
                Tier::Quality => ("Parakeet 0.6B + smart clean-up", "Parakeet 0.6B + clean-up", "English · slower, most accurate"),
            };
            let speech = t.models().find(|m| m.kind == Kind::Speech).expect("every pack has a speech model");
            PackRow {
                name: name.into(),
                short: short.into(),
                sub: format!("{sub} · {}", if needs_16 { format!("{download} · needs 16 GB memory") } else { format!("{download} · {ram} memory") }).into(),
                speech_id: speech.id.into(),
                mark: ["P1", "P1", "P6"][i].into(),
                tint: slint::Color::from_rgb_u8([0xEA, 0xFF, 0xE2][i], [0xF8, 0xE3, 0xF0][i], [0xD2, 0xD3, 0xFF][i]),
                active: true,
                line: t.line().into(),
                menu_sub: format!("{} · {ram} memory", MENU[i]).into(),
                chip_sub: format!(
                    "{} · {download} download{}",
                    if i == recommended { "Recommended" } else { MENU[i] },
                    if needs_16 { ", 16 GB RAM" } else { "" }
                )
                .into(),
                download: download.as_str().into(),
                memory: ram.as_str().into(),
                facts: if needs_16 { format!("{download} · needs 16 GB memory") } else { format!("{download} · {ram} memory") }.into(),
                parts: ModelRc::new(VecModel::from(parts)),
                acc,
                spd,
                have: missing == 0,
                get: bytes(missing).into(),
                busy: false,
                progress: 0.0,
            }
        })
        .collect()
}

/// Two letters and a tint for a speech model's badge.
pub(super) fn mark_of(id: &str) -> (&'static str, slint::Color) {
    let c = |v: u32| slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8);
    match id {
        "parakeet-110m" => ("P1", c(0xFFE3D3)),
        "parakeet-0.6b-v2" => ("P6", c(0xE2F0FF)),
        "parakeet-v3" => ("P3", c(0xE2F0FF)),
        "indic-hi" => ("IC", c(0xFFF0B8)),
        "indic-ta" => ("IC", c(0xFFE3D3)),
        "whisper-base" => ("Wb", c(0xEAF8D2)),
        "whisper-small" => ("Ws", c(0xEAF8D2)),
        "whisper-tiny-en" => ("Wt", c(0xEAF8D2)),
        "nemo-de" => ("FC", c(0xEBE4FF)),
        "whisper-small-en" => ("Se", c(0xEAF8D2)),
        "whisper-base-en" => ("Be", c(0xEAF8D2)),
        "whisper-medium-en" => ("Me", c(0xEAF8D2)),
        "whisper-distil-small-en" => ("Ds", c(0xE2F7F1)),
        "whisper-distil-medium-en" => ("Dm", c(0xE2F7F1)),
        "whisper-distil-large-v3" => ("Dl", c(0xE2F7F1)),
        "whisper-turbo" => ("Wt", c(0xD9F1C2)),
        "gigaam-ru" => ("GA", c(0xFFDDE0)),
        "nemo-ja" => ("PJ", c(0xE2F0FF)),
        "moonshine-base-en" => ("Mb", c(0xFFF0B8)),
        "moonshine-tiny-en" => ("Mt", c(0xFFF0B8)),
        "canary-180m-flash" => ("Ca", c(0xEBE4FF)),
        "silero-vad" => ("SV", c(0xE2F7F1)),
        "silero-vad-int8" => ("S8", c(0xE2F7F1)),
        "s1-mini" => ("S1", c(0xFFE3D3)),
        "qwen2.5-0.5b" => ("Q5", c(0xFFEBD6)),
        "qwen2.5-1.5b" => ("Q1", c(0xFFE0C2)),
        "smollm2-1.7b" => ("Sm", c(0xFFF0B8)),
        "qwen3-4b" => ("Q3", c(0xFFD6D0)),
        _ => ("··", c(0xEFE9DD)),
    }
}

/// The speech model the agent will load: an installed optional pack, else the pack's own model.
pub(super) fn speech_in_use(config: &Config) -> &'static voicio_models::Model {
    let dir = config.models_dir();
    let id = match (config.speech_pack.as_str(), config.language.as_str()) {
        ("", "hi") => "indic-hi",
        (id, _) => id,
    };
    voicio_models::model(id)
        .filter(|m| m.optional && voicio_models::status(&dir, m) == voicio_models::Status::Installed)
        .unwrap_or_else(|| config.tier().models().find(|m| m.kind == voicio_models::Kind::Speech).expect("every pack has a speech model"))
}

/// The card's fact table: only what the catalog really knows, in the vendor-card order.
fn facts_of(m: &voicio_models::Model) -> Vec<Fact> {
    use voicio_models::Kind;
    let f = |l: &str, v: String| Fact { label: l.into(), value: v.into() };
    let mut v = vec![f("Download", bytes(m.download_bytes()))];
    if m.installed_bytes() > m.download_bytes() + 1_048_576 {
        v.push(f("On disk", bytes(m.installed_bytes())));
    }
    v.push(f("Memory", format!("about {} while loaded", bytes(m.ram_mb as u64 * 1_048_576))));
    if !m.languages.is_empty() {
        v.push(f("Languages", m.languages.to_string()));
    }
    v.push(f(
        "Output",
        match m.kind {
            Kind::Speech => "Text",
            Kind::Cleanup => "Punctuated, tidied text",
            Kind::VoiceDetection => "Where speech starts and stops",
            Kind::Speakers => "Who spoke when",
        }
        .into(),
    ));
    v.push(f("Runs on", "This computer's processor (CPU), offline".into()));
    v.push(f("Licence", m.license.to_string()));
    v.push(f("Made by", m.maker.to_string()));
    v
}

pub(super) fn lang_row(dir: &std::path::Path, m: &voicio_models::Model, in_use: &str, builtin: bool, added: bool) -> LangRow {
    let (mark, tint) = mark_of(m.id);
    let installed = voicio_models::status(dir, m) == voicio_models::Status::Installed;
    LangRow {
        role: match (m.kind, m.optional) {
            (voicio_models::Kind::Speech, true) => "Language pack",
            (voicio_models::Kind::Speech, false) => "Speech",
            (voicio_models::Kind::Cleanup, _) => "Clean-up",
            (voicio_models::Kind::VoiceDetection, _) => "Voice detection",
            (voicio_models::Kind::Speakers, _) => "Meeting notes",
        }
        .into(),
        blurb: format!("{} {}", m.summary, m.detail).into(),
        note: m.note.into(),
        facts: ModelRc::new(VecModel::from(facts_of(m))),
        id: m.id.into(),
        mark: mark.into(),
        tint,
        name: m.name.into(),
        kind: match m.kind {
            voicio_models::Kind::Speech => "voice",
            voicio_models::Kind::Cleanup => "clean",
            voicio_models::Kind::VoiceDetection => "vad",
            voicio_models::Kind::Speakers => "vad", // listed with voice detection: a helper model, not a voice
        }
        .into(),
        sub: if m.kind != voicio_models::Kind::Speech {
            m.summary.trim_end_matches('.').to_string()
        } else if builtin {
            format!("{} · by {} · included", m.languages, m.maker)
        } else {
            format!("{} · by {}", m.languages, m.maker)
        }
        .into(),
        short: bytes(m.download_bytes()).into(),
        size: format!("{} · {} memory", bytes(m.download_bytes()), bytes(m.ram_mb as u64 * 1_048_576)).into(),
        experimental: m.experimental,
        installed,
        in_use: m.id == in_use,
        builtin,
        busy: false,
        progress: 0.0,
        status: "".into(),
        added: added || installed,
        rec: false,
        stats: format!("{} download · about {} memory · Runs on CPU · {}", bytes(m.download_bytes()), bytes(m.ram_mb as u64 * 1_048_576), m.license).into(),
        chips: ModelRc::new(VecModel::from(lang_chips(m.languages))),
    }
}

/// "25 European languages: English, German…" and "99 languages incl. Hindi, Arabic" as short chips (at most three and "+n").
fn lang_chips(text: &str) -> Vec<slint::SharedString> {
    let (head, rest) = match text.split_once(':').or_else(|| text.split_once(" incl. ")) {
        Some((h, r)) if h.contains("languages") => (Some(h.trim()), r),
        _ => (None, text),
    };
    let mut all: Vec<&str> = rest.split(',').map(|c| c.trim().trim_end_matches('…').trim()).filter(|c| !c.is_empty()).collect();
    let extra = all.len().saturating_sub(3);
    all.truncate(3);
    head.into_iter().chain(all).map(Into::into).chain((extra > 0).then(|| format!("+{extra}").into())).collect()
}

/// Rebuilds the packs, the language models and the sidebar switcher from the files on disk.
pub(super) fn refresh_models(window: &SettingsWindow) {
    let config = Config::load();
    let dir = config.models_dir();
    let recommended = voicio_models::Tier::ALL.iter().position(|t| *t == crate::models_cmd::recommended()).unwrap_or(1);
    let in_use = speech_in_use(&config);
    let mut langs: Vec<LangRow> = voicio_models::all()
        .filter(|m| m.kind == voicio_models::Kind::Speech)
        .map(|m| lang_row(&dir, m, in_use.id, false, false))
        .collect();
    let cleanup_in_use = if config.cleanup { config.cleanup_model_id() } else { "rules" };
    let mut rules = lang_row(&dir, voicio_models::model("s1-mini").expect("catalog has s1-mini"), cleanup_in_use, false, false);
    rules.id = "rules".into();
    rules.name = "Basic tidy-up".into();
    rules.mark = "Rb".into();
    rules.sub = "Simple rules: capital letters, full stops, fillers removed".into();
    rules.stats = "No download · negligible memory · Runs on CPU".into();
    rules.size = "built in, fastest".into();
    rules.installed = true;
    rules.experimental = false;
    rules.role = "Clean-up".into();
    rules.blurb = "Simple rules, no model: capital letters, full stops, fillers removed.".into();
    rules.note = "".into();
    rules.facts = ModelRc::new(VecModel::from(vec![
        Fact { label: "Download".into(), value: "none, built in".into() },
        Fact { label: "Memory".into(), value: "negligible".into() },
        Fact { label: "Languages".into(), value: "English".into() },
        Fact { label: "Output".into(), value: "Punctuated, tidied text".into() },
        Fact { label: "Runs on".into(), value: "This computer's processor (CPU), offline".into() },
    ]));
    rules.in_use = cleanup_in_use == "rules";
    rules.builtin = true;
    langs.push(rules);
    langs.extend(voicio_models::cleanup_models().map(|m| lang_row(&dir, m, cleanup_in_use, false, false)));
    langs.extend(voicio_models::all().filter(|m| m.kind == voicio_models::Kind::VoiceDetection).map(|m| {
        let mut r = lang_row(&dir, m, m.id, true, false);
        r.size = format!("{} · {} memory", bytes(m.download_bytes()), bytes(m.ram_mb as u64 * 1_048_576)).into();
        r
    }));
    // Speaker labels for meeting notes: optional, downloaded from the same tab.
    langs.extend(voicio_models::all().filter(|m| m.kind == voicio_models::Kind::Speakers).map(|m| {
        let mut r = lang_row(&dir, m, "", false, false);
        r.size = format!("{} · {} memory", bytes(m.download_bytes()), bytes(m.ram_mb as u64 * 1_048_576)).into();
        r
    }));
    // the recommended model is the speech and clean-up model of the recommended pack (existing `recommended()` logic)
    let rec_tier = crate::models_cmd::recommended();
    let rec_speech = rec_tier.models().find(|m| m.kind == voicio_models::Kind::Speech).map(|m| m.id);
    let rec_cleanup = if rec_tier.cleanup() { rec_tier.models().find(|m| m.kind == voicio_models::Kind::Cleanup).map(|m| m.id) } else { Some("rules") };
    for r in &mut langs {
        r.rec = Some(r.id.as_str()) == rec_speech || Some(r.id.as_str()) == rec_cleanup;
    }
    let added = UI.with(|ui| ui.borrow().onb_added.clone());
    let onb: Vec<LangRow> = voicio_models::library().map(|m| lang_row(&dir, m, "", false, added.iter().any(|a| a == m.id))).collect();
    UI.with(|ui| {
        let ui = ui.borrow();
        let mut rows = pack_rows(&dir, recommended);
        // a downloaded language model in use means no speech tier is the one in use
        rows[tier_of(&config)].active = !in_use.optional;
        ui.packs.set_vec(rows);
        let tab = ["voice", "clean", "vad"][window.get_models_tab().clamp(0, 2) as usize];
        ui.switch_rows.set_vec(langs.iter().filter(|r| r.kind == "voice").cloned().collect::<Vec<LangRow>>());
        ui.home_rows.set_vec(langs.iter().filter(|r| r.kind == "voice" && r.installed).cloned().collect::<Vec<LangRow>>());
        ui.lang_rows.set_vec(langs.into_iter().filter(|r| r.kind == tab).collect::<Vec<LangRow>>());
        ui.onb_langs.set_vec(onb);
    });
    window.set_speech_name(in_use.name.into());
    window.set_pack_index(tier_of(&config) as i32);
    window.set_recommended_pack(recommended as i32);
    window.set_pack_sub(
        match config.cloud_active() {
            Some(id) if config.cloud_mode == "always" => format!("Cloud: {}", crate::cloud::provider(id).map_or(id.to_string(), provider_title)),
            _ => format!("{} · offline", in_use.languages.split([':', ',']).next().unwrap_or("English")),
        }
        .into(),
    );
    // clean-up and tone are written for English: say so, gently, when the voice model is for another language
    let lang = in_use.languages.split([':', ',']).next().unwrap_or("").trim();
    let note = if lang.is_empty() || lang.starts_with("English") || (config.cloud_active().is_some() && config.cloud_mode == "always") {
        String::new()
    } else {
        format!("This model is for {lang}. English clean-up is off. Switch to Parakeet for English.")
    };
    window.set_speech_lang_note(note.into());
    window.set_models_busy(UI.with(|ui| ui.borrow().install_cancel.is_some()));
    window.set_onb_total(onb_total(window).into());
}

pub(super) fn refresh_open_window() {
    if let Some(w) = UI.with(|ui| ui.borrow().settings.as_ref().map(|w| w.clone_strong())) {
        refresh_models(&w);
    }
}

/// Switches to pack `index` (the same `config.tier` + reload the Models page always used), and
/// downloads what it is missing.
pub(super) fn pick_pack(index: usize) {
    let tier = voicio_models::Tier::ALL[index];
    let mut config = Config::load();
    let missing = voicio_models::missing(&config.models_dir(), tier);
    config.tier = tier.name().to_lowercase();
    config.speech_pack = String::new(); // picking a speech model here replaces any language model
    save_and_reload(config, "the model");
    start_install(missing, Some(index)); // queued behind a running download, never silently skipped
    refresh_open_window();
}

/// "Use" on a language model: the agent loads it for the next dictation.
pub(super) fn use_language_model(id: &str) {
    let mut config = Config::load();
    if id == "rules" || voicio_models::model(id).is_some_and(|m| m.kind == voicio_models::Kind::Cleanup) {
        config.cleanup = id != "rules";
        if id != "rules" {
            config.cleanup_model = id.into();
        }
        save_and_reload(config, "the clean-up model");
        refresh_open_window();
        return;
    }
    let Some(model) = voicio_models::model(id) else { return };
    if !model.optional {
        // a built-in speech model: its set decides which one the engine loads
        config.tier = if id == "parakeet-0.6b-v2" { "quality" } else { "standard" }.into();
    }
    config.speech_pack = if model.optional { id.to_string() } else { String::new() };
    config.language = "auto".into(); // the model decides; "hi" would override the choice
    save_and_reload(config, "the language model");
    refresh_open_window();
}

pub(super) fn cancel_install() {
    QUEUED.with(|q| *q.borrow_mut() = None); // cancelling also drops what was waiting
    UI.with(|ui| {
        if let Some(cancel) = &ui.borrow().install_cancel {
            cancel.cancel();
        }
    })
}

thread_local! {
    /// A download asked for while another one runs; it starts when that one finishes.
    static QUEUED: std::cell::RefCell<Option<(Vec<&'static voicio_models::Model>, Option<usize>)>> = const { std::cell::RefCell::new(None) };
}

/// The one place a download ends, on the event loop: clears the busy state, shows the result and
/// starts whatever was queued meanwhile. Always runs (see `Finish`), so the page can never stay
/// "downloading" after the worker is gone.
fn finish_install(error: String) {
    let paused = UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        ui.install_cancel = None;
        ui.install_tier = None;
        ui.install_paused
    });
    let queued = QUEUED.with(|q| q.borrow_mut().take());
    let error = if paused || queued.is_some() { String::new() } else { error };
    UI.with(|ui| {
        if let Some(window) = &ui.borrow().settings {
            window.set_models_message(error.as_str().into());
            window.set_dl_error(error.as_str().into());
            window.set_dl_paused(paused && queued.is_none());
            window.set_dl_done(error.is_empty() && !paused && queued.is_none());
            if error.is_empty() && !paused && queued.is_none() {
                window.set_dl_fraction(1.0);
            }
        }
    });
    refresh_open_window();
    if let Some((targets, tier)) = queued {
        start_install(targets, tier);
    }
}

/// Posts `finish_install` when dropped: on the normal end, on an early return and on a panic.
struct Finish(Option<String>);

impl Drop for Finish {
    fn drop(&mut self) {
        let error = self.0.take().unwrap_or_else(|| "The download stopped unexpectedly. Try again; it will resume.".into());
        let _ = slint::invoke_from_event_loop(move || finish_install(error));
    }
}

/// Downloads `targets` one after another on a worker thread, reporting each file's progress to the
/// Models page, the pack cards and setup's Download step. While another download runs, the new one
/// waits its turn (cancel the running one first to replace it).
pub(super) fn start_install(targets: Vec<&'static voicio_models::Model>, tier: Option<usize>) {
    if targets.is_empty() {
        return;
    }
    if UI.with(|ui| ui.borrow().install_cancel.is_some()) {
        QUEUED.with(|q| *q.borrow_mut() = Some((targets, tier)));
        UI.with(|ui| {
            if let Some(window) = &ui.borrow().settings {
                window.set_models_message("Waiting for the current download to finish, then this one starts.".into());
            }
        });
        return;
    }
    let dir = Config::load().models_dir();
    let cancel = voicio_models::Cancel::default();
    UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        ui.install_cancel = Some(cancel.clone());
        ui.install_tier = tier;
        ui.install_paused = false;
        ui.dl_rows.set_vec(targets.iter().map(|m| dl_row(m)).collect::<Vec<_>>());
        if let Some(window) = &ui.settings {
            window.set_models_busy(true);
            window.set_models_message("".into());
            window.set_dl_paused(false);
            window.set_dl_error("".into());
            window.set_dl_done(false);
        }
    });
    // what each model still has to fetch is what `install` will report as its total
    let needs: Vec<u64> = targets.iter().map(|m| m.missing_bytes(&dir)).collect();
    let all_bytes: u64 = needs.iter().sum::<u64>().max(1);
    let started = std::time::Instant::now();
    let spawned = std::thread::Builder::new().name("model-download".into()).spawn(move || {
        let mut guard = Finish(None);
        let mut error = String::new();
        let mut finished: u64 = 0; // bytes of the models already done
        let mut fetched: u64 = 0; // bytes really downloaded this run, resumed bytes excluded
        for (model, need) in targets.into_iter().zip(needs) {
            let (before, fetched_before) = (finished, fetched);
            let session = std::cell::Cell::new(0u64);
            let mut report = |p: voicio_models::Progress| {
                session.set(p.session);
                let done_model = p.done.min(p.total).min(need);
                let fraction = if need > 0 { (done_model as f32 / need as f32).min(1.0) } else { 0.0 };
                let done = (before + done_model).min(all_bytes);
                let overall = (done as f32 / all_bytes as f32).min(1.0);
                let elapsed = started.elapsed().as_secs_f32();
                let got = (fetched_before + p.session) as f32;
                let left = if got > 4.0 * 1_048_576.0 && elapsed > 3.0 {
                    remaining((all_bytes - done) as f32 / (got / elapsed))
                } else {
                    format!("{} to go", bytes(all_bytes - done))
                };
                let text = match p.phase {
                    "Resuming" => "Checking what is already downloaded".to_string(),
                    phase => format!("{phase} {:.0}%", fraction * 100.0),
                };
                let _ = slint::invoke_from_event_loop(move || show_progress(model.id, fraction, &text, overall, &left));
            };
            let result = voicio_models::install(&dir, model, &cancel, &mut report);
            fetched += session.get();
            if let Err(e) = result {
                error = e.to_string();
                break;
            }
            finished += need;
            let id = model.id;
            let overall = (finished as f32 / all_bytes as f32).min(1.0);
            let _ = slint::invoke_from_event_loop(move || show_progress(id, 1.0, "Done", overall, ""));
        }
        guard.0 = Some(error);
    });
    if let Err(e) = spawned {
        finish_install(format!("Could not start the download: {e}"));
    }
}

pub(super) fn remaining(seconds: f32) -> String {
    let s = seconds.max(1.0).round() as u32;
    if s < 60 {
        format!("About {s} seconds left")
    } else {
        format!("About {} minutes left", s.div_ceil(60))
    }
}

/// One file row of setup's Download step.
pub(super) fn dl_row(m: &voicio_models::Model) -> DlRow {
    use voicio_models::Kind;
    let c = |v: u32| slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let (name, glyph, tint) = match (m.kind, m.optional) {
        (Kind::VoiceDetection, _) => ("Voice detection".to_string(), "1", c(0xEAF8D2)),
        (Kind::Cleanup, _) => ("Smart clean-up".to_string(), "3", c(0xE2F0FF)),
        (Kind::Speech, false) => ("Speech recognition".to_string(), "2", c(0xFFE3D3)),
        (Kind::Speakers, _) => ("Speaker labels".to_string(), "+", c(0xF3E8FF)),
        (Kind::Speech, true) => (m.languages.split([':', ',']).next().unwrap_or(m.languages).to_string(), "+", c(0xFFF0B8)),
    };
    DlRow { id: m.id.into(), name: name.into(), detail: format!("{} · {}", m.name, bytes(m.download_bytes())).into(), glyph: glyph.into(), tint, progress: 0.0, state: "Waiting".into() }
}

pub(super) fn show_progress(id: &str, fraction: f32, text: &str, overall: f32, left: &str) {
    UI.with(|ui| {
        let ui = ui.borrow();
        for rows in [ui.lang_rows.clone(), ui.home_rows.clone(), ui.switch_rows.clone(), ui.onb_langs.clone()] {
            for i in 0..rows.row_count() {
                if let Some(mut row) = rows.row_data(i) {
                    if row.id == id {
                        row.busy = fraction < 1.0;
                        row.progress = fraction;
                        row.status = text.into();
                        rows.set_row_data(i, row);
                    }
                }
            }
        }
        for i in 0..ui.dl_rows.row_count() {
            if let Some(mut row) = ui.dl_rows.row_data(i) {
                if row.id == id {
                    row.progress = fraction;
                    row.state = if fraction >= 1.0 { "Done".into() } else { format!("{:.0}%", fraction * 100.0).into() };
                    ui.dl_rows.set_row_data(i, row);
                }
            }
        }
        if let Some(t) = ui.install_tier {
            if let Some(mut row) = ui.packs.row_data(t) {
                row.busy = true;
                row.progress = overall;
                ui.packs.set_row_data(t, row);
            }
        }
        if let Some(w) = &ui.settings {
            w.set_dl_fraction(overall);
            if !left.is_empty() {
                w.set_dl_left(left.into());
            }
        }
    });
}

pub(super) fn remove_model(id: &str) {
    let Some(model) = voicio_models::model(id) else { return };
    if UI.with(|ui| ui.borrow().install_cancel.is_some()) {
        UI.with(|ui| {
            if let Some(window) = &ui.borrow().settings {
                window.set_models_message("A download is running. Cancel it or wait for it to finish before removing a model.".into());
            }
        });
        return;
    }
    let mut config = Config::load();
    let dir = config.models_dir();
    delete_files(&dir, model);
    if config.speech_pack == id {
        config.speech_pack.clear();
        save_and_reload(config, "the language model");
    } else if model.kind == voicio_models::Kind::Cleanup && config.cleanup_model_id() == id && id != "s1-mini" {
        config.cleanup_model = "s1-mini".into(); // back to the default; it is used again once installed, else rules
        save_and_reload(config, "the clean-up model");
    }
    refresh_open_window();
}

fn delete_files(dir: &std::path::Path, model: &voicio_models::Model) {
    let id = model.id;
    for file in model.files() {
        let path = dir.join(file.path);
        let _ = std::fs::remove_file(&path);
        let mut part = path.clone().into_os_string();
        part.push(".part");
        let _ = std::fs::remove_file(&part);
        if let Some(parent) = path.parent() {
            if parent != dir {
                let _ = std::fs::remove_dir(parent); // only succeeds when empty
            }
        }
    }
    // the archive of an archive model and its partial download: `.downloads/<id>.*`
    let downloads = dir.join(".downloads");
    if let Ok(entries) = std::fs::read_dir(&downloads) {
        let prefix = format!("{id}.");
        for entry in entries.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&prefix)) {
            let _ = std::fs::remove_file(entry.path());
        }
        let _ = std::fs::remove_dir(&downloads);
    }
}
