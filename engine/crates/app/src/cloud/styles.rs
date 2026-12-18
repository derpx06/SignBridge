use super::*;

// ---- the five styles -------------------------------------------------------------------------------

pub(super) const BOUNDARY: &str = "----voicioBoundary7MA4YWxkTrZu0gW";
pub(super) const POLL_EVERY: Duration = Duration::from_millis(400);
/// A Retry-After longer than this is not waited for: the dictation falls back to the on-device text.
pub(super) const MAX_RETRY_AFTER_S: u64 = 10;

pub(super) struct Call<'a> {
    p: &'a Provider,
    key: &'a str,
    model: &'a str,
    region: &'a str,
    /// Tests: replace every URL's scheme and host with this, and skip retry waits.
    base: Option<&'a str>,
    cancel: &'a AtomicBool,
    /// Per-request deadline, sized to the audio being sent.
    timeout: Cell<Duration>,
    /// `cloud-check --probe`: every exchange, for the table (None in normal use).
    trace: Option<RefCell<Vec<Trace>>>,
}

/// One HTTP exchange seen by `probe`: never holds a key (keys are only in headers).
#[derive(Debug, Clone)]
pub struct Trace {
    pub method: String,
    pub url: String,
    /// 0 = no HTTP response (DNS, TLS, connect or timeout: see `body`).
    pub status: u16,
    pub body: String,
}

/// The invalid key the probe sends: real URL, method, headers and body shape, no account involved.
pub const PROBE_KEY: &str = "voicio-probe-invalid";

/// Sends `pcm` (the bench clip) to provider `id` with `PROBE_KEY` and returns every exchange, so a caller can
/// check the provider rejected the key (401/403) rather than the URL (404/405) or the request shape (400/415/422).
pub fn probe(id: &str, region: &str, pcm16k: &[f32]) -> (Result<String, CloudError>, Vec<Trace>) {
    let Some(p) = provider(id) else { return (Err(CloudError::Unsupported), Vec::new()) };
    let cancel = AtomicBool::new(false);
    let mut call = Call::new(p, PROBE_KEY, p.model(""), region, None, &cancel);
    call.trace = Some(RefCell::new(Vec::new()));
    let r = call.run(pcm16k, Some("en"));
    (r, call.trace.map(RefCell::into_inner).unwrap_or_default())
}

/// One failed request: the error, and how long to wait before the single retry (None = do not retry).
pub(super) struct Failure(CloudError, Option<Duration>);

/// No CR, LF or quote may reach a multipart name: it would split the header or end the name. (Values only lose CR/LF: a JSON value like Azure's definition needs its quotes.)
fn clean(s: &str) -> String {
    s.chars().filter(|c| !matches!(c, '\r' | '\n' | '"')).collect()
}

pub(super) fn multipart(fields: &[(String, String)], file_field: &str, file: &[u8]) -> Vec<u8> {
    let (file_field, mut b) = (clean(file_field), Vec::new());
    for (k, v) in fields {
        let _ = write!(b, "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n{}\r\n", clean(k), v.replace(['\r', '\n'], ""));
    }
    let _ = write!(b, "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{file_field}\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n");
    b.extend(file);
    let _ = write!(b, "\r\n--{BOUNDARY}--\r\n");
    b
}

/// Percent-encodes a query value (language codes and model ids are plain, but never trust that).
pub(super) fn enc(v: &str) -> String {
    v.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub(super) fn agent(timeout: Duration) -> ureq::Agent {
    let b = ureq::Agent::config_builder();
    #[cfg(not(target_os = "linux"))]
    let b = b.tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).build());
    b.timeout_connect(Some(Duration::from_secs(10))).timeout_global(Some(timeout)).http_status_as_error(false).build().into()
}

