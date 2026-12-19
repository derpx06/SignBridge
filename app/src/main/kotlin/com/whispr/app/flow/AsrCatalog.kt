package com.whispr.app.flow

/**
 * The speech models the phone can run (generated from engine/crates/models/src/catalog_data.rs, so the sizes and SHA-256 are the
 * desktop's: every file is checked against them before it is used). All run through sherpa-onnx; only the config differs by [Family].
 */
enum class Family { NemoTransducer, Whisper, Moonshine }

class AsrFile(val name: String, val url: String, val size: Long, val sha256: String)

class AsrModel(
    val id: String, val name: String, val maker: String, val languages: String, val summary: String, val family: Family,
    val license: String, val ramMb: Int, val files: List<AsrFile>,
    /** Parakeet 110M ships as one archive (the original download); the others are fetched file by file. */
    val archiveUrl: String? = null, val archiveSha256: String = "", val archiveSize: Long = 0,
    /** Whisper only: file name prefix ("tiny.en") and the language ("" = auto-detect). */
    val whisperPrefix: String = "", val whisperLanguage: String = "",
) {
    val downloadBytes: Long get() = archiveUrl?.let { archiveSize } ?: files.sumOf { it.size }
    val installedBytes: Long get() = files.sumOf { it.size }
    val downloadMb: Int get() = ((downloadBytes + 500_000) / 1_000_000).toInt()
    val installedMb: Int get() = ((installedBytes + 500_000) / 1_000_000).toInt()
    /** Rough floor for the phone's total memory (the model needs [ramMb] while loaded, on top of the app). */
    val needsGbRam: Int get() = if (ramMb >= 2000) 8 else if (ramMb >= 1000) 6 else if (ramMb >= 600) 4 else 3
}

