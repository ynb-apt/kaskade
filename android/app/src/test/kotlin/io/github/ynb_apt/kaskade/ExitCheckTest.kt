package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ExitCheckTest {
    @Test
    fun parse() {
        assertEquals(true to "203.0.113.47", ExitChecks.parse("""{"IsTor":true,"IP":"203.0.113.47"}"""))
        assertEquals(false to "198.51.100.4", ExitChecks.parse("""{ "IsTor" : false, "IP" : "198.51.100.4" }"""))
        assertEquals(true to null, ExitChecks.parse("""{"IsTor":true}"""))
        assertNull(ExitChecks.parse("<html>Fehler</html>"))
    }

    @Test
    fun judge() {
        val sel = Selection(exit = listOf("ch", "at"), exclude = listOf("us"))
        assertEquals(Verdict.Match, ExitChecks.judge(sel, true, "ch"))
        assertEquals(Verdict.Mismatch, ExitChecks.judge(sel, true, "de"))
        assertEquals(Verdict.Mismatch, ExitChecks.judge(sel, true, null))
        assertEquals(Verdict.Excluded, ExitChecks.judge(sel, true, "us"))
        assertEquals(Verdict.NotTor, ExitChecks.judge(sel, false, "ch"))
        // Exit automatisch: jedes Land außer den gesperrten passt.
        val auto = Selection(exclude = listOf("us"))
        assertEquals(Verdict.Match, ExitChecks.judge(auto, true, "de"))
        assertEquals(Verdict.Match, ExitChecks.judge(auto, true, null))
        assertEquals(Verdict.Excluded, ExitChecks.judge(auto, true, "us"))
    }
}
