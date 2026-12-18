// Generated from the files in the models folder; checksums are SHA-256 of the exact upstream files.
// Do not edit by hand: re-run the generator when a model changes.

use crate::FileSpec;

pub static SILERO: &[FileSpec] = &[
    FileSpec { path: "silero_vad.onnx", url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx", size: 643854, sha256: "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6" },
];

/// Files of the 110M model after extracting its official archive.
pub static PARAKEET_110M: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8/encoder.int8.onnx", url: "", size: 131113202, sha256: "0f35509ddeb9b39002fb077d979a9fe74f06eb0bc4dd5c34f512f82e5111d657" },
    FileSpec { path: "sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8/decoder.int8.onnx", url: "", size: 3955863, sha256: "f7c331c5504c2e593c76ed22b728e3f554af6c4a383dde862e719ced08b1da19" },
    FileSpec { path: "sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8/joiner.int8.onnx", url: "", size: 1411403, sha256: "bf7dff69e9f2cdbe9943d70da358f38b361c115ba0105bae7e908e0d6ec782f6" },
    FileSpec { path: "sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8/tokens.txt", url: "", size: 9953, sha256: "450e56bd2f036fe5b6aa821865838cc5aa9d8b0106134ce9a9ba0664abe6cd10" },
];

pub const PARAKEET_110M_ARCHIVE_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8.tar.bz2";
pub const PARAKEET_110M_ARCHIVE_SIZE: u64 = 108035095;
pub const PARAKEET_110M_ARCHIVE_SHA256: &str = "f628312e9fdf8686374cb01a69425c41732529d540860311f16f37cbc32cfe9b";

