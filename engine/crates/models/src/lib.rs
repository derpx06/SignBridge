//! Voicio's models: what exists, which tier fits this machine, whether the files are installed
//! and intact, and the downloader. This crate holds all of the app's model-download network code;
//! dictation itself never needs the network once the files are on disk.
//!
//! Every file is pinned by SHA-256 in `catalog_data.rs`, so a changed, truncated or tampered file
//! is rejected whichever server it came from.

mod catalog_data;
mod install;

pub use install::{install, Cancel, InstallError, Progress};

use std::path::Path;

/// One file of a model, pinned by size and SHA-256.
pub struct FileSpec {
    /// Path relative to the models folder.
    pub path: &'static str,
    /// Where to download it (empty when it comes out of an archive).
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

pub enum Source {
    Files(&'static [FileSpec]),
    /// A `.tar.bz2` whose entries are exactly the listed paths (other entries are ignored).
    Archive { url: &'static str, size: u64, sha256: &'static str, files: &'static [FileSpec] },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    VoiceDetection,
    Speech,
    Cleanup,
    /// Who spoke when, for meeting notes.
    Speakers,
}

pub struct Model {
    pub id: &'static str,
    /// The model's own name, first: "IndicConformer Hindi", "Parakeet v3".
    pub name: &'static str,
    /// Who made it, for "<languages> · by <maker>".
    pub maker: &'static str,
    pub kind: Kind,
    /// One line a non-expert can act on.
    pub summary: &'static str,
    pub detail: &'static str,
    /// Extra memory while loaded.
    pub ram_mb: u32,
    pub license: &'static str,
    /// Credit the licence requires us to show (About page and Models page).
    pub credit: &'static str,
    pub source: Source,
    /// Not part of any tier: a language pack the user adds from the Model library.
    pub optional: bool,
    /// Languages it understands, for people (empty for models that are not speech models).
    pub languages: &'static str,
    /// Caveat shown beside the model (empty for none).
    pub note: &'static str,
    /// The speech engine can run it today. False: downloadable, engine support coming.
    pub engine_ready: bool,
    /// Licence-clean and loadable, but not verified end to end by us. Shown with a caveat; never pre-selected.
    pub experimental: bool,
}

impl Model {
    pub fn files(&self) -> &'static [FileSpec] {
        match &self.source {
            Source::Files(files) | Source::Archive { files, .. } => files,
        }
    }

    /// Bytes to download.
    pub fn download_bytes(&self) -> u64 {
        match &self.source {
            Source::Files(files) => files.iter().map(|f| f.size).sum(),
            Source::Archive { size, .. } => *size,
        }
    }

    /// Bytes still to download into `dir` (what `install` will fetch): zero when installed.
    pub fn missing_bytes(&self, dir: &Path) -> u64 {
        match &self.source {
            Source::Files(files) => files.iter().filter(|f| !present(dir, f)).map(|f| f.size).sum(),
            Source::Archive { size, files, .. } => {
                if files.iter().all(|f| present(dir, f)) {
                    0
                } else {
                    *size
                }
            }
        }
    }

    /// Bytes on disk once installed.
    pub fn installed_bytes(&self) -> u64 {
        self.files().iter().map(|f| f.size).sum()
    }
}

pub static CATALOG: &[Model] = &[
    Model {
        id: "speakers",
        name: "Speaker labels",
        maker: "pyannote + 3D-Speaker",
        kind: Kind::Speakers,
        summary: "Tells the people in a meeting apart, so notes say who said what.",
        detail: "Two small models that run once when a meeting recording stops. Needed for speaker names in meeting notes; dictation never uses them.",
        ram_mb: 120,
        license: "MIT + Apache-2.0",
        credit: "pyannote segmentation 3.0 (CNRS, MIT) and 3D-Speaker CAM++ (Alibaba, Apache-2.0), sherpa-onnx exports",
        source: Source::Files(catalog_data::SPEAKERS),
        optional: true,
        languages: "",
        note: "",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "silero-vad",
        name: "Silero VAD",
        maker: "Silero",
        kind: Kind::VoiceDetection,
        summary: "Best all-round: finds where you are speaking, so silence is never transcribed.",
        detail: "A tiny model that runs all the time while you dictate.",
        ram_mb: 5,
        license: "MIT",
        credit: "Silero VAD, MIT licence",
        source: Source::Files(catalog_data::SILERO),
        optional: false,
        languages: "",
        note: "",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "parakeet-110m",
        name: "Parakeet 110M",
        maker: "NVIDIA",
        kind: Kind::Speech,
        summary: "Best all-round: fast, light and accurate English speech recognition. Good on any laptop.",
        detail: "NVIDIA Parakeet TDT, 110 million parameters, int8. About 25 seconds of speech per second of compute on a modern CPU.",
        ram_mb: 310,
        license: "CC-BY-4.0",
        credit: "NVIDIA Parakeet TDT 110M, CC-BY-4.0, via sherpa-onnx",
        source: Source::Archive {
            url: catalog_data::PARAKEET_110M_ARCHIVE_URL,
            size: catalog_data::PARAKEET_110M_ARCHIVE_SIZE,
            sha256: catalog_data::PARAKEET_110M_ARCHIVE_SHA256,
            files: catalog_data::PARAKEET_110M,
        },
        optional: false,
        languages: "English",
        note: "",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "parakeet-0.6b-v2",
        name: "Parakeet 0.6B",
        maker: "NVIDIA",
        kind: Kind::Speech,
        summary: "Best accuracy: the most accurate English option. Needs a computer with 16 GB of memory.",
        detail: "NVIDIA Parakeet TDT, 600 million parameters, int8. Noticeably better on accents, names and noisy rooms; slower to load.",
        ram_mb: 1500,
        license: "CC-BY-4.0",
        credit: "NVIDIA Parakeet TDT 0.6B v2, CC-BY-4.0, via sherpa-onnx",
        source: Source::Files(catalog_data::PARAKEET_06B),
        optional: false,
        languages: "English",
        note: "",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "s1-mini",
        name: "S1-mini",
        maker: "Superwhisper",
        kind: Kind::Cleanup,
        summary: "Best all-round: adds punctuation, removes fillers and fixes numbers after you speak.",
        detail: "A small language model that tidies the text. Voicio rejects any rewrite that changes your meaning and falls back to the raw text.",
        ram_mb: 420,
        license: "Apache-2.0",
        credit: "\"S1-mini\" by \"Superwhisper\" (based on Qwen3-0.6B, Alibaba Cloud), Apache-2.0",
        source: Source::Files(catalog_data::S1_MINI),
        optional: false,
        languages: "English",
        note: "",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "qwen2.5-0.5b",
        name: "Qwen2.5 0.5B",
        maker: "Alibaba Cloud",
        kind: Kind::Cleanup,
        summary: "Small general-purpose model. In our test it fixed about half the sentences exactly, clearly fewer than S1-mini.",
        detail: "A general instruction model (500 million parameters, Q4_K_M) told to fix grammar and fillers only. Voicio rejects any rewrite that changes your meaning and falls back to simple rules.",
        ram_mb: 650,
        license: "Apache-2.0",
        credit: "Qwen2.5-0.5B-Instruct by Alibaba Cloud, Apache-2.0",
        source: Source::Files(catalog_data::QWEN25_05B),
        optional: true,
        languages: "English",
        note: "Experimental: not trained for dictation clean-up; 49% exact vs S1-mini 71% in our test. Needs about 0.7 GB of memory.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "qwen2.5-1.5b",
        name: "Qwen2.5 1.5B",
        maker: "Alibaba Cloud",
        kind: Kind::Cleanup,
        summary: "Medium general model. In our test it was about 3 times slower than S1-mini and less accurate.",
        detail: "A general instruction model (1.5 billion parameters, Q4_K_M) told to fix grammar and fillers only. Voicio rejects any rewrite that changes your meaning and falls back to simple rules.",
        ram_mb: 1300,
        license: "Apache-2.0",
        credit: "Qwen2.5-1.5B-Instruct by Alibaba Cloud, Apache-2.0",
        source: Source::Files(catalog_data::QWEN25_15B),
        optional: true,
        languages: "English",
        note: "Experimental: not trained for dictation clean-up; 63% exact vs S1-mini 71% in our test. Needs about 1.3 GB of memory.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "smollm2-1.7b",
        name: "SmolLM2 1.7B",
        maker: "Hugging Face",
        kind: Kind::Cleanup,
        summary: "Medium general model from Hugging Face. Not measured by us yet.",
        detail: "A general instruction model (1.7 billion parameters, Q4_K_M) told to fix grammar and fillers only. Voicio rejects any rewrite that changes your meaning and falls back to simple rules.",
        ram_mb: 1250,
        license: "Apache-2.0",
        credit: "SmolLM2-1.7B-Instruct by Hugging Face, Apache-2.0",
        source: Source::Files(catalog_data::SMOLLM2_17B),
        optional: true,
        languages: "English",
        note: "Experimental: untested, not trained for dictation clean-up. Needs about 1.3 GB of memory.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "qwen3-4b",
        name: "Qwen3 4B",
        maker: "Alibaba Cloud",
        kind: Kind::Cleanup,
        summary: "Largest general model. Not measured by us yet; slow and needs a computer with 8 GB of memory.",
        detail: "A general instruction model (4 billion parameters, Q4_K_M) told to fix grammar and fillers only. Voicio rejects any rewrite that changes your meaning and falls back to simple rules.",
        ram_mb: 2900,
        license: "Apache-2.0",
        credit: "Qwen3-4B by Alibaba Cloud, Apache-2.0",
        source: Source::Files(catalog_data::QWEN3_4B),
        optional: true,
        languages: "English",
        note: "Experimental: untested and slow on most laptops. Needs about 3 GB of memory.",
        engine_ready: true,
        experimental: true,
    },
    // ---- Model library: optional language packs. Pinned like every other file; the speech worker
    // runs all of them (transducer, NeMo CTC, Whisper: see docs/research/engine-model-support.md).
    Model {
        id: "indic-hi",
        name: "IndicConformer Hindi",
        maker: "AI4Bharat",
        kind: Kind::Speech,
        summary: "Hindi speech recognition from AI4Bharat's IndicConformer, int8.",
        detail: "A community export of AI4Bharat IndicConformer for sherpa-onnx (NeMo CTC). Not made or checked by AI4Bharat or Voicio: community export, quality unverified.",
        ram_mb: 450,
        license: "MIT",
        credit: "IndicConformer Hindi (AI4Bharat), community sherpa-onnx export by parismitaglobalsolutions, MIT",
        source: Source::Files(catalog_data::INDIC_HI),
        optional: true,
        languages: "Hindi",
        note: "Community export, quality unverified.",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "parakeet-v3",
        name: "Parakeet v3",
        maker: "NVIDIA",
        kind: Kind::Speech,
        summary: "Best multilingual: one model for English, German, French, Spanish, Italian, Dutch, Polish, Portuguese, Russian, Ukrainian and 15 more.",
        detail: "NVIDIA Parakeet TDT 0.6B v3, int8, with automatic language detection. Same size class as the English 0.6B model.",
        ram_mb: 1500,
        license: "CC-BY-4.0",
        credit: "NVIDIA Parakeet TDT 0.6B v3, CC-BY-4.0, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::PARAKEET_V3),
        optional: true,
        languages: "25 European languages: English, German, French, Spanish, Italian, Polish…",
        note: "",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "whisper-small",
        name: "Whisper small",
        maker: "OpenAI",
        kind: Kind::Speech,
        summary: "The widest language coverage, including Hindi. Less accurate than the dedicated models.",
        detail: "OpenAI Whisper small, multilingual, int8, via sherpa-onnx.",
        ram_mb: 1000,
        license: "MIT",
        credit: "OpenAI Whisper small, MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::WHISPER_SMALL),
        optional: true,
        languages: "99 languages incl. Hindi, Arabic, Chinese, Japanese",
        note: "Verified on English; Hindi output from the small model was garbled in testing, use the Hindi pack for Hindi.",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "whisper-tiny-en",
        name: "Whisper tiny.en",
        maker: "OpenAI",
        kind: Kind::Speech,
        summary: "Fastest Whisper: the smallest English model. Fast, but clearly less accurate than Parakeet.",
        detail: "OpenAI Whisper tiny.en, int8, via sherpa-onnx. LibriSpeech test-clean/other WER 8.44 / 14.86 (OpenAI model card, FP32).",
        ram_mb: 285,
        license: "Apache-2.0",
        credit: "OpenAI Whisper tiny.en, Apache-2.0, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::WHISPER_TINY_EN),
        optional: true,
        languages: "English",
        note: "Low accuracy; only for very small machines.",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "whisper-base",
        name: "Whisper base",
        maker: "OpenAI",
        kind: Kind::Speech,
        summary: "A small multilingual model. Better than tiny, still well behind the dedicated models.",
        detail: "OpenAI Whisper base, multilingual, int8, via sherpa-onnx. LibriSpeech test-clean/other WER 5.01 / 12.85 (OpenAI model card, FP32).",
        ram_mb: 360,
        license: "Apache-2.0",
        credit: "OpenAI Whisper base, Apache-2.0, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::WHISPER_BASE),
        optional: true,
        languages: "99 languages incl. Hindi, Arabic, Chinese, Japanese",
        note: "May invent words on silence or noise.",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "indic-ta",
        name: "IndicConformer Tamil",
        maker: "AI4Bharat",
        kind: Kind::Speech,
        summary: "Tamil speech recognition from AI4Bharat's IndicConformer, int8.",
        detail: "A community export of AI4Bharat IndicConformer for sherpa-onnx (NeMo CTC). Independent FLEURS test (first 100 sentences): WER 33.5, CER 16.7. Not made or checked by AI4Bharat or Voicio.",
        ram_mb: 330,
        license: "MIT",
        credit: "IndicConformer Tamil (AI4Bharat), community sherpa-onnx export by csndhanasekar, MIT",
        source: Source::Files(catalog_data::INDIC_TA),
        optional: true,
        languages: "Tamil",
        note: "Community export; accuracy measured by a third party only.",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "nemo-de",
        name: "NeMo FastConformer German",
        maker: "NVIDIA",
        kind: Kind::Speech,
        summary: "German speech recognition with punctuation and capitals, in a small download.",
        detail: "NVIDIA NeMo FastConformer hybrid large (German, punctuation and case), transducer, int8, via sherpa-onnx.",
        ram_mb: 165,
        license: "CC-BY-4.0",
        credit: "NVIDIA NeMo FastConformer German, CC-BY-4.0, via sherpa-onnx",
        source: Source::Archive {
            url: catalog_data::NEMO_DE_ARCHIVE_URL,
            size: catalog_data::NEMO_DE_ARCHIVE_SIZE,
            sha256: catalog_data::NEMO_DE_ARCHIVE_SHA256,
            files: catalog_data::NEMO_DE,
        },
        optional: true,
        languages: "German, with punctuation",
        note: "Experimental: not tested by us end to end and no accuracy figure was verified. Parakeet v3 also covers German.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "whisper-small-en",
        name: "Whisper small.en",
        maker: "OpenAI",
        kind: Kind::Speech,
        summary: "Good English accuracy at a moderate size. A step up from Whisper base.",
        detail: "OpenAI Whisper small.en (English-only), int8, via sherpa-onnx.",
        ram_mb: 1000,
        license: "MIT",
        credit: "OpenAI Whisper small.en, MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::WHISPER_SMALL_EN),
        optional: true,
        languages: "English",
        note: "May invent words on silence or noise. Parakeet is more accurate and faster.",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "whisper-base-en",
        name: "Whisper base.en",
        maker: "OpenAI",
        kind: Kind::Speech,
        summary: "A small English-only Whisper. Better than tiny.en, light on memory.",
        detail: "OpenAI Whisper base.en (English-only), int8, via sherpa-onnx.",
        ram_mb: 360,
        license: "MIT",
        credit: "OpenAI Whisper base.en, MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::WHISPER_BASE_EN),
        optional: true,
        languages: "English",
        note: "May invent words on silence or noise.",
        engine_ready: true,
        experimental: false,
    },
    Model {
        id: "whisper-medium-en",
        name: "Whisper medium.en",
        maker: "OpenAI",
        kind: Kind::Speech,
        summary: "Large, slow Whisper for English. Needs a strong computer.",
        detail: "OpenAI Whisper medium.en (English-only), int8, via sherpa-onnx. About 950 MB on disk.",
        ram_mb: 2600,
        license: "MIT",
        credit: "OpenAI Whisper medium.en, MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::WHISPER_MEDIUM_EN),
        optional: true,
        languages: "English",
        note: "Experimental: slow on CPU and heavy on memory; Parakeet 0.6B is both more accurate and faster. Not tested by us end to end.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "whisper-distil-small-en",
        name: "Distil-Whisper small.en",
        maker: "Hugging Face",
        kind: Kind::Speech,
        summary: "A faster, slimmer small English Whisper made by distillation.",
        detail: "Distil-Whisper small.en: Whisper small.en distilled by Hugging Face to run faster with similar accuracy on English. int8, via sherpa-onnx.",
        ram_mb: 800,
        license: "MIT",
        credit: "Distil-Whisper small.en (Hugging Face), MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::WHISPER_DISTIL_SMALL_EN),
        optional: true,
        languages: "English",
        note: "Experimental: not tested by us end to end.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "whisper-distil-medium-en",
        name: "Distil-Whisper medium.en",
        maker: "Hugging Face",
        kind: Kind::Speech,
        summary: "Near medium.en accuracy with a much smaller, faster decoder. English only.",
        detail: "Distil-Whisper medium.en: distilled from Whisper medium.en by Hugging Face (about 6x faster than Whisper large-v2 on the model card). int8, via sherpa-onnx.",
        ram_mb: 1500,
        license: "MIT",
        credit: "Distil-Whisper medium.en (Hugging Face), MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::WHISPER_DISTIL_MEDIUM_EN),
        optional: true,
        languages: "English",
        note: "Experimental: not tested by us end to end. Parakeet 0.6B is still the better choice on speed and accuracy.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "whisper-turbo",
        name: "Whisper large-v3 turbo",
        maker: "OpenAI",
        kind: Kind::Speech,
        summary: "The best Whisper for many languages: near large-v3 accuracy, much faster. Heavy download.",
        detail: "OpenAI Whisper large-v3-turbo (pruned decoder), 99 languages with auto-detect, int8, via sherpa-onnx. About 1 GB on disk.",
        ram_mb: 2800,
        license: "MIT",
        credit: "OpenAI Whisper large-v3-turbo, MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::WHISPER_TURBO),
        optional: true,
        languages: "99 languages incl. Hindi, Arabic, Chinese, Japanese",
        note: "Experimental: needs 8 GB+ of memory and is slow on CPU; may invent words on silence. Not tested by us end to end.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "whisper-distil-large-v3",
        name: "Distil-Whisper large-v3",
        maker: "Hugging Face",
        kind: Kind::Speech,
        summary: "Large-v3 quality on English in a faster package. English only.",
        detail: "Distil-Whisper large-v3, distilled by Hugging Face from Whisper large-v3 (within about 1% WER of it on the model card, several times faster). int8, via sherpa-onnx. About 1 GB on disk.",
        ram_mb: 2700,
        license: "MIT",
        credit: "Distil-Whisper large-v3 (Hugging Face), MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::WHISPER_DISTIL_LARGE_V3),
        optional: true,
        languages: "English",
        note: "Experimental: needs 8 GB+ of memory. Parakeet 0.6B v2 is lighter and benchmarks in the same range on English. Not tested by us end to end.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "gigaam-ru",
        name: "GigaAM v3 Russian",
        maker: "SberDevices",
        kind: Kind::Speech,
        summary: "Russian speech recognition from the GigaAM v3 CTC model, with a clean licence.",
        detail: "GigaAM v3 CTC (Russian), exported to sherpa-onnx (NeMo CTC), int8.",
        ram_mb: 420,
        license: "MIT",
        credit: "GigaAM v3 (SberDevices/GigaChat team), MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::GIGAAM_RU),
        optional: true,
        languages: "Russian",
        note: "Experimental: not tested by us end to end. Parakeet v3 also covers Russian.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "nemo-ja",
        name: "Parakeet Japanese 0.6B",
        maker: "NVIDIA",
        kind: Kind::Speech,
        summary: "Japanese speech recognition from NVIDIA Parakeet. Large download.",
        detail: "NVIDIA parakeet-tdt_ctc-0.6b-ja, CTC head, int8. NVIDIA reports character error rates of about 6 to 13% on JSUT, Common Voice and TEDxJP.",
        ram_mb: 1100,
        license: "CC-BY-4.0",
        credit: "NVIDIA Parakeet TDT-CTC 0.6B Japanese, CC-BY-4.0, via sherpa-onnx",
        source: Source::Files(catalog_data::NEMO_JA),
        optional: true,
        languages: "Japanese",
        note: "Experimental: not tested by us end to end.",
        engine_ready: true,
        experimental: true,
    },
    Model {
        id: "moonshine-base-en",
        name: "Moonshine base",
        maker: "Useful Sensors",
        kind: Kind::Speech,
        summary: "Tiny, very fast English recognition built for edge devices.",
        detail: "Moonshine base English, int8, via sherpa-onnx. Designed for short, live speech.",
        ram_mb: 300,
        license: "MIT",
        credit: "Moonshine (Useful Sensors), MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::MOONSHINE_BASE_EN),
        optional: true,
        languages: "English",
        note: "Coming soon: Voicio's speech engine cannot run Moonshine yet.",
        engine_ready: false,
        experimental: false,
    },
    Model {
        id: "moonshine-tiny-en",
        name: "Moonshine tiny",
        maker: "Useful Sensors",
        kind: Kind::Speech,
        summary: "The smallest and fastest English model in the library.",
        detail: "Moonshine tiny English, int8, via sherpa-onnx.",
        ram_mb: 200,
        license: "MIT",
        credit: "Moonshine (Useful Sensors), MIT, via sherpa-onnx (csukuangfj)",
        source: Source::Files(catalog_data::MOONSHINE_TINY_EN),
        optional: true,
        languages: "English",
        note: "Coming soon: Voicio's speech engine cannot run Moonshine yet.",
        engine_ready: false,
        experimental: false,
    },
    Model {
        id: "canary-180m-flash",
        name: "Canary 180M Flash",
        maker: "NVIDIA",
        kind: Kind::Speech,
        summary: "Small NVIDIA model for English, German, French and Spanish that can also translate.",
        detail: "NVIDIA Canary-180M-Flash (encoder-decoder), English, Spanish, German and French, int8, via sherpa-onnx.",
        ram_mb: 400,
        license: "CC-BY-4.0",
        credit: "NVIDIA Canary 180M Flash, CC-BY-4.0, via sherpa-onnx",
        source: Source::Files(catalog_data::CANARY_180M),
        optional: true,
        languages: "English, Spanish, German, French",
        note: "Coming soon: Voicio's speech engine cannot run Canary yet.",
        engine_ready: false,
        experimental: false,
    },
    Model {
        id: "silero-vad-int8",
        name: "Silero VAD int8",
        maker: "Silero",
        kind: Kind::VoiceDetection,
        summary: "A quarter-size copy of the default voice detector. Same job, smaller file.",
        detail: "Silero VAD v5 quantised to int8 (about 0.2 MB).",
        ram_mb: 3,
        license: "MIT",
        credit: "Silero VAD, MIT licence, int8 export via sherpa-onnx",
        source: Source::Files(catalog_data::SILERO_INT8),
        optional: true,
        languages: "Any language",
        note: "Coming soon: Voicio loads one fixed voice-detector file today, and the saving is tiny.",
        engine_ready: false,
        experimental: false,
    },
];

/// Every model in the catalog.
pub fn all() -> impl Iterator<Item = &'static Model> {
    CATALOG.iter()
}

/// Optional language packs for the Model library (optional cleanup models are listed by `cleanup_models`, not here).
pub fn library() -> impl Iterator<Item = &'static Model> {
    CATALOG.iter().filter(|m| m.optional && m.kind != Kind::Cleanup && m.kind != Kind::Speakers)
}

