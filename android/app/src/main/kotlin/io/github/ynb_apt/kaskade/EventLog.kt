package io.github.ynb_apt.kaskade

import android.util.Log
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import java.io.File
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.util.Locale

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

    /**
     * Eine Meldung: [text] mit Uhrzeit für die Anzeige, [report] für den Diagnosebericht, also ohne
     * Länder und Relays. [seconds] ist die Uhrzeit in Sekunden, der Bericht zeigt nur Abstände.
     */
    data class Entry(val seconds: Int, val text: String, val report: String)

    val entries = MutableStateFlow<List<Entry>>(emptyList())

    /** [report]: was der Diagnosebericht statt [msg] zeigt, wenn darin Länder oder Relays stehen. */
    fun add(msg: String, report: String = msg) {
        // Auch nach logcat; in Unit-Tests gibt es kein android.util.Log.
        quietly { Log.i("kaskade", msg) }
        val now = LocalTime.now()
        entries.update { (it + Entry(now.toSecondOfDay(), "${now.format(time)} $msg", report)).takeLast(MAX_LINES) }
    }

    fun clear() {
        entries.value = emptyList()
    }

    /**
     * Protokoll für den Bericht: geschwärzt (auch die Servernamen [hosts]), mit Abständen („0:07“)
     * statt Uhrzeiten, damit niemand sieht, wann du online warst.
     */
    fun report(list: List<Entry> = entries.value, hosts: Set<String> = emptySet()): List<String> {
        val start = list.firstOrNull()?.seconds ?: return emptyList()
        return list.map { e ->
            // Über Mitternacht läuft die Uhrzeit wieder bei 0 los.
            val s = Math.floorMod(e.seconds - start, 24 * 3600)
            "%d:%02d %s".format(Locale.ROOT, s / 60, s % 60, Redact.text(e.report, hosts))
        }
    }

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
