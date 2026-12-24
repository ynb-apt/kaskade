package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class RedactTest {
    /** Dieselben Beispiele wie die Desktop-Version. */
    @Test
    fun sharedCases() {
        val cases = File("../../tools/redact-cases.tsv").readLines().filter { it.isNotEmpty() && !it.startsWith("#") }
        for (l in cases) {
            val (text, want) = l.split('\t', limit = 2)
            assertEquals(text, want, Redact.text(text))
        }
        assertTrue("${cases.size} Beispiele", cases.size > 20)
        assertEquals("eins [IP]\nzwei [IP]\n", Redact.text("eins 192.0.2.1\nzwei 192.0.2.2\n"))
    }

    /** Ein Server im Heimnetz sieht nicht wie ein Name aus dem Netz aus; der Bericht nennt ihn beim Schwärzen. */
    @Test
    fun knownHosts() {
        val text = "cannot resolve nas: x\nno route to nas:51820, endpoint=nas:1, nasal nas.log"
        assertEquals(text, Redact.text(text))
        assertEquals("cannot resolve [Host]: x\nno route to [Host]:51820, endpoint=[Host]:1, nasal nas.log", Redact.text(text, setOf("nas")))
        assertEquals("Adressen bleiben als solche erkennbar", "[IP]:51820", Redact.text("192.0.2.1:51820", setOf("192.0.2.1")))
    }

    @Test
    fun ipv6Forms() {
        for (ip in listOf("2001:db8::1", "2001:db8:0:0:0:0:0:1", "fe80::", "::ffff:192.0.2.1", "2001:db8::a:b:c:d")) {
            assertEquals("[IP]", Redact.text(ip))
        }
        // Uhrzeiten und andere Doppelpunkte sind keine Adressen.
        for (same in listOf("12:30:45", "a::b::c", "1:2:3:4:5:6:7:8:9", "::", "::1", "count::")) assertEquals(same, Redact.text(same))
    }
}
