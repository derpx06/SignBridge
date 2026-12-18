use super::*;

/// The ten providers shown first, in this order; the rest follow under "More providers".
/// ponytail: a fixed list until the registry's own `featured`/`order` fields land in cloud.rs; then sort by those.
pub(super) const FEATURED: [&str; 10] = ["groq", "openai", "gemini", "deepgram", "elevenlabs", "mistral", "assemblyai", "azure", "sarvam", "soniox"];

/// The providers in the order the Cloud manager shows them.
pub(super) fn cloud_order() -> Vec<&'static crate::cloud::Provider> {
    let mut all: Vec<&crate::cloud::Provider> = crate::cloud::providers().iter().collect();
    all.sort_by_key(|p| FEATURED.iter().position(|f| *f == p.id).unwrap_or(FEATURED.len()));
    all.extend(crate::cloud::provider(crate::cloud::CUSTOM)); // the user's own server, last
    all
}

/// The provider's own name for the Cloud manager (provider first, the model is a setting inside it):
/// the maker, "Google Gemini" for Google, and the name's qualifier when a maker has two entries.
pub(super) fn provider_title(p: &crate::cloud::Provider) -> String {
    let maker = if p.maker == "Google" { "Google Gemini".to_string() } else { p.maker.clone() };
    let twins = crate::cloud::providers().iter().filter(|o| o.maker == p.maker).count() > 1;
    match p.name.rsplit_once('(').filter(|_| twins) {
        Some((_, tail)) => format!("{maker} ({tail}"),
        None => maker,
    }
}

/// The provider behind row `index` of the Cloud manager.
pub(super) fn cloud_at(index: i32) -> Option<&'static crate::cloud::Provider> {
    cloud_order().get(index.max(0) as usize).copied()
}

pub(super) fn cloud_rows(config: &Config) -> Vec<CloudRow> {
    let c = |v: u32| slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8);
    const TINTS: [u32; 6] = [0xFFE3D3, 0xE2F0FF, 0xEAF8D2, 0xFFF0B8, 0xEBE4FF, 0xE8E2D6];
    cloud_order()
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let custom = p.id == crate::cloud::CUSTOM;
            let chosen = Some(config.cloud_model_for(&p.id)).filter(|m| !m.is_empty()).unwrap_or(p.default_model.as_str());
            let host = if custom { crate::cloud::parse_endpoint(&config.cloud_custom_url).map_or_else(|_| p.host.clone(), |e| e.host) } else { p.host_for(&config.cloud_region) };
            let title = provider_title(p);
            let mark: String = {
                let caps: String = title.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_alphanumeric()).take(2).collect();
                if caps.chars().count() == 2 { caps } else { title.chars().take(2).collect() }
            };
            CloudRow {
                id: p.id.as_str().into(),
                title: provider_title(p).into(),
                name: p.name.as_str().into(),
                maker: p.maker.as_str().into(),
                mark: mark.into(),
                tint: c(TINTS[i % TINTS.len()]),
                price: p.price_note.as_str().into(),
                speed: p.speed_note.as_str().into(),
                speed_short: p.speed_note.split(':').next().unwrap_or("").into(),
                host: host.into(),
                models: ModelRc::new(VecModel::from(if custom { vec![SharedString::from(chosen)] } else { p.models.iter().map(|m| SharedString::from(m.as_str())).collect::<Vec<_>>() })),
                model_index: if custom { 0 } else { p.models.iter().position(|m| m == chosen).unwrap_or(0) as i32 },
                custom,
                needs_region: p.needs_region,
                has_key: crate::cloud::load_key(&p.id).is_some(),
                slow: p.slow,
                live_supported: p.live_supported(),
                live_experimental: p.live.as_ref().is_some_and(|l| l.experimental),
                live_on: config.cloud_live.contains(&p.id),
            }
        })
        .collect()
}

pub(super) fn refresh_cloud(window: &SettingsWindow) {
    let config = Config::load();
    let rows = cloud_rows(&config);
    let chosen = rows.iter().position(|r| r.id == config.cloud_provider.as_str());
    UI.with(|ui| ui.borrow().cloud_rows.set_vec(rows));
    if let Some(i) = chosen {
        window.set_cloud_index(i as i32);
    }
    window.set_cloud_custom_url(config.cloud_custom_url.as_str().into());
    window.set_cloud_custom_model(config.cloud_model_for(crate::cloud::CUSTOM).into());
    window.set_cloud_default(config.cloud_active().unwrap_or("").into());
    window.set_cloud_default_title(config.cloud_active().and_then(crate::cloud::provider).map(provider_title).unwrap_or_default().into());
    window.set_cloud_featured(FEATURED.iter().filter(|f| crate::cloud::provider(f).is_some()).count() as i32);
    let excluded: Vec<String> = crate::cloud::excluded().iter().map(|e| e.name.to_string()).collect();
    window.set_cloud_excluded(if excluded.is_empty() { String::new() } else { format!("Not offered (they need more than an API key): {}.", excluded.join(", ")) }.into());
}

