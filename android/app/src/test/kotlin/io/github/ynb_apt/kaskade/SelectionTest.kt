package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SelectionTest {
    @Test
    fun toggleAndExclude() {
        var s = Selection().toggle(Role.Exit, "de").toggle(Role.Exit, "nl")
        assertEquals(listOf("de", "nl"), s.exit)
        s = s.toggleExclude("de")
        assertEquals(listOf("nl"), s.exit)
        assertTrue(s.isExcluded("de"))
        // Ein gesperrtes Land einer Rolle zuordnen entsperrt es.
        s = s.toggle(Role.Entry, "de")
        assertFalse(s.isExcluded("de"))
        assertEquals(listOf(Role.Entry), s.rolesOf("de"))
        assertEquals(Selection(exit = listOf("nl"), entry = listOf("de")), s.toggle(Role.Entry, "de").toggle(Role.Entry, "de"))
    }

    @Test
    fun presets() {
        val s = Selection(exit = listOf("us", "ch")).applyPreset(PRESETS[0].second)
        assertEquals(listOf("ch"), s.exit)
        assertEquals("Five Eyes", s.presetName())
        assertNull(s.toggleExclude("us").presetName())
    }

    /** Gleiches Format wie die Desktop-Version (Test torrc_has_nodes in src/tor.rs). */
    @Test
    fun torrcAndSetconf() {
        assertEquals("", Selection().torrc())
        val s = Selection(exit = listOf("de"))
        assertEquals("ExitNodes {de}\nStrictNodes 1\n", s.torrc())
        assertEquals(
            listOf("EntryNodes ", "MiddleNodes ", "ExitNodes {de}", "ExcludeNodes ", "StrictNodes 1"),
            s.setconf(),
        )
        assertEquals("StrictNodes 0", Selection().setconf().last())
        assertEquals(
            "EntryNodes {de},{nl}\nExcludeNodes {us}\nStrictNodes 1\n",
            Selection(entry = listOf("de", "nl"), exclude = listOf("us")).torrc(),
        )
    }

    /** Mit Bridges ist die Bridge der Einstieg (wie options() in src/selection.rs). */
    @Test
    fun bridgesDropEntryNodes() {
        val s = Selection(entry = listOf("de"), exit = listOf("ch"))
        assertEquals("ExitNodes {ch}\nStrictNodes 1\n", s.torrc(bridges = true))
        assertEquals("EntryNodes ", s.setconf(bridges = true).first())
        assertEquals("EntryNodes {de}", s.setconf().first())
    }

    @Test
    fun encodeDecode() {
        val s = Selection(entry = listOf("de"), middle = listOf("nl", "ch"), exclude = listOf("us"))
        assertEquals(s, Selection.decode(s.encode()))
        assertEquals(Selection(), Selection.decode(null))
        assertEquals(Selection(exit = listOf("gb")), Selection.decode("exit=UK,xx,gb;kaputt"))
    }

    @Test
    fun available() {
        val st = RelayStats(mapOf("de" to Counts(100, 40, 10), "nl" to Counts(50, 20, 3)), 150, 0)
        val s = Selection(entry = listOf("de", "nl"), exit = listOf("nl"))
        assertEquals(60, s.available(Role.Entry, st))
        assertEquals(3, s.available(Role.Exit, st))
        assertNull(s.available(Role.Middle, st))
    }
}
