package com.whispr.app.storage

import com.whispr.app.flow.AsrCatalog
import com.whispr.app.flow.Family
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The catalogue is what the engine opens: a missing or misnamed file would be a model that downloads and then never loads. */
class AsrCatalogTest {
    @Test fun idsAreUniqueAndTheDefaultExists() {
        assertEquals(AsrCatalog.all.size, AsrCatalog.all.map { it.id }.toSet().size)
        assertNotNull(AsrCatalog.byId(AsrCatalog.DEFAULT))
        assertTrue("a phone should offer plenty of choices", AsrCatalog.all.size >= 8)
    }

    @Test fun everyFileIsPinned() {
        for (m in AsrCatalog.all) for (f in m.files) {
            assertTrue("${m.id}/${f.name}: sha256", Regex("[0-9a-f]{64}").matches(f.sha256))
            assertTrue("${m.id}/${f.name}: size", f.size > 0)
            // Files are fetched one by one unless the model is the archive download.
            if (m.archiveUrl == null) assertTrue("${m.id}/${f.name}: url", f.url.startsWith("https://huggingface.co/") && f.url.endsWith(f.name))
            assertTrue("${m.id}/${f.name}: no path tricks", '/' !in f.name && f.name != ".." )
        }
    }

    @Test fun eachFamilyHasTheFilesItsConfigOpens() {
        for (m in AsrCatalog.all) {
            val names = m.files.map { it.name }.toSet()
            val need = when (m.family) {
                Family.NemoTransducer -> listOf("encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt")
                Family.Whisper -> listOf("${m.whisperPrefix}-encoder.int8.onnx", "${m.whisperPrefix}-decoder.int8.onnx", "${m.whisperPrefix}-tokens.txt")
                Family.Moonshine -> listOf("preprocess.onnx", "encode.int8.onnx", "uncached_decode.int8.onnx", "cached_decode.int8.onnx", "tokens.txt")
            }
            assertEquals("${m.id}: files", need.toSet(), names)
        }
    }

    @Test fun englishOnlyWhisperIsPinnedToEnglishAndMultilingualAutoDetects() {
        for (m in AsrCatalog.all.filter { it.family == Family.Whisper }) {
            assertEquals(m.id, if (m.languages == "English") "en" else "", m.whisperLanguage)
        }
    }
}
