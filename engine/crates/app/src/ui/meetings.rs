//! The Meetings page: start/stop meeting notes, the live words, and the saved notes (Markdown files).

use super::*;

/// One saved meeting as the page shows it, read from its Markdown.
pub(super) fn row(path: &std::path::Path) -> Option<MeetingRow> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    let title = lines.next()?.trim_start_matches("# ").replace("Meeting notes, ", "Meeting, ");
    let meta = lines.find(|l| l.starts_with("Length "))?.replace("Length ", "").to_string();
    let first = lines.find(|l| !l.trim().is_empty()).unwrap_or("");
    // "**You** (00:00:03): words" -> "You: words"
    let preview = match first.split_once("**") {
        Some((_, rest)) => match rest.split_once("**") {
            Some((who, said)) => format!("{who}: {}", said.split_once("): ").map_or(said, |(_, s)| s)),
            None => first.to_string(),
        },
        None => first.to_string(),
    };
    Some(MeetingRow { path: path.to_string_lossy().into_owned().into(), title: title.into(), meta: meta.into(), preview: crate::tray_menu::preview(&preview, 220).into() })
}

/// Re-reads the saved notes and the recording state into the open window. Safe from any thread.
pub fn refresh_meetings() {
    let _ = slint::invoke_from_event_loop(refresh_meetings_now);
}

pub(super) fn refresh_meetings_now() {
    let rows: Vec<MeetingRow> = crate::meeting::default_dir().map(|d| crate::meeting::list(&d)).unwrap_or_default().iter().filter_map(|p| row(p)).collect();
    let live = crate::meeting::live();
    UI.with(|ui| {
        if let Some(window) = &ui.borrow().settings {
            fill(window, rows, &live);
        }
    });
}

pub(super) fn fill(window: &SettingsWindow, rows: Vec<MeetingRow>, live: &crate::meeting::Live) {
    window.set_meetings(ModelRc::new(VecModel::from(rows)));
    window.set_meeting_on(live.recording);
    window.set_meeting_live(crate::tray_menu::preview(&live.last, 160).into());
    window.set_meeting_note(live.note.as_str().into());
    let secs = live.started.map_or(0, |t| t.elapsed().as_secs());
    window.set_meeting_time(format!("{}:{:02}", secs / 60, secs % 60).into());
}

pub(super) fn wire(window: &SettingsWindow) {
    window.on_meeting_toggle(|| command(Cmd::Meeting));
    window.on_meeting_folder(|| {
        if let Some(dir) = crate::meeting::default_dir() {
            let _ = crate::durable::private_dir(&dir);
            open_url(&dir.to_string_lossy());
        }
    });
    window.on_meeting_open(|path| open_url(&path));
    window.on_meeting_copy(|path| {
        let Ok(text) = std::fs::read_to_string(path.as_str()) else { return };
        if let Err(e) = UI.with(|ui| ui.borrow_mut().injector.copy(&text)) {
            notify("Could not copy", &e);
        }
    });
    window.on_meeting_delete(|path| {
        // Only files inside the meetings folder: the path comes from the page, never trust it further.
        let inside = crate::meeting::default_dir().is_some_and(|d| std::path::Path::new(path.as_str()).parent() == Some(d.as_path()));
        if inside {
            let _ = std::fs::remove_file(path.as_str());
        }
        refresh_meetings_now();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_meeting_becomes_a_row() {
        let dir = std::env::temp_dir().join(format!("voicio-meet-row-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("m.md");
        std::fs::write(&path, "# Meeting notes, 2026-12-18 14:05\n\nLength 00:42:10 · You, Speaker 1\n\n**You** (00:00:03): Shall we start?\n\n**Speaker 1** (00:00:05): Yes.\n").unwrap();
        let r = row(&path).unwrap();
        assert_eq!((r.title.as_str(), r.meta.as_str(), r.preview.as_str()), ("Meeting, 2026-12-18 14:05", "00:42:10 · You, Speaker 1", "You: Shall we start?"));
        std::fs::write(&path, "not a meeting").unwrap();
        assert!(row(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
