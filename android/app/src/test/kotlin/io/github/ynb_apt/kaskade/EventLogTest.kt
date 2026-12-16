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
        val lines = EventLog.lines.value
        assertEquals(400, lines.size)
        assertTrue(lines.first().endsWith(" Zeile 50"))
        assertTrue(lines.last().endsWith(" Zeile 449"))
        // Uhrzeit vorne: HH:mm:ss
        assertTrue(Regex("^\\d\\d:\\d\\d:\\d\\d Zeile 449$").matches(lines.last()))
        assertEquals(lines.joinToString("\n"), EventLog.text())
        EventLog.clear()
        assertTrue(EventLog.lines.value.isEmpty())
    }

    @Test
    fun crashReportIsShownOnce() {
        val dir = Files.createTempDirectory("kaskade-log").toFile()
        try {
            EventLog.clear()
            EventLog.loadCrash(dir, "Abgestürzt:")
            assertTrue(EventLog.lines.value.isEmpty())

            File(dir, "crash.txt").writeText("main: java.lang.IllegalStateException: kaputt\n\tat a.b(C.kt:1)")
            EventLog.loadCrash(dir, "Abgestürzt:")
            val text = EventLog.text()
            assertTrue(text.contains("Abgestürzt:\nmain: java.lang.IllegalStateException: kaputt"))
            assertFalse(File(dir, "crash.txt").exists())

            EventLog.loadCrash(dir, "Abgestürzt:")
            assertEquals(1, EventLog.lines.value.size)
        } finally {
            dir.deleteRecursively()
            EventLog.clear()
        }
    }

    @Test
    fun colors() {
        assertEquals(K.Warn, lineColor("12:00:00 Tor [WARN] Problem bootstrapping"))
        assertEquals(K.Red, lineColor("12:00:00 Tor [ERR] Reading config failed"))
        assertEquals(K.Red, lineColor("12:00:00 Fehler: hev-socks5-tunnel startet nicht"))
        assertEquals(K.Red, lineColor("12:00:00 Error: no permission"))
        assertEquals(K.Text, lineColor("12:00:00 Tor [NOTICE] Bootstrapped 100% (done): Done"))
    }
}
