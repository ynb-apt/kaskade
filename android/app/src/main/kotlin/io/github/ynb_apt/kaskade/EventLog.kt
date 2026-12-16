package io.github.ynb_apt.kaskade

import android.util.Log
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import java.io.File
import java.time.LocalTime
import java.time.format.DateTimeFormatter

/**
 * Protokoll für die Oberfläche: Schritte beim Verbinden, Meldungen von Tor und ein Absturz beim
 * letzten Lauf. Ohne USB-Debugging ist das der einzige Weg, Fehler auf dem Handy zu sehen.
 * Bleibt nur im Speicher (außer dem Absturzbericht). Tor schwärzt Ziele und Adressen
 * in seinen Meldungen (SafeLogging 1 in der torrc).
 */
object EventLog {
    private const val MAX_LINES = 400
    private const val CRASH_FILE = "crash.txt"
    private val time = DateTimeFormatter.ofPattern("HH:mm:ss")

    val lines = MutableStateFlow<List<String>>(emptyList())

    fun add(msg: String) {
        // Auch nach logcat; in Unit-Tests gibt es kein android.util.Log.
        quietly { Log.i("kaskade", msg) }
        val line = "${LocalTime.now().format(time)} $msg"
        lines.update { (it + line).takeLast(MAX_LINES) }
    }

    fun clear() {
        lines.value = emptyList()
    }

    fun text(): String = lines.value.joinToString("\n")

    /** Hält einen Absturz fest, bevor Android den Prozess beendet. */
    fun installCrashHandler(dir: File) {
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, e ->
            quietly { File(dir, CRASH_FILE).writeText("${thread.name}: ${e.stackTraceToString()}") }
            previous?.uncaughtException(thread, e)
        }
    }

    /** Absturzbericht des letzten Laufs ins Protokoll holen (einmalig). */
    fun loadCrash(dir: File, title: String) {
        val f = File(dir, CRASH_FILE)
        if (!f.exists()) return
        val report = runCatching { f.readText() }.getOrNull()
        f.delete()
        if (report != null) add("$title\n${report.lines().take(40).joinToString("\n")}")
    }
}
