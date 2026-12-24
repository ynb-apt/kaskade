package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RelaysTest {
    /** Dieselben Daten wie im Test ns_parse in src/relays.rs. */
    private val sample = """
        r BaumiMiddleRelays AARRU4FvZE54rWG9Lt78faKFh6Q eix/SBJMXl6v9jToqznd2Ux9QSw 2038-01-01 00:00:00 91.66.247.27 9006 0
        a [2a02:810c:82:aa00:be24:11ff:fe7f:e9a3]:9006
        s Fast Running V2Dir Valid
        w Bandwidth=3400
        r Quintex152 AAjZZA/klH9z41X2fiDC0pC7xyw BDFFvjHa6+cyWRE+vo5pVxwriRk 2038-01-01 00:00:00 204.8.96.141 444 0
        a [2620:7:6003::141]:81
        s Exit Fast Guard Running Stable V2Dir Valid
        w Bandwidth=12000
        r badone AAoQ1DAR6kkoo19hBAX5K0QztNw 6QuhQBYyojOsiAubcSZD/ccPYqU 2038-01-01 00:00:00 104.53.221.159 9001 0
        s BadExit Exit Fast Guard Running Stable Valid
        w Bandwidth=200
        r kaputt
        s Fast Running
        r anon AAoQ1DAR6kkoo19hBAX5K0QztNw 6QuhQBYyojOsiAubcSZD/ccPYqU 2038-01-01 00:00:00 10.1.2.3 9001 0
        s Fast Running Valid
    """.trimIndent()

    private fun parsed() = NsParser().apply { sample.lines().forEach(::feed) }.relays

    @Test
    fun nsParse() {
        val r = parsed()
        assertEquals("kaputte r-Zeile wird übersprungen", 4, r.size)
        assertEquals("BaumiMiddleRelays", r[0].nick)
        assertEquals("91.66.247.27", r[0].ip)
        assertEquals("00045153816F644E78AD61BD2EDEFC7DA28587A4", r[0].fp)
        assertFalse(r[0].guard || r[0].exit)
        assertTrue(r[1].guard && r[1].exit)
        assertTrue("BadExit zählt nicht als Exit", r[2].guard && !r[2].exit)
    }

    @Test
    fun aggregateAndCache() {
        val geo = mapOf("91.66.247.27" to "de", "204.8.96.141" to "us", "104.53.221.159" to "US", "10.1.2.3" to "??")
        val st = aggregate(parsed(), geo)
        assertEquals(4, st.total)
        assertEquals(1, st.unknown)
        assertEquals(Counts(1, 0, 0, bw = 3400), st.get("de"))
        // BadExit zählt nicht als Exit-Kapazität, ein Exit nicht als Guard-Kapazität.
        assertEquals(Counts(2, 2, 1, bw = 12200, exitBw = 12000, guardBw = 200), st.get("us"))
        assertEquals(st, RelayStats.fromTsv(st.toTsv()))
        assertNull(RelayStats.fromTsv(""))
        assertNull(RelayStats.fromTsv("de\tx\t1\t1\n"))
        assertNull(RelayStats.fromTsv("de\t1\t1\t1\t1\t1\tx\n"))
        // Alte Caches: ohne Bandbreite, ohne Guard-Bandbreite.
        assertEquals(Counts(3, 2, 1), RelayStats.fromTsv("de\t3\t2\t1\n")!!.get("de"))
        assertEquals(Counts(3, 2, 1, 500, 100), RelayStats.fromTsv("de\t3\t2\t1\t500\t100\n")!!.get("de"))
    }

    @Test
    fun base64() {
        assertEquals("000000", b64ToHex("AAAA"))
        assertEquals("FF", b64ToHex("/w"))
        assertNull(b64ToHex("a!b"))
    }

    /** Dieselben Fälle wie im Test circuit_parse in src/tor.rs. */
    @Test
    fun circuits() {
        val status = """
            circuit-status=
            3 BUILT ${'$'}AAA~guard1,${'$'}BBB~mid1 BUILD_FLAGS=IS_INTERNAL,NEED_CAPACITY PURPOSE=GENERAL
            4 BUILT ${'$'}AAA~guard1,${'$'}CCC~mid2,${'$'}DDD~exit2 BUILD_FLAGS=NEED_CAPACITY PURPOSE=GENERAL TIME_CREATED=x
            5 EXTENDED ${'$'}AAA~guard1 PURPOSE=GENERAL
        """.trimIndent()
        val c = pickCircuit(status)
        assertEquals(3, c.size)
        assertEquals("DDD" to "exit2", c[2])
        assertEquals(listOf("3", "4", "5"), generalCircuitIds(status))

        val conflux = """
            45 BUILT ${'$'}A~a,${'$'}B~b,${'$'}NL~nlexit PURPOSE=CONFLUX_LINKED CONFLUX_ID=1
            59 BUILT ${'$'}A~a,${'$'}C~c,${'$'}US~usexit PURPOSE=GENERAL
            60 BUILT ${'$'}A~a,${'$'}D~d,${'$'}US2~usexit2 PURPOSE=CONFLUX_LINKED CONFLUX_ID=2
            54 EXTENDED ${'$'}A~a,${'$'}E~e PURPOSE=MEASURE_TIMEOUT
        """.trimIndent()
        assertEquals("usexit2", pickCircuit(conflux)[2].second)
        assertEquals(listOf("45", "59", "60"), generalCircuitIds(conflux))

        val one = "circuit-status=7 BUILT ${'$'}A~a,${'$'}B~b,${'$'}C~c PURPOSE=GENERAL\n8 BUILT ${'$'}X~x PURPOSE=HS_CLIENT_REND"
        assertEquals(listOf("7"), generalCircuitIds(one))
        assertTrue(pickCircuit("").isEmpty())
    }

    @Test
    fun bootstrap() {
        val done = parseBootstrap("NOTICE BOOTSTRAP PROGRESS=100 TAG=done SUMMARY=\"Done\"")
        assertEquals(Bootstrap(100, "Done", null), done)
        val warn = parseBootstrap(
            "WARN BOOTSTRAP PROGRESS=10 TAG=conn_done SUMMARY=\"Connected to a relay\" WARNING=\"Connection refused\" REASON=CONNECTREFUSED",
        )
        assertEquals(10, warn.progress)
        assertEquals("Connection refused", warn.warning)
        assertEquals(0, parseBootstrap(null).progress)
        assertEquals("91.66.247.27", ipFromNs(sample.lines().take(4).joinToString("\n")))
    }
}
