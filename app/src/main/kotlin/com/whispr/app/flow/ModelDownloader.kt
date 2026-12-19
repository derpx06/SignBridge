package com.whispr.app.flow

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.StatFs
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import org.apache.commons.compress.archivers.tar.TarArchiveInputStream
import org.apache.commons.compress.compressors.bzip2.BZip2CompressorInputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import java.net.UnknownHostException
import java.security.MessageDigest

/** A failure whose [message] is already fit to show the user. */
class DownloadException(message: String) : Exception(message)

/** What must be sorted out before a download can start. */
enum class Preflight { Ok, Offline, Metered, NoSpace }

/**
 * Downloads the speech model the user asked for. Every file is checked against a SHA-256 that is
 * pinned here, and nothing is moved into place until all checks pass. This is the only network
 * code for the speech model; dictation itself never touches the network.
 *
 * The download is resumable (HTTP Range into a `.part` file that survives rotation, a closed app and
 * process death) and runs on a process-wide scope, so leaving a screen or rotating does not restart it.
 * Screens just read [phase], [progress] and [error].
 */
object ModelDownloader {
    /** Sizes shown to the user: what is fetched, and what the unpacked model takes on the phone. */
    const val DOWNLOAD_MB = 105
    const val INSTALLED_MB = 130
    /** Archive + unpacked copy exist together for a moment, plus headroom. */
    private const val NEEDED_BYTES = 320L * 1024 * 1024

    private const val VAD_URL = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx"
    private const val VAD_SHA256 = "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6"

    enum class Phase { Idle, Downloading, Unpacking, Done, Failed }

    // Compose-observable state; lives for the process so screens can come and go.
    var phase by mutableStateOf(Phase.Idle); private set
    var progress by mutableFloatStateOf(0f); private set
    var error by mutableStateOf<String?>(null); private set
    /** The catalogue id being downloaded (or last downloaded), so a list can show progress on the right row. */
    var current by mutableStateOf(AsrCatalog.DEFAULT); private set

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var job: Job? = null
    @Volatile private var cancelled = false

    val running: Boolean get() = job?.isActive == true