/// Models offered as text clean-up, S1-mini first.
pub fn cleanup_models() -> impl Iterator<Item = &'static Model> {
    CATALOG.iter().filter(|m| m.kind == Kind::Cleanup)
}

/// The GGUF file of a cleanup model, relative to the models folder.
pub fn cleanup_file(m: &Model) -> &'static str {
    m.files().iter().map(|f| f.path).find(|p| p.ends_with(".gguf")).unwrap_or_default()
}

pub fn model(id: &str) -> Option<&'static Model> {
    CATALOG.iter().find(|m| m.id == id)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    /// Speech model plus rule-based cleanup: smallest and fastest.
    Lite,
    /// Lite plus the cleanup model.
    Standard,
    /// The big speech model plus the cleanup model.
    Quality,
}

impl Tier {
    pub const ALL: [Tier; 3] = [Tier::Lite, Tier::Standard, Tier::Quality];

    pub fn name(self) -> &'static str {
        match self {
            Tier::Lite => "Lite",
            Tier::Standard => "Standard",
            Tier::Quality => "Quality",
        }
    }

    /// The pack's name for people (the stored id stays `name().to_lowercase()`).
    pub fn label(self) -> &'static str {
        match self {
            Tier::Lite => "Lite",
            Tier::Standard => "Balanced",
            Tier::Quality => "Max",
        }
    }

    /// One sentence for the pack's card.
    pub fn line(self) -> &'static str {
        match self {
            Tier::Lite => "Fastest and lightest. A simple tidy-up: capitals and full stops.",
            Tier::Standard => "Smart clean-up of punctuation, fillers and numbers. Right for most people.",
            Tier::Quality => "The most accurate. Best with accents, names, jargon and noisy rooms.",
        }
    }

    /// Accuracy and speed out of five, for the segment bars.
    pub fn scores(self) -> (i32, i32) {
        match self {
            Tier::Lite => (3, 5),
            Tier::Standard => (4, 4),
            Tier::Quality => (5, 2),
        }
    }

    pub fn parse(text: &str) -> Option<Tier> {
        Tier::ALL.into_iter().find(|t| t.name().eq_ignore_ascii_case(text))
    }

    pub fn summary(self) -> &'static str {
        match self {
            Tier::Lite => "Fast and light. Tidies your text with simple rules (capital letters, full stops).",
            Tier::Standard => "Adds smart cleanup of punctuation, fillers, grammar and numbers. Stays under 1 GB of memory in total.",
            Tier::Quality => "The most accurate speech model, plus smart cleanup. Needs about 16 GB of memory.",
        }
    }

    /// The pack's one-word promise, shown on its card.
    pub fn tagline(self) -> &'static str {
        match self {
            Tier::Lite => "Efficient",
            Tier::Standard => "Balanced, recommended",
            Tier::Quality => "Highest accuracy",
        }
    }

    pub fn speed(self) -> &'static str {
        match self {
            Tier::Lite => "Fastest to start and to type",
            Tier::Standard => "Fast; smart cleanup adds a moment after you stop",
            Tier::Quality => "Slower to load and to type",
        }
    }

    pub fn audience(self) -> &'static str {
        match self {
            Tier::Lite => "Older or low-memory laptops (4 to 8 GB), or if you only want quick notes.",
            Tier::Standard => "Most people on an 8 GB or larger computer.",
            Tier::Quality => "16 GB or more of memory; accents, names, jargon and noisy rooms.",
        }
    }

    pub fn model_ids(self) -> &'static [&'static str] {
        match self {
            Tier::Lite => &["silero-vad", "parakeet-110m"],
            Tier::Standard => &["silero-vad", "parakeet-110m", "s1-mini"],
            Tier::Quality => &["silero-vad", "parakeet-0.6b-v2", "s1-mini"],
        }
    }

    pub fn models(self) -> impl Iterator<Item = &'static Model> {
        self.model_ids().iter().filter_map(|id| model(id))
    }

    /// Whether the cleanup model is part of this tier.
    pub fn cleanup(self) -> bool {
        self != Tier::Lite
    }

    /// Memory the tier needs while dictating.
    pub fn ram_mb(self) -> u32 {
        self.models().map(|m| m.ram_mb).sum()
    }

    pub fn download_bytes(self) -> u64 {
        self.models().map(Model::download_bytes).sum()
    }
}

