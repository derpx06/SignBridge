use super::*;

// ---- live (streaming) transcription -----------------------------------------------------------------

/// What one streamed dictation has heard so far. The same rules on Android and Chrome.
#[derive(Default)]
pub(super) struct LiveState {
    pub(super) finals: String,
    pub(super) partial: String,
    pub(super) ready: bool,
    pub(super) end_sent: bool,
    pub(super) done: bool,
    pub(super) error: Option<String>,
}

pub(super) fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn matches(v: &serde_json::Value, when: &BTreeMap<String, serde_json::Value>) -> bool {
    when.iter().all(|(ptr, want)| match v.pointer(ptr) {
        None | Some(serde_json::Value::Null) => false,
        Some(got) => want == "*" || got == want,
    })
}

impl LiveState {
    pub(super) fn append(&mut self, join: &str, t: &str) {
        if !self.finals.is_empty() && !t.is_empty() {
            self.finals.push_str(join);
        }
        self.finals.push_str(t);
    }

    /// One server message. True = the text shown changed.
    pub(super) fn on(&mut self, live: &Live, msg: &str) -> bool {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(msg) else { return false };
        let before = self.text(live);
        if let Some(r) = &live.ready {
            self.ready |= matches(&v, r);
        }
        let Some(rule) = live.messages.iter().find(|r| matches(&v, &r.when)) else { return false };
        let text = || v.pointer(&rule.text).map(|t| t.as_str().map_or_else(|| t.to_string(), str::to_string)).unwrap_or_default();
        match rule.action.as_str() {
            "partial" => self.partial = text(),
            "delta" => self.partial.push_str(&text()),
            "final" => {
                self.append(&live.join, &text());
                self.partial.clear();
                self.done |= self.end_sent && live.end_done == "final";
            }
            "tokens" => {
                let mut partial = String::new();
                for t in v.pointer(&rule.text).and_then(|t| t.as_array()).into_iter().flatten() {
                    let s = t["text"].as_str().unwrap_or("");
                    if s.starts_with('<') && s.ends_with('>') {
                        continue; // <fin>, <end> markers
                    }
                    if t["is_final"] == true { self.finals.push_str(s) } else { partial.push_str(s) }
                }
                self.partial = partial;
            }
            "result" => {
                self.finals = text();
                self.partial.clear();
                self.done = true;
            }
            "done" => self.done = true,
            "error" => self.error = Some(if rule.text.is_empty() { msg.to_string() } else { text() }),
            _ => {}
        }
        self.text(live) != before
    }

    pub(super) fn text(&self, live: &Live) -> String {
        let sep = if self.finals.is_empty() || self.partial.is_empty() { "" } else { live.join.as_str() };
        collapse(&format!("{}{sep}{}", self.finals, self.partial))
    }
}

/// An error message from a live stream to the error the user sees.
pub(super) fn classify_live(msg: &str) -> CloudError {
    let l = msg.to_lowercase();
    // numeric close codes first (1008 policy violation / 4001 unauthorised: key; 4402 / 4029: credit / rate)
    let code = l.strip_prefix("closed ").and_then(|r| r.split_whitespace().next()).and_then(|c| c.parse::<u16>().ok());
    match code {
        Some(1008 | 4001 | 4401 | 4403) => return CloudError::KeyRejected,
        Some(402 | 4402) => return CloudError::NoCredit,
        Some(429 | 4029 | 4429) => return CloudError::RateLimited,
        _ => {}
    }
    let any = |words: &[&str]| words.iter().any(|w| super::rules::has_word(&l, w));
    match classify(400, msg) {
        CloudError::KeyRejected => CloudError::KeyRejected,
        _ if any(&["authenticat", "authentication", "not_authorised", "not authorized", "invalid token", "unauthorized"]) => CloudError::KeyRejected,
        _ if any(&["quota", "credit", "credits", "balance", "insufficient", "payment"]) => CloudError::NoCredit,
        _ if any(&["rate", "rate limit", "rate_limit", "too many requests"]) => CloudError::RateLimited,
        _ => CloudError::BadResponse,
    }
}

