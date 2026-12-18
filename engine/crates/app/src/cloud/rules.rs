use super::*;

// ---- rules shared with Android (Cloud.kt) and Chrome (cloud.ts): keep the three in step ----------

/// Azure: a region name, or a host under one of Azure's two Speech domains (scheme and "/" ignored).
/// Anything else (another domain, a path, a port) is refused, so audio can only go to Azure.
pub(super) fn azure_host(region: &str, template: &str) -> Option<String> {
    let r = region.trim().to_ascii_lowercase();
    let r = r.strip_prefix("https://").unwrap_or(&r).trim_end_matches('/');
    let label = |s: &str| !s.is_empty() && s.len() <= 63 && !s.starts_with('-') && !s.ends_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if label(r) {
        return Some(template.replace("{region}", r));
    }
    [".cognitiveservices.azure.com", ".api.cognitive.microsoft.com"].iter().find_map(|d| r.strip_suffix(d).filter(|n| label(n)).map(|_| r.to_string()))
}

/// Whole-word search: `needle` (lowercase, may hold spaces or underscores) must not sit inside a longer
/// word, so "rate" does not match "generate" or "accurate".
pub(super) fn has_word(haystack: &str, needle: &str) -> bool {
    let alnum = |c: char| c.is_ascii_alphanumeric();
    haystack.match_indices(needle).any(|(i, _)| {
        !haystack[..i].chars().next_back().is_some_and(alnum) && !haystack[i + needle.len()..].chars().next().is_some_and(alnum)
    })
}

/// An HTTP failure to the error the user sees. Bodies are only searched, never shown or logged.
/// Loose credit words (credit, balance, payment) count only on 402/429; on a 401/403 they are an auth error.
pub(super) fn classify(status: u16, body: &str) -> CloudError {
    let b = body.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| has_word(&b, w));
    // exact machine codes are trusted even on 401/403 (ElevenLabs answers 401 quota_exceeded); loose words only on 429
    let code = has(&["insufficient_quota", "insufficient_credit", "insufficient_credits", "quota_exceeded", "billing_hard_limit"]);
    let credit = has(&["insufficient_quota", "insufficient_credit", "insufficient_credits", "credit", "credits", "balance", "payment", "billing_hard_limit", "quota_exceeded"]);
    let bad_key = has(&["api_key_invalid", "api key not valid", "invalid api key", "invalid_api_key", "incorrect api key", "invalid_auth", "unauthorized"]);
    match status {
        402 => CloudError::NoCredit,
        401 | 403 if code => CloudError::NoCredit,
        401 | 403 => CloudError::KeyRejected,
        429 if credit => CloudError::NoCredit,
        429 => CloudError::RateLimited,
        413 => CloudError::TooLong,
        400 if bad_key => CloudError::KeyRejected, // Gemini: 400 API_KEY_INVALID
        404 | 405 => CloudError::Unsupported, // wrong model or address: the key was never tested
        408 => CloudError::Offline,
        498 | 500..=599 => CloudError::Server(status), // 498: Groq flex tier at capacity
        _ => CloudError::BadAudio,
    }
}

/// Retry once after this long (Retry-After when it is a few seconds, else 0.5-1.5 s of jitter), or not at
/// all: only rate limits, server errors and dropped connections are retried; a long Retry-After is not waited.
pub(super) fn retry_after(e: &CloudError, header: Option<&str>) -> Option<Duration> {
    if !matches!(e, CloudError::RateLimited | CloudError::Server(_) | CloudError::Offline) {
        return None;
    }
    match header.and_then(|h| h.trim().parse::<u64>().ok()) {
        Some(s) if s <= MAX_RETRY_AFTER_S => Some(Duration::from_secs(s)),
        Some(_) => None,
        None => {
            use std::hash::{BuildHasher, Hasher};
            Some(Duration::from_millis(500 + std::collections::hash_map::RandomState::new().build_hasher().finish() % 1000))
        }
    }
}

/// Per request: 30 s plus 2 s per second of audio (covers a slow upload of the WAV, 32 kB per second).
pub(super) fn timeout_for(samples: usize) -> Duration {
    Duration::from_millis(30_000 + samples as u64 * 2_000 / 16_000)
}

/// Splits a recording longer than `max` samples at its quietest 100 ms in the second half of each
/// stretch, so no word is cut in two when a provider caps the length (Sarvam: 30 s per request).
pub fn split(pcm: &[f32], max: usize) -> Vec<std::ops::Range<usize>> {
    const W: usize = 1_600; // 100 ms
    const STEP: usize = 800;
    let (mut out, mut start) = (Vec::new(), 0);
    while max > W && pcm.len() - start > max {
        let energy = |at: usize| pcm[at..at + W].iter().map(|x| x * x).sum::<f32>();
        let best = (start + max / 2..=start + max - W).step_by(STEP).fold((f32::MAX, start + max - W), |(e, at), i| {
            let ei = energy(i);
            if ei <= e { (ei, i) } else { (e, at) } // ties: the latest, for fewer requests
        });
        let cut = best.1 + W / 2;
        out.push(start..cut);
        start = cut;
    }
    out.push(start..pcm.len());
    out
}

/// LLM transcribers (Gemini, OpenRouter): `tidy`, then refuse an answer that is about the audio rather
/// than a transcript of it ("I'm sorry, I can't transcribe this audio", "[silence]") -> "" (no text).
pub fn transcript_only(s: &str) -> String {
    let t = tidy(s);
    let l = t.to_lowercase();
    let marker = t.len() < 40 && (t.starts_with('[') && t.ends_with(']') || t.starts_with('(') && t.ends_with(')') || t.starts_with('<') && t.ends_with('>'));
    let opener = ["i'm sorry", "i am sorry", "sorry", "i cannot", "i can't", "i can not", "i'm unable", "i am unable", "unfortunately", "as an ai", "there is no", "there's no", "no speech", "the audio", "this audio", "the recording", "this recording", "the provided audio"];
    let about_audio = ["audio", "transcri", "speech", "recording"].iter().any(|w| l.contains(w));
    if marker || (about_audio && opener.iter().any(|o| l.starts_with(o))) { String::new() } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_match_whole_and_auth_errors_are_not_credit() {
        assert!(has_word("a rate limit", "rate") && !has_word("cannot generate audio", "rate") && has_word("quota_exceeded!", "quota_exceeded"));
        assert_eq!(classify(429, "please generate less"), CloudError::RateLimited);
        assert_eq!(classify(429, "Your credit balance is too low"), CloudError::NoCredit);
        assert_eq!(classify(401, "invalid api key; check your billing credit"), CloudError::KeyRejected);
        assert_eq!(classify(403, "payment required"), CloudError::KeyRejected);
        assert_eq!(classify(402, ""), CloudError::NoCredit);
    }

    #[test]
    fn live_close_codes_and_whole_words() {
        assert_eq!(classify_live("closed 1008 policy"), CloudError::KeyRejected);
        assert_eq!(classify_live("please generate again"), CloudError::BadResponse);
        assert_eq!(classify_live("rate limit hit"), CloudError::RateLimited);
        assert_eq!(classify_live("closed 4402 insufficient credits"), CloudError::NoCredit);
    }
}
