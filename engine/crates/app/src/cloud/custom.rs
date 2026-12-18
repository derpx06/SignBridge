use super::*;

// ---- the "Custom (OpenAI-compatible)" provider -------------------------------------------------------
// Not in the shared registry (Android and Chrome do not have it): the user's own server that speaks
// POST .../audio/transcriptions (whisper.cpp, faster-whisper, vLLM, LocalAI, Ollama proxies, Azure OpenAI-style gateways).
// Batch only: there is no live (streaming) API to describe, so `live_supported()` is false.
// The address travels in the `region` argument of `transcribe` (the agent passes config.cloud_custom_url
// through `transcribe_saved`, which reads it itself).

pub const CUSTOM: &str = "custom";
pub const CUSTOM_DEFAULT_MODEL: &str = "whisper-1";

/// A validated server address.
#[derive(Debug, PartialEq)]
pub struct Endpoint {
    /// The full URL of the transcription endpoint.
    pub url: String,
    /// host or host:port, what the consent text names.
    pub host: String,
    /// http:// on a local or private network: the audio (and key) are not encrypted.
    pub plain_http: bool,
}

fn private_host(host: &str) -> bool {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    if host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") || host.ends_with(".lan") || host.ends_with(".internal") {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(a)) => a.is_loopback() || a.is_private() || a.is_link_local() || a == Ipv4Addr::UNSPECIFIED,
        Ok(IpAddr::V6(a)) => a.is_loopback() || (a.segments()[0] & 0xfe00) == 0xfc00 || (a.segments()[0] & 0xffc0) == 0xfe80 || a == Ipv6Addr::UNSPECIFIED,
        // a one-label name ("whisper-box", a docker service) cannot be on the public internet
        Err(_) => !host.contains('.'),
    }
}

