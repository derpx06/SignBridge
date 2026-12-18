//! OPTIONAL cloud speech-to-text (bring your own key). Off by default; offline stays the default
//! engine and the automatic fallback: every failure is an `Err`, so the caller keeps the local result.
//! The providers and their request shapes come from the shared registry `providers/cloud-stt.json`
//! (the same file Android and Chrome use); this file implements its five request styles.
//! Keys live in a 0600 file under the config dir (never in config.toml, never in a URL, never logged).
#![allow(dead_code)] // registry fields read only by tests or docs (`docs`, `notes`, `Excluded.id/reason`); `disclosure` is now used

use serde::Deserialize;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    fmt,
    io::Write,
    path::PathBuf,
    sync::{atomic::{AtomicBool, Ordering}, OnceLock},
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq)]
pub enum CloudError {
    NoKey,
    /// Azure needs the region (or resource host) of the user's Speech resource.
    NeedsRegion,
    Offline,
    Cancelled,
    KeyRejected,
    NoCredit,
    RateLimited,
    TooLong,
    BadAudio,
    Server(u16),
    BadResponse,
    /// The reply had no transcript (silence, or an LLM that answered with something else).
    NoText,
    Unsupported,
    /// Custom server: the address is empty, malformed, or plain http to a public host.
    BadUrl,
    /// Custom server: HTTP 404/405, no transcription endpoint at that address or an unknown model.
    NotFound,
}

/// The same texts on Android (`CloudErrorKind`) and Chrome (`CLOUD_ERROR_TEXT`).
impl fmt::Display for CloudError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NoKey => f.write_str("No API key is saved for this provider."),
            Self::NeedsRegion => f.write_str("Enter the region (for example westeurope) or the resource host of your Azure Speech resource."),
            Self::Offline => f.write_str("Could not reach the provider (offline or timed out)."),
            Self::Cancelled => f.write_str("Cancelled."),
            Self::KeyRejected => f.write_str("The provider rejected this API key."),
            Self::NoCredit => f.write_str("This account is out of credit or quota."),
            Self::RateLimited => f.write_str("Rate limited by the provider; try again shortly."),
            Self::TooLong => f.write_str("This recording is too long for the provider."),
            Self::BadAudio => f.write_str("The provider could not process the audio."),
            Self::Server(c) => write!(f, "The provider is having problems (HTTP {c})."),
            Self::BadResponse => f.write_str("The provider sent a reply Voicio could not read."),
            Self::NoText => f.write_str("The provider returned no transcript."),
            Self::Unsupported => f.write_str("This provider is not supported."),
            Self::BadUrl => f.write_str("The server address is missing or not allowed (use https://, or http:// only for your own computer or network)."),
            Self::NotFound => f.write_str("The server has no transcription endpoint at that address, or does not know that model (HTTP 404). Check the address and the model name."),
        }
    }
}
impl std::error::Error for CloudError {}

mod registry;
pub use self::registry::*;
mod rules;
pub use self::rules::*;
mod styles;
pub use self::styles::*;
mod live;
pub use self::live::*;
mod keys;
pub use self::keys::*;
mod custom;
pub use self::custom::*;

// ---- public entry points ---------------------------------------------------------------------------

/// Mono PCM at `rate` to 16 kHz (box filter: the mean of each output sample's span, a cheap low-pass).
/// ponytail: not a polyphase resampler; fine for speech recognition, replace if accuracy ever matters here.
pub fn resample_16k(pcm: &[f32], rate: u32) -> Vec<f32> {
    if rate == 16_000 || rate == 0 {
        return pcm.to_vec();
    }
    let ratio = rate as f64 / 16_000.0;
    let n = (pcm.len() as f64 / ratio).floor() as usize;
    (0..n)
        .map(|i| {
            let a = (i as f64 * ratio) as usize;
            let b = (((i + 1) as f64 * ratio) as usize).clamp(a + 1, pcm.len());
            pcm[a..b].iter().sum::<f32>() / (b - a) as f32
        })
        .collect()
}

/// One transcription with `key`. `model` "" = the provider's default. `cancel` stops it between
/// requests, polls and retry waits (the agent ignores a late answer anyway). Longer than the provider's
/// per-request cap: split at quiet points, sent in order, texts joined.
pub fn transcribe(id: &str, key: &str, model: &str, region: &str, pcm16k: &[f32], language: Option<&str>, cancel: &AtomicBool) -> Result<String, CloudError> {
    if id == CUSTOM {
        return custom::transcribe(key, model, region, pcm16k, language, cancel); // `region` is the server address here
    }
    let p = provider(id).ok_or(CloudError::Unsupported)?;
    Call::new(p, key.trim(), p.model(model), region.trim(), None, cancel).run(pcm16k, language)
}

/// For the agent: the saved key, the transcription, a friendly error text (never containing the key).
pub fn transcribe_saved(id: &str, model: &str, region: &str, pcm16k: &[f32], language: Option<&str>, cancel: &AtomicBool) -> Result<String, String> {
    let key = load_key(id).ok_or_else(|| CloudError::NoKey.to_string())?;
    let custom_url = (id == CUSTOM).then(|| crate::config::Config::load().cloud_custom_url);
    transcribe(id, &key, model, custom_url.as_deref().unwrap_or(region), pcm16k, language, cancel).map_err(|e| e.to_string())
}