/// One blocking exchange: (status, Retry-After, body), or (error text, worth retrying). Only a refused
/// or reset connection is retryable (nothing was understood by the server); TLS, certificate, DNS and
/// timeouts are not, so the WAV is never uploaded twice for them.
type Exchange = Result<(u16, Option<String>, Result<String, ureq::Error>), (String, bool)>;
fn http_exchange(agent: &ureq::Agent, method: &str, url: &str, auth: &(String, String), headers: &std::collections::BTreeMap<String, String>, ct: Option<&str>, body: &[u8]) -> Exchange {
    let net = |e: ureq::Error| {
        use std::io::ErrorKind::*;
        let retry = match &e {
            ureq::Error::ConnectionFailed => true,
            ureq::Error::Io(io) => matches!(io.kind(), ConnectionReset | ConnectionAborted | ConnectionRefused | BrokenPipe),
            _ => false,
        };
        (e.to_string(), retry)
    };
    let mut resp = if method == "POST" {
        let mut r = agent.post(url);
        if !auth.0.is_empty() {
            r = r.header(&auth.0, &auth.1);
        }
        for (k, v) in headers {
            r = r.header(k, v);
        }
        if let Some(ct) = ct {
            r = r.header("Content-Type", ct);
        }
        r.send(body).map_err(net)?
    } else {
        let mut r = if method == "DELETE" { agent.delete(url) } else { agent.get(url) };
        if !auth.0.is_empty() {
            r = r.header(&auth.0, &auth.1);
        }
        for (k, v) in headers {
            r = r.header(k, v);
        }
        r.call().map_err(net)?
    };
    let header = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
    let text = resp.body_mut().with_config().limit(1 << 20).read_to_string();
    Ok((resp.status().as_u16(), header, text))
}

pub(super) fn pointer_str(v: &serde_json::Value, ptr: &str) -> Result<String, CloudError> {
    v.pointer(ptr).and_then(|t| t.as_str()).map(str::to_string).ok_or(CloudError::BadResponse)
}

impl<'a> Call<'a> {
    pub(super) fn new(p: &'a Provider, key: &'a str, model: &'a str, region: &'a str, base: Option<&'a str>, cancel: &'a AtomicBool) -> Self {
        Call { p, key, model, region, base, cancel, timeout: Cell::new(timeout_for(0)), trace: None }
    }

