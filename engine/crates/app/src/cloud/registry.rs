use super::*;

// ---- the registry ----------------------------------------------------------------------------------

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub(super) enum Style {
    /// multipart form: the audio file plus configurable fields (OpenAI-compatible, ElevenLabs, Sarvam, Azure, ...)
    Multipart,
    /// the WAV as the request body, options in the query (Deepgram)
    Raw,
    /// JSON with base64 audio and a fixed "transcribe verbatim" prompt (Gemini, OpenRouter)
    JsonAudio,
    /// upload, create a job, poll it (AssemblyAI, Soniox)
    UploadPoll,
}

#[derive(Deserialize, Debug)]
pub(super) struct Lang {
    #[serde(default)]
    pub(super) field: String,
    /// "iso" (en), "locale" (en-US, from the registry's table) or "indic" (hi-IN)
    pub(super) format: String,
    /// What to send when the language is automatic; None = leave the field out.
    pub(super) auto: Option<String>,
    #[serde(default)]
    pub(super) list: bool,
}

#[derive(Deserialize, Debug)]
pub(super) struct JsonField {
    pub(super) name: String,
    pub(super) value: String,
    pub(super) value_auto: Option<String>,
}

#[derive(Deserialize, Debug)]
pub(super) struct Upload {
    pub(super) url: String,
    pub(super) body: String,
    pub(super) id: String,
}

#[derive(Deserialize, Debug)]
pub(super) struct Create {
    pub(super) url: String,
    pub(super) ref_field: String,
    pub(super) model_field: String,
    #[serde(default)]
    pub(super) model_list: bool,
    /// Sent after the chosen model, so the provider can fall back for a language it does not cover.
    pub(super) model_fallback: Option<String>,
    pub(super) id: String,
}

#[derive(Deserialize, Debug)]
pub(super) struct PollStatus {
    pub(super) url: String,
    pub(super) field: String,
    pub(super) done: String,
    pub(super) failed: String,
}

/// One provider of the shared registry. The public fields are what the Settings UI shows.
#[derive(Deserialize, Debug)]
pub struct Provider {
    pub id: String,
    /// The model's name (model first: "Nova-3"), with `maker` as the subtitle.
    pub name: String,
    pub maker: String,
    pub models: Vec<String>,
    pub default_model: String,
    pub price_note: String,
    pub speed_note: String,
    /// Where the audio goes (named in the consent text). Azure's contains `{region}`: use `host_for`.
    pub host: String,
    pub docs: String,
    pub needs_region: bool,
    /// Upload-then-poll providers: about 1-3 s slower than the others.
    pub slow: bool,
    /// At least one request fact was not confirmed by the provider's docs (see `notes`).
    pub experimental: bool,
    #[serde(default)]
    pub notes: String,
    pub max_seconds: u32,
    pub(super) style: Style,
    #[serde(default)]
    pub(super) url: String,
    pub(super) auth: (String, String),
    #[serde(default)]
    pub(super) headers: BTreeMap<String, String>,
    #[serde(default)]
    pub(super) query: BTreeMap<String, String>,
    #[serde(default)]
    pub(super) file_field: String,
    #[serde(default)]
    pub(super) model_field: String,
    #[serde(default)]
    pub(super) fields: BTreeMap<String, String>,
    pub(super) json_field: Option<JsonField>,
    pub(super) lang: Lang,
    #[serde(default)]
    pub(super) body: String,
    /// Gemini's `generationConfig`.
    #[serde(default)]
    pub(super) generation_config: serde_json::Value,
    pub(super) upload: Option<Upload>,
    pub(super) create: Option<Create>,
    pub(super) status: Option<PollStatus>,
    #[serde(default)]
    pub(super) result: String,
    #[serde(default)]
    pub(super) cleanup: Vec<String>,
    pub(super) text: String,
    /// The provider's streaming WebSocket, if it has one (see `live`).
    pub live: Option<Live>,
}