object AsrCatalog {
    const val DEFAULT = "parakeet-110m"
    /** The list built into the app: always works, with or without a network. */
    val bundled: List<AsrModel> = listOf(
        AsrModel(
        "parakeet-110m", "Parakeet 110M", "NVIDIA", "English", "Best all-round: fast, light and accurate English speech recognition. Good on any phone.", Family.NemoTransducer,
        "CC-BY-4.0", 310,
        listOf(
            AsrFile("encoder.int8.onnx", "", 131113202L, "0f35509ddeb9b39002fb077d979a9fe74f06eb0bc4dd5c34f512f82e5111d657"),
            AsrFile("decoder.int8.onnx", "", 3955863L, "f7c331c5504c2e593c76ed22b728e3f554af6c4a383dde862e719ced08b1da19"),
            AsrFile("joiner.int8.onnx", "", 1411403L, "bf7dff69e9f2cdbe9943d70da358f38b361c115ba0105bae7e908e0d6ec782f6"),
            AsrFile("tokens.txt", "", 9953L, "450e56bd2f036fe5b6aa821865838cc5aa9d8b0106134ce9a9ba0664abe6cd10"),
        ),
        archiveUrl = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8.tar.bz2", archiveSha256 = "f628312e9fdf8686374cb01a69425c41732529d540860311f16f37cbc32cfe9b", archiveSize = 108035095L,
        ),
        AsrModel(
        "parakeet-v3", "Parakeet v3", "NVIDIA", "25 European languages: English, German, French, Spanish, Italian, Polish…", "Best multilingual: one model for English, German, French, Spanish, Italian, Dutch, Polish, Portuguese, Russian, Ukrainian and 15 more.", Family.NemoTransducer,
        "CC-BY-4.0", 1500,
        listOf(
            AsrFile("encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/ed5d745623472f97cfc2e6c2916ee248798fc5a8/encoder.int8.onnx", 652282294L, "1afbe69c1ffdabee94755f42e4daf1d93549131a3da11356bda84fcef0f2c479"),
            AsrFile("decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/ed5d745623472f97cfc2e6c2916ee248798fc5a8/decoder.int8.onnx", 11845274L, "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5"),
            AsrFile("joiner.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/ed5d745623472f97cfc2e6c2916ee248798fc5a8/joiner.int8.onnx", 6355277L, "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98"),
            AsrFile("tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/ed5d745623472f97cfc2e6c2916ee248798fc5a8/tokens.txt", 93939L, "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d"),
        ),
        ),
        AsrModel(
        "whisper-tiny-en", "Whisper tiny.en", "OpenAI", "English", "Fastest Whisper: the smallest English model. Fast, but clearly less accurate than Parakeet.", Family.Whisper,
        "Apache-2.0", 285,
        listOf(
            AsrFile("tiny.en-encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-tiny.en/resolve/d026532c022fa99fd789d6b32446a1df7b6bfc43/tiny.en-encoder.int8.onnx", 12937772L, "0ce578b827c94a961aacb8fa14b02f096504b337e5c94be37c36238cbe3e8bc6"),
            AsrFile("tiny.en-decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-tiny.en/resolve/d026532c022fa99fd789d6b32446a1df7b6bfc43/tiny.en-decoder.int8.onnx", 89853865L, "06c0e6ff6348d427e51839219d1c886c18cfdf411e629e33f5e1679bff9c1527"),
            AsrFile("tiny.en-tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-tiny.en/resolve/d026532c022fa99fd789d6b32446a1df7b6bfc43/tiny.en-tokens.txt", 835554L, "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930"),
        ),
        whisperPrefix = "tiny.en", whisperLanguage = "en",
        ),
        AsrModel(
        "whisper-base-en", "Whisper base.en", "OpenAI", "English", "A small English-only Whisper. Better than tiny.en, light on memory.", Family.Whisper,
        "MIT", 360,
        listOf(
            AsrFile("base.en-encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base.en/resolve/59eea950fc76df2453efb57e6c0fd334548e8ffe/base.en-encoder.int8.onnx", 29120534L, "ef6b936f4c9b1d90a3b68634b60c4ed8576b26172b33c2535ec0e933c9edb823"),
            AsrFile("base.en-decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base.en/resolve/59eea950fc76df2453efb57e6c0fd334548e8ffe/base.en-decoder.int8.onnx", 130669978L, "f7162ad6db2dbef16cfaeaa7f945b9d7dd9c1b8d472f6aca82f2273d185e4d41"),
            AsrFile("base.en-tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base.en/resolve/59eea950fc76df2453efb57e6c0fd334548e8ffe/base.en-tokens.txt", 835554L, "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930"),
        ),
        whisperPrefix = "base.en", whisperLanguage = "en",
        ),
        AsrModel(
        "whisper-small-en", "Whisper small.en", "OpenAI", "English", "Good English accuracy at a moderate size. A step up from Whisper base.", Family.Whisper,
        "MIT", 1000,
        listOf(
            AsrFile("small.en-encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small.en/resolve/d9533f69affd85061aee349af7fea5cb2996dbbe/small.en-encoder.int8.onnx", 112442483L, "8bdac288f369aa94ee2194059238c465ed82ea9d47ee8fa4a8c0a891873e462f"),
            AsrFile("small.en-decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small.en/resolve/d9533f69affd85061aee349af7fea5cb2996dbbe/small.en-decoder.int8.onnx", 262223042L, "710ccf890e10f3faa15f51ec346081a2723c9f3adb6e4da81c6573a5a6f877fb"),
            AsrFile("small.en-tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small.en/resolve/d9533f69affd85061aee349af7fea5cb2996dbbe/small.en-tokens.txt", 835554L, "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930"),
        ),
        whisperPrefix = "small.en", whisperLanguage = "en",
        ),
        AsrModel(
        "whisper-distil-small-en", "Distil-Whisper small.en", "Hugging Face", "English", "A faster, slimmer small English Whisper made by distillation.", Family.Whisper,
        "MIT", 800,
        listOf(
            AsrFile("distil-small.en-encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-small.en/resolve/0492324bca9e12a6fca0089bb846f2dd723b50d8/distil-small.en-encoder.int8.onnx", 102961431L, "397a76d2308c2c1ec91a4ecc12f20fede69bb17be41a1cef050993520328beca"),
            AsrFile("distil-small.en-decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-small.en/resolve/0492324bca9e12a6fca0089bb846f2dd723b50d8/distil-small.en-decoder.int8.onnx", 195079097L, "3074092bca078786ecda9c9e88449f14e9ebde1d60be4d41de8cacda55e065e0"),
            AsrFile("distil-small.en-tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-small.en/resolve/0492324bca9e12a6fca0089bb846f2dd723b50d8/distil-small.en-tokens.txt", 835554L, "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930"),
        ),
        whisperPrefix = "distil-small.en", whisperLanguage = "en",
        ),
        AsrModel(
        "whisper-base", "Whisper base", "OpenAI", "99 languages incl. Hindi, Arabic, Chinese, Japanese", "A small multilingual model. Better than tiny, still well behind the dedicated models.", Family.Whisper,
        "Apache-2.0", 360,
        listOf(
            AsrFile("base-encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base/resolve/bb53ee204431c90d314c1cc08d28d23e5b7927cc/base-encoder.int8.onnx", 29120534L, "0b8fb1304b6109976038efff5ace81720e00386f3ff6b54ee8c75291ca0a1e11"),
            AsrFile("base-decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base/resolve/bb53ee204431c90d314c1cc08d28d23e5b7927cc/base-decoder.int8.onnx", 130672026L, "9759d217388a01b3a4c7c15533201067b48ae819c4daafc8624e64b9409dc02d"),
            AsrFile("base-tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base/resolve/bb53ee204431c90d314c1cc08d28d23e5b7927cc/base-tokens.txt", 816730L, "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126"),
        ),
        whisperPrefix = "base", whisperLanguage = "",
        ),
        AsrModel(
        "whisper-small", "Whisper small", "OpenAI", "99 languages incl. Hindi, Arabic, Chinese, Japanese", "The widest language coverage, including Hindi. Less accurate than the dedicated models.", Family.Whisper,
        "MIT", 1000,
        listOf(
            AsrFile("small-encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small/resolve/8f3c18b358db4d1f2fc1eae49d75cd20989e4309/small-encoder.int8.onnx", 112442483L, "4cbe7b22fa9026b843b60a68640c747de05bafb1a11b57edc0e66c232d9f33a9"),
            AsrFile("small-decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small/resolve/8f3c18b358db4d1f2fc1eae49d75cd20989e4309/small-decoder.int8.onnx", 262226114L, "acad50b5c782696e91b55914cc5ab4f756f1532f76e22aa6fc615f39fb69a8ee"),
            AsrFile("small-tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small/resolve/8f3c18b358db4d1f2fc1eae49d75cd20989e4309/small-tokens.txt", 816730L, "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126"),
        ),
        whisperPrefix = "small", whisperLanguage = "",
        ),
        AsrModel(
        "moonshine-tiny-en", "Moonshine tiny", "Useful Sensors", "English", "The smallest and fastest English model in the library.", Family.Moonshine,
        "MIT", 200,
        listOf(
            AsrFile("preprocess.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/preprocess.onnx", 6800738L, "f33addce61a143460fe753b5ee5b7db255e5140b5b779c065b94f6c83ff0bf4e"),
            AsrFile("encode.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/encode.int8.onnx", 18249187L, "8774dfba578de027ec6595c2c654a0836434489bc963a0db124a7f181f571acb"),
            AsrFile("uncached_decode.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/uncached_decode.int8.onnx", 53216096L, "216737000dd5881a17aa043f6bbd286add33e4c3b0ae257153e2ec15438bdc41"),
            AsrFile("cached_decode.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/cached_decode.int8.onnx", 45264830L, "2aff28bba6a03d8dcf5c9feac45462629bae37317442299f28115ad09da773f6"),
            AsrFile("tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-tiny-en-int8/resolve/bf2b762c076d8ea61e2af0b3851c9564fb77552e/tokens.txt", 436688L, "1165c2aeb9f72f457a83be2d459a09054f27490acd9b41bd43794dfd25e296ea"),
        ),
        ),
        AsrModel(
        "moonshine-base-en", "Moonshine base", "Useful Sensors", "English", "Tiny, very fast English recognition built for edge devices.", Family.Moonshine,
        "MIT", 300,
        listOf(
            AsrFile("preprocess.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/preprocess.onnx", 14077290L, "ffa630d395c5ccf76f5d4954be5b882df76aaf6491519ec01fd82ea7a3819fb2"),
            AsrFile("encode.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/encode.int8.onnx", 50311494L, "7e38770f776f2e5583a53b052936005df2ba5c833d7e09c2a5fd796b94bf73e2"),
            AsrFile("uncached_decode.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/uncached_decode.int8.onnx", 122120451L, "c01f4b35093bcac20d352d23a75a539e772964579f9d024a90e5e6f09cae9987"),
            AsrFile("cached_decode.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/cached_decode.int8.onnx", 99983837L, "2db74e51cedf64a8b1be3c8192e0bb5e4923af0e90bd9e87f8e8771873f8ea03"),
            AsrFile("tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/052b0798ad1bf046a140fdd4efcd9426530fa3f5/tokens.txt", 436688L, "1165c2aeb9f72f457a83be2d459a09054f27490acd9b41bd43794dfd25e296ea"),
        ),
        ),
        AsrModel(
        "parakeet-v2", "Parakeet v2", "NVIDIA", "English", "The most accurate English model here. Same size as Parakeet v3, English only.", Family.NemoTransducer,
        "CC-BY-4.0", 1500,
        listOf(
            AsrFile("decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/84b478d541cdbf0c296a7ab5f1e20a6f8f998114/decoder.int8.onnx", 7257753L, "4d097bae3bac5c96018d5293ba39f1b657296102b142affda40378f38b020f41"),
            AsrFile("encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/84b478d541cdbf0c296a7ab5f1e20a6f8f998114/encoder.int8.onnx", 652282309L, "92a10bd9c23936ea0566c29f963bc57c2a5df4261b6a8921c39abea66557ca8b"),
            AsrFile("joiner.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/84b478d541cdbf0c296a7ab5f1e20a6f8f998114/joiner.int8.onnx", 1739080L, "77a29f3e5ac7d37074e0af465391b80f314015d5b97f0f90c6c7767f1d56f428"),
            AsrFile("tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/84b478d541cdbf0c296a7ab5f1e20a6f8f998114/tokens.txt", 9384L, "ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d"),
        ),
        ),
        AsrModel(
        "whisper-distil-medium-en", "Distil-Whisper medium.en", "Hugging Face", "English", "Near medium-size English accuracy, but about twice as fast as Whisper medium.", Family.Whisper,
        "MIT", 1500,
        listOf(
            AsrFile("distil-medium.en-decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-medium.en/resolve/7cefcb28aa6bcb1f6946066b5fad5fea7098c99e/distil-medium.en-decoder.int8.onnx", 244743630L, "d2b315f45ee321ef6f21eb08c8c24d0855d8933fbaaa3301219bf5f710ad7df2"),
            AsrFile("distil-medium.en-encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-medium.en/resolve/7cefcb28aa6bcb1f6946066b5fad5fea7098c99e/distil-medium.en-encoder.int8.onnx", 327915521L, "8d80f145ebcfb1a34f6bf3d27be0f298eed4305531c8a31cf6b5d8eff266a384"),
            AsrFile("distil-medium.en-tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-distil-medium.en/resolve/7cefcb28aa6bcb1f6946066b5fad5fea7098c99e/distil-medium.en-tokens.txt", 835554L, "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930"),
        ),
        whisperPrefix = "distil-medium.en", whisperLanguage = "en",
        ),
        AsrModel(
        "whisper-medium-en", "Whisper medium.en", "OpenAI", "English", "Very accurate English Whisper. Big and slower; for tablets and flagship phones.", Family.Whisper,
        "MIT", 2400,
        listOf(
            AsrFile("medium.en-decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-medium.en/resolve/251ab4521f354490e8f2c206fbd0b7f3f6b0a7ec/medium.en-decoder.int8.onnx", 571055161L, "7303be339ed4e51f4ffb7ae84f3803b10cf8e67e1dcf8a98cb4d843f0dea0141"),
            AsrFile("medium.en-encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-medium.en/resolve/251ab4521f354490e8f2c206fbd0b7f3f6b0a7ec/medium.en-encoder.int8.onnx", 374196283L, "5a8e3a36619e0b67db9320eef3152db59d4b440f5ce0212d2c162a61b750bf80"),
            AsrFile("medium.en-tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-medium.en/resolve/251ab4521f354490e8f2c206fbd0b7f3f6b0a7ec/medium.en-tokens.txt", 835554L, "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930"),
        ),
        whisperPrefix = "medium.en", whisperLanguage = "en",
        ),
        AsrModel(
        "whisper-medium", "Whisper medium", "OpenAI", "99 languages incl. Hindi, Arabic, Chinese, Japanese", "High-accuracy multilingual Whisper. Big and slower; detects the language by itself.", Family.Whisper,
        "MIT", 2400,
        listOf(
            AsrFile("medium-decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-medium/resolve/8c31d28503847560985df21f90e14f0c736e075e/medium-decoder.int8.onnx", 571059257L, "595d00a338a365a7bfa0ca7f296cabc639583bef770ab6130df90f49a6412747"),
            AsrFile("medium-encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-medium/resolve/8c31d28503847560985df21f90e14f0c736e075e/medium-encoder.int8.onnx", 374196283L, "1c54582b4d829de0089f6cb63bbbdb3bf7555398bacaf855fbecf1a84dfd193e"),
            AsrFile("medium-tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-medium/resolve/8c31d28503847560985df21f90e14f0c736e075e/medium-tokens.txt", 816730L, "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126"),
        ),
        whisperPrefix = "medium", whisperLanguage = "",
        ),
        AsrModel(
        "whisper-turbo", "Whisper turbo", "OpenAI", "99 languages incl. Hindi, Arabic, Chinese, Japanese", "Whisper large-v3 speed-tuned: near-best multilingual accuracy, much faster than large.", Family.Whisper,
        "MIT", 2600,
        listOf(
            AsrFile("turbo-decoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-decoder.int8.onnx", 361080764L, "20accd02388482eb3a46bd615631adfdc85e1eb2c7db9ea3f02a40ffe6b81547"),
            AsrFile("turbo-encoder.int8.onnx", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-encoder.int8.onnx", 674716297L, "b02dcdf54f348741e93fe732b67d933c8dcb6735655f710640143081db38878b"),
            AsrFile("turbo-tokens.txt", "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-tokens.txt", 816730L, "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126"),
        ),
        whisperPrefix = "turbo", whisperLanguage = "",
        ),
    )

    /** Models the website's list added since this app was built (see [CatalogSync]); never replaces a built-in entry. */
    @Volatile var extra: List<AsrModel> = emptyList()

    val all: List<AsrModel> get() = bundled + extra.filter { e -> bundled.none { it.id == e.id } }

    fun byId(id: String): AsrModel? = all.firstOrNull { it.id == id }
}