pub static PARAKEET_06B: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/84b478d541cdbf0c296a7ab5f1e20a6f8f998114/encoder.int8.onnx", size: 652282309, sha256: "92a10bd9c23936ea0566c29f963bc57c2a5df4261b6a8921c39abea66557ca8b" },
    FileSpec { path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/84b478d541cdbf0c296a7ab5f1e20a6f8f998114/decoder.int8.onnx", size: 7257753, sha256: "4d097bae3bac5c96018d5293ba39f1b657296102b142affda40378f38b020f41" },
    FileSpec { path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/joiner.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/84b478d541cdbf0c296a7ab5f1e20a6f8f998114/joiner.int8.onnx", size: 1739080, sha256: "77a29f3e5ac7d37074e0af465391b80f314015d5b97f0f90c6c7767f1d56f428" },
    FileSpec { path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/84b478d541cdbf0c296a7ab5f1e20a6f8f998114/tokens.txt", size: 9384, sha256: "ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d" },
];

pub static S1_MINI: &[FileSpec] = &[
    FileSpec { path: "s1-mini/s1-mini-q4_k_m.gguf", url: "https://huggingface.co/superwhisper/s1-mini-GGUF/resolve/34add00a48a2e5d24e5a4ee5405a99620a3a240c/s1-mini-q4_k_m.gguf", size: 484219808, sha256: "3b41ebe2502cbd03e811d5d16b022f5ab551eda58d62597d152f89535003c634" },
    FileSpec { path: "s1-mini/LICENSE", url: "https://huggingface.co/superwhisper/s1-mini-GGUF/resolve/34add00a48a2e5d24e5a4ee5405a99620a3a240c/LICENSE", size: 12033, sha256: "f715982df6ce767ae64864d74b95644e5d658aab54717dbceeb252eb3cbcb421" },
    FileSpec { path: "s1-mini/NOTICE", url: "https://huggingface.co/superwhisper/s1-mini-GGUF/resolve/34add00a48a2e5d24e5a4ee5405a99620a3a240c/NOTICE", size: 507, sha256: "6eb1e98a0d0046dd1b71da19d3b64ebccc12622e7d62e5efcad10298b4d66292" },
];

// Optional language packs (Model library). Sizes and SHA-256 re-verified by downloading each file.
pub static INDIC_HI: &[FileSpec] = &[
    FileSpec { path: "indicconformer-hi/model.int8.onnx", url: "https://huggingface.co/parismitaglobalsolutions/indicconformer-sherpa-onnx/resolve/9721eb71eea141fae0982cfcdb9dd2e3d4953c4a/hi/model.int8.onnx", size: 197595593, sha256: "915c71e04dd7e5378a4057fdebb252b3a587188e4e99db6d7ce0909ad5ad05fa" },
    FileSpec { path: "indicconformer-hi/tokens.txt", url: "https://huggingface.co/parismitaglobalsolutions/indicconformer-sherpa-onnx/resolve/9721eb71eea141fae0982cfcdb9dd2e3d4953c4a/tokens.txt", size: 67605, sha256: "ee60967630213f31951817ac8b402b92ec18cce80718a24a49b388e56672dfb2" },
];

pub static PARAKEET_V3: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/ed5d745623472f97cfc2e6c2916ee248798fc5a8/encoder.int8.onnx", size: 652282294, sha256: "1afbe69c1ffdabee94755f42e4daf1d93549131a3da11356bda84fcef0f2c479" },
    FileSpec { path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/ed5d745623472f97cfc2e6c2916ee248798fc5a8/decoder.int8.onnx", size: 11845274, sha256: "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5" },
    FileSpec { path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/joiner.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/ed5d745623472f97cfc2e6c2916ee248798fc5a8/joiner.int8.onnx", size: 6355277, sha256: "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98" },
    FileSpec { path: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/ed5d745623472f97cfc2e6c2916ee248798fc5a8/tokens.txt", size: 93939, sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d" },
];

pub static WHISPER_SMALL: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-whisper-small/small-encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small/resolve/8f3c18b358db4d1f2fc1eae49d75cd20989e4309/small-encoder.int8.onnx", size: 112442483, sha256: "4cbe7b22fa9026b843b60a68640c747de05bafb1a11b57edc0e66c232d9f33a9" },
    FileSpec { path: "sherpa-onnx-whisper-small/small-decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small/resolve/8f3c18b358db4d1f2fc1eae49d75cd20989e4309/small-decoder.int8.onnx", size: 262226114, sha256: "acad50b5c782696e91b55914cc5ab4f756f1532f76e22aa6fc615f39fb69a8ee" },
    FileSpec { path: "sherpa-onnx-whisper-small/small-tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small/resolve/8f3c18b358db4d1f2fc1eae49d75cd20989e4309/small-tokens.txt", size: 816730, sha256: "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126" },
];

// Added from docs/research/model-catalogue-100.json. Sizes and SHA-256 computed by downloading each file.
pub static WHISPER_TINY_EN: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-whisper-tiny.en/tiny.en-encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-tiny.en/resolve/d026532c022fa99fd789d6b32446a1df7b6bfc43/tiny.en-encoder.int8.onnx", size: 12937772, sha256: "0ce578b827c94a961aacb8fa14b02f096504b337e5c94be37c36238cbe3e8bc6" },
    FileSpec { path: "sherpa-onnx-whisper-tiny.en/tiny.en-decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-tiny.en/resolve/d026532c022fa99fd789d6b32446a1df7b6bfc43/tiny.en-decoder.int8.onnx", size: 89853865, sha256: "06c0e6ff6348d427e51839219d1c886c18cfdf411e629e33f5e1679bff9c1527" },
    FileSpec { path: "sherpa-onnx-whisper-tiny.en/tiny.en-tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-tiny.en/resolve/d026532c022fa99fd789d6b32446a1df7b6bfc43/tiny.en-tokens.txt", size: 835554, sha256: "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930" },
];

pub static WHISPER_BASE: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-whisper-base/base-encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base/resolve/bb53ee204431c90d314c1cc08d28d23e5b7927cc/base-encoder.int8.onnx", size: 29120534, sha256: "0b8fb1304b6109976038efff5ace81720e00386f3ff6b54ee8c75291ca0a1e11" },
    FileSpec { path: "sherpa-onnx-whisper-base/base-decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base/resolve/bb53ee204431c90d314c1cc08d28d23e5b7927cc/base-decoder.int8.onnx", size: 130672026, sha256: "9759d217388a01b3a4c7c15533201067b48ae819c4daafc8624e64b9409dc02d" },
    FileSpec { path: "sherpa-onnx-whisper-base/base-tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base/resolve/bb53ee204431c90d314c1cc08d28d23e5b7927cc/base-tokens.txt", size: 816730, sha256: "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126" },
];