/// Checks what the user typed and returns the endpoint to POST to. `http://localhost:8000`, `.../v1`,
/// `.../v1/` and the full `.../v1/audio/transcriptions` all work: with no path `/v1/audio/transcriptions`
/// is added, with a path `/audio/transcriptions` (unless it already ends so). https is required except for
/// localhost, loopback, private and link-local addresses and one-label names. The error is a sentence for the user and never repeats the input.
pub fn parse_endpoint(input: &str) -> Result<Endpoint, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("Enter the address of your server, for example http://localhost:8000/v1".into());
    }
    if s.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
        return Err("The address must not contain spaces or control characters.".into());
    }
    let (https, rest) = if let Some(r) = s.get(..8).filter(|p| p.eq_ignore_ascii_case("https://")).map(|_| &s[8..]) {
        (true, r)
    } else if let Some(r) = s.get(..7).filter(|p| p.eq_ignore_ascii_case("http://")).map(|_| &s[7..]) {
        (false, r)
    } else {
        return Err("The address must start with https:// (or http:// for a server on your own computer or network).".into());
    };
    if rest.contains(['?', '#']) {
        return Err("Leave out the ? and # parts: enter only the server address, for example https://whisper.example.com/v1".into());
    }
    let (authority, path) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
    if authority.contains('@') {
        return Err("Do not put a user name or password in the address; paste the key into the key box.".into());
    }
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (h, after) = v6.split_once(']').ok_or("The address has an unclosed [ .")?;
        (h.to_ascii_lowercase(), after.strip_prefix(':'))
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_ascii_lowercase(), Some(p)),
            None => (authority.to_ascii_lowercase(), None),
        }
    };
    let v6 = host.contains(':');
    let host_ok = !host.is_empty() && !host.starts_with(['.', '-']) && !host.ends_with(['.', '-']) && (v6 && host.parse::<std::net::Ipv6Addr>().is_ok() || !v6 && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_')));
    if !host_ok {
        return Err("The server name in the address is not valid.".into());
    }
    if let Some(p) = port {
        if p.parse::<u16>().ok().filter(|p| *p != 0).is_none() {
            return Err("The port in the address must be a number from 1 to 65535.".into());
        }
    }
    let path = path.trim_end_matches('/');
    let segments_ok = path.split('/').all(|s| s != ".." && s != "." && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~')));
    if !segments_ok || path.contains("//") {
        return Err("The path in the address has characters Voicio does not accept (letters, digits and - . _ ~ only).".into());
    }
    if !https && !private_host(&host) {
        return Err("Plain http:// is only allowed for localhost or a server on your own network. Use https:// for anything on the internet, so your audio and key cannot be read on the way.".into());
    }
    let path = if path.is_empty() { "/v1/audio/transcriptions".to_string() } else if path.ends_with("/audio/transcriptions") { format!("/{path}") } else { format!("/{path}/audio/transcriptions") };
    let shown = if v6 { format!("[{host}]") } else { host };
    let host = port.map_or(shown.clone(), |p| format!("{shown}:{p}"));
    Ok(Endpoint { url: format!("{}://{host}{path}", if https { "https" } else { "http" }), host, plain_http: !https })
}

/// The consent text, naming the real host (and warning when the link is not encrypted).
pub fn custom_disclosure(input: &str) -> String {
    match parse_endpoint(input) {
        Ok(e) if e.plain_http => format!("Your audio is sent to {} (the server you entered) over plain http, which is not encrypted: anyone on that network could read it. Voicio does not send audio anywhere unless you turn this on.", e.host),
        Ok(e) => format!("Your audio is sent to {} (the server you entered) over the internet for transcription, under that server's rules. Voicio does not send audio anywhere unless you turn this on.", e.host),
        Err(_) => "Your audio is sent to the server whose address you enter here, and nowhere else. Voicio does not send audio anywhere unless you turn this on.".into(),
    }
}

fn build(url: &str, host: &str) -> Provider {
    serde_json::from_value(serde_json::json!({
        "id": CUSTOM, "name": "OpenAI-compatible", "maker": "Custom server", "models": [], "default_model": CUSTOM_DEFAULT_MODEL,
        "price_note": "Your own server", "speed_note": "Depends on your server", "host": host, "docs": "", "needs_region": false,
        "slow": false, "experimental": false, "max_seconds": 600, "style": "multipart", "url": url,
        "auth": ["Authorization", "Bearer "], "file_field": "file", "model_field": "model",
        "fields": { "response_format": "json" },
        "lang": { "field": "language", "format": "iso", "auto": null }, "text": "/text"
    }))
    .expect("the custom provider template is valid (checked by a test)")
}

/// The provider as the Settings page lists it (no address yet).
pub(super) fn template() -> &'static Provider {
    static T: OnceLock<Provider> = OnceLock::new();
    T.get_or_init(|| build("", "your server"))
}