/// Locked load-mutate-save (so two handlers never lose each other's change), then tell the agent.
fn update_and_reload(what: &str, f: impl FnOnce(&mut Config)) {
    match Config::update(f) {
        Ok(config) => command(Cmd::ReloadConfig(config)),
        Err(e) => notify(&format!("Could not save {what}"), &e.to_string()),
    }
}

pub(super) fn cloud_status(w: &SettingsWindow, text: &str, kind: &str) {
    if kind == "ok" && w.get_cloud_dialog() && text.starts_with("Connected") {
        w.set_cloud_dialog(false); // the key or server works: close the form, the card shows the result
    }
    w.set_cloud_status(text.into());
    w.set_cloud_status_kind(kind.into());
}

pub(super) fn setup_cloud(window: &SettingsWindow) {
    let weak = window.as_weak();
    window.on_cloud_pick(move |index| {
        if let Some(w) = weak.upgrade() {
            // the disclosure is shown before any key is added, next to the consent checkbox
            match cloud_at(index).filter(|p| crate::cloud::load_key(&p.id).is_none()) {
                Some(p) if p.id == crate::cloud::CUSTOM => cloud_status(&w, &crate::cloud::custom_disclosure(w.get_cloud_custom_url().trim()), ""),
                Some(p) => cloud_status(&w, &p.disclosure(w.get_cloud_region().trim()), ""),
                None => cloud_status(&w, "", ""),
            }
        }
    });
    window.on_cloud_model(|index, model| {
        let Some(p) = cloud_at(index) else { return };
        let Some(m) = p.models.get(model.max(0) as usize) else { return };
        update_and_reload("the cloud model", |config| {
            config.cloud_models.insert(p.id.clone(), m.clone());
            if config.cloud_provider == p.id {
                config.cloud_model = m.clone();
            }
        });
        UI.with(|ui| {
            let ui = ui.borrow();
            if let Some(mut row) = ui.cloud_rows.row_data(index as usize) {
                row.model_index = model;
                ui.cloud_rows.set_row_data(index as usize, row);
            }
        });
    });
    let weak = window.as_weak();
    window.on_cloud_add_key(move |index, key, region| {
        let Some(p) = cloud_at(index) else { return };
        let Some(w) = weak.upgrade() else { return };
        // The backend enforces consent: the checkbox state (or an earlier consent) is required here, not just in the UI.
        if !(w.get_cloud_consent() || Config::load().has_consent(&p.id)) {
            cloud_status(&w, "Tick the box to agree that your recordings are sent to this provider first.", "error");
            return;
        }
        let custom = p.id == crate::cloud::CUSTOM;
        let mut region = region.trim().to_string();
        let mut model = UI.with(|ui| ui.borrow().cloud_rows.row_data(index as usize).and_then(|r| p.models.get(r.model_index.max(0) as usize).cloned())).unwrap_or_else(|| p.default_model.clone());
        let mut disclosure = p.disclosure(&region);
        if custom {
            // the address travels as the "region"; validated here so a bad address never leaves the page
            let typed = w.get_cloud_custom_url().trim().to_string();
            match crate::cloud::parse_endpoint(&typed) {
                Ok(_) => (),
                Err(e) => return cloud_status(&w, &e, "error"),
            }
            model = w.get_cloud_custom_model().trim().to_string();
            if model.is_empty() {
                model = crate::cloud::CUSTOM_DEFAULT_MODEL.into();
            }
            if model.len() > 200 || model.chars().any(char::is_control) {
                return cloud_status(&w, "The model name is not valid.", "error");
            }
            disclosure = crate::cloud::custom_disclosure(&typed);
            region = typed;
        }
        cloud_status(&w, &format!("Testing the connection. {disclosure}"), "busy");
        let (id, key) = (p.id.clone(), key.to_string());
        let weak = w.as_weak();
        std::thread::spawn(move || {
            let outcome = crate::cloud::test_key(&id, &key, &model, &region)
                .map_err(|e| if custom { format!("Could not connect: {e}") } else { format!("Key rejected: {e}") })
                .and_then(|()| if key.trim().is_empty() { crate::cloud::delete_key(&id); Ok(()) } else { crate::cloud::save_key(&id, &key).map_err(|e| format!("Could not store the key: {e}")) });
            let _ = weak.upgrade_in_event_loop(move |w| match outcome {
                Ok(()) => {
                    update_and_reload("the cloud provider", |config| {
                        config.grant_consent(&id); // the checkbox was ticked (checked above)
                        // The first key you add becomes the default, so "All dictations" just works.
                        if config.cloud_active().is_none() || config.cloud_provider.is_empty() || config.cloud_provider == id {
                            config.cloud_provider = id.clone();
                            config.cloud_consented = id.clone();
                            config.cloud_model = model.clone();
                        }
                        config.cloud_models.insert(id.clone(), model);
                        if custom {
                            config.cloud_custom_url = region;
                        } else if !region.is_empty() {
                            config.cloud_region = region;
                        }
                    });
                    refresh_cloud(&w);
                    cloud_status(&w, &format!("Connected. {} {disclosure}", if custom { "The server answered." } else { "The key works." }), "ok");
                }
                Err(message) => cloud_status(&w, &message, "error"),
            });
        });
    });
    let weak = window.as_weak();
    window.on_cloud_set_default(move |index| {
        let Some(p) = cloud_at(index) else { return };
        let Some(w) = weak.upgrade() else { return };
        let model = if p.id == crate::cloud::CUSTOM {
            Some(Config::load().cloud_model_for(&p.id).to_string()).filter(|m| !m.is_empty()).unwrap_or_else(|| p.default_model.clone())
        } else {
            UI.with(|ui| ui.borrow().cloud_rows.row_data(index as usize).and_then(|r| p.models.get(r.model_index.max(0) as usize).cloned())).unwrap_or_else(|| p.default_model.clone())
        };
        if !Config::load().has_consent(&p.id) {
            // never granted here: consent is only recorded when the key is added with the checkbox ticked
            cloud_status(&w, "Remove the key and add it again, ticking the box, to agree that recordings go to this provider.", "error");
            return;
        }
        let region = w.get_cloud_region().to_string();
        let mode_on = std::cell::Cell::new(false);
        update_and_reload("the cloud provider", |config| {
            config.cloud_provider = p.id.clone();
            config.cloud_consented = p.id.clone();
            config.cloud_models.insert(p.id.clone(), model.clone());
            config.cloud_model = model;
            if p.needs_region {
                config.cloud_region = region;
            }
            if config.cloud_mode == "off" {
                config.cloud_mode = "always".into();
                mode_on.set(true);
            }
        });
        if mode_on.get() {
            w.set_cloud_mode(1);
        }
        refresh_cloud(&w);
        refresh_models(&w);
        cloud_status(&w, &format!("{} is now the default.", provider_title(p)), "ok");
    });
    let weak = window.as_weak();
    window.on_cloud_remove_key(move |index| {
        let Some(p) = cloud_at(index) else { return };
        let Some(w) = weak.upgrade() else { return };
        crate::cloud::delete_key(&p.id);
        update_and_reload("the cloud provider", |config| {
            config.revoke_consent(&p.id);
            if p.id == crate::cloud::CUSTOM {
                config.cloud_custom_url.clear(); // the next address needs a fresh consent
            }
            if config.cloud_provider == p.id {
                config.cloud_provider.clear();
                config.cloud_model.clear();
            }
        });
        refresh_cloud(&w);
        refresh_models(&w);
        cloud_status(&w, if p.id == crate::cloud::CUSTOM { "Disconnected." } else { "Key removed." }, "");
    });
    window.on_cloud_live(|index, on| {
        let Some(p) = cloud_at(index) else { return };
        update_and_reload("the live setting", |config| {
            config.cloud_live.retain(|l| *l != p.id);
            if on {
                config.cloud_live.push(p.id.clone());
            }
        });
        UI.with(|ui| {
            let ui = ui.borrow();
            if let Some(mut row) = ui.cloud_rows.row_data(index.max(0) as usize) {
                row.live_on = on;
                ui.cloud_rows.set_row_data(index as usize, row);
            }
        });
    });
    let weak = window.as_weak();
    window.on_cloud_mode_changed(move |mode| {
        let Some(w) = weak.upgrade() else { return };
        update_and_reload("the cloud setting", |config| config.cloud_mode = ["off", "always", "fallback"][mode.clamp(0, 2) as usize].into());
        refresh_cloud(&w);
        refresh_models(&w);
        if mode > 0 && Config::load().cloud_provider.is_empty() {
            cloud_status(&w, "Add a key below and make that provider the default.", "");
        }
    });
}

// ---- First-run setup ------------------------------------------------------------------------------
