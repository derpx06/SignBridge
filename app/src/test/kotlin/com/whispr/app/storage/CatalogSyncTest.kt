package com.whispr.app.storage

import com.whispr.app.flow.AsrCatalog
import com.whispr.app.flow.CatalogSync
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The website's list is untrusted input: it may add models, never smuggle in an unexpected host, file name or missing checksum. */
@RunWith(RobolectricTestRunner::class)
class CatalogSyncTest {
    private val sha = "a".repeat(64)
    private fun file(name: String, url: String = "https://huggingface.co/x/y/resolve/abc/$name", sha256: String = sha, size: Long = 10) =
        """{"name":"$name","url":"$url","size":$size,"sha256":"$sha256"}"""

    private fun model(id: String = "new-model", files: List<String>, family: String = "Moonshine") = """{"id":"$id","name":"N","maker":"M","languages":"English","summary":"s","family":"$family","license":"MIT","ramMb":300,"files":[${files.joinToString(",")}]}"""
    private fun list(vararg models: String) = """{"schema":1,"models":[${models.joinToString(",")}]}"""
    private val moon = listOf("preprocess.onnx", "encode.int8.onnx", "uncached_decode.int8.onnx", "cached_decode.int8.onnx", "tokens.txt")

    @Test fun theSiteListMatchesTheBundledOne() {
        val text = java.io.File("../site/models.json").readText()
        val parsed = CatalogSync.parse(text)
        assertEquals(AsrCatalog.bundled.map { it.id }.toSet(), parsed.map { it.id }.toSet().intersect(AsrCatalog.bundled.map { it.id }.toSet()))
        assertEquals("every entry on the site passes the checks", AsrCatalog.bundled.size, parsed.size)
    }

    @Test fun aGoodEntryIsAccepted() {
        assertEquals(listOf("new-model"), CatalogSync.parse(list(model(files = moon.map { file(it) }))).map { it.id })
    }

    @Test fun badEntriesAreDropped() {
        val ok = model("ok", files = moon.map { file(it) })
        val bad = listOf(
            model("evil-host", files = moon.map { file(it, url = "https://evil.example/$it") }),
            model("http", files = moon.map { file(it, url = "http://huggingface.co/$it") }),
            model("no-sha", files = moon.map { file(it, sha256 = "") }),
            model("traversal", files = moon.map { file(if (it == "tokens.txt") "../tokens.txt" else it) }),
            model("missing-file", files = moon.drop(1).map { file(it) }),
            model("unknown-family", files = moon.map { file(it) }, family = "Mystery"),
        )
        assertEquals(listOf("ok"), CatalogSync.parse(list(ok, *bad.toTypedArray())).map { it.id })
    }

    @Test fun aBrokenOrUnknownDocumentThrows() {
        for (t in listOf("not json", """{"schema":2,"models":[]}""")) try { CatalogSync.parse(t); fail(t) } catch (_: Exception) {}
    }

    @Test fun listedModelsAreAddedButNeverReplaceBuiltInOnes() {
        val fake = CatalogSync.parse(list(model("whisper-tiny-en", files = moon.map { file(it) }), model("brand-new", files = moon.map { file(it) })))
        AsrCatalog.extra = fake
        try {
            assertEquals(AsrCatalog.bundled.size + 1, AsrCatalog.all.size)
            assertTrue(AsrCatalog.byId("brand-new") != null)
            assertEquals("Whisper tiny.en", AsrCatalog.byId("whisper-tiny-en")!!.name)
        } finally { AsrCatalog.extra = emptyList() }
    }
}