    /// The language value to send, already in the provider's format; None = leave it out.
    pub(super) fn lang(&self, language: Option<&str>) -> Option<String> {
        let l = &self.p.lang;
        let chosen = language.map(str::trim).filter(|v| !v.is_empty() && *v != "auto" && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        let value = chosen.and_then(|v| {
            let base = v.split('-').next().unwrap_or(v).to_ascii_lowercase();
            match l.format.as_str() {
                "locale" if v.contains('-') => Some(v.to_string()),
                "locale" => registry().locales.get(&base).cloned(),
                "indic" if v.contains('-') => Some(v.to_string()),
                "indic" => Some(format!("{base}-IN")),
                "name" => registry().language_names.get(&base).cloned(),
                _ => Some(base), // ISO 639-1: "en-US" -> "en"
            }
        });
        value.or_else(|| l.auto.clone())
    }

    pub(super) fn url(&self, template: &str, id: &str, file: &str) -> Result<String, CloudError> {
        let p = self.p;
        let mut url = template.replace("{model}", self.model).replace("{id}", &enc(id)).replace("{file}", &enc(file));
        if p.needs_region {
            let host = azure_host(self.region, &p.host).ok_or(CloudError::NeedsRegion)?;
            url = url.replace(&p.host, &host);
        }
        Ok(match self.base {
            Some(base) => format!("{base}{}", url.splitn(4, '/').nth(3).map_or(String::new(), |path| format!("/{path}"))),
            None => url,
        })
    }

    /// Waits `d` unless cancelled meanwhile (false).
    pub(super) fn pause(&self, d: Duration) -> bool {
        let d = if self.base.is_some() { Duration::ZERO } else { d };
        let start = Instant::now();
        while start.elapsed() < d {
            if self.cancel.load(Ordering::Relaxed) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        !self.cancel.load(Ordering::Relaxed)
    }

    /// One request, retried once on a rate limit, server error or dropped connection (not on a timeout,
    /// and never on a rejected key). Clean-up DELETEs are not retried and are sent even when cancelled.
    pub(super) fn send(&self, method: &str, url: &str, content_type: Option<&str>, body: &[u8]) -> Result<serde_json::Value, CloudError> {
        let mut retried = false;
        loop {
            if method != "DELETE" && self.cancel.load(Ordering::Relaxed) {
                return Err(CloudError::Cancelled);
            }
            match self.send_once(method, url, content_type, body) {
                Ok(v) => return Ok(v),
                Err(Failure(_, Some(wait))) if !retried && method != "DELETE" => {
                    retried = true;
                    if !self.pause(wait) {
                        return Err(CloudError::Cancelled);
                    }
                }
                Err(Failure(e, _)) => return Err(e),
            }
        }
    }

    pub(super) fn send_once(&self, method: &str, url: &str, content_type: Option<&str>, body: &[u8]) -> Result<serde_json::Value, Failure> {
        // a custom server may need no key: then no Authorization header at all
        let auth = if self.key.is_empty() { (String::new(), String::new()) } else { (self.p.auth.0.clone(), format!("{}{}", self.p.auth.1, self.key)) };
        let agent = agent(self.timeout.get());
        // never include ureq's error text anywhere: it can echo the URL or headers
        let trace = |status: u16, body: &str| {
            if let Some(t) = &self.trace {
                let body: String = body.replace(self.key, "<key>").chars().take(300).collect();
                t.borrow_mut().push(Trace { method: method.into(), url: url.into(), status, body });
            }
        };
        // The request runs on a helper thread so Esc is felt at once: on cancel the thread is abandoned
        // (it ends by itself at the request deadline) and the caller returns.
        let (method_o, url_o, headers, ct, body_o) = (method.to_string(), url.to_string(), self.p.headers.clone(), content_type.map(str::to_string), body.to_vec());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(http_exchange(&agent, &method_o, &url_o, &auth, &headers, ct.as_deref(), &body_o));
        });
        let done = loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(done) => break done,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) if method != "DELETE" && self.cancel.load(Ordering::Relaxed) => return Err(Failure(CloudError::Cancelled, None)),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return Err(Failure(CloudError::Offline, None)),
            }
        };
        let (code, header, text) = match done {
            Ok(x) => x,
            Err((e, retryable)) => {
                trace(0, &e);
                let e = CloudError::Offline;
                let wait = if retryable { retry_after(&e, None) } else { None };
                return Err(Failure(e, wait));
            }
        };
        trace(code, text.as_deref().unwrap_or(""));
        if !(200..300).contains(&code) {
            let e = classify(code, text.as_deref().unwrap_or(""));
            let wait = retry_after(&e, header.as_deref());
            return Err(Failure(e, wait));
        }
        let text = text.map_err(|_| Failure(CloudError::Offline, None))?;
        if method == "DELETE" || text.trim().is_empty() {
            return Ok(serde_json::Value::Null);
        }
        serde_json::from_str(&text).map_err(|_| Failure(CloudError::BadResponse, None))
    }

    pub(super) fn run(&self, pcm: &[f32], language: Option<&str>) -> Result<String, CloudError> {
        if self.key.is_empty() && self.p.id != CUSTOM {
            return Err(CloudError::NoKey);
        }
        let mut texts = Vec::new();
        for part in split(pcm, self.p.max_seconds as usize * 16_000) {
            self.timeout.set(timeout_for(part.len()));
            texts.push(self.run_one(&pcm[part], language)?);
        }
        let text = texts.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        if text.is_empty() { Err(CloudError::NoText) } else { Ok(text) }
    }

    pub(super) fn run_one(&self, pcm: &[f32], language: Option<&str>) -> Result<String, CloudError> {
        let p = self.p;
        let wav = encode_wav(pcm);
        let lang = self.lang(language);
        match p.style {
            Style::Multipart => {
                let mut fields: Vec<(String, String)> = Vec::new();
                if !p.model_field.is_empty() {
                    fields.push((p.model_field.clone(), self.model.to_string()));
                }
                fields.extend(p.fields.iter().map(|(k, v)| (k.clone(), v.clone())));
                if let (Some(l), false) = (&lang, p.lang.field.is_empty()) {
                    fields.push((p.lang.field.clone(), l.clone()));
                }
                if let Some(j) = &p.json_field {
                    let value = match (&lang, &j.value_auto) {
                        (None, Some(auto)) => auto.clone(),
                        _ => j.value.replace("{lang}", lang.as_deref().unwrap_or("")),
                    };
                    fields.push((j.name.clone(), value.replace("{model}", self.model)));
                }
                let mut url = self.url(&p.url, "", "")?;
                for (i, (k, v)) in p.query.iter().enumerate() {
                    url.push_str(&format!("{}{k}={}", if i == 0 && !url.contains('?') { '?' } else { '&' }, enc(v)));
                }
                let v = self.send("POST", &url, Some(&format!("multipart/form-data; boundary={BOUNDARY}")), &multipart(&fields, &p.file_field, &wav))?;
                pointer_str(&v, &p.text).map(|t| t.trim().to_string())
            }
            Style::Raw => {
                let mut url = self.url(&p.url, "", "")?;
                let mut q: Vec<(String, String)> = p.query.iter().map(|(k, v)| (k.clone(), v.replace("{model}", self.model))).collect();
                if let Some(l) = &lang {
                    q.push((p.lang.field.clone(), l.clone()));
                }
                for (i, (k, v)) in q.iter().enumerate() {
                    url.push_str(&format!("{}{k}={}", if i == 0 { '?' } else { '&' }, enc(v)));
                }
                let v = self.send("POST", &url, Some("audio/wav"), &wav)?;
                pointer_str(&v, &p.text).map(|t| t.trim().to_string())
            }
            Style::JsonAudio => {
                use base64::Engine as _;
                let data = base64::engine::general_purpose::STANDARD.encode(&wav);
                let mut prompt = registry().prompt.clone();
                if let Some(l) = &lang {
                    prompt.push_str(&format!(" The speech is in the language with code {l}."));
                }
                let body = if p.body == "gemini" {
                    serde_json::json!({
                        "contents": [{ "role": "user", "parts": [{ "text": prompt }, { "inlineData": { "mimeType": "audio/wav", "data": data } }] }],
                        "generationConfig": p.generation_config,
                    })
                } else {
                    serde_json::json!({
                        "model": self.model,
                        "temperature": 0,
                        "messages": [{ "role": "user", "content": [{ "type": "text", "text": prompt }, { "type": "input_audio", "input_audio": { "data": data, "format": "wav" } }] }]
                    })
                };
                let v = self.send("POST", &self.url(&p.url, "", "")?, Some("application/json"), body.to_string().as_bytes())?;
                pointer_str(&v, &p.text).map(|t| transcript_only(&t))
            }
            Style::UploadPoll => {
                let (Some(up), Some(create), Some(status)) = (&p.upload, &p.create, &p.status) else { return Err(CloudError::Unsupported) };
                let uploaded = if up.body == "raw" {
                    self.send("POST", &self.url(&up.url, "", "")?, Some("application/octet-stream"), &wav)?
                } else {
                    self.send("POST", &self.url(&up.url, "", "")?, Some(&format!("multipart/form-data; boundary={BOUNDARY}")), &multipart(&[], "file", &wav))?
                };
                let file = pointer_str(&uploaded, &up.id)?;
                let job = (|| {
                    let mut body = serde_json::Map::new();
                    body.insert(create.ref_field.clone(), file.clone().into());
                    let mut models = vec![self.model];
                    if let Some(f) = create.model_fallback.as_deref().filter(|f| *f != self.model) {
                        models.push(f);
                    }
                    body.insert(create.model_field.clone(), if create.model_list { serde_json::json!(models) } else { self.model.into() });
                    if let Some(l) = &lang {
                        body.insert(p.lang.field.clone(), if p.lang.list { serde_json::json!([l]) } else { l.clone().into() });
                    }
                    let created = self.send("POST", &self.url(&create.url, "", "")?, Some("application/json"), serde_json::Value::Object(body).to_string().as_bytes())?;
                    pointer_str(&created, &create.id)
                })();
                let outcome = match &job {
                    Ok(id) => self.poll(status, id, &file),
                    Err(e) => Err(if *e == CloudError::Cancelled { CloudError::Cancelled } else { CloudError::BadResponse }),
                };
                // Best effort: the provider keeps nothing once the text is back (or the job failed).
                self.timeout.set(timeout_for(0));
                for c in p.cleanup.iter().filter(|c| job.is_ok() || !c.contains("{id}")) {
                    if let Ok(url) = self.url(c, job.as_deref().unwrap_or(""), &file) {
                        let _ = self.send("DELETE", &url, None, &[]);
                    }
                }
                job?;
                outcome
            }
        }
    }

    /// Polls every 400 ms until the job is done, failed or cancelled, or the deadline (30 s plus the
    /// audio's length) has passed.
    pub(super) fn poll(&self, status: &PollStatus, id: &str, file: &str) -> Result<String, CloudError> {
        let limit = self.timeout.get();
        let start = Instant::now();
        loop {
            let v = self.send("GET", &self.url(&status.url, id, file)?, None, &[])?;
            let state = pointer_str(&v, &status.field)?;
            if state == status.done {
                let v = if self.p.result.is_empty() { v } else { self.send("GET", &self.url(&self.p.result, id, file)?, None, &[])? };
                return pointer_str(&v, &self.p.text).map(|t| t.trim().to_string());
            }
            if state == status.failed {
                return Err(CloudError::BadAudio);
            }
            if start.elapsed() > limit {
                return Err(CloudError::Offline);
            }
            if !self.pause(POLL_EVERY) {
                return Err(CloudError::Cancelled);
            }
        }
    }
}
