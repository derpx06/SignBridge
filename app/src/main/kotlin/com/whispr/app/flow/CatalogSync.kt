package com.whispr.app.flow

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * The model list on the website (site/models.json). The app keeps a copy in its private files, uses it whenever it
 * has one, and refreshes it at most once a day when it is online. Only that one small file is fetched, with no
 * identifiers. Each entry is checked before it is trusted: https download links on known hosts only, a SHA-256 for every
 * file, safe file names, and the files the model's family needs. The downloader then verifies each file against that
 * SHA-256, so the list can add models but never make the app run a file it was not told to expect.
 */
object CatalogSync {
    const val URL_LIST = "https://derpx06.github.io/SignBridge/models.json"
    private const val MAX_BYTES = 512 * 1024
    private const val EVERY_MS = 24L * 60 * 60 * 1000
    private val HOSTS = setOf("huggingface.co", "github.com")
    private val SHA = Regex("[0-9a-f]{64}")

    private fun file(context: Context) = File(context.filesDir, "models.json")

    /** Loads the saved copy (call once at start-up; cheap and offline). */
    fun loadSaved(context: Context) {
        val f = file(context)
        if (f.isFile) runCatching { AsrCatalog.extra = parse(f.readText()) }
    }

    /** Fetches the list when allowed and due. Blocking: call off the main thread. Returns true if a new copy was saved. */
    fun refresh(context: Context, force: Boolean = false): Boolean {
        val settings = FlowSettings(context)
        if (!settings.catalogSync && !force) return false
        if (!force && System.currentTimeMillis() - settings.catalogFetchedAt < EVERY_MS) return false
        if (!online(context)) return false
        return runCatching {
            val conn = (URL(URL_LIST).openConnection() as HttpURLConnection).apply {
                connectTimeout = 8000; readTimeout = 8000; instanceFollowRedirects = true
                setRequestProperty("User-Agent", "Voicio-model-list")
            }
            try {
                if (conn.responseCode != 200) return false
                val bytes = conn.inputStream.use { it.readNBytes(MAX_BYTES + 1) }
                if (bytes.size > MAX_BYTES) return false
                val text = bytes.toString(Charsets.UTF_8)
                val models = parse(text) // throws on a bad list: then nothing is saved
                val tmp = File(context.filesDir, "models.json.tmp")
                tmp.writeText(text)
                if (!tmp.renameTo(file(context))) { file(context).writeText(text); tmp.delete() }
                AsrCatalog.extra = models
                settings.catalogFetchedAt = System.currentTimeMillis()
                true
            } finally { conn.disconnect() }
        }.getOrDefault(false)
    }

    private fun online(context: Context): Boolean {
        val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return false
        val caps = cm.getNetworkCapabilities(cm.activeNetwork ?: return false) ?: return false
        return caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) && caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
    }

    /** The valid models in a models.json text (invalid entries are skipped; a broken document throws). */
    fun parse(text: String): List<AsrModel> {
        val root = JSONObject(text)
        require(root.optInt("schema") == 1) { "unknown list version" }
        val arr = root.getJSONArray("models")
        val out = ArrayList<AsrModel>()
        for (i in 0 until arr.length()) runCatching { model(arr.getJSONObject(i)) }.getOrNull()?.let(out::add)
        return out
    }

    private fun safeUrl(u: String): Boolean {
        val url = runCatching { URL(u) }.getOrNull() ?: return false
        return url.protocol == "https" && url.host in HOSTS && url.userInfo == null
    }

    private fun model(o: JSONObject): AsrModel {
        val id = o.getString("id")
        require(Regex("[a-z0-9][a-z0-9.-]{0,40}").matches(id)) { "id" }
        val family = Family.valueOf(o.getString("family"))
        val fa = o.getJSONArray("files")
        val archive = o.optString("archiveUrl", "").ifBlank { null }
        val files = (0 until fa.length()).map {
            val f = fa.getJSONObject(it)
            val name = f.getString("name")
            require(Regex("[A-Za-z0-9._-]{1,80}").matches(name) && name != "." && name != "..") { "file name" }
            val url = f.optString("url", "")
            require(archive != null || safeUrl(url)) { "url" }
            val size = f.getLong("size"); require(size in 1..3_000_000_000L) { "size" }
            val sha = f.getString("sha256"); require(SHA.matches(sha)) { "sha256" }
            AsrFile(name, url, size, sha)
        }
        val prefix = o.optString("whisperPrefix", "")
        val names = files.map { it.name }.toSet()
        val need = when (family) {
            Family.NemoTransducer -> setOf("encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt")
            Family.Whisper -> { require(Regex("[A-Za-z0-9.-]{1,30}").matches(prefix)) { "prefix" }; setOf("$prefix-encoder.int8.onnx", "$prefix-decoder.int8.onnx", "$prefix-tokens.txt") }
            Family.Moonshine -> setOf("preprocess.onnx", "encode.int8.onnx", "uncached_decode.int8.onnx", "cached_decode.int8.onnx", "tokens.txt")
        }
        require(names == need) { "files" }
        val archiveSha = o.optString("archiveSha256", "")
        if (archive != null) { require(safeUrl(archive) && SHA.matches(archiveSha)) { "archive" } }
        return AsrModel(
            id, o.getString("name").take(60), o.getString("maker").take(60), o.getString("languages").take(120), o.getString("summary").take(240),
            family, o.getString("license").take(30), o.getInt("ramMb").coerceIn(50, 16000), files,
            archive, archiveSha, o.optLong("archiveSize", 0L), prefix, o.optString("whisperLanguage", ""),
        )
    }
}
