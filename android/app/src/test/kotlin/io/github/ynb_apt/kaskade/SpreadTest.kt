package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.File
import java.util.Locale

class SpreadTest {
    /** Dieselben Relay-Zahlen und Stufen wie im Test levels_for_typical_choices in src/spread.rs. */
    @Test
    fun levelsForTypicalChoices() {
        val st = RelayStats.fromTsv(File("../../tools/demo-relays.tsv").readText())!!
        fun level(s: Selection) = Spread(s, st, bridges = false).level
        assertEquals(5, level(Selection()))
        assertEquals(5, level(Selection(exclude = listOf("ru"))))
        assertEquals("Five Eyes sperren", 5, level(Selection(exclude = PRESETS[0].second)))
        assertEquals(4, level(Selection(exit = listOf("nl"))))
        assertEquals(4, level(Selection(exit = listOf("de"))))
        assertEquals(3, level(Selection(exit = listOf("at"))))
        assertEquals(2, level(Selection(exit = listOf("ch"))))
        assertEquals("Fourteen Eyes sperren", 2, level(Selection(exclude = PRESETS[2].second)))
        assertEquals(1, level(Selection(listOf("de"), listOf("se"), listOf("ch"))))
        // Von Hand nachgerechnet: 1 von 118 Wegen, ohne Five Eyes 55,6 %.
        assertEquals(1 / 118.15, Spread(Selection(exit = listOf("ch")), st, false).fraction, 1e-5)
        assertEquals(0.5558, Spread(Selection(exclude = PRESETS[0].second), st, false).fraction, 1e-4)
    }

    /** Dieselben Fälle wie im Test shares_and_odds in src/spread.rs. */
    @Test
    fun sharesPerRole() {
        val st = RelayStats(
            mapOf(
                "de" to Counts(100, 60, 20, bw = 1000, exitBw = 200, guardBw = 600),
                "ch" to Counts(10, 5, 2, bw = 300, exitBw = 50, guardBw = 200),
                "nl" to Counts(50, 10, 30, bw = 1000, exitBw = 750, guardBw = 200),
            ),
            160,
        )
        val s = Spread(Selection(entry = listOf("de"), exit = listOf("ch"), exclude = listOf("nl")), st, bridges = false)
        assertEquals(RoleSpread(60, 0.6), s[Role.Entry])
        // Middle automatisch, aber ohne NL: (800 + 250) von (800 + 250 + 250).
        assertEquals(110, s[Role.Middle]!!.relays)
        assertEquals(0.808, s[Role.Middle]!!.share, 0.001)
        assertEquals(RoleSpread(2, 0.05), s[Role.Exit])
        assertEquals(Role.Exit, s.tightest)
        assertEquals(3, s.level)
        assertEquals(41, oneIn(s.fraction))
        // Mit Bridges zählt der Entry nicht.
        val b = Spread(Selection(entry = listOf("ch")), st, bridges = true)
        assertNull(b[Role.Entry])
        assertEquals(1.0, b.fraction, 0.0)
        // Kein passendes Relay.
        assertEquals(0.0, Spread(Selection(exit = listOf("at")), st, false).fraction, 0.0)
        // Alter Cache ohne Bandbreite: nach Anzahl.
        val old = st.copy(byCc = st.byCc.mapValues { (_, c) -> Counts(c.relays, c.guards, c.exits) })
        assertEquals(26, oneIn(Spread(Selection(exit = listOf("ch")), old, false).fraction))
    }

    @Test
    fun numbers() {
        assertEquals(listOf(10L, 41L, 110L, 27_000L), listOf(1 / 9.6, 1 / 41.2, 1 / 112.2, 1 / 27_215.0).map(::oneIn))
        fun text(x: Double, l: Locale) = shareText(x, l).replace('\u00a0', ' ')
        val shares = listOf(0.256, 0.0706, 0.0028, 0.0002, 0.0, 1.0)
        assertEquals(listOf("26 %", "7,1 %", "0,3 %", "<0,1 %", "0,0 %", "100 %"), shares.map { text(it, Locale.GERMAN) })
        assertEquals(listOf("26%", "7.1%", "0.3%", "<0.1%", "0.0%", "100%"), shares.map { text(it, Locale.ENGLISH) })
        assertEquals("5 %", shareText(0.05, Locale.GERMAN, digits = 0).replace('\u00a0', ' '))
        assertEquals("\u061C۰٫۳٪", shareText(0.0028, Locale.forLanguageTag("fa")))
    }
}
