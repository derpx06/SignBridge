use super::*;

/// Types or copies the finished dictation into the focused app.
pub fn deliver(text: String, type_text: bool) {
    let words = text.split_whitespace().count();
    let _ = slint::invoke_from_event_loop(move || with_pill(|p| p.typed = Some(words)));
    // Typing costs a couple of milliseconds per character: on the UI thread it froze the pill in
    // the middle of its "done" animation. macOS needs input synthesis on the main thread; every
    // other desktop gets a worker thread that owns its own injector (and clipboard).
    #[cfg(not(target_os = "macos"))]
    {
        use std::sync::{mpsc, OnceLock};
        static WORKER: OnceLock<mpsc::Sender<(String, bool)>> = OnceLock::new();
        let tx = WORKER.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<(String, bool)>();
            let _ = std::thread::Builder::new().name("deliver".into()).spawn(move || {
                let mut injector = Injector::default();
                for (text, type_text) in rx {
                    report_delivery(injector.deliver(&text, type_text));
                }
            });
            tx
        });
        let _ = tx.send((text, type_text));
    }
    #[cfg(target_os = "macos")]
    {
        let _ = slint::invoke_from_event_loop(move || {
            let result = UI.with(|ui| ui.borrow_mut().injector.deliver(&text, type_text));
            report_delivery(result);
        });
    }
}

pub(super) fn report_delivery(result: Result<Delivered, String>) {
    match result {
        Ok(Delivered::Typed) => {}
        // No pop-ups: the text is in the History page, and the log has the reason.
        Ok(Delivered::Clipboard) => eprintln!("voicio: could not type; the text is on the clipboard"),
        Err(e) => eprintln!("voicio: could not insert the text: {e}"),
    }
}

pub(super) fn notify(summary: &str, body: &str) {
    #[cfg(target_os = "linux")]
    crate::dbus::notify(summary, body);
    #[cfg(not(target_os = "linux"))]
    eprintln!("voicio: {summary}: {body}");
}