/// 16 kHz to `rate` (24 kHz for OpenAI) by linear interpolation.
pub(super) fn resample_from_16k(pcm: &[f32], rate: u32) -> Vec<f32> {
    if rate == 16_000 || pcm.is_empty() {
        return pcm.to_vec();
    }
    let n = pcm.len() * rate as usize / 16_000;
    (0..n).map(|i| {
        let x = i as f64 * 16_000.0 / rate as f64;
        let (a, f) = (x as usize, (x - x.floor()) as f32);
        pcm[a] * (1.0 - f) + pcm[(a + 1).min(pcm.len() - 1)] * f
    }).collect()
}

pub(super) trait Rw: std::io::Read + std::io::Write {}
impl<T: std::io::Read + std::io::Write> Rw for T {}

/// A failed live session: the error, and what the server said (for `probe`; never contains the key).
pub(super) struct LiveFail(pub(super) CloudError, pub(super) String);

/// Streams 16 kHz mono audio from `audio` (closed by the caller when the user stops) to provider `id` and
/// returns the final text; `on_text` gets the words so far whenever they change. Runs on the caller's thread.
pub fn live(id: &str, key: &str, model: &str, region: &str, language: Option<&str>, audio: std::sync::mpsc::Receiver<Vec<f32>>, cancel: &AtomicBool, on_text: impl FnMut(&str)) -> Result<String, CloudError> {
    let p = provider(id).ok_or(CloudError::Unsupported)?;
    live_run(p, key.trim(), model, region.trim(), language, None, audio, cancel, on_text).map_err(|f| f.0)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn live_run(p: &Provider, key: &str, model: &str, region: &str, language: Option<&str>, base: Option<&str>, audio: std::sync::mpsc::Receiver<Vec<f32>>, cancel: &AtomicBool, mut on_text: impl FnMut(&str)) -> Result<String, LiveFail> {
    use std::sync::mpsc::TryRecvError;
    use tungstenite::{client::IntoClientRequest, Message};
    let fail = |e: CloudError, s: &str| LiveFail(e, s.replace(key, "<key>"));
    let live = p.live.as_ref().ok_or(fail(CloudError::Unsupported, "no live API"))?;
    if key.is_empty() {
        return Err(fail(CloudError::NoKey, ""));
    }
    let model = live.model_for(model);
    // the language, in the provider's format (same rules as batch)
    let lang = live.lang.as_ref().and_then(|l| {
        let chosen = language.map(str::trim).filter(|v| !v.is_empty() && *v != "auto" && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        chosen.map(|v| v.split('-').next().unwrap_or(v).to_ascii_lowercase()).or_else(|| l.auto.clone()).map(|v| (l.field.clone(), v))
    });
    let mut url = live.url.replace("{model}", model);
    let mut q: Vec<(String, String)> = live.query.iter().map(|(k, v)| (k.clone(), v.replace("{model}", model))).collect();
    if let Some((field, v)) = lang.as_ref().filter(|(f, _)| !f.is_empty()) {
        q.push((field.clone(), v.clone()));
    }
    for (i, (k, v)) in q.iter().enumerate() {
        url.push_str(&format!("{}{k}={}", if i == 0 && !url.contains('?') { '?' } else { '&' }, enc(v)));
    }
    if p.needs_region {
        url = url.replace(&p.host, &azure_host(region, &p.host).ok_or(fail(CloudError::NeedsRegion, ""))?);
    }
    if let Some(b) = base {
        url = format!("{b}{}", url.splitn(4, '/').nth(3).map_or(String::new(), |path| format!("/{path}")));
    }
    let lang_v = lang.as_ref().map(|(_, v)| v.as_str());
    let start = match (lang_v, &live.start_auto) {
        (None, Some(auto)) => auto.clone(),
        _ => live.start.replace("{lang}", lang_v.unwrap_or("")),
    }
    .replace("{model}", model);

    // connect: TCP (+ rustls for wss), then the WebSocket handshake with the key in a header
    let mut req = url.as_str().into_client_request().map_err(|e| fail(CloudError::Unsupported, &e.to_string()))?;
    let (h, prefix) = live.auth.as_ref().unwrap_or(&p.auth);
    req.headers_mut().insert(tungstenite::http::HeaderName::from_bytes(h.as_bytes()).map_err(|_| fail(CloudError::Unsupported, "header"))?, format!("{prefix}{key}").parse().map_err(|_| fail(CloudError::KeyRejected, "key is not a valid header value"))?);
    let uri = req.uri().clone();
    let host = uri.host().unwrap_or("").to_string();
    let tls = uri.scheme_str() == Some("wss");
    let port = uri.port_u16().unwrap_or(if tls { 443 } else { 80 });
    let addr = std::net::ToSocketAddrs::to_socket_addrs(&(host.as_str(), port)).ok().and_then(|mut a| a.next()).ok_or(fail(CloudError::Offline, "DNS lookup failed"))?;
    let tcp = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(10)).map_err(|e| fail(CloudError::Offline, &e.to_string()))?;
    let handle = tcp.try_clone().map_err(|e| fail(CloudError::Offline, &e.to_string()))?;
    handle.set_read_timeout(Some(Duration::from_secs(15))).ok();
    handle.set_write_timeout(Some(Duration::from_secs(8))).ok(); // a stalled network must not freeze the capsule
    let _ = handle.set_nodelay(true);
    let stream: Box<dyn Rw + Send> = if tls {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let config = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| fail(CloudError::Offline, &e.to_string()))?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name = rustls::pki_types::ServerName::try_from(host.clone()).map_err(|e| fail(CloudError::Offline, &e.to_string()))?;
        let conn = rustls::ClientConnection::new(std::sync::Arc::new(config), name).map_err(|e| fail(CloudError::Offline, &e.to_string()))?;
        Box::new(rustls::StreamOwned::new(conn, tcp))
    } else {
        Box::new(tcp)
    };
    let (mut ws, _) = match tungstenite::client::client(req, stream) {
        Ok(ok) => ok,
        Err(tungstenite::HandshakeError::Failure(tungstenite::Error::Http(resp))) => {
            let status = resp.status().as_u16();
            let body = resp.body().as_deref().map(String::from_utf8_lossy).unwrap_or_default().to_string();
            return Err(fail(classify(status, &body), &format!("HTTP {status} {body}")));
        }
        Err(e) => return Err(fail(CloudError::Offline, &e.to_string())),
    };
    handle.set_read_timeout(Some(Duration::from_millis(20))).ok();

    let mut st = LiveState { ready: live.ready.is_none(), ..LiveState::default() };
    let text_frame = |s: String| Message::Text(s.into());
    if !start.is_empty() {
        ws.send(text_frame(start)).map_err(|e| fail(CloudError::Offline, &e.to_string()))?;
    }
    let frame = live.rate as usize / 10; // 100 ms
    let mut pending: Vec<i16> = Vec::with_capacity(frame * 2);
    let mut held: std::collections::VecDeque<Vec<f32>> = Default::default(); // until `ready`, at most ~2 s
    let (mut seq, mut stopped, mut capped, mut last_msg) = (0u64, false, false, Instant::now());
    let mut end_at: Option<Instant> = None;
    let started = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = ws.close(None);
            return Err(fail(CloudError::Cancelled, ""));
        }
        // the provider's own cap on a stream: stop sending audio and send its end message
        if !stopped && live.max_seconds > 0 && started.elapsed() > Duration::from_secs(live.max_seconds as u64) {
            stopped = true;
            capped = true;
        }
        // audio in -> 100 ms frames out
        loop {
            match audio.try_recv() {
                Ok(_) if capped => {}
                Ok(chunk) => held.push_back(chunk),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    stopped = true;
                    break;
                }
            }
        }
        while held.len() > 40 && !st.ready {
            held.pop_front(); // a server that never says "ready" must not grow memory
        }
        if st.ready {
            while let Some(chunk) = held.pop_front() {
                pending.extend(resample_from_16k(&chunk, live.rate).iter().map(|s| (s.clamp(-1.0, 1.0) * 32767.0).round() as i16));
                while pending.len() >= frame || (stopped && held.is_empty() && !pending.is_empty()) {
                    let take = pending.len().min(frame);
                    let bytes: Vec<u8> = pending.drain(..take).flat_map(|s| s.to_le_bytes()).collect();
                    let msg = if live.audio.is_empty() {
                        Message::Binary(bytes.into())
                    } else {
                        use base64::Engine as _;
                        text_frame(live.audio.replace("{audio}", &base64::engine::general_purpose::STANDARD.encode(&bytes)))
                    };
                    ws.send(msg).map_err(|e| fail(CloudError::Offline, &e.to_string()))?;
                    seq += 1;
                }
            }
            if stopped && end_at.is_none() && held.is_empty() {
                match &live.end {
                    Some(end) => ws.send(text_frame(end.replace("{seq}", &seq.to_string()))).map_err(|e| fail(CloudError::Offline, &e.to_string()))?,
                    None => {
                        let _ = ws.close(None);
                    }
                }
                st.end_sent = true;
                end_at = Some(Instant::now());
            }
        }
        // messages in
        match ws.read() {
            Ok(Message::Text(t)) => {
                last_msg = Instant::now();
                if st.on(live, t.as_str()) {
                    on_text(&st.text(live));
                }
            }
            Ok(Message::Close(frame)) => {
                if st.error.is_none() && !st.end_sent {
                    let why = frame.map(|f| format!("closed {} {}", u16::from(f.code), f.reason)).unwrap_or_else(|| "closed".into());
                    return Err(fail(classify_live(&why), &why));
                }
                break;
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) if st.end_sent => break,
            Err(e) => return Err(fail(CloudError::Offline, &e.to_string())),
        }
        if let Some(e) = st.error.take() {
            let _ = ws.close(None);
            return Err(fail(classify_live(&e), &e));
        }
        if st.done {
            break;
        }
        if let Some(at) = end_at {
            // all finals: the provider said so, or it went quiet for 2 s, or 10 s passed
            if at.elapsed() > Duration::from_secs(10) || last_msg.elapsed() > Duration::from_secs(2) && at.elapsed() > Duration::from_secs(2) {
                break;
            }
        } else if !st.ready && started.elapsed() > Duration::from_secs(10) {
            return Err(fail(CloudError::Offline, "the provider never became ready"));
        }
    }
    let _ = ws.close(None);
    let _ = ws.flush();
    let text = collapse(&st.text(live));
    if text.is_empty() { Err(fail(CloudError::NoText, "")) } else { Ok(text) }
}