/// The tier that fits this machine: never one that would leave the system short of memory.
/// The floor is an 8 GB, 4-core laptop. Quality is never picked automatically: it is a choice
/// for people with 16 GB or more who want the most accurate model.
pub fn recommended_tier(total_mb: f64, cores: usize) -> Tier {
    if total_mb >= 7_000.0 && cores >= 4 {
        Tier::Standard
    } else {
        Tier::Lite
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Status {
    Installed,
    Missing,
    /// Some files are present (an interrupted install or a deleted file).
    Incomplete,
}

/// The file exists with the right size and can be opened (an unreadable file is not installed).
pub(crate) fn present(dir: &Path, f: &FileSpec) -> bool {
    let path = dir.join(f.path);
    std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == f.size) && std::fs::File::open(&path).is_ok()
}

/// Fast check by presence and size: enough to decide whether dictation can start.
pub fn status(dir: &Path, model: &Model) -> Status {
    let files = model.files();
    let found = files.iter().filter(|f| present(dir, f)).count();
    if found == files.len() {
        Status::Installed
    } else if found == 0 {
        Status::Missing
    } else {
        Status::Incomplete
    }
}

pub fn tier_installed(dir: &Path, tier: Tier) -> bool {
    tier.models().all(|m| status(dir, m) == Status::Installed)
}

/// Folder (under the models folder) of the tier's speech model, as the engine expects it.
pub fn speech_dir(tier: Tier) -> &'static str {
    let speech = tier.models().find(|m| m.kind == Kind::Speech).expect("every tier has a speech model");
    let path = speech.files()[0].path;
    path.rsplit_once('/').map_or(path, |(dir, _)| dir)
}

