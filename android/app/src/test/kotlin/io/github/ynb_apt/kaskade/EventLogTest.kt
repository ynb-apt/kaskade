package io.github.ynb_apt.kaskade

import io.github.ynb_apt.kaskade.ui.K
import io.github.ynb_apt.kaskade.ui.lineColor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

class EventLogTest {
    @Test
    fun keepsOnlyTheNewestLines() {
        EventLog.clear()
        repeat(450) { EventLog.add("Zeile $it") }
        val lines = EventLog.entries.value.map { it.text }
        assertEquals(400, lines.size)
        assertTrue(lines.first().endsWith(" Zeile 50"))
        assertTrue(lines.last().endsWith(" Zeile 449"))
        // Uhrzeit vorne: HH:mm:ss
        assertTrue(Regex("^\\d\\d:\\d\\d:\\d\\d Zeile 449$").matches(lines.last()))
        EventLog.clear()
        assertTrue(EventLog.entries.value.isEmpty())
    }

    @Test
    fun reportHasNoTimesAndNoAddresses() {
        fun e(h: Int, m: Int, s: Int, msg: String) = EventLog.Entry((h * 60 + m) * 60 + s, "$h:$m:$s $msg", msg)
        val log = listOf(e(23, 59, 50, "Start"), e(23, 59, 57, "Server 192.0.2.8:51820"), e(0, 1, 5, "Fertig"))
        // Über Mitternacht hinweg; keine Uhrzeiten, nur Abstände.
        assertEquals(listOf("0:00 Start", "0:07 Server [IP]:51820", "1:15 Fertig"), EventLog.report(log))
        assertEquals(emptyList<String>(), EventLog.report(emptyList()))
    }

    @Test
    fun crashReportIsShownOnce() {
        val dir = Files.createTempDirectory("kaskade-log").toFile()
        try {
            EventLog.clear()
            EventLog.loadCrash(dir, "Abgestürzt:")
            assertTrue(EventLog.entries.value.isEmpty())

            File(dir, "crash.txt").writeText("main: java.lang.IllegalStateException: kaputt\n\tat a.b(C.kt:1)")
            EventLog.loadCrash(dir, "Abgestürzt:")
            val text = EventLog.entries.value.joinToString("\n") { it.text }
            assertTrue(text.contains("Abgestürzt:\nmain: java.lang.IllegalStateException: kaputt"))
            assertFalse(File(dir, "crash.txt").exists())

            EventLog.loadCrash(dir, "Abgestürzt:")
            assertEquals(1, EventLog.entries.value.size)
        } finally {
            dir.deleteRecursively()
            EventLog.clear()
        }
    }

    @Test
    fun colors() {
        val words = listOf("Fehler:", "Erreur\u00a0:")
        assertEquals(K.Warn, lineColor("12:00:00 Tor [WARN] Problem bootstrapping", words))
        assertEquals(K.Red, lineColor("12:00:00 Tor [ERR] Reading config failed", words))
        assertEquals(K.Red, lineColor("12:00:00 Fehler: hev-socks5-tunnel startet nicht", words))
        assertEquals(K.Red, lineColor("12:00:00 Erreur\u00a0: pas de permission", words))
        assertEquals(K.Text, lineColor("12:00:00 Tor [NOTICE] Bootstrapped 100% (done): Done", words))
    }
}
