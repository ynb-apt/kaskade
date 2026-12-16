package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Test

class RatesTest {
    @Test
    fun rateFromCounters() {
        assertEquals(1000L, rate(5_000, 6_000, 1_000_000_000))
        assertEquals(2000L, rate(0, 1_000, 500_000_000))
        // Neu gestarteter Tunnel: Zähler kleiner als vorher
        assertEquals(0L, rate(6_000, 100, 1_000_000_000))
        assertEquals(0L, rate(0, 100, 0))
    }

    @Test
    fun historyKeepsTheLastMinute() {
        var h = emptyList<Long>()
        repeat(HISTORY + 5) { h = h.pushRate(it.toLong()) }
        assertEquals(HISTORY, h.size)
        assertEquals(5L, h.first())
        assertEquals((HISTORY + 4).toLong(), h.last())
        assertEquals(listOf(0L), emptyList<Long>().pushRate(-3))
    }
}
