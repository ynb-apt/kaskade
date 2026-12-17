package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ProfilesTest {
    /** So schreibt die Desktop-Version profiles.conf (write_profiles in src/store.rs). */
    private val desktop = """
        # kaskade-Profile: Länder je Rolle (ISO-Codes), optional VPN-Server, Bridges und Routen-Timer.

        [Schweiz raus]
        entry = de, nl
        middle = se
        exit = ch
        exclude = us, gb, ca, au, nz
        vpn = proton/ch-12.conf
        bridges = snowflake
        neue_route_min = 10

        [Schnell]
        entry =
        middle =
        exit = "nl"
    """.trimIndent()

    @Test
    fun parseDesktop() {
        val list = Profiles.parse(desktop)
        assertEquals(listOf("Schweiz raus", "Schnell"), list.map { it.name })
        val p = list[0]
        assertEquals(Selection(listOf("de", "nl"), listOf("se"), listOf("ch"), PRESETS.first().second), p.selection)
        assertEquals(BridgeMode.Snowflake, p.bridges)
        assertEquals(listOf("vpn" to "proton/ch-12.conf", "neue_route_min" to "10"), p.extra)
        assertEquals(Selection(exit = listOf("nl")), list[1].selection)
        assertEquals(null, list[1].bridges)
    }

    @Test
    fun roundTrip() {
        val list = Profiles.parse(desktop)
        val text = Profiles.format(list)
        assertEquals(list, Profiles.parse(text))
        // Gleiche Reihenfolge der Schlüssel wie in der Desktop-Version.
        assertTrue(text, "exclude = us, gb, ca, au, nz\nvpn = proton/ch-12.conf\nbridges = snowflake\nneue_route_min = 10\n" in text)
        assertTrue(text, text.startsWith("# kaskade-Profile:"))
        assertTrue(text, "[Schnell]\nentry = \nmiddle = \nexit = nl\n" in text)
    }

    @Test
    fun rules() {
        val text = """
            entry = de
            [  ]
            exit = ch
            [A]
            exit = ch, uk, xx, ch
            nie = us
            unbekannt = 1
            [a]
            exit = se
            [B[x]]
        """.trimIndent()
        val list = Profiles.parse(text)
        // Zeilen vor dem ersten Abschnitt und nach „[ ]“ gehören zu keinem; gleicher Name: der spätere gewinnt.
        assertEquals(listOf("a", "Bx"), list.map { it.name })
        assertEquals(Selection(exit = listOf("se")), list[0].selection)
        assertEquals(
            Selection(exit = listOf("ch", "gb"), exclude = listOf("us")),
            Profiles.parse("[A]\nexit = ch, uk, xx, ch\nnie = us").single().selection,
        )
    }

    @Test
    fun cleanName() {
        assertEquals("Heim", Profiles.cleanName("  [Heim]\n"))
        assertEquals(Profiles.MAX_NAME, Profiles.cleanName("x".repeat(40)).length)
        // Emoji zählen als ein Zeichen und zerbrechen nicht.
        val e = Profiles.cleanName("🇨🇭".repeat(20))
        assertEquals(Profiles.MAX_NAME, e.codePointCount(0, e.length))
    }

    @Test
    fun merge() {
        val a = Profile("A", Selection(exit = listOf("ch")))
        val b = Profile("B", Selection(exit = listOf("se")))
        val a2 = Profile("a", Selection(exit = listOf("nl")))
        val c = Profile("C", Selection())
        assertEquals(listOf(a2, b, c), Profiles.merge(listOf(a, b), listOf(a2, c)))
    }
}