pub static INDIC_TA: &[FileSpec] = &[
    FileSpec { path: "indicconformer-ta/model.int8.onnx", url: "https://huggingface.co/csndhanasekar/sherpa-onnx-indicconformer-ta-int8/resolve/a41ba03ed8e489eda5e108cb49099b7c9cf83e8b/model.int8.onnx", size: 137563718, sha256: "dfedd42ca1a143fa0f08808b6b5d8f03d1a86e904d68375b335e39417128c0de" },
    FileSpec { path: "indicconformer-ta/tokens.txt", url: "https://huggingface.co/csndhanasekar/sherpa-onnx-indicconformer-ta-int8/resolve/a41ba03ed8e489eda5e108cb49099b7c9cf83e8b/tokens.txt", size: 3299, sha256: "61c6ad5e1d4b28ebbd38853209cf169bdc4dcd62cc32d9ec5185f3530371636d" },
];

pub static NEMO_DE: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-nemo-transducer-stt_de_fastconformer_hybrid_large_pc-int8/encoder.int8.onnx", url: "", size: 131114014, sha256: "10fbb959c36c461afb02ea87c109119eb001f30e91a130663bd6d5bbcba74ba9" },
    FileSpec { path: "sherpa-onnx-nemo-transducer-stt_de_fastconformer_hybrid_large_pc-int8/decoder.int8.onnx", url: "", size: 3955863, sha256: "4633a4b0a3f21f7ace4df02e772f5b5e63d45f84a71ee1e2660998fc4beb46ad" },
    FileSpec { path: "sherpa-onnx-nemo-transducer-stt_de_fastconformer_hybrid_large_pc-int8/joiner.int8.onnx", url: "", size: 1408183, sha256: "bac3af36a9bd66bfcad2ae6a35f17c7853e034e497134a8b0cbe48a8e954bd9f" },
    FileSpec { path: "sherpa-onnx-nemo-transducer-stt_de_fastconformer_hybrid_large_pc-int8/tokens.txt", url: "", size: 10686, sha256: "abb1136142604d6d1766ad5060bd4f4b1048d7a096cd094b2d40eec3e666be9f" },
];

pub const NEMO_DE_ARCHIVE_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-transducer-stt_de_fastconformer_hybrid_large_pc-int8.tar.bz2";
pub const NEMO_DE_ARCHIVE_SIZE: u64 = 108124747;
pub const NEMO_DE_ARCHIVE_SHA256: &str = "73b3cce9f94a19fc04bc54b55abd576b622e3925a84ddd554a95e5984bc11677";