    /** Checks the phone can take the download now. Cheap; call from the UI thread. */
    fun preflight(context: Context, model: AsrModel = ModelStore.selected(context)): Preflight {
        val cm = context.getSystemService(ConnectivityManager::class.java)
        val caps = cm?.getNetworkCapabilities(cm.activeNetwork)
        if (caps == null || !caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)) return Preflight.Offline
        val dir = ModelStore.root(context).also { it.mkdirs() }
        val partial = File(dir, ".download").walkTopDown().filter { it.isFile }.sumOf { it.length() }
        // Archive and unpacked copy exist together for a moment; file-by-file downloads need the files once, plus headroom.
        val needed = if (model.archiveUrl != null) NEEDED_BYTES else model.installedBytes + 150L * 1024 * 1024
        if (StatFs(dir.path).availableBytes + partial < needed) return Preflight.NoSpace
        if (cm.isActiveNetworkMetered) return Preflight.Metered
        return Preflight.Ok
    }

    /** True when a half-finished download is waiting to be resumed. */
    fun hasPartial(context: Context) = File(ModelStore.root(context), ".download").walkTopDown().any { it.isFile && it.length() > 0 }

    /** Starts (or continues) the download in the background. Does nothing if one is already running. */
    fun start(context: Context, model: AsrModel = ModelStore.selected(context)) {
        if (running) return
        current = model.id
        val app = context.applicationContext
        cancelled = false
        error = null
        phase = Phase.Downloading
        job = scope.launch {
            try {
                download(app, model) { progress = it }
                phase = Phase.Done
            } catch (e: Exception) {
                if (cancelled) { phase = Phase.Idle } else { error = friendly(e); phase = Phase.Failed }
            }
        }
    }

    /**
     * Installs a model from files the user already has (picked in the system file picker), with no download. Files are matched by
     * name, each one is checked against the catalogue's size and SHA-256, and nothing is installed unless every file the model needs
     * is there. A voice-detector file (silero_vad.onnx) may be included too; without one, the detector is fetched if it is missing.
     */
    fun importFiles(context: Context, model: AsrModel, uris: List<android.net.Uri>) {
        if (running) return
        current = model.id
        val app = context.applicationContext
        cancelled = false
        error = null
        progress = 0f
        phase = Phase.Unpacking
        job = scope.launch {
            val work = File(ModelStore.root(app).also { it.mkdirs() }, ".download")
            val staged = File(work, "${model.id}-import")
            try {
                staged.deleteRecursively(); staged.mkdirs()
                val wanted = model.files.associateBy { it.name }
                val have = HashSet<String>()
                var vadFile: File? = null
                for ((i, uri) in uris.withIndex()) {
                    val name = app.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)
                        ?.use { c -> if (c.moveToFirst()) c.getString(0) else null } ?: continue
                    val spec = wanted[name]
                    val isVad = name == "silero_vad.onnx"
                    if (spec == null && !isVad) continue
                    val out = File(staged, name)
                    val digest = MessageDigest.getInstance("SHA-256")
                    app.contentResolver.openInputStream(uri)?.use { input -> out.outputStream().use { copyHashing(input, it, digest) { } } }
                        ?: throw DownloadException("Could not read $name.")
                    val sum = digest.digest().hex()
                    if (isVad) {
                        if (sum != VAD_SHA256) { out.delete(); throw DownloadException("silero_vad.onnx is not the expected file.") }
                        vadFile = out
                    } else {
                        if (out.length() != spec!!.size || sum != spec.sha256) { out.delete(); throw DownloadException("$name is not the right file for ${model.name} (it does not match the checksum).") }
                        have += name
                    }
                    progress = (i + 1f) / uris.size
                }
                val missing = model.files.map { it.name }.filter { it !in have }
                if (missing.isNotEmpty()) throw DownloadException("Missing for ${model.name}: ${missing.joinToString(", ")}. Pick all of its files together.")
                val haveVad = ModelStore.vad(app).let { it.isFile && it.length() > 100_000L }
                if (!haveVad && vadFile == null) { phase = Phase.Downloading; fetch(VAD_URL, File(work, "silero_vad.onnx").also { vadFile = it }, VAD_SHA256) { } }
                EngineHolder.close()
                val target = ModelStore.dir(app, model)
                target.deleteRecursively(); target.parentFile?.mkdirs()
                val vadSrc = vadFile
                if (vadSrc != null) vadSrc.renameTo(File(staged.parentFile, "vad.tmp")) // keep it out of the model folder
                if (!staged.renameTo(target)) throw DownloadException("Could not install the model. Free some storage and try again.")
                if (vadSrc != null && !haveVad) File(staged.parentFile, "vad.tmp").renameTo(ModelStore.vad(app))
                work.deleteRecursively()
                progress = 1f
                phase = Phase.Done
            } catch (e: Exception) {
                staged.deleteRecursively()
                error = friendly(e); phase = Phase.Failed
            }
        }
    }

    /** Stops the running download but keeps the partial file, so the next [start] resumes. */
    fun cancel() { cancelled = true }

    /** Forgets a finished or failed run so a screen opened later starts clean. */
    fun reset() { if (!running) { phase = Phase.Idle; error = null; progress = 0f } }

    /** Removes one installed speech model (and its half-finished download), keeping the others. */
    fun deleteModel(context: Context, model: AsrModel) {
        cancel()
        EngineHolder.close()
        ModelStore.dir(context, model).deleteRecursively()
        File(ModelStore.root(context), ".download").listFiles { f -> f.name.startsWith(model.id) || (model.archiveUrl != null && f.name == "asr.part") }?.forEach { it.deleteRecursively() }
        reset()
    }

    /** Removes every installed speech model, the voice detector and any half-finished download. */
    fun delete(context: Context) {
        cancel()
        EngineHolder.close()
        // Keep the optional Smart Edit model (it lives under the same root).
        AsrCatalog.all.forEach { ModelStore.dir(context, it).deleteRecursively() }
        ModelStore.vad(context).delete()
        ModelStore.root(context).listFiles { f -> f.name.endsWith(".download") || f.name.endsWith(".partial") }?.forEach { it.deleteRecursively() }
        reset()
    }

    /** [onProgress] gets 0..1. Blocks; call from a background thread. Throws [DownloadException] or an IOException. */
    fun download(context: Context, model: AsrModel, onProgress: (Float) -> Unit) {
        val root = ModelStore.root(context).also { it.mkdirs() }
        val work = File(root, ".download").also { it.mkdirs() }
        val staged = File(work, model.id)
        var ok = false
        try {
            phase = Phase.Downloading
            if (model.archiveUrl != null) {
                val archive = File(work, "asr.part")
                fetch(model.archiveUrl, archive, model.archiveSha256) { onProgress(it * 0.85f) }
                phase = Phase.Unpacking
                staged.deleteRecursively(); staged.mkdirs()
                extract(archive, staged, model.files.associate { it.name to it.sha256 }) { onProgress(0.85f + it * 0.12f) }
            } else {
                // One file at a time, each resumable and checked; a finished file is kept if the next one fails.
                staged.mkdirs()
                val total = model.installedBytes.toFloat()
                var before = 0L
                for (f in model.files) {
                    val done = File(staged, f.name)
                    if (!(done.isFile && done.length() == f.size)) {
                        val part = File(work, "${model.id}-${f.name}.part")
                        fetch(f.url, part, f.sha256) { onProgress((before + it * f.size) / total * 0.97f) }
                        if (!part.renameTo(done)) throw DownloadException("Could not save the model. Free some storage and try again.")
                    }
                    before += f.size
                }
            }
            val vad = File(work, "silero_vad.onnx")
            val haveVad = ModelStore.vad(context).let { it.isFile && it.length() > 100_000L }
            if (!haveVad) fetch(VAD_URL, vad, VAD_SHA256) { }
            EngineHolder.close()
            val target = ModelStore.dir(context, model)
            target.deleteRecursively()
            if (!staged.renameTo(target)) throw DownloadException("Could not install the model. Free some storage and try again.")
            if (!haveVad && !vad.renameTo(ModelStore.vad(context))) throw DownloadException("Could not install the voice detector. Free some storage and try again.")
            onProgress(1f)
            ok = true
        } finally {
            // Keep partial files after a failure so the next try resumes; drop everything once installed.
            if (ok) work.deleteRecursively() else if (model.archiveUrl != null) staged.deleteRecursively()
        }
    }

    /** Resumes into [to] with a Range request when a partial file exists. */
    private fun fetch(url: String, to: File, sha256: String, onProgress: (Float) -> Unit) {
        val digest = MessageDigest.getInstance("SHA-256")
        var have = if (to.exists()) to.length() else 0L
        if (have > 0) to.inputStream().buffered().use { input -> // re-hash what we have so the final check covers every byte
            val buf = ByteArray(1 shl 16)
            while (true) { val n = input.read(buf); if (n < 0) break; digest.update(buf, 0, n) }
        }
        val connection = (URL(url).openConnection() as HttpURLConnection).apply {
            connectTimeout = 15_000
            readTimeout = 30_000
            instanceFollowRedirects = true
            if (have > 0) setRequestProperty("Range", "bytes=$have-")
        }
        try {
            val code = connection.responseCode
            when {
                code == 416 -> Unit // the partial file is already everything; the checksum below decides
                code == 200 -> if (have > 0) { to.delete(); digest.reset(); have = 0 } // server ignored Range: start over
                code == 206 && have > 0 -> Unit
                else -> throw DownloadException("The download server answered with an error (HTTP $code). Try again in a moment.")
            }
            if (code != 416) {
                val total = (have + connection.contentLengthLong).coerceAtLeast(1)
                var done = have
                FileOutputStream(to, have > 0).use { out ->
                    connection.inputStream.use { input ->
                        val buffer = ByteArray(64 * 1024)
                        while (true) {
                            if (cancelled) throw IOException("cancelled")
                            val n = input.read(buffer)
                            if (n < 0) break
                            out.write(buffer, 0, n)
                            digest.update(buffer, 0, n)
                            done += n
                            onProgress((done.toFloat() / total).coerceIn(0f, 1f))
                        }
                    }
                }
                if (done < total && connection.contentLengthLong > 0) throw IOException("connection closed early")
            }
            if (digest.digest().hex() != sha256) {
                to.delete()
                throw DownloadException("The downloaded file was damaged, so it was discarded. Tap Try again to download it fresh.")
            }
        } finally {
            connection.disconnect()
        }
    }

    private fun extract(archive: File, into: File, files: Map<String, String>, onProgress: (Float) -> Unit) {
        val size = archive.length().coerceAtLeast(1)
        val counted = CountingStream(archive.inputStream().buffered())
        TarArchiveInputStream(BZip2CompressorInputStream(counted)).use { tar ->
            val found = HashSet<String>()
            while (true) {
                if (cancelled) throw IOException("cancelled")
                val entry = tar.nextEntry ?: break
                val name = entry.name.substringAfterLast('/')
                val expected = files[name] ?: continue
                if (entry.isDirectory) continue
                val out = File(into, name) // name has no separators, so it cannot leave `into`
                val digest = MessageDigest.getInstance("SHA-256")
                out.outputStream().use { sink -> copyHashing(tar, sink, digest) { onProgress((counted.count.toFloat() / size).coerceIn(0f, 1f)) } }
                if (digest.digest().hex() != expected) throw DownloadException("A model file ($name) was damaged. Tap Try again to download it fresh.")
                found += name
            }
            if (found.size != files.size) throw DownloadException("The model download was incomplete. Tap Try again.")
        }
    }

    private class CountingStream(private val inner: InputStream) : InputStream() {
        var count = 0L
        override fun read(): Int = inner.read().also { if (it >= 0) count++ }
        override fun read(b: ByteArray, off: Int, len: Int): Int = inner.read(b, off, len).also { if (it > 0) count += it }
        override fun close() = inner.close()
    }

    private fun copyHashing(input: InputStream, out: java.io.OutputStream, digest: MessageDigest, tick: () -> Unit) {
        val buffer = ByteArray(64 * 1024)
        while (true) {
            val n = input.read(buffer)
            if (n < 0) return
            digest.update(buffer, 0, n)
            out.write(buffer, 0, n)
            tick()
        }
    }

    /** Turns an exception into a sentence a person can act on. Never shows raw exception text. */
    internal fun friendly(e: Exception): String = when {
        e is DownloadException -> e.message.orEmpty()
        e is UnknownHostException -> "Cannot reach the download server. Check your internet connection. Your progress is kept."
        e is SocketTimeoutException -> "The connection timed out. Check your internet connection and try again. Your progress is kept."
        e is IOException && e.message?.contains("space left", true) == true -> "Your phone is out of storage. Free about ${INSTALLED_MB * 2} MB and try again."
        e is IOException -> "The download was interrupted. Your progress is kept, so Try again continues where it stopped."
        else -> "Something went wrong while downloading. Tap Try again."
    }

    private fun ByteArray.hex() = joinToString("") { "%02x".format(it) }
}
