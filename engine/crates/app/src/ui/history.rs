use super::*;

/// Remembers a finished dictation for the History page.
pub fn add_history(text: String, basic: bool) {
    let _ = slint::invoke_from_event_loop(move || {
        UI.with(|ui| ui.borrow_mut().history.add_marked(&text, basic));
        refresh_history();
    });
}

// ---- History ------------------------------------------------------------------------------------

/// What a dictation looks like: a bulleted list, an email (greeting and sign-off), or a note.
pub(super) fn kind_of(text: &str) -> &'static str {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let bullets = lines.iter().filter(|l| l.starts_with(['•', '-', '*']) || l.split_once(". ").is_some_and(|(n, _)| n.parse::<u32>().is_ok())).count();
    let first = lines.first().map(|l| l.to_lowercase()).unwrap_or_default();
    let greeting = ["hi ", "hi,", "hello", "dear ", "hey ", "good morning", "good afternoon"].iter().any(|g| first.starts_with(g));
    if bullets >= 2 {
        "List"
    } else if greeting && lines.len() >= 2 {
        "Email"
    } else {
        "Note"
    }
}

/// Days since the Unix epoch in local time (good enough for grouping: uses the TZ offset of now).
pub(super) fn local_day(at: u64, offset: i64) -> i64 {
    (at as i64 + offset).div_euclid(86_400)
}

pub(super) fn local_offset() -> i64 {
    // ponytail: the offset is read once from `date +%z` on Unix; UTC elsewhere. Add a time-zone crate if
    // grouping across a DST change ever matters.
    #[cfg(unix)]
    {
        if let Some(out) = std::process::Command::new("date").arg("+%z").output().ok().filter(|o| o.status.success()) {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if s.len() == 5 {
                let sign = if s.starts_with('-') { -1 } else { 1 };
                let (h, m) = (s[1..3].parse::<i64>().unwrap_or(0), s[3..5].parse::<i64>().unwrap_or(0));
                return sign * (h * 3600 + m * 60);
            }
        }
    }
    0
}

pub(super) fn clock(at: u64, offset: i64) -> String {
    let secs = (at as i64 + offset).rem_euclid(86_400);
    format!("{:02}:{:02}", secs / 3600, secs / 60 % 60)
}

pub(super) fn day_label(day: i64, today: i64) -> String {
    match today - day {
        0 => "TODAY".into(),
        1 => "YESTERDAY".into(),
        n if n < 7 => format!("{n} DAYS AGO"),
        _ => {
            // civil date from days since epoch (Howard Hinnant's algorithm)
            let z = day + 719_468;
            let era = z.div_euclid(146_097);
            let doe = z - era * 146_097;
            let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let d = doy - (153 * mp + 2) / 5 + 1;
            let m = if mp < 10 { mp + 3 } else { mp - 9 };
            const MONTHS: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
            format!("{d} {}", MONTHS[(m - 1) as usize])
        }
    }
}

/// History rows (newest first) grouped by day, filtered (0 all, 1 today, 2 lists, 3 emails).
pub(super) fn history_rows(entries: &[(usize, &crate::history::Entry)], filter: i32, now: u64, offset: i64) -> Vec<HistoryRow> {
    let today = local_day(now, offset);
    let mut rows: Vec<HistoryRow> = Vec::new();
    let mut last_day = None;
    for (index, e) in entries {
        let kind = kind_of(&e.text);
        let day = local_day(e.at, offset);
        let keep = match filter {
            1 => day == today,
            2 => kind == "List",
            3 => kind == "Email",
            _ => true,
        };
        if !keep {
            continue;
        }
        let words = e.text.split_whitespace().count();
        rows.push(HistoryRow {
            text: e.text.as_str().into(),
            line: e.text.split_whitespace().collect::<Vec<_>>().join(" ").into(),
            when: crate::history::ago(e.at, now).into(),
            day: day_label(day, today).into(),
            first: last_day != Some(day),
            kind: kind.into(),
            meta: format!("{} · {words} {}{}", clock(e.at, offset), if words == 1 { "word" } else { "words" }, match e.basic { Some(true) => " · Basic clean-up", Some(false) => " · Polished", None => "" }).into(),
            index: *index as i32,
        });
        last_day = Some(day);
    }
    rows
}

/// Rebuilds the rows the History page and Home page show, from the data, the search and the filter.
pub(super) fn refresh_history() {
    UI.with(|ui| {
        let ui = ui.borrow();
        let now = crate::history::now();
        let offset = local_offset();
        let found = ui.history.search(&ui.history_query);
        ui.history_rows.set_vec(history_rows(&found, ui.history_filter, now, offset));
        let all = ui.history.search("");
        ui.recent_rows.set_vec(history_rows(&all[..all.len().min(3)], 0, now, offset));
        if let Some(w) = &ui.settings {
            w.set_history_total(ui.history.len() as i32);
            w.set_history_subtitle(history_subtitle(w.get_history_days()).into());
        }
    });
    refresh_now(); // the tray's recent list
}

pub(super) fn history_subtitle(days: i32) -> String {
    if days > 0 {
        format!("Kept on this computer for {days} days. Only you can see it.")
    } else {
        "Kept in memory only while Voicio runs. Nothing is written to disk.".into()
    }
}

pub(super) fn refresh_dictionary(config: &Config) {
    UI.with(|ui| {
        ui.borrow().dict_rows.set_vec(
            config.replacements.iter().map(|r| DictRow { phrase: r.matched_phrase.as_str().into(), output: r.output.as_str().into() }).collect::<Vec<_>>(),
        );
    });
}

// ---- Health -------------------------------------------------------------------------------------