// Research additions (Models page v2). Sizes and SHA-256 come from the Hugging Face file listing (LFS oid) or were hashed after download; URLs pin the repo commit.
pub static WHISPER_SMALL_EN: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-whisper-small.en/small.en-encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small.en/resolve/d9533f69affd85061aee349af7fea5cb2996dbbe/small.en-encoder.int8.onnx", size: 112442483, sha256: "8bdac288f369aa94ee2194059238c465ed82ea9d47ee8fa4a8c0a891873e462f" },
    FileSpec { path: "sherpa-onnx-whisper-small.en/small.en-decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small.en/resolve/d9533f69affd85061aee349af7fea5cb2996dbbe/small.en-decoder.int8.onnx", size: 262223042, sha256: "710ccf890e10f3faa15f51ec346081a2723c9f3adb6e4da81c6573a5a6f877fb" },
    FileSpec { path: "sherpa-onnx-whisper-small.en/small.en-tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small.en/resolve/d9533f69affd85061aee349af7fea5cb2996dbbe/small.en-tokens.txt", size: 835554, sha256: "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930" },
];
pub static WHISPER_BASE_EN: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-whisper-base.en/base.en-encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base.en/resolve/59eea950fc76df2453efb57e6c0fd334548e8ffe/base.en-encoder.int8.onnx", size: 29120534, sha256: "ef6b936f4c9b1d90a3b68634b60c4ed8576b26172b33c2535ec0e933c9edb823" },
    FileSpec { path: "sherpa-onnx-whisper-base.en/base.en-decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base.en/resolve/59eea950fc76df2453efb57e6c0fd334548e8ffe/base.en-decoder.int8.onnx", size: 130669978, sha256: "f7162ad6db2dbef16cfaeaa7f945b9d7dd9c1b8d472f6aca82f2273d185e4d41" },
    FileSpec { path: "sherpa-onnx-whisper-base.en/base.en-tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base.en/resolve/59eea950fc76df2453efb57e6c0fd334548e8ffe/base.en-tokens.txt", size: 835554, sha256: "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930" },
];
pub static WHISPER_MEDIUM_EN: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-whisper-medium.en/medium.en-encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-medium.en/resolve/251ab4521f354490e8f2c206fbd0b7f3f6b0a7ec/medium.en-encoder.int8.onnx", size: 374196283, sha256: "5a8e3a36619e0b67db9320eef3152db59d4b440f5ce0212d2c162a61b750bf80" },
    FileSpec { path: "sherpa-onnx-whisper-medium.en/medium.en-decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-medium.en/resolve/251ab4521f354490e8f2c206fbd0b7f3f6b0a7ec/medium.en-decoder.int8.onnx", size: 571055161, sha256: "7303be339ed4e51f4ffb7ae84f3803b10cf8e67e1dcf8a98cb4d843f0dea0141" },
    FileSpec { path: "sherpa-onnx-whisper-medium.en/medium.en-tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-medium.en/resolve/251ab4521f354490e8f2c206fbd0b7f3f6b0a7ec/medium.en-tokens.txt", size: 835554, sha256: "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930" },
];
pub static WHISPER_DISTIL_SMALL_EN: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-whisper-distil-small.en/distil-small.en-encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-small.en/resolve/0492324bca9e12a6fca0089bb846f2dd723b50d8/distil-small.en-encoder.int8.onnx", size: 102961431, sha256: "397a76d2308c2c1ec91a4ecc12f20fede69bb17be41a1cef050993520328beca" },
    FileSpec { path: "sherpa-onnx-whisper-distil-small.en/distil-small.en-decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-small.en/resolve/0492324bca9e12a6fca0089bb846f2dd723b50d8/distil-small.en-decoder.int8.onnx", size: 195079097, sha256: "3074092bca078786ecda9c9e88449f14e9ebde1d60be4d41de8cacda55e065e0" },
    FileSpec { path: "sherpa-onnx-whisper-distil-small.en/distil-small.en-tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-small.en/resolve/0492324bca9e12a6fca0089bb846f2dd723b50d8/distil-small.en-tokens.txt", size: 835554, sha256: "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930" },
];
pub static WHISPER_DISTIL_MEDIUM_EN: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-whisper-distil-medium.en/distil-medium.en-encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-medium.en/resolve/7cefcb28aa6bcb1f6946066b5fad5fea7098c99e/distil-medium.en-encoder.int8.onnx", size: 327915521, sha256: "8d80f145ebcfb1a34f6bf3d27be0f298eed4305531c8a31cf6b5d8eff266a384" },
    FileSpec { path: "sherpa-onnx-whisper-distil-medium.en/distil-medium.en-decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-medium.en/resolve/7cefcb28aa6bcb1f6946066b5fad5fea7098c99e/distil-medium.en-decoder.int8.onnx", size: 244743630, sha256: "d2b315f45ee321ef6f21eb08c8c24d0855d8933fbaaa3301219bf5f710ad7df2" },
    FileSpec { path: "sherpa-onnx-whisper-distil-medium.en/distil-medium.en-tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-medium.en/resolve/7cefcb28aa6bcb1f6946066b5fad5fea7098c99e/distil-medium.en-tokens.txt", size: 835554, sha256: "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930" },
];
pub static WHISPER_TURBO: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-whisper-turbo/turbo-encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-encoder.int8.onnx", size: 674716297, sha256: "b02dcdf54f348741e93fe732b67d933c8dcb6735655f710640143081db38878b" },
    FileSpec { path: "sherpa-onnx-whisper-turbo/turbo-decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-decoder.int8.onnx", size: 361080764, sha256: "20accd02388482eb3a46bd615631adfdc85e1eb2c7db9ea3f02a40ffe6b81547" },
    FileSpec { path: "sherpa-onnx-whisper-turbo/turbo-tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-tokens.txt", size: 816730, sha256: "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126" },
];
pub static WHISPER_DISTIL_LARGE_V3: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-whisper-distil-large-v3/distil-large-v3-encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-large-v3/resolve/589fe9a7ce0ca4f026841dd4ca073f8dbd09d5b8/distil-large-v3-encoder.int8.onnx", size: 668147591, sha256: "b4220a4b837a6d32d2b1e37fbe01123f511655bce92321691385728b49f5ea76" },
    FileSpec { path: "sherpa-onnx-whisper-distil-large-v3/distil-large-v3-decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-large-v3/resolve/589fe9a7ce0ca4f026841dd4ca073f8dbd09d5b8/distil-large-v3-decoder.int8.onnx", size: 314871757, sha256: "c7b673da3cda2a0ef3f97c1c26a47ed9879a387cf15a59aca907ee08eb6a6a5b" },
    FileSpec { path: "sherpa-onnx-whisper-distil-large-v3/distil-large-v3-tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-large-v3/resolve/589fe9a7ce0ca4f026841dd4ca073f8dbd09d5b8/distil-large-v3-tokens.txt", size: 816730, sha256: "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126" },
];