/// Dictation can run: voice detection and the speech model are installed. The cleanup model is
/// optional, because a missing one only means rule-based cleanup.
pub fn can_dictate(dir: &Path, tier: Tier) -> bool {
    tier.models().filter(|m| m.kind != Kind::Cleanup).all(|m| status(dir, m) == Status::Installed)
}

/// Like [`can_dictate`], but a chosen speech model (an installed language pack) stands in for the
/// tier's own speech model, so a custom model works without the tier's one being downloaded too.
pub fn can_dictate_with(dir: &Path, tier: Tier, speech: Option<&Model>) -> bool {
    match speech {
        Some(m) if status(dir, m) == Status::Installed => {
            tier.models().filter(|t| t.kind == Kind::VoiceDetection).all(|t| status(dir, t) == Status::Installed)
        }
        _ => can_dictate(dir, tier),
    }
}

/// The cleanup model `id` (a catalog id of Kind::Cleanup) is fully installed.
pub fn cleanup_model_installed(dir: &Path, id: &str) -> bool {
    model(id).is_some_and(|m| m.kind == Kind::Cleanup && status(dir, m) == Status::Installed)
}

/// Models of a tier that still need downloading.
pub fn missing(dir: &Path, tier: Tier) -> Vec<&'static Model> {
    tier.models().filter(|m| status(dir, m) != Status::Installed).collect()
}