/// Batch transcription with the user's server. `key` may be empty (no Authorization header is sent).
pub(super) fn transcribe(key: &str, model: &str, address: &str, pcm16k: &[f32], language: Option<&str>, cancel: &AtomicBool) -> Result<String, CloudError> {
    let ep = parse_endpoint(address).map_err(|_| CloudError::BadUrl)?;
    let p = build(&ep.url, &ep.host);
    let model = if model.trim().is_empty() { CUSTOM_DEFAULT_MODEL } else { model.trim() };
    Call::new(&p, key.trim(), model, "", None, cancel).run(pcm16k, language).map_err(|e| if e == CloudError::Unsupported { CloudError::NotFound } else { e })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{Read, Write}, net::TcpListener, time::Duration};

    /// (status, body, extra headers, delay before answering)
    type Reply = (u16, String, &'static str, u64);

    /// Fake OpenAI-compatible server: one reply per connection, in order; returns the raw requests it saw.
    fn serve(replies: Vec<Reply>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for (status, body, extra, delay) in replies {
                let (mut c, _) = l.accept().unwrap();
                let (mut buf, mut tmp) = (Vec::new(), [0u8; 8192]);
                loop {
                    let n = c.read(&mut tmp).unwrap_or(0);
                    buf.extend(&tmp[..n]);
                    let s = String::from_utf8_lossy(&buf).to_lowercase();
                    if let Some(i) = s.find("\r\n\r\n") {
                        let cl = s.lines().find_map(|l| l.strip_prefix("content-length: ")).map_or(0, |v| v.trim().parse::<usize>().unwrap());
                        if buf.len() >= i + 4 + cl { break; }
                    }
                    if n == 0 { break; }
                }
                std::thread::sleep(Duration::from_millis(delay));
                let _ = write!(c, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                seen.push(String::from_utf8_lossy(&buf).into_owned());
            }
            seen
        });
        (base, h)
    }

    fn ok(body: &str) -> Reply { (200, body.into(), "", 0) }
    fn go(base: &str, key: &str, model: &str, lang: Option<&str>) -> Result<String, CloudError> {
        transcribe(key, model, base, &[0.1; 16_000], lang, &AtomicBool::new(false))
    }

    #[test]
    fn the_template_is_valid_and_batch_only() {
        let p = provider(CUSTOM).unwrap();
        assert!(!p.live_supported() && p.models.is_empty() && p.default_model == CUSTOM_DEFAULT_MODEL);
        assert_eq!(providers().len(), 16, "the shared registry is unchanged");
        assert!(providers().iter().all(|p| p.id != CUSTOM));
        // live is a clean "not supported", never a broken socket
        let (_tx, rx) = std::sync::mpsc::channel();
        assert_eq!(live(CUSTOM, "k", "", "", None, rx, &AtomicBool::new(false), |_| {}), Err(CloudError::Unsupported));
        let mut c = crate::config::Config { cloud_provider: CUSTOM.into(), cloud_consented: CUSTOM.into(), cloud_mode: "always".into(), cloud_live: vec![CUSTOM.into()], ..Default::default() };
        assert_eq!(c.cloud_active(), Some(CUSTOM));
        assert!(!c.cloud_live_on(), "a Live toggle left in the config does nothing for the custom server");
        c.cloud_consented.clear();
        assert_eq!(c.cloud_active(), None, "no consent, no cloud");
        c.grant_consent(CUSTOM);
        assert!(c.has_consent(CUSTOM) && !c.has_consent("openai"), "consent is per provider id");
    }

    #[test]
    fn addresses_are_validated_and_normalised() {
        let u = |s: &str| parse_endpoint(s).map(|e| e.url);
        for (input, want) in [
            ("http://localhost:8000", "http://localhost:8000/v1/audio/transcriptions"),
            ("http://localhost:8000/", "http://localhost:8000/v1/audio/transcriptions"),
            ("  http://127.0.0.1:9000/v1  ", "http://127.0.0.1:9000/v1/audio/transcriptions"),
            ("http://127.0.0.1:9000/v1/", "http://127.0.0.1:9000/v1/audio/transcriptions"),
            ("http://127.0.0.1:9000/v1///", "http://127.0.0.1:9000/v1/audio/transcriptions"),
            ("http://127.0.0.1:9000/v1/audio/transcriptions", "http://127.0.0.1:9000/v1/audio/transcriptions"),
            ("http://127.0.0.1:9000/inference", "http://127.0.0.1:9000/inference/audio/transcriptions"),
            ("https://whisper.example.com", "https://whisper.example.com/v1/audio/transcriptions"),
            ("HTTPS://Whisper.Example.com/openai/v1", "https://whisper.example.com/openai/v1/audio/transcriptions"),
            ("https://8.8.8.8:8443/v1", "https://8.8.8.8:8443/v1/audio/transcriptions"),
            ("http://192.168.1.20:8080/v1", "http://192.168.1.20:8080/v1/audio/transcriptions"),
            ("http://10.0.0.5", "http://10.0.0.5/v1/audio/transcriptions"),
            ("http://172.16.4.4/v1", "http://172.16.4.4/v1/audio/transcriptions"),
            ("http://[::1]:8000/v1", "http://[::1]:8000/v1/audio/transcriptions"),
            ("http://[fd00::2]/v1", "http://[fd00::2]/v1/audio/transcriptions"),
            ("http://whisper-box:8000", "http://whisper-box:8000/v1/audio/transcriptions"),
            ("http://nas.local:8000", "http://nas.local:8000/v1/audio/transcriptions"),
            ("https://res.openai.azure.com/openai/deployments/w1", "https://res.openai.azure.com/openai/deployments/w1/audio/transcriptions"),
        ] {
            assert_eq!(u(input).as_deref(), Ok(want), "{input}");
        }
        for bad in [
            "", "   ", "localhost:8000", "ftp://x.com", "file:///etc/passwd", "ws://localhost", "https://", "https:///v1", "http://",
            "http://example.com/v1", "http://8.8.8.8", "http://172.32.0.1", "http://[2001:db8::1]/v1", "http://localhost.evil.com",
            "https://user:pw@host.com/v1", "https://host.com/v1?x=1", "https://host.com/v1#f", "https://ho st.com", "https://host.com:99999",
            "https://host.com:0", "https://host.com:abc", "https://host.com/../x", "https://host.com/a//b", "https://host.com/a b", "https://-bad.com",
            "https://host.com\r\nX: y", "http://[::1", "https://ho$t.com", "https://host.com/%2e%2e/x",
        ] {
            let e = parse_endpoint(bad).expect_err(bad);
            assert!(!e.contains("passwd") && !e.contains("pw@"), "the message never echoes the input: {e}");
        }
        assert!(parse_endpoint("http://localhost:8000").unwrap().plain_http && !parse_endpoint("https://a.com").unwrap().plain_http);
        assert_eq!(parse_endpoint("https://Whisper.Example.com:8443/v1").unwrap().host, "whisper.example.com:8443");
        assert!(custom_disclosure("https://whisper.example.com/v1").contains("whisper.example.com"));
        assert!(custom_disclosure("http://192.168.1.20:8080").contains("not encrypted") && custom_disclosure("http://192.168.1.20:8080").contains("192.168.1.20:8080"));
        assert!(custom_disclosure("nonsense").contains("whose address you enter"));
    }

    #[test]
    fn request_shape_with_and_without_a_key() {
        let (base, h) = serve(vec![ok(r#"{"text":" hello from my server "}"#), ok(r#"{"text":"no key"}"#), ok(r#"{"text":"x"}"#)]);
        assert_eq!(go(&format!("{base}/v1"), "SECRETKEY", "Systran/faster-whisper-small", Some("hi")).unwrap(), "hello from my server");
        assert_eq!(go(&base, "", "", None).unwrap(), "no key");
        assert_eq!(go(&base, "  ", "  ", Some("auto")).unwrap(), "x");
        let seen = h.join().unwrap();
        let (a, b, c) = (&seen[0], &seen[1], &seen[2]);
        assert!(a.starts_with("POST /v1/audio/transcriptions HTTP/1.1"), "{a}");
        let low = a.to_lowercase();
        assert!(low.contains("authorization: bearer secretkey") && low.contains("multipart/form-data; boundary="));
        assert!(a.contains("name=\"file\"; filename=\"audio.wav\"") && a.contains("RIFF"));
        assert!(a.contains("name=\"model\"\r\n\r\nSystran/faster-whisper-small\r\n") && a.contains("name=\"response_format\"\r\n\r\njson\r\n") && a.contains("name=\"language\"\r\n\r\nhi\r\n"));
        assert!(!a.lines().next().unwrap().contains("SECRETKEY"), "never in the URL");
        // no key: no Authorization header at all; default model; language left out when automatic
        assert!(!b.to_lowercase().contains("authorization"), "{b}");
        assert!(b.starts_with("POST /v1/audio/transcriptions ") && b.contains("name=\"model\"\r\n\r\nwhisper-1\r\n") && !b.contains("name=\"language\""));
        assert!(!c.to_lowercase().contains("authorization") && c.contains("name=\"model\"\r\n\r\nwhisper-1\r\n") && !c.contains("name=\"language\""));
    }

    #[test]
    fn path_variants_reach_the_right_url() {
        let (base, h) = serve((0..4).map(|_| ok(r#"{"text":"t"}"#)).collect());
        for tail in ["", "/", "/v1/", "/v1/audio/transcriptions"] {
            assert_eq!(go(&format!("{base}{tail}"), "", "", None).unwrap(), "t", "{tail}");
        }
        let seen = h.join().unwrap();
        assert!(seen.iter().all(|r| r.starts_with("POST /v1/audio/transcriptions HTTP/1.1")), "{seen:?}");
        let (base, h) = serve(vec![ok(r#"{"text":"t"}"#)]);
        go(&format!("{base}/openai/deployments/w1"), "", "", None).unwrap();
        assert!(h.join().unwrap()[0].starts_with("POST /openai/deployments/w1/audio/transcriptions "));
    }

    #[test]
    fn http_errors_map_to_clear_errors() {
        let one = |status: u16, body: &str| {
            let (base, h) = serve(vec![(status, body.into(), "Retry-After: 0\r\n", 0), (status, body.into(), "Retry-After: 0\r\n", 0)]);
            let r = go(&base, "SECRETKEY", "", None);
            drop(h); // the second reply is only used by a retry
            r
        };
        assert_eq!(one(401, r#"{"error":{"message":"Invalid API key","type":"invalid_request_error"}}"#), Err(CloudError::KeyRejected));
        assert_eq!(one(403, "{}"), Err(CloudError::KeyRejected));
        assert_eq!(one(404, "not found"), Err(CloudError::NotFound));
        assert_eq!(one(405, ""), Err(CloudError::NotFound));
        assert_eq!(one(413, ""), Err(CloudError::TooLong));
        assert_eq!(one(429, r#"{"error":"slow down"}"#), Err(CloudError::RateLimited));
        assert_eq!(one(429, r#"{"error":{"code":"insufficient_quota"}}"#), Err(CloudError::NoCredit));
        assert_eq!(one(500, "boom"), Err(CloudError::Server(500)));
        assert_eq!(one(503, "boom"), Err(CloudError::Server(503)));
        assert_eq!(one(422, "bad"), Err(CloudError::BadAudio));
        for e in [CloudError::KeyRejected, CloudError::NotFound, CloudError::BadUrl, CloudError::RateLimited] {
            assert!(!e.to_string().contains("SECRETKEY"));
        }
    }

    #[test]
    fn a_rate_limit_is_retried_once_and_can_succeed() {
        let (base, h) = serve(vec![(429, "{}".into(), "Retry-After: 0\r\n", 0), ok(r#"{"text":"second try"}"#)]);
        assert_eq!(go(&base, "k", "", None).unwrap(), "second try");
        assert_eq!(h.join().unwrap().len(), 2);
    }

    #[test]
    fn bad_replies_are_errors_not_crashes() {
        let r = |body: &str| { let (b, _h) = serve(vec![ok(body)]); go(&b, "", "", None) };
        assert_eq!(r("not json at all"), Err(CloudError::BadResponse));
        assert_eq!(r(r#"{"texto":"x"}"#), Err(CloudError::BadResponse));
        assert_eq!(r(r#"{"text":42}"#), Err(CloudError::BadResponse));
        assert_eq!(r(r#"{"text":"   "}"#), Err(CloudError::NoText));
        assert_eq!(r(r#"{"text":"ok","extra":{"segments":[1,2,3]}}"#).unwrap(), "ok");
        // ~3 MB of reply: refused (read limit 1 MiB), no allocation blow-up, no hang
        let huge = format!(r#"{{"text":"{}"}}"#, "a".repeat(3 << 20));
        let t = std::time::Instant::now();
        assert!(r(&huge).is_err());
        assert!(t.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_bad_address_never_touches_the_network() {
        for addr in ["", "http://example.com", "ftp://x", "https://u:p@a.com", "garbage"] {
            assert_eq!(go(addr, "KEY", "", None), Err(CloudError::BadUrl), "{addr}");
        }
    }

    #[test]
    fn an_unreachable_server_is_offline() {
        let port = { let l = TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap().port() }; // freed again: nothing listens
        assert_eq!(go(&format!("http://127.0.0.1:{port}"), "", "", None), Err(CloudError::Offline));
    }

    #[test]
    fn cancel_stops_a_stalled_request_at_once() {
        let (base, _h) = serve(vec![(200, r#"{"text":"late"}"#.into(), "", 20_000)]);
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let c2 = cancel.clone();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(300)); c2.store(true, Ordering::Relaxed); });
        let t = std::time::Instant::now();
        assert_eq!(transcribe("", "", &base, &[0.1; 16_000], None, &cancel), Err(CloudError::Cancelled));
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
        let already = AtomicBool::new(true);
        assert_eq!(transcribe("", "", &base, &[0.1; 16_000], None, &already), Err(CloudError::Cancelled));
    }

    #[test]
    fn a_server_that_never_answers_times_out() {
        let (base, _h) = serve(vec![(200, r#"{"text":"late"}"#.into(), "", 40_000)]);
        let t = std::time::Instant::now();
        assert_eq!(go(&base, "", "", None), Err(CloudError::Offline));
        assert!((28..36).contains(&t.elapsed().as_secs()), "{:?}: 30 s plus 2 s per second of audio", t.elapsed());
    }

    #[test]
    fn test_key_accepts_a_server_that_answers_the_silence_oddly() {
        let (base, _h) = serve(vec![(422, "bad audio".into(), "", 0)]);
        assert_eq!(test_key(CUSTOM, "", "", &base), Ok(()), "reachable and authorised is enough");
        let (base, _h) = serve(vec![ok(r#"{"text":""}"#)]);
        assert_eq!(test_key(CUSTOM, "", "m", &base), Ok(()));
        let (base, _h) = serve(vec![(401, "{}".into(), "", 0)]);
        assert_eq!(test_key(CUSTOM, "wrong", "", &base), Err(CloudError::KeyRejected));
        assert_eq!(test_key(CUSTOM, "", "", "nope"), Err(CloudError::BadUrl));
    }

    #[cfg(unix)]
    #[test]
    fn the_key_file_is_owner_only_and_the_address_makes_a_keyless_server_connected() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("voicio-custom-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::env::set_var("XDG_CONFIG_HOME", &d);
        assert_eq!(load_key(CUSTOM), None, "nothing saved: not connected");
        save_key(CUSTOM, "  sk-custom-123 \n").unwrap();
        let f = key_path(CUSTOM).unwrap();
        assert!(f.starts_with(&d), "{f:?}");
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(f.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "sk-custom-123");
        assert_eq!(load_key(CUSTOM).as_deref(), Some("sk-custom-123"));
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(load_key(CUSTOM).as_deref(), Some("sk-custom-123"));
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600, "a loose file is tightened");
        delete_key(CUSTOM);
        assert_eq!(load_key(CUSTOM), None);
        crate::config::Config::update(|c| c.cloud_custom_url = "http://localhost:8000/v1".into()).unwrap();
        assert_eq!(load_key(CUSTOM).as_deref(), Some(""), "address saved, no key: connected without a key");
        assert!(!std::fs::read_to_string(crate::config::Config::path().unwrap()).unwrap().contains("sk-custom"), "keys never go to config.toml");
        // transcribe_saved reads the address from the config and sends audio there
        let (base, h) = serve(vec![ok(r#"{"text":"from the saved config"}"#)]);
        crate::config::Config::update(|c| c.cloud_custom_url = base.clone()).unwrap();
        assert_eq!(transcribe_saved(CUSTOM, "m1", "ignored-azure-region", &[0.1; 16_000], None, &AtomicBool::new(false)).unwrap(), "from the saved config");
        let seen = h.join().unwrap();
        assert!(seen[0].contains("name=\"model\"\r\n\r\nm1\r\n") && !seen[0].to_lowercase().contains("authorization"));
        std::env::remove_var("XDG_CONFIG_HOME");
        let _ = std::fs::remove_dir_all(&d);
    }
}