pub static GIGAAM_RU: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-nemo-ctc-giga-am-v3-russian/model.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16/resolve/32a4c7cc81809bd132e2d935ab99e9e6ab47fbec/model.int8.onnx", size: 224721476, sha256: "f86ebfa0429ced91be6054fc344827e9c6c2572f3c318416cd974b06f66437ec" },
    FileSpec { path: "sherpa-onnx-nemo-ctc-giga-am-v3-russian/tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16/resolve/32a4c7cc81809bd132e2d935ab99e9e6ab47fbec/tokens.txt", size: 196, sha256: "17cc514451bcceac9c280068c71502f8448f99e9fb1456b8d0761651fd0392f2" },
    FileSpec { path: "sherpa-onnx-nemo-ctc-giga-am-v3-russian/LICENSE", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16/resolve/32a4c7cc81809bd132e2d935ab99e9e6ab47fbec/LICENSE", size: 1070, sha256: "f00de6715714c7a63d08639cdbfaa40224eefc407302614bd19f1a8b98c875aa" },
];
pub static NEMO_JA: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-nemo-parakeet-tdt_ctc-0.6b-ja-35000-int8/model.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt_ctc-0.6b-ja-35000-int8/resolve/bef18eb066808c90bd0f5df5be685767b0732de8/model.int8.onnx", size: 655542604, sha256: "3addd00ef5bd1742078389e540b77394e4a508bdf2f4c9ad1b4a76d93e76598e" },
    FileSpec { path: "sherpa-onnx-nemo-parakeet-tdt_ctc-0.6b-ja-35000-int8/tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt_ctc-0.6b-ja-35000-int8/resolve/bef18eb066808c90bd0f5df5be685767b0732de8/tokens.txt", size: 28557, sha256: "732f64c53909f2620c713f4106b487d92e6f54a6915b3cd3d1dbd32f9f4f392a" },
];