/// A live (streaming) API from the registry: words arrive while the user speaks.
#[derive(Deserialize, Debug)]
pub struct Live {
    pub models: Vec<String>,
    pub default_model: String,
    pub max_seconds: u32,
    #[serde(default)]
    pub experimental: bool,
    #[serde(default)]
    pub notes: String,
    pub(super) url: String,
    #[serde(default)]
    pub(super) query: BTreeMap<String, String>,
    /// The chosen batch model -> its live counterpart.
    #[serde(default)]
    pub(super) map: BTreeMap<String, String>,
    pub(super) lang: Option<Lang>,
    /// Native header; None = the provider's batch `auth`.
    pub(super) auth: Option<(String, String)>,
    /// How a browser connects (a short-lived token); only Chrome uses it, `probe` checks its endpoint.
    pub(super) browser: Option<LiveBrowser>,
    #[serde(default)]
    pub(super) start: String,
    pub(super) start_auto: Option<String>,
    /// Hold the audio until a message matching this arrives.
    pub(super) ready: Option<BTreeMap<String, serde_json::Value>>,
    #[serde(default = "rate_16k")]
    pub(super) rate: u32,
    /// "" = binary pcm_s16le frames; otherwise a JSON text template with `{audio}` (base64).
    #[serde(default)]
    pub(super) audio: String,
    pub(super) messages: Vec<LiveRule>,
    #[serde(default)]
    pub(super) join: String,
    /// Sent when the user stops (`{seq}` = audio frames sent); None = just close.
    pub(super) end: Option<String>,
    /// "final": the first final after `end` means every final has arrived.
    #[serde(default)]
    pub(super) end_done: String,
}

impl Live {
    /// The live model for the chosen (batch) model: its mapped counterpart, the same id when it is also a
    /// live model, else the live default. Same rule on Android and Chrome.
    pub fn model_for<'a>(&'a self, model: &'a str) -> &'a str {
        match self.map.get(model) {
            Some(m) => m,
            None if self.models.iter().any(|m| m == model) => model,
            None => &self.default_model,
        }
    }
}

pub(super) fn rate_16k() -> u32 {
    16_000
}

#[derive(Deserialize, Debug)]
pub(super) struct LiveBrowser {
    pub(super) token: TokenSpec,
}

#[derive(Deserialize, Debug)]
pub(super) struct TokenSpec {
    pub(super) url: String,
    #[serde(default)]
    pub(super) body: String,
}

#[derive(Deserialize, Debug)]
pub(super) struct LiveRule {
    #[serde(rename = "match")]
    pub(super) when: BTreeMap<String, serde_json::Value>,
    #[serde(rename = "do")]
    pub(super) action: String,
    #[serde(default)]
    pub(super) text: String,
}

/// A provider left out on purpose, with the reason the UI shows.
#[derive(Deserialize, Debug)]
pub struct Excluded {
    pub id: String,
    pub name: String,
    pub reason: String,
}

#[derive(Deserialize)]
pub(super) struct Registry {
    pub(super) prompt: String,
    pub(super) locales: HashMap<String, String>,
    /// For `lang.format` "name" (Lemonfox): "en" -> "english".
    pub(super) language_names: HashMap<String, String>,
    pub(super) providers: Vec<Provider>,
    pub(super) excluded: Vec<Excluded>,
}

pub(super) fn registry() -> &'static Registry {
    static R: OnceLock<Registry> = OnceLock::new();
    R.get_or_init(|| serde_json::from_str(include_str!("../../../../../providers/cloud-stt.json")).expect("providers/cloud-stt.json is valid (checked by a test)"))
}

/// Every supported provider, in the registry's order.
pub fn providers() -> &'static [Provider] {
    &registry().providers
}

/// Providers deliberately not supported, with the reason.
pub fn excluded() -> &'static [Excluded] {
    &registry().excluded
}

pub fn provider(id: &str) -> Option<&'static Provider> {
    if id == CUSTOM {
        return Some(custom::template());
    }
    providers().iter().find(|p| p.id == id)
}

impl Provider {
    /// The host the audio goes to; for Azure `region` is a region ("westeurope") or the resource's host
    /// or endpoint ("https://me.cognitiveservices.azure.com/"). An unusable Azure value shows as typed.
    pub fn host_for(&self, region: &str) -> String {
        if !self.needs_region {
            return self.host.clone();
        }
        azure_host(region, &self.host).unwrap_or_else(|| self.host.replace("{region}", region.trim()))
    }

    /// Show this and get an explicit opt-in before ever enabling the provider.
    pub fn disclosure(&self, region: &str) -> String {
        format!("Your audio is sent to {} ({}) over the internet for transcription, under {}'s terms. Voicio does not send audio anywhere unless you turn this on.", self.maker, self.host_for(region), self.maker)
    }

    pub(super) fn model<'a>(&'a self, model: &'a str) -> &'a str {
        if model.is_empty() { &self.default_model } else { model }
    }

    /// Words can stream in while speaking (desktop: any provider with a `live` API).
    pub fn live_supported(&self) -> bool {
        self.live.is_some()
    }
}