/// Live (WebSocket) probe row for `cloud-check --probe`: the browser token endpoint (if any) and the native
/// WebSocket with `PROBE_KEY`; None = the provider has no live API.
pub fn probe_live(id: &str, region: &str, pcm16k: &[f32]) -> Option<(bool, String)> {
    let p = provider(id)?;
    let live = p.live.as_ref()?;
    let mut out = Vec::new();
    let mut ok = true;
    if let Some(b) = &live.browser {
        // the token request carries the key in the batch auth header (Cartesia's live header differs)
        let (h, prefix) = &p.auth;
        let resp = agent(Duration::from_secs(20)).post(&b.token.url).header(h, &format!("{prefix}{PROBE_KEY}")).header("Content-Type", "application/json");
        let resp = p.headers.iter().fold(resp, |r, (k, v)| r.header(k, v));
        let (status, body) = match resp.send(b.token.body.replace("{model}", &live.default_model).as_bytes()) {
            Ok(mut r) => (r.status().as_u16(), r.body_mut().read_to_string().unwrap_or_default()),
            Err(e) => (0, e.to_string()),
        };
        let (pass, why) = crate::cloud_check::verdict(status, &body);
        ok &= pass;
        out.push(format!("token {} {status} {why} {:?}", if pass { "PASS" } else { "FAIL" }, body.chars().take(80).collect::<String>()));
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = tx.send(pcm16k[..pcm16k.len().min(16_000)].to_vec());
    drop(tx);
    let cancel = AtomicBool::new(false);
    let r = live_run(p, PROBE_KEY, "", region, Some("en"), None, rx, &cancel, |_| {});
    let (pass, detail) = match r {
        Ok(t) => (false, format!("accepted an invalid key? {t:?}")),
        Err(LiveFail(CloudError::KeyRejected, d)) => (true, format!("key rejected: {d}")),
        Err(LiveFail(e, d)) => {
            let (pass, why) = d.strip_prefix("HTTP ").and_then(|s| s.split_once(' ')).and_then(|(c, b)| c.parse::<u16>().ok().map(|c| crate::cloud_check::verdict(c, b))).unwrap_or((false, ""));
            (pass, format!("{} {why}: {d}", e))
        }
    };
    ok &= pass;
    out.push(format!("ws {} {}", if pass { "PASS" } else { "FAIL" }, detail.chars().take(160).collect::<String>()));
    Some((ok, format!("{} {}  {}", if ok { "PASS" } else { "FAIL" }, live.url, out.join("  |  "))))
}