pub static MOONSHINE_BASE_EN: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-moonshine-base-en-int8/preprocess.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/preprocess.onnx", size: 14077290, sha256: "ffa630d395c5ccf76f5d4954be5b882df76aaf6491519ec01fd82ea7a3819fb2" },
    FileSpec { path: "sherpa-onnx-moonshine-base-en-int8/encode.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/encode.int8.onnx", size: 50311494, sha256: "7e38770f776f2e5583a53b052936005df2ba5c833d7e09c2a5fd796b94bf73e2" },
    FileSpec { path: "sherpa-onnx-moonshine-base-en-int8/uncached_decode.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/uncached_decode.int8.onnx", size: 122120451, sha256: "c01f4b35093bcac20d352d23a75a539e772964579f9d024a90e5e6f09cae9987" },
    FileSpec { path: "sherpa-onnx-moonshine-base-en-int8/cached_decode.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/cached_decode.int8.onnx", size: 99983837, sha256: "2db74e51cedf64a8b1be3c8192e0bb5e4923af0e90bd9e87f8e8771873f8ea03" },
    FileSpec { path: "sherpa-onnx-moonshine-base-en-int8/tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/tokens.txt", size: 436688, sha256: "1165c2aeb9f72f457a83be2d459a09054f27490acd9b41bd43794dfd25e296ea" },
    FileSpec { path: "sherpa-onnx-moonshine-base-en-int8/LICENSE", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/LICENSE", size: 1071, sha256: "29f60769d1779eb7e196d96b8d2dd471d0263cf8200c79e55c0c00183971ee1b" },
];
pub static MOONSHINE_TINY_EN: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-moonshine-tiny-en-int8/preprocess.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/preprocess.onnx", size: 6800738, sha256: "f33addce61a143460fe753b5ee5b7db255e5140b5b779c065b94f6c83ff0bf4e" },
    FileSpec { path: "sherpa-onnx-moonshine-tiny-en-int8/encode.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/encode.int8.onnx", size: 18249187, sha256: "8774dfba578de027ec6595c2c654a0836434489bc963a0db124a7f181f571acb" },
    FileSpec { path: "sherpa-onnx-moonshine-tiny-en-int8/uncached_decode.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/uncached_decode.int8.onnx", size: 53216096, sha256: "216737000dd5881a17aa043f6bbd286add33e4c3b0ae257153e2ec15438bdc41" },
    FileSpec { path: "sherpa-onnx-moonshine-tiny-en-int8/cached_decode.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/cached_decode.int8.onnx", size: 45264830, sha256: "2aff28bba6a03d8dcf5c9feac45462629bae37317442299f28115ad09da773f6" },
    FileSpec { path: "sherpa-onnx-moonshine-tiny-en-int8/tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/tokens.txt", size: 436688, sha256: "1165c2aeb9f72f457a83be2d459a09054f27490acd9b41bd43794dfd25e296ea" },
    FileSpec { path: "sherpa-onnx-moonshine-tiny-en-int8/LICENSE", url: "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/LICENSE", size: 1071, sha256: "29f60769d1779eb7e196d96b8d2dd471d0263cf8200c79e55c0c00183971ee1b" },
];
pub static CANARY_180M: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-nemo-canary-180m-flash-en-es-de-fr-int8/encoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-canary-180m-flash-en-es-de-fr-int8/resolve/9077164e0d3dd1d5353743e89ceaa1d3a770838c/encoder.int8.onnx", size: 132678643, sha256: "7a75b4e2a5857a6dcc0819503bbe3fad66943db4a3ccf21d3f27c633667d303f" },
    FileSpec { path: "sherpa-onnx-nemo-canary-180m-flash-en-es-de-fr-int8/decoder.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-canary-180m-flash-en-es-de-fr-int8/resolve/9077164e0d3dd1d5353743e89ceaa1d3a770838c/decoder.int8.onnx", size: 74437848, sha256: "e41a2ab9c0c2fe81a1e8ade5a45fb02a74bc4db7d1f91b89a54a25e2cf79cba2" },
    FileSpec { path: "sherpa-onnx-nemo-canary-180m-flash-en-es-de-fr-int8/tokens.txt", url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-canary-180m-flash-en-es-de-fr-int8/resolve/9077164e0d3dd1d5353743e89ceaa1d3a770838c/tokens.txt", size: 53555, sha256: "2dae6fc7815f9640645e0c765522b278ee0cef49b482d91f6913e334628d3e77" },
];