/// Re-hashes the given installed models and deletes any file whose checksum differs (a same-size
/// corrupt file passes `status` but crashes the native loader). Returns the names of the models that
/// were damaged; they show as incomplete afterwards, so the Models page offers the download again.
pub fn remove_damaged(dir: &Path, models: &[&Model]) -> Vec<&'static str> {
    let mut cache = Verified::load(dir);
    let mut changed = false;
    let mut damaged = Vec::new();
    for model in models.iter().filter(|m| status(dir, m) != Status::Missing) {
        let mut bad = false;
        for file in model.files() {
            let path = dir.join(file.path);
            if !path.is_file() {
                continue;
            }
            let stamp = Verified::stamp(&path);
            if stamp.is_some() && cache.0.get(file.path) == stamp.as_ref() {
                continue; // same size and modification time as when it last hashed correctly
            }
            match install::sha256_file(&path) {
                Ok(d) if d == file.sha256 => {
                    if let Some(stamp) = stamp {
                        cache.0.insert(file.path.to_string(), stamp);
                        changed = true;
                    }
                }
                Ok(_) => {
                    let _ = std::fs::remove_file(&path);
                    changed |= cache.0.remove(file.path).is_some();
                    bad = true;
                }
                Err(_) => {} // unreadable right now: leave it; `status` already says not installed
            }
        }
        if bad {
            damaged.push(model.name);
        }
    }
    if changed {
        cache.save(dir);
    }
    damaged
}