/// Sends 1 s of silence; Ok means the key works. A provider that accepts the key but not the silent
/// audio (400/422), or answers without text, still counts as a working key.
pub fn test_key(id: &str, key: &str, model: &str, region: &str) -> Result<(), CloudError> {
    match transcribe(id, key, model, region, &vec![0.0; 16_000], None, &AtomicBool::new(false)) {
        Ok(_) | Err(CloudError::BadResponse | CloudError::BadAudio | CloudError::NoText) => Ok(()),
        Err(e) => Err(e),
    }
}

/// 16 kHz mono 16-bit PCM WAV, in memory.
pub fn encode_wav(pcm: &[f32]) -> Vec<u8> {
    let data = (pcm.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + data as usize);
    w.extend(b"RIFF");
    w.extend((36 + data).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes()); // PCM
    w.extend(1u16.to_le_bytes()); // mono
    w.extend(16_000u32.to_le_bytes());
    w.extend(32_000u32.to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend(data.to_le_bytes());
    for s in pcm {
        w.extend(((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    w
}

/// LLM transcribers (Gemini, OpenRouter) sometimes wrap the text: drop a code fence, a
/// "Here is the transcript:" preamble and surrounding quotes. Same rules on Android and Chrome.
pub fn tidy(s: &str) -> String {
    let mut t = s.trim();
    if let Some(rest) = t.strip_prefix("```") {
        t = rest.split_once('\n').map_or("", |(_, body)| body).trim_end();
        t = t.strip_suffix("```").unwrap_or(t).trim();
    }
    if let Some(i) = t.find(':').filter(|&i| i < 80) {
        let head = t[..i].to_lowercase();
        if !head.contains('\n') && (head.contains("transcri") || head.starts_with("here is") || head.starts_with("here's")) {
            t = t[i + 1..].trim();
        }
    }
    for (a, b) in [("\"", "\""), ("\u{201c}", "\u{201d}")] {
        if t.len() >= a.len() + b.len() && t.starts_with(a) && t.ends_with(b) {
            t = t[a.len()..t.len() - b.len()].trim();
            break;
        }
    }
    t.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{Read, Write}, net::TcpListener};

    /// Mock server answering one connection per reply, in order: (base_url, handle yielding the raw requests).
    fn mock(replies: Vec<(u16, String, &'static str)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for (status, reply, extra) in replies {
                let (mut c, _) = l.accept().unwrap();
                let mut buf = Vec::new();
                let mut tmp = [0u8; 8192];
                loop {
                    let n = c.read(&mut tmp).unwrap();
                    buf.extend(&tmp[..n]);
                    let s = String::from_utf8_lossy(&buf).to_lowercase();
                    if let Some(i) = s.find("\r\n\r\n") {
                        let cl = s.lines().find_map(|l| l.strip_prefix("content-length: ")).map_or(0, |v| v.trim().parse::<usize>().unwrap());
                        if buf.len() >= i + 4 + cl { break; }
                    }
                    if n == 0 { break; }
                }
                let _ = write!(c, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
                seen.push(String::from_utf8_lossy(&buf).into_owned());
            }
            seen
        });
        (base, h)
    }

    fn run_with(id: &str, model: &str, region: &str, replies: &[(u16, &str)], lang: Option<&str>) -> (Result<String, CloudError>, Vec<String>) {
        let (base, h) = mock(replies.iter().map(|(s, r)| (*s, r.to_string(), "")).collect());
        let p = provider(id).unwrap();
        let cancel = AtomicBool::new(false);
        let r = Call::new(p, "SECRET", p.model(model), region, Some(&base), &cancel).run(&[0.1; 16_000], lang);
        let seen = h.join().unwrap();
        for req in &seen {
            let first = req.lines().next().unwrap_or("");
            assert!(!first.contains("SECRET"), "{id}: key in the URL: {first}");
        }
        (r, seen)
    }

    fn run(id: &str, reply: &str, lang: Option<&str>) -> (Result<String, CloudError>, String) {
        let (r, mut seen) = run_with(id, "", "", &[(200, reply)], lang);
        (r, seen.remove(0))
    }

    #[test]
    fn registry_parses_and_every_provider_is_usable() {
        assert_eq!(providers().len(), 16, "15 providers, Lemonfox twice (EU)");
        assert_eq!(excluded().len(), 6);
        for p in providers() {
            assert!(p.models.contains(&p.default_model), "{}", p.id);
            assert!(key_path(&p.id).is_some(), "{}: ids must be plain for the key file", p.id);
            assert!(!p.name.is_empty() && !p.maker.is_empty() && !p.price_note.is_empty() && !p.speed_note.is_empty());
            assert!(p.text.starts_with('/'), "{}", p.id);
            match p.style {
                Style::Multipart => assert!(!p.file_field.is_empty() && !p.url.is_empty()),
                Style::Raw | Style::JsonAudio => assert!(!p.url.is_empty()),
                Style::UploadPoll => assert!(p.upload.is_some() && p.create.is_some() && p.status.is_some()),
            }
            assert!(p.disclosure("westeurope").contains(&p.maker));
        }
        assert_eq!(provider("azure").unwrap().host_for("westeurope"), "westeurope.api.cognitive.microsoft.com");
        assert_eq!(provider("azure").unwrap().host_for("me.cognitiveservices.azure.com"), "me.cognitiveservices.azure.com");
        assert!(provider("nope").is_none());
    }

    #[test]
    fn resampling_to_16k_keeps_duration_and_level() {
        let pcm = vec![0.5f32; 48_000];
        let out = resample_16k(&pcm, 48_000);
        assert_eq!(out.len(), 16_000);
        assert!(out.iter().all(|s| (s - 0.5).abs() < 1e-6));
        assert_eq!(resample_16k(&pcm, 16_000).len(), 48_000);
        assert_eq!(resample_16k(&[], 44_100).len(), 0);
    }

    #[test]
    fn wav_header_and_samples() {
        let w = encode_wav(&[0.0, 1.0, -1.0, 2.0]);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()), 36 + 8);
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 16_000);
        assert_eq!(u16::from_le_bytes(w[34..36].try_into().unwrap()), 16);
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 8);
        let s: Vec<i16> = w[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(s, [0, 32767, -32767, 32767]);
    }

    #[test]
    fn multipart_openai_compatible() {
        for (id, path) in [("groq", "POST /openai/v1/audio/transcriptions "), ("openai", "POST /v1/audio/transcriptions "), ("mistral", "POST /v1/audio/transcriptions "), ("together", "POST /v1/audio/transcriptions ")] {
            let (r, req) = run(id, r#"{"text":" hello world ","languages":["en"]}"#, Some("hi"));
            assert_eq!(r.unwrap(), "hello world", "{id}");
            assert!(req.starts_with(path), "{id}: {req}");
            let low = req.to_lowercase();
            assert!(low.contains("authorization: bearer secret") && low.contains("multipart/form-data; boundary="), "{id}");
            assert!(req.contains("name=\"file\"; filename=\"audio.wav\"") && req.contains("name=\"language\"\r\n\r\nhi\r\n"), "{id}");
        }
        let (_, req) = run("together", r#"{"text":"x"}"#, None);
        assert!(req.contains("name=\"language\"\r\n\r\nauto\r\n") && req.contains("openai/whisper-large-v3"));
        let (_, req) = run("lemonfox", r#"{"text":"x"}"#, None);
        assert!(!req.contains("name=\"model\"") && !req.contains("name=\"language\""));
    }

    #[test]
    fn multipart_variants() {
        let (r, req) = run("elevenlabs", r#"{"language_code":"eng","text":"hi there","words":[]}"#, None);
        assert_eq!(r.unwrap(), "hi there");
        assert!(req.starts_with("POST /v1/speech-to-text ") && req.to_lowercase().contains("xi-api-key: secret"));
        assert!(req.contains(&format!("name=\"model_id\"\r\n\r\n{}\r\n", provider("elevenlabs").unwrap().default_model)) && !req.contains("language_code"));

        let (r, req) = run("cartesia", r#"{"type":"transcript","text":"ink"}"#, Some("de"));
        assert_eq!(r.unwrap(), "ink");
        assert!(req.starts_with("POST /stt ") && req.to_lowercase().contains("cartesia-version: 2026-08-14") && req.contains("ink-whisper"));

        let (r, req) = run("sarvam", r#"{"request_id":"x","transcript":"namaste","language_code":"hi-IN"}"#, Some("hi"));
        assert_eq!(r.unwrap(), "namaste");
        assert!(req.starts_with("POST /speech-to-text ") && req.to_lowercase().contains("api-subscription-key: secret"));
        assert!(req.contains("saaras:v4") && req.contains("\r\nhi-IN\r\n"));
        let (_, req) = run("sarvam", r#"{"transcript":"x"}"#, None);
        assert!(req.contains("\r\nunknown\r\n"));

        let (r, mut seen) = run_with("azure", "", "westeurope", &[(200, r#"{"durationMilliseconds":900,"combinedPhrases":[{"text":"Hallo Welt."}],"phrases":[]}"#)], Some("de"));
        assert_eq!(r.unwrap(), "Hallo Welt.");
        let req = seen.remove(0);
        assert!(req.starts_with("POST /speechtotext/transcriptions:transcribe?api-version=2025-10-15 "), "{req}");
        assert!(req.to_lowercase().contains("ocp-apim-subscription-key: secret") && req.contains("name=\"audio\"; filename=") && req.contains("{\"locales\":[\"de-DE\"]}"));
        let (r, _) = run_with("azure", "", "", &[], None);
        assert_eq!(r, Err(CloudError::NeedsRegion));
        let (r, _) = run_with("azure", "", "evil.com/x?", &[], None);
        assert_eq!(r, Err(CloudError::NeedsRegion));

        let (r, mut seen) = run_with("speechmatics", "", "", &[(201, r#"{"id":"j1","status":"done","txt":"from the job\n"}"#)], None);
        assert_eq!(r.unwrap(), "from the job");
        let req = seen.remove(0);
        assert!(req.starts_with("POST /v2/jobs?format=txt&wait=25 "), "{req}");
        assert!(req.contains("name=\"data_file\"; filename=") && req.contains(r#""language":"auto","operating_point":"enhanced""#));
        assert_eq!(run_with("speechmatics", "", "", &[(201, r#"{"id":"j1","status":"created"}"#)], None).0, Err(CloudError::BadResponse));
    }

    #[test]
    fn raw_body_deepgram() {
        let (r, req) = run("deepgram", r#"{"results":{"channels":[{"alternatives":[{"transcript":"good morning","confidence":0.99}]}]}}"#, Some("en"));
        assert_eq!(r.unwrap(), "good morning");
        assert!(req.starts_with("POST /v1/listen?model=nova-3&smart_format=true&language=en "), "{req}");
        let low = req.to_lowercase();
        assert!(low.contains("authorization: token secret") && low.contains("content-type: audio/wav"));
        assert!(req.contains("RIFF") && !req.contains("multipart"));
        let (_, req) = run("deepgram", r#"{"results":{"channels":[{"alternatives":[{"transcript":""}]}]}}"#, None);
        assert!(req.contains("&language=multi "));
    }

    #[test]
    fn json_audio_gemini_and_openrouter() {
        let (r, mut seen) = run_with("gemini", "gemini-3.8-flash", "", &[(200, r#"{"candidates":[{"content":{"parts":[{"text":"Here is the transcript: \"Call me at five.\"\n"}]}}]}"#)], Some("en"));
        assert_eq!(r.unwrap(), "Call me at five.");
        let req = seen.remove(0);
        assert!(req.starts_with("POST /v1beta/models/gemini-3.8-flash:generateContent "), "{req}");
        assert!(req.to_lowercase().contains("x-goog-api-key: secret"));
        let body: serde_json::Value = serde_json::from_str(req.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["generationConfig"]["temperature"], 0);
        assert_eq!(body["contents"][0]["parts"][1]["inlineData"]["mimeType"], "audio/wav");
        assert!(body["contents"][0]["parts"][1]["inlineData"]["data"].as_str().unwrap().starts_with("UklGR")); // "RIFF"
        assert!(body["contents"][0]["parts"][0]["text"].as_str().unwrap().contains("verbatim") && body["contents"][0]["parts"][0]["text"].as_str().unwrap().contains("code en"));

        let (r, mut seen) = run_with("openrouter", "", "", &[(200, r#"{"choices":[{"message":{"role":"assistant","content":"```\nsee you soon\n```"}}]}"#)], None);
        assert_eq!(r.unwrap(), "see you soon");
        let req = seen.remove(0);
        assert!(req.starts_with("POST /api/v1/chat/completions ") && req.to_lowercase().contains("authorization: bearer secret"));
        let body: serde_json::Value = serde_json::from_str(req.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["model"], provider("openrouter").unwrap().default_model.as_str());
        assert_eq!(body["messages"][0]["content"][1]["input_audio"]["format"], "wav");
    }

    #[test]
    fn tidy_strips_wrappers_only() {
        assert_eq!(tidy("  \"Hello.\" "), "Hello.");
        assert_eq!(tidy("Transcription: hi there"), "hi there");
        assert_eq!(tidy("Sure, here's the transcript:\n“Ok.”"), "Ok.");
        assert_eq!(tidy("```text\nabc\n```"), "abc");
        assert_eq!(tidy("Note: buy milk"), "Note: buy milk");
        assert_eq!(tidy("He said \"no\" twice"), "He said \"no\" twice");
    }

    #[test]
    fn upload_and_poll_assemblyai() {
        let (r, seen) = run_with("assemblyai", "", "", &[
            (200, r#"{"upload_url":"https://cdn.example/u1"}"#),
            (200, r#"{"id":"t1","status":"queued"}"#),
            (200, r#"{"id":"t1","status":"processing","text":null}"#),
            (200, r#"{"id":"t1","status":"completed","text":" done text "}"#),
        ], Some("en"));
        assert_eq!(r.unwrap(), "done text");
        assert!(seen[0].starts_with("POST /v2/upload ") && seen[0].to_lowercase().contains("authorization: secret") && seen[0].contains("RIFF"));
        assert!(seen[1].starts_with("POST /v2/transcript "));
        let body: serde_json::Value = serde_json::from_str(seen[1].split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body, serde_json::json!({"audio_url":"https://cdn.example/u1","speech_models":[provider("assemblyai").unwrap().default_model, "universal-2"],"language_code":"en"}));
        assert!(seen[2].starts_with("GET /v2/transcript/t1 ") && seen[3].starts_with("GET /v2/transcript/t1 "));
        let (r, _) = run_with("assemblyai", "", "", &[(200, r#"{"upload_url":"u"}"#), (200, r#"{"id":"t1"}"#), (200, r#"{"status":"error","error":"bad audio"}"#)], None);
        assert_eq!(r, Err(CloudError::BadAudio));
    }

    #[test]
    fn upload_and_poll_soniox_cleans_up() {
        let (r, seen) = run_with("soniox", "", "", &[
            (201, r#"{"id":"f-1","filename":"audio.wav"}"#),
            (201, r#"{"id":"tr-1","status":"queued"}"#),
            (200, r#"{"id":"tr-1","status":"completed"}"#),
            (200, r#"{"id":"tr-1","text":"soniox text","tokens":[]}"#),
            (204, ""),
            (204, ""),
        ], Some("fr"));
        assert_eq!(r.unwrap(), "soniox text");
        assert!(seen[0].starts_with("POST /v1/files ") && seen[0].contains("name=\"file\"; filename=") && seen[0].to_lowercase().contains("authorization: bearer secret"));
        let body: serde_json::Value = serde_json::from_str(seen[1].split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body, serde_json::json!({"file_id":"f-1","model":"stt-async-v6","language_hints":["fr"]}));
        assert!(seen[2].starts_with("GET /v1/transcriptions/tr-1 ") && seen[3].starts_with("GET /v1/transcriptions/tr-1/transcript "));
        assert!(seen[4].starts_with("DELETE /v1/transcriptions/tr-1 ") && seen[5].starts_with("DELETE /v1/files/f-1 "));
    }

    #[test]
    fn errors_map_and_never_leak_key() {
        for (status, want) in [(401, CloudError::KeyRejected), (403, CloudError::KeyRejected), (402, CloudError::NoCredit), (400, CloudError::BadAudio)] {
            let (r, seen) = run_with("groq", "", "", &[(status, "{}")], None);
            assert_eq!((r, seen.len()), (Err(want), 1), "{status}: never retried");
        }
        // rate limits and server errors are retried once, then reported
        for (status, want) in [(429, CloudError::RateLimited), (503, CloudError::Server(503))] {
            let (r, seen) = run_with("groq", "", "", &[(status, "{}"), (status, "{}")], None);
            assert_eq!((r, seen.len()), (Err(want), 2));
        }
        assert_eq!(run("groq", "not json", None).0, Err(CloudError::BadResponse));
        // closed port => offline, and the message never carries the key
        let cancel = AtomicBool::new(false);
        let p = provider("groq").unwrap();
        let e = Call::new(p, "SECRET", p.model(""), "", Some("http://127.0.0.1:1"), &cancel).run(&[0.0; 160], None).unwrap_err();
        assert_eq!(e, CloudError::Offline);
        assert!(!e.to_string().contains("SECRET"));
        assert_eq!(transcribe("groq", "", "", "", &[0.0], None, &cancel), Err(CloudError::NoKey));
        assert_eq!(transcribe("nope", "k", "", "", &[0.0], None, &cancel), Err(CloudError::Unsupported));
        assert!(key_path("../x").is_none() && key_path("").is_none());
    }

    #[test]
    fn contract_cases_from_the_docs() {
        let doc: serde_json::Value = serde_json::from_str(include_str!("../../../../../providers/tests/contract.json")).unwrap();
        let cases = doc["cases"].as_array().unwrap();
        assert_eq!(cases.len(), providers().len(), "one contract case per provider");
        for c in cases {
            let id = c["provider"].as_str().unwrap();
            let replies: Vec<(u16, String, &str)> = c["replies"].as_array().unwrap().iter().map(|r| (r[0].as_u64().unwrap() as u16, r[1].as_str().map_or_else(|| r[1].to_string(), str::to_string), "")).collect();
            let (base, h) = mock(replies);
            let p = provider(id).unwrap();
            let cancel = AtomicBool::new(false);
            let got = Call::new(p, "SECRET", p.model(""), c["region"].as_str().unwrap_or(""), Some(&base), &cancel).run(&[0.1; 16_000], c["lang"].as_str());
            let seen = h.join().unwrap();
            assert_eq!(got.as_deref(), Ok(c["text"].as_str().unwrap()), "{id}");
            let want = c["requests"].as_array().unwrap();
            assert_eq!(seen.len(), want.len(), "{id}: request count");
            for (req, w) in seen.iter().zip(want) {
                let (head, body) = req.split_once("\r\n\r\n").unwrap();
                let line = head.lines().next().unwrap();
                let target = line.split(' ').nth(1).unwrap();
                let (path, query) = target.split_once('?').unwrap_or((target, ""));
                assert!(line.starts_with(&format!("{} ", w["method"].as_str().unwrap())) && path == w["path"].as_str().unwrap(), "{id}: {line}");
                assert!(!line.contains("SECRET"), "{id}: key in the URL");
                let hdr = w["header"].as_array().unwrap();
                let want_h = format!("{}: {}", hdr[0].as_str().unwrap(), hdr[1].as_str().unwrap().replace("KEY", "SECRET")).to_lowercase();
                assert!(head.to_lowercase().lines().any(|l| l == want_h), "{id}: missing {want_h}");
                for (k, v) in w["query"].as_object().into_iter().flatten() {
                    assert!(query.split('&').any(|kv| kv == format!("{k}={}", enc(v.as_str().unwrap()))), "{id}: query {k} in {query}");
                }
                for (k, v) in w["form"].as_object().into_iter().flatten() {
                    match v.as_str() {
                        Some(v) => assert!(body.contains(&format!("name=\"{k}\"\r\n\r\n{v}\r\n")), "{id}: form {k}={v}"),
                        None => assert!(body.contains(&format!("name=\"{k}\"")), "{id}: form {k}"),
                    }
                }
                if let Some(json) = w["json"].as_object() {
                    let sent: serde_json::Value = serde_json::from_str(body).unwrap();
                    for (k, v) in json {
                        assert_eq!(&sent[k], v, "{id}: json {k}");
                    }
                }
                if let Some(ct) = w["raw"].as_str() {
                    assert!(head.to_lowercase().contains(&format!("content-type: {ct}")) && body.starts_with("RIFF"), "{id}: raw body");
                }
            }
        }
    }

    #[test]
    fn shared_rules() {
        // errors
        assert_eq!(classify(429, r#"{"error":{"type":"insufficient_quota"}}"#), CloudError::NoCredit);
        assert_eq!(classify(429, r#"{"error":{"code":"rate_limit_exceeded"}}"#), CloudError::RateLimited);
        assert_eq!(classify(400, r#"{"error":{"status":"INVALID_ARGUMENT","details":[{"reason":"API_KEY_INVALID"}]}}"#), CloudError::KeyRejected);
        assert_eq!(classify(401, r#"{"detail":{"status":"quota_exceeded"}}"#), CloudError::NoCredit);
        assert_eq!(classify(422, "{}"), CloudError::BadAudio);
        assert_eq!(classify(498, ""), CloudError::Server(498));
        // retries
        assert_eq!(retry_after(&CloudError::RateLimited, Some("3")), Some(Duration::from_secs(3)));
        assert_eq!(retry_after(&CloudError::RateLimited, Some("60")), None);
        assert!(retry_after(&CloudError::Server(503), None).is_some_and(|d| (500..1500).contains(&(d.as_millis() as u64))));
        assert_eq!(retry_after(&CloudError::KeyRejected, Some("1")), None);
        assert_eq!(timeout_for(16_000 * 60), Duration::from_secs(150));
        // Azure hosts
        let t = "{region}.api.cognitive.microsoft.com";
        assert_eq!(azure_host(" WestEurope ", t).as_deref(), Some("westeurope.api.cognitive.microsoft.com"));
        assert_eq!(azure_host("https://my-res.cognitiveservices.azure.com/", t).as_deref(), Some("my-res.cognitiveservices.azure.com"));
        for bad in ["", "evil.com", "x.cognitiveservices.azure.com.evil.com", "a/b", "me.cognitiveservices.azure.com:444", "-x"] {
            assert_eq!(azure_host(bad, t), None, "{bad}");
        }
        // LLM answers that are not transcripts
        assert_eq!(transcript_only("I'm sorry, but I can't transcribe this audio."), "");
        assert_eq!(transcript_only("[silence]"), "");
        assert_eq!(transcript_only("There is no speech in the audio."), "");
        assert_eq!(transcript_only("I'm sorry I can't make it tonight."), "I'm sorry I can't make it tonight.");
        assert_eq!(transcript_only("Here is the transcript: \"Call me.\""), "Call me.");
    }

    #[test]
    fn long_audio_splits_at_the_quietest_point_and_joins() {
        // 50 s of tone with a quiet gap at 22-22.2 s; Sarvam caps a request at 29 s
        let mut pcm = vec![0.3f32; 50 * 16_000];
        pcm[22 * 16_000..22 * 16_000 + 3_200].fill(0.0);
        let parts = split(&pcm, 29 * 16_000);
        assert_eq!(parts.len(), 2);
        assert!((22 * 16_000..22 * 16_000 + 3_200).contains(&parts[0].end), "{parts:?}");
        assert_eq!(parts[1].end, pcm.len());
        assert_eq!(split(&pcm[..16_000], 29 * 16_000), vec![0..16_000]);
        let parts = split(&vec![0.1; 100 * 16_000], 29 * 16_000);
        assert!(parts.iter().all(|r| r.len() <= 29 * 16_000) && parts.len() == 4, "{parts:?}");

        let (base, h) = mock(vec![(200, r#"{"transcript":"one"}"#.into(), ""), (200, r#"{"transcript":" two "}"#.into(), "")]);
        let p = provider("sarvam").unwrap();
        let cancel = AtomicBool::new(false);
        let r = Call::new(p, "k", p.model(""), "", Some(&base), &cancel).run(&pcm, Some("en"));
        assert_eq!(r.unwrap(), "one two");
        assert_eq!(h.join().unwrap().len(), 2);
    }

    #[test]
    fn retry_after_is_respected_and_cancel_stops() {
        let (base, h) = mock(vec![(429, "{}".into(), "Retry-After: 0\r\n"), (200, r#"{"text":"ok"}"#.into(), "")]);
        let p = provider("groq").unwrap();
        let cancel = AtomicBool::new(false);
        assert_eq!(Call::new(p, "k", p.model(""), "", Some(&base), &cancel).run(&[0.1; 16_000], None).unwrap(), "ok");
        assert_eq!(h.join().unwrap().len(), 2);
        let (base, h) = mock(vec![(429, "{}".into(), "Retry-After: 120\r\n")]);
        assert_eq!(Call::new(p, "k", p.model(""), "", Some(&base), &cancel).run(&[0.1; 16_000], None), Err(CloudError::RateLimited));
        assert_eq!(h.join().unwrap().len(), 1, "a long Retry-After is not waited for");
        cancel.store(true, Ordering::Relaxed);
        assert_eq!(transcribe("groq", "k", "", "", &[0.1; 16_000], None, &cancel), Err(CloudError::Cancelled));
        // LLM refusal -> no text (the caller keeps the on-device text)
        let (r, _) = run_with("gemini", "", "", &[(200, r#"{"candidates":[{"content":{"parts":[{"text":"I'm sorry, I cannot transcribe this audio."}]}}]}"#)], None);
        assert_eq!(r, Err(CloudError::NoText));
    }

    fn feed(id: &str, msgs: &[&str]) -> LiveState {
        let live = provider(id).unwrap().live.as_ref().unwrap();
        let mut st = LiveState { ready: true, ..LiveState::default() };
        for m in msgs {
            st.on(live, m);
        }
        st
    }

    #[test]
    fn live_messages_follow_each_providers_rules() {
        let live = |id: &str| provider(id).unwrap().live.as_ref().unwrap();
        let st = feed("deepgram", &[r#"{"type":"Results","is_final":true,"channel":{"alternatives":[{"transcript":"yeah so my"}]}}"#, r#"{"type":"Results","is_final":false,"channel":{"alternatives":[{"transcript":"credit card"}]}}"#]);
        assert_eq!(st.text(live("deepgram")), "yeah so my credit card");
        let st = feed("assemblyai", &[r#"{"type":"Turn","end_of_turn":false,"transcript":"my number is five"}"#, r#"{"type":"Turn","end_of_turn":true,"transcript":"My number is 555-0134."}"#, r#"{"type":"Turn","end_of_turn":false,"transcript":"thanks"}"#]);
        assert_eq!(st.text(live("assemblyai")), "My number is 555-0134. thanks");
        let st = feed("soniox", &[r#"{"tokens":[{"text":"How","is_final":true},{"text":"'re","is_final":false}]}"#, r#"{"tokens":[{"text":"'re","is_final":true},{"text":" you","is_final":true},{"text":"<fin>","is_final":true}]}"#, r#"{"tokens":[],"finished":true}"#]);
        assert_eq!((st.text(live("soniox")).as_str(), st.done), ("How're you", true));
        let st = feed("mistral", &[r#"{"type":"transcription.text.delta","text":"Hel"}"#, r#"{"type":"transcription.text.delta","text":"lo there"}"#]);
        assert_eq!(st.text(live("mistral")), "Hello there");
        let st = feed("mistral", &[r#"{"type":"transcription.done","text":"Hello there."}"#]);
        assert_eq!((st.text(live("mistral")).as_str(), st.done), ("Hello there.", true));
        let mut st = feed("openai", &[r#"{"type":"conversation.item.input_audio_transcription.delta","item_id":"item_003","delta":"Hello,"}"#]);
        assert_eq!(st.text(live("openai")), "Hello,");
        st.end_sent = true;
        st.on(live("openai"), r#"{"type":"conversation.item.input_audio_transcription.completed","item_id":"item_003","transcript":"Hello, how are you?"}"#);
        assert_eq!((st.text(live("openai")).as_str(), st.done), ("Hello, how are you?", true));
        let st = feed("speechmatics", &[r#"{"message":"AddTranscript","metadata":{"transcript":"Hello world."}}"#, r#"{"message":"AddPartialTranscript","metadata":{"transcript":"how"}}"#, r#"{"message":"EndOfTranscript"}"#]);
        assert_eq!((st.text(live("speechmatics")).as_str(), st.done), ("Hello world. how", true));
        let st = feed("cartesia", &[r#"{"type":"transcript","is_final":true,"text":"How are"}"#, r#"{"type":"transcript","is_final":true,"text":" you doing today?"}"#, r#"{"type":"done"}"#]);
        assert_eq!((st.text(live("cartesia")).as_str(), st.done), ("How are you doing today?", true));
        let st = feed("elevenlabs", &[r#"{"message_type":"auth_error","error":"Invalid API key"}"#]);
        assert_eq!(classify_live(st.error.as_deref().unwrap()), CloudError::KeyRejected);
        assert!(providers().iter().filter(|p| p.live_supported()).count() >= 8);
        // live models: mapped counterpart, same id, or the live default; every one is a live model
        assert_eq!(live("elevenlabs").model_for("scribe_v3"), "scribe_v3_live");
        assert_eq!(live("openai").model_for("gpt-transcribe"), "gpt-live-transcribe");
        assert_eq!(live("deepgram").model_for("nova-3"), "nova-3");
        assert_eq!(live("soniox").model_for("stt-async-v6"), "stt-rt-v6");
        assert_eq!(live("assemblyai").model_for(""), "universal-3-6-pro");
        for p in providers().iter().filter(|p| p.live_supported()) {
            let l = p.live.as_ref().unwrap();
            assert!(l.models.contains(&l.default_model), "{}", p.id);
            for m in p.models.iter().chain(l.map.values()) {
                assert!(l.models.iter().any(|x| x == l.model_for(m)), "{}: {m}", p.id);
            }
        }
        assert_eq!(resample_from_16k(&[0.0, 1.0], 24_000).len(), 3);
    }

    /// A fake streaming provider: checks the handshake, collects the audio, answers like Deepgram.
    #[test]
    fn live_stream_end_to_end_against_a_fake_server() {
        use tungstenite::Message;
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("ws://{}", l.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (c, _) = l.accept().unwrap();
            let mut seen = String::new();
            let mut ws = tungstenite::accept_hdr(c, |req: &tungstenite::handshake::server::Request, resp| {
                seen = format!("{} auth={:?}", req.uri(), req.headers().get("authorization"));
                Ok(resp)
            }).unwrap();
            let (mut bytes, mut frames) = (0, 0);
            ws.send(Message::Text(r#"{"type":"Results","is_final":false,"channel":{"alternatives":[{"transcript":"hel"}]}}"#.into())).unwrap();
            loop {
                match ws.read().unwrap() {
                    Message::Binary(b) => { bytes += b.len(); frames += 1; }
                    Message::Text(t) => {
                        assert_eq!(t.as_str(), r#"{"type":"CloseStream"}"#);
                        ws.send(Message::Text(r#"{"type":"Results","is_final":true,"channel":{"alternatives":[{"transcript":"hello world"}]}}"#.into())).unwrap();
                        ws.send(Message::Text(r#"{"type":"Metadata"}"#.into())).unwrap();
                        break;
                    }
                    _ => {}
                }
            }
            let _ = ws.close(None);
            (seen, bytes, frames)
        });
        let (tx, rx) = std::sync::mpsc::channel();
        for _ in 0..10 {
            tx.send(vec![0.1f32; 1_600]).unwrap(); // 1 s in 100 ms chunks
        }
        drop(tx);
        let cancel = AtomicBool::new(false);
        let mut shown = Vec::new();
        let r = live_run(provider("deepgram").unwrap(), "SECRET", "", "", Some("en"), Some(&base), rx, &cancel, |t| shown.push(t.to_string()));
        assert_eq!(r.map_err(|f| f.1).unwrap(), "hello world");
        assert!(shown.contains(&"hel".to_string()));
        let (seen, bytes, frames) = server.join().unwrap();
        assert!(seen.starts_with("/v1/listen?") && seen.contains("model=nova-3") && seen.contains("encoding=linear16") && seen.contains("sample_rate=16000") && seen.contains("language=en"), "{seen}");
        assert!(seen.contains("auth=Some(\"Token SECRET\")") && !seen.split(' ').next().unwrap().contains("SECRET"), "{seen}");
        assert_eq!((bytes, frames), (32_000, 10));
    }

    /// Speechmatics: no audio before RecognitionStarted; EndOfStream carries the number of frames sent.
    #[test]
    fn live_waits_for_ready_and_counts_frames() {
        use tungstenite::Message;
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("ws://{}", l.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut ws = tungstenite::accept(l.accept().unwrap().0).unwrap();
            let start = ws.read().unwrap().into_text().unwrap().to_string();
            std::thread::sleep(Duration::from_millis(150));
            assert!(ws.can_read());
            ws.send(Message::Text(r#"{"message":"RecognitionStarted"}"#.into())).unwrap();
            let mut frames = 0;
            let end = loop {
                match ws.read().unwrap() {
                    Message::Binary(_) => frames += 1,
                    Message::Text(t) => break t.to_string(),
                    _ => {}
                }
            };
            ws.send(Message::Text(r#"{"message":"AddTranscript","metadata":{"transcript":"Hello world."}}"#.into())).unwrap();
            ws.send(Message::Text(r#"{"message":"EndOfTranscript"}"#.into())).unwrap();
            (start, frames, end)
        });
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(vec![0.1f32; 4_000]).unwrap();
        drop(tx);
        let cancel = AtomicBool::new(false);
        let r = live_run(provider("speechmatics").unwrap(), "SECRET", "", "", None, Some(&base), rx, &cancel, |_| {});
        assert_eq!(r.map_err(|f| f.1).unwrap(), "Hello world.");
        let (start, frames, end) = server.join().unwrap();
        assert!(start.contains(r#""language":"en""#) && start.contains(r#""model":"enhanced""#), "{start}");
        assert_eq!((frames, end.as_str()), (3, r#"{"message":"EndOfStream","last_seq_no":3}"#));
    }
}