pub static SILERO_INT8: &[FileSpec] = &[
    FileSpec { path: "silero_vad.int8.onnx", url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.int8.onnx", size: 212860, sha256: "c36d490aff5ab924ca6c7aeec4d8f6bd3d22db6fa17611b9c5b17eae58ac3a20" },
];

pub static QWEN25_05B: &[FileSpec] = &[
    FileSpec { path: "qwen2.5-0.5b/qwen2.5-0.5b-instruct-q4_k_m.gguf", url: "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/9217f5db79a29953eb74d5343926648285ec7e67/qwen2.5-0.5b-instruct-q4_k_m.gguf", size: 491400032, sha256: "74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db" },
    FileSpec { path: "qwen2.5-0.5b/LICENSE", url: "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/9217f5db79a29953eb74d5343926648285ec7e67/LICENSE", size: 11343, sha256: "832dd9e00a68dd83b3c3fb9f5588dad7dcf337a0db50f7d9483f310cd292e92e" },
];

pub static QWEN25_15B: &[FileSpec] = &[
    FileSpec { path: "qwen2.5-1.5b/qwen2.5-1.5b-instruct-q4_k_m.gguf", url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/91cad51170dc346986eccefdc2dd33a9da36ead9/qwen2.5-1.5b-instruct-q4_k_m.gguf", size: 1117320736, sha256: "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e" },
    FileSpec { path: "qwen2.5-1.5b/LICENSE", url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/91cad51170dc346986eccefdc2dd33a9da36ead9/LICENSE", size: 11343, sha256: "832dd9e00a68dd83b3c3fb9f5588dad7dcf337a0db50f7d9483f310cd292e92e" },
];

pub static QWEN3_4B: &[FileSpec] = &[
    FileSpec { path: "qwen3-4b/Qwen3-4B-Q4_K_M.gguf", url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/bc640142c66e1fdd12af0bd68f40445458f3869b/Qwen3-4B-Q4_K_M.gguf", size: 2497280256, sha256: "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5" },
    FileSpec { path: "qwen3-4b/LICENSE", url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/bc640142c66e1fdd12af0bd68f40445458f3869b/LICENSE", size: 11544, sha256: "5de36594c10839788a8c589443a8ef9d8b8d17c65a1b5807206ae037fc36c6bd" },
];

pub static SMOLLM2_17B: &[FileSpec] = &[
    FileSpec { path: "smollm2-1.7b/smollm2-1.7b-instruct-q4_k_m.gguf", url: "https://huggingface.co/HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF/resolve/2d4a76a30b4af41ecd395c35725ac11688d4cfe4/smollm2-1.7b-instruct-q4_k_m.gguf", size: 1055609536, sha256: "decd2598bc2c8ed08c19adc3c8fdd461ee19ed5708679d1c54ef54a5a30d4f33" },
];

/// Speaker labels for meeting notes: pyannote segmentation 3.0 (sherpa-onnx export) + 3D-Speaker CAM++ embeddings.
pub static SPEAKERS: &[FileSpec] = &[
    FileSpec { path: "sherpa-onnx-pyannote-segmentation-3-0/model.int8.onnx", url: "https://huggingface.co/csukuangfj/sherpa-onnx-pyannote-segmentation-3-0/resolve/9403a6902bb58e3d5ae8c7e77c3422de279db2e0/model.int8.onnx", size: 1540506, sha256: "d582f4b4c6b48205de7e0643c57df0df5615a3c176189be3fc461e9d18827b5d" },
    FileSpec { path: "sherpa-onnx-pyannote-segmentation-3-0/LICENSE", url: "https://huggingface.co/csukuangfj/sherpa-onnx-pyannote-segmentation-3-0/resolve/9403a6902bb58e3d5ae8c7e77c3422de279db2e0/LICENSE", size: 1061, sha256: "14d7016ad68e7394d6e6b78d96cc2ae431c905287b89674cfdf021e79e62b8ba" },
    FileSpec { path: "3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx", url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx", size: 28281165, sha256: "53cab20ba8f2eb2f6e2d89ecc18e88ef3222169b61b4419cbc13666744a4574b" },
];
