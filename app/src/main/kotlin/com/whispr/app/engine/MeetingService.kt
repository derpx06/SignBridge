package com.whispr.app.engine

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.whispr.app.MainActivity
import com.whispr.app.R
import com.whispr.app.data.Note
import com.whispr.app.data.NotesStore
import com.whispr.app.flow.EngineHolder
import com.whispr.app.flow.FlowSettings
import com.whispr.core.dictation.MeetingLine
import com.whispr.core.dictation.MeetingNotes
import com.whispr.core.dictation.Pipeline
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.Executors

/**
 * Meeting notes on the phone: the microphone hears the room (or a call on speaker) until Stop, with the screen off too
 * (a microphone foreground service). Android does not let apps record other apps' calls, so there is one track and no
 * "You / Others"; each stretch of talk gets its time. Saved as a note; no audio is kept. Sessions roll over every
 * [PART_MS] because one engine session holds at most 30 minutes of audio.
 */
class MeetingService : Service() {
    /** What the Notes screen shows; written on the main thread. */
    object Live {
        var on by mutableStateOf(false)
        var startedAt by mutableStateOf(0L)
        var last by mutableStateOf("")
        var saving by mutableStateOf(false)
        var savedNoteId by mutableStateOf<Long?>(null)
        var error by mutableStateOf("")
    }

    private val main = Handler(Looper.getMainLooper())
    private val background = Executors.newSingleThreadExecutor()
    private var capture: AudioCapture? = null
    @Volatile private var session: SherpaEngine.Session? = null
    private var partStartMs = 0L
    private val backlog = ArrayList<FloatArray>()
    private val lines = ArrayList<Triple<Long, Long, String>>() // whole-meeting times; touched on `background`
    private var startedElapsed = 0L
    private val tick = object : Runnable { override fun run() { notifyProgress(); main.postDelayed(this, 1_000) } }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) { stopMeeting(); return START_NOT_STICKY }
        if (Live.on) return START_NOT_STICKY
        val notification = notification("Listening", "")
        if (Build.VERSION.SDK_INT >= 30) startForeground(NOTE_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        else startForeground(NOTE_ID, notification)
        begin()
        return START_NOT_STICKY
    }

    private fun begin() {
        Live.on = true; Live.saving = false; Live.last = ""; Live.error = ""; Live.savedNoteId = null
        Live.startedAt = System.currentTimeMillis()
        startedElapsed = SystemClock.elapsedRealtime()
        EngineHolder.setBusy(this, true)
        capture = AudioCapture(
            onChunk = { samples, _ -> main.post { if (Live.on) feed(samples) } },
            onFailure = { message -> main.post { Live.error = message; stopMeeting() } },
        ).also { it.start() }
        background.execute {
            try { EngineHolder.get(this) } catch (e: Throwable) {
                EngineHolder.close()
                main.post { Live.error = "Not enough free memory. Close a few apps and try again."; stopMeeting() }
                return@execute
            }
            main.post { if (Live.on) newPart() }
        }
        main.postDelayed(tick, 1_000)
    }

    /** Starts the next engine session; audio heard meanwhile waits in [backlog]. Main thread. */
    private fun newPart() {
        val engine = try { EngineHolder.get(this) } catch (e: Throwable) { return }
        partStartMs = SystemClock.elapsedRealtime() - startedElapsed
        val s = engine.newSession { text -> main.post { Live.last = tail(text) } }
        session = s
        backlog.forEach { s.feed(it) }
        backlog.clear()
    }

    private fun feed(samples: FloatArray) {
        val s = session
        if (s == null) { backlog.add(samples); return }
        if (SystemClock.elapsedRealtime() - startedElapsed - partStartMs >= PART_MS || !s.feed(samples)) {
            session = null
            backlog.add(samples)
            finishPart(s, partStartMs)
            newPart()
        }
    }

    private fun finishPart(s: SherpaEngine.Session, offsetMs: Long) = background.execute {
        runCatching { s.stop() }
        s.timed.forEach { (a, b, t) -> lines.add(Triple(a + offsetMs, b + offsetMs, t)) }
    }

    private fun stopMeeting() {
        if (!Live.on) { stopSelf(); return }
        Live.on = false
        Live.saving = true
        main.removeCallbacks(tick)
        val mic = capture; capture = null
        val last = session; session = null
        val offset = partStartMs
        val lengthMs = SystemClock.elapsedRealtime() - startedElapsed
        val startedAt = Live.startedAt
        notifyProgress()
        background.execute { mic?.stop() }
        if (last != null) finishPart(last, offset)
        background.execute {
            val settings = FlowSettings(this)
            val dictionary = settings.dictionary()
            val cleaned = lines.sortedBy { it.first }.mapNotNull { (a, b, t) ->
                Pipeline.process(t, dictionary, Pipeline.Options(cleanup = settings.cleanup, format = false)).text.takeIf { it.isNotBlank() }?.let { Triple(a, b, it) }
            }
            val body = MeetingNotes.body(lengthMs, cleaned.map { MeetingLine(it.first, it.third) }, cleaned.map { it.second })
            val id = System.currentTimeMillis()
            val title = "Meeting, " + SimpleDateFormat("d MMM, HH:mm", Locale.getDefault()).format(Date(startedAt))
            main.post {
                if (cleaned.isNotEmpty()) { NotesStore.ensure(this); NotesStore.upsert(Note(id, title, body, startedAt)); Live.savedNoteId = id }
                else if (Live.error.isEmpty()) Live.error = "Nothing was heard, so nothing was saved."
                Live.saving = false
                EngineHolder.setBusy(this, false)
                EngineHolder.touch()
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
            }
        }
    }

    override fun onDestroy() {
        if (Live.on) stopMeeting() // the system or the user ended the service: still save what was said
        main.removeCallbacks(tick)
        super.onDestroy()
    }

    private fun notifyProgress() {
        val secs = (SystemClock.elapsedRealtime() - startedElapsed) / 1000
        val text = if (Live.on) "%d:%02d · %s".format(secs / 60, secs % 60, Live.last.ifEmpty { "Listening" }) else "Saving the notes…"
        getSystemService(NotificationManager::class.java).notify(NOTE_ID, notification(if (Live.on) "Taking meeting notes" else "Meeting notes", text))
    }

    private fun notification(title: String, text: String): Notification {
        val nm = getSystemService(NotificationManager::class.java)
        if (nm.getNotificationChannel(CHANNEL) == null) {
            nm.createNotificationChannel(NotificationChannel(CHANNEL, "Meeting notes", NotificationManager.IMPORTANCE_LOW).apply { description = "Shown while Voicio writes down a meeting" })
        }
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(this, 1, Intent(this, MeetingService::class.java).setAction(ACTION_STOP), PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_launcher_monochrome)
            .setContentTitle(title)
            .setContentText(text)
            .setOngoing(Live.on)
            .setContentIntent(open)
            .apply { if (Live.on) addAction(Notification.Action.Builder(null, "Stop and save", stop).build()) }
            .build()
    }

    companion object {
        private const val CHANNEL = "meeting"
        private const val NOTE_ID = 7
        private const val ACTION_STOP = "stop"
        private const val PART_MS = 25 * 60 * 1000L

        fun start(context: Context) { context.startForegroundService(Intent(context, MeetingService::class.java)) }
        fun stop(context: Context) { context.startService(Intent(context, MeetingService::class.java).setAction(ACTION_STOP)) }

        private fun tail(text: String, max: Int = 120): String = text.trim().let { if (it.length <= max) it else "…" + it.takeLast(max).substringAfter(' ') }
    }
}