/// `.verified` in the models folder: (size, mtime) of files that already hashed correctly, so
/// the next start does not re-read 650 MB. A file that changes in any way is hashed again.
struct Verified(std::collections::HashMap<String, (u64, u128)>);

impl Verified {
    fn stamp(path: &Path) -> Option<(u64, u128)> {
        let m = std::fs::metadata(path).ok()?;
        let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
        Some((m.len(), t.as_nanos()))
    }

    fn load(dir: &Path) -> Self {
        let text = std::fs::read_to_string(dir.join(".verified")).unwrap_or_default();
        let mut map = std::collections::HashMap::new();
        for line in text.lines() {
            let mut p = line.splitn(3, '\t');
            if let (Some(Ok(size)), Some(Ok(nanos)), Some(path)) = (p.next().map(str::parse), p.next().map(str::parse), p.next()) {
                map.insert(path.to_string(), (size, nanos));
            }
        }
        Verified(map)
    }

    fn save(&self, dir: &Path) {
        let text: String = self.0.iter().map(|(path, (size, nanos))| format!("{size}\t{nanos}\t{path}\n")).collect();
        let tmp = dir.join(".verified.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join(".verified"));
        }
    }
}

/// Full check: re-hashes every file (ignoring the `.verified` cache). Slow for the big models, so only on request.
pub fn verify(dir: &Path, model: &Model) -> Result<(), String> {
    for file in model.files() {
        let path = dir.join(file.path);
        let digest = install::sha256_file(&path).map_err(|e| format!("{}: {e}", file.path))?;
        if digest != file.sha256 {
            return Err(format!("{} is damaged (checksum differs)", file.path));
        }
    }
    Ok(())
}

pub fn format_bytes(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{mb:.0} MB")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_fit_the_machine() {
        assert_eq!(recommended_tier(4_000.0, 2), Tier::Lite);
        assert_eq!(recommended_tier(8_000.0, 4), Tier::Standard);
        assert_eq!(recommended_tier(8_000.0, 2), Tier::Lite);
        assert_eq!(recommended_tier(32_000.0, 16), Tier::Standard); // Quality is opt-in
        assert_eq!(recommended_tier(16_000.0, 4), Tier::Standard);
    }

    #[test]
    fn every_tier_model_is_in_the_catalog_and_has_files() {
        for tier in Tier::ALL {
            assert_eq!(tier.models().count(), tier.model_ids().len(), "{tier:?}");
            assert!(tier.download_bytes() > 0);
        }
        assert!(CATALOG.iter().all(|m| m.files().iter().all(|f| f.sha256.len() == 64)));
    }

    #[test]
    fn every_entry_is_pinned_and_unique() {
        let mut ids = std::collections::HashSet::new();
        for m in CATALOG {
            assert!(ids.insert(m.id), "duplicate id {}", m.id);
            assert!(!m.summary.is_empty() && !m.license.is_empty() && !m.credit.is_empty(), "{}", m.id);
            for f in m.files() {
                assert!(f.size > 0 && f.sha256.len() == 64 && f.sha256.bytes().all(|b| b.is_ascii_hexdigit()), "{} {}", m.id, f.path);
                if let Source::Files(_) = m.source {
                    assert!(f.url.starts_with("https://"), "{} {}", m.id, f.path);
                }
            }
            if !m.engine_ready {
                assert!(!m.note.is_empty(), "{} needs a note explaining why it is not ready", m.id);
            }
        }
    }

    #[test]
    fn status_notices_missing_and_truncated_files() {
        let dir = tempfile::tempdir().unwrap();
        let m = model("silero-vad").unwrap();
        assert_eq!(status(dir.path(), m), Status::Missing);
        std::fs::write(dir.path().join("silero_vad.onnx"), b"short").unwrap();
        assert_eq!(status(dir.path(), m), Status::Missing); // wrong size does not count as present
        assert!(!tier_installed(dir.path(), Tier::Lite));
    }

    #[test]
    fn same_size_corrupt_file_is_found_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let m = model("silero-vad").unwrap();
        let f = &m.files()[0];
        std::fs::write(dir.path().join(f.path), vec![7u8; f.size as usize]).unwrap();
        assert_eq!(status(dir.path(), m), Status::Installed); // size alone looks fine
        assert_eq!(remove_damaged(dir.path(), &[m]), vec![m.name]);
        assert_eq!(status(dir.path(), m), Status::Missing);
        assert!(remove_damaged(dir.path(), &[m]).is_empty()); // nothing installed: nothing to report
    }

    #[test]
    fn verified_files_are_not_hashed_again_until_they_change() {
        let dir = tempfile::tempdir().unwrap();
        let m = model("silero-vad").unwrap();
        let f = &m.files()[0];
        let path = dir.path().join(f.path);
        std::fs::write(&path, vec![7u8; f.size as usize]).unwrap();
        // pretend the bytes are right: a stamp recorded for the current (size, mtime) skips the hash
        let mut cache = Verified(Default::default());
        cache.0.insert(f.path.to_string(), Verified::stamp(&path).unwrap());
        cache.save(dir.path());
        assert!(remove_damaged(dir.path(), &[m]).is_empty(), "trusted from .verified");
        assert!(path.exists());
        // touching the file invalidates the stamp, so the bad content is found
        let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
        drop(file);
        assert_eq!(remove_damaged(dir.path(), &[m]), vec![m.name]);
    }

    #[test]
    fn missing_bytes_follow_what_is_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let m = model("s1-mini").unwrap();
        assert_eq!(m.missing_bytes(dir.path()), m.download_bytes());
        let small = &m.files()[2]; // NOTICE
        std::fs::create_dir_all(dir.path().join("s1-mini")).unwrap();
        std::fs::File::create(dir.path().join(small.path)).unwrap().set_len(small.size).unwrap();
        assert_eq!(m.missing_bytes(dir.path()), m.download_bytes() - small.size);
        let archive = model("parakeet-110m").unwrap();
        assert_eq!(archive.missing_bytes(dir.path()), archive.download_bytes());
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_file_is_not_installed() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let m = model("silero-vad").unwrap();
        let path = dir.path().join(m.files()[0].path);
        std::fs::File::create(&path).unwrap().set_len(m.files()[0].size).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        let readable = std::fs::File::open(&path).is_ok(); // root ignores modes
        assert_eq!(status(dir.path(), m) == Status::Installed, readable);
    }

    #[test]
    fn speech_folder_matches_what_the_engine_loads() {
        assert_eq!(speech_dir(Tier::Lite), "sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8");
        assert_eq!(speech_dir(Tier::Standard), speech_dir(Tier::Lite));
        assert_eq!(speech_dir(Tier::Quality), "sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8");
    }

    #[test]
    fn dictation_needs_speech_and_voice_detection_but_not_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!can_dictate(dir.path(), Tier::Standard));
        for id in ["silero-vad", "parakeet-110m"] {
            for f in model(id).unwrap().files() {
                let path = dir.path().join(f.path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::File::create(path).unwrap().set_len(f.size).unwrap();
            }
        }
        assert!(can_dictate(dir.path(), Tier::Standard));
        assert!(!cleanup_model_installed(dir.path(), "s1-mini"));
    }

    #[test]
    fn cleanup_models_have_a_gguf_and_stay_out_of_the_language_library() {
        assert_eq!(cleanup_models().next().unwrap().id, "s1-mini");
        for m in cleanup_models() {
            assert!(cleanup_file(m).ends_with(".gguf"), "{}", m.id);
        }
        assert!(library().all(|m| m.kind != Kind::Cleanup));
        assert!(cleanup_models().filter(|m| m.optional).count() >= 3);
    }

    #[test]
    fn library_packs_are_pinned_and_honest_about_engine_support() {
        assert_eq!(library().count(), 20);
        for m in library() {
            assert!(!m.languages.is_empty());
            assert!(!Tier::ALL.iter().any(|t| t.model_ids().contains(&m.id)), "{} must not be in a tier", m.id);
        }
        assert!(model("indic-hi").unwrap().note.contains("unverified"));
    }

    #[test]
    fn names_put_the_model_first_and_say_who_made_it() {
        for m in CATALOG {
            assert!(!m.maker.is_empty(), "{} needs a maker", m.id);
            assert!(!m.name.contains('('), "{}: the model name comes first, languages go in the subtitle", m.id);
        }
        assert_eq!(model("indic-hi").unwrap().name, "IndicConformer Hindi");
        assert_eq!(model("parakeet-v3").unwrap().name, "Parakeet v3");
        assert_eq!(Tier::ALL.map(Tier::label), ["Lite", "Balanced", "Max"]);
        assert!(Tier::ALL.iter().all(|t| Tier::parse(t.name()) == Some(*t)), "stored ids are unchanged");
    }

    #[test]
    fn standard_is_lite_plus_cleanup_and_sizes_are_sane() {
        assert!(Tier::Standard.cleanup() && !Tier::Lite.cleanup());
        assert!(Tier::Quality.ram_mb() > Tier::Standard.ram_mb());
        assert!(Tier::Standard.download_bytes() > Tier::Lite.download_bytes());
    }

    #[test]
    fn standard_tier_fits_in_one_gigabyte_with_the_agent() {
        // the agent itself is about 30-40 MB; the worker (voice detection + speech + cleanup) must leave room for it
        assert!(Tier::Standard.ram_mb() + 60 < 1024, "Standard needs {} MB", Tier::Standard.ram_mb());
        assert!(Tier::Lite.ram_mb() < Tier::Standard.ram_mb());
    }

    #[test]
    fn library_entries_are_clean_and_well_formed() {
        let mut ids = std::collections::HashSet::new();
        for m in CATALOG {
            assert!(ids.insert(m.id), "duplicate id {}", m.id);
            let l = m.license.to_lowercase();
            assert!(!["nc", "non-commercial", "research", "llama", "gemma", "lfm", "openrail"].iter().any(|b| l.contains(b)), "{} licence {}", m.id, m.license);
            assert!(m.ram_mb > 0 && m.download_bytes() > 0 && m.installed_bytes() > 0, "{}", m.id);
            assert!(m.files().iter().all(|f| f.size > 0 && f.sha256.len() == 64), "{}", m.id);
            let urls: Vec<&str> = match &m.source {
                Source::Files(f) => f.iter().map(|f| f.url).collect(),
                Source::Archive { url, .. } => vec![*url],
            };
            assert!(urls.iter().all(|u| u.starts_with("https://")), "{} needs https urls", m.id);
        }
        for m in library().filter(|m| m.experimental) {
            assert!(m.note.starts_with("Experimental"), "{} must say so in its note", m.id);
            assert!(!Tier::ALL.iter().any(|t| t.model_ids().contains(&m.id)));
        }
        assert!(library().any(|m| m.experimental));
    }
}

#[cfg(test)]
mod chosen_speech_tests {
    use super::*;

    #[test]
    fn a_chosen_model_is_enough_when_the_tiers_own_is_missing() {
        let dir = std::env::temp_dir().join(format!("voicio-cds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // nothing installed: neither the tier nor a chosen model can dictate
        assert!(!can_dictate(&dir, Tier::Standard));
        assert!(!can_dictate_with(&dir, Tier::Standard, model("whisper-tiny-en")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
