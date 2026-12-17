package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BridgesTest {
    @Test
    fun modeKeysLikeDesktop() {
        // Gleiche Schlüssel wie BridgeMode::key/parse in src/bridges.rs.
        assertEquals(listOf("aus", "obfs4", "snowflake", "meek", "eigene"), BridgeMode.entries.map { it.key })
        assertEquals(BridgeMode.Off, BridgeMode.parse("off"))
        assertEquals(BridgeMode.Custom, BridgeMode.parse(" Custom "))
        assertEquals(BridgeMode.Snowflake, BridgeMode.parse("snowflake"))
        assertNull(BridgeMode.parse("irgendwas"))
        assertNull(BridgeMode.parse(null))
    }

    @Test
    fun parseLines() {
        val text = """
            # von bridges.torproject.org
            Bridge obfs4 192.0.2.1:443 AAAA cert=x iat-mode=0

              webtunnel [2001:db8::1]:443 BBBB url=https://example.com/x ver=0.0.1
            192.0.2.9:9001 CCCC
        """.trimIndent()
        assertEquals(
            listOf(
                "obfs4 192.0.2.1:443 AAAA cert=x iat-mode=0",
                "webtunnel [2001:db8::1]:443 BBBB url=https://example.com/x ver=0.0.1",
                "192.0.2.9:9001 CCCC",
            ),
            Bridges.parseLines(text),
        )
    }

    @Test
    fun transportOf() {
        assertEquals("obfs4", Bridges.transportOf("obfs4 192.0.2.1:443 AAAA"))
        assertEquals("meek_lite", Bridges.transportOf("meek_lite 192.0.2.20:80 url=x"))
        assertNull("einfache Bridge", Bridges.transportOf("192.0.2.9:9001 CCCC"))
        assertNull(Bridges.transportOf("[2001:db8::1]:443 CCCC"))
        assertNull(Bridges.transportOf(""))
    }

    @Test
    fun builtinFromDesktop() {
        // Aus src/bridges.rs erzeugt; jede Art braucht genau ihren Transport.
        assertEquals(setOf("obfs4"), Bridges.transports(Bridges.lines(BridgeMode.Obfs4, "")))
        assertEquals(setOf("snowflake"), Bridges.transports(Bridges.lines(BridgeMode.Snowflake, "")))
        assertEquals(setOf("meek_lite"), Bridges.transports(Bridges.lines(BridgeMode.Meek, "")))
        assertTrue(Bridges.lines(BridgeMode.Off, "obfs4 x").isEmpty())
        assertTrue(BUILTIN_OBFS4.size >= 3)
        assertTrue(BUILTIN_SNOWFLAKE.all { "url=" in it && "ice=" in it })
    }

    @Test
    fun unsupported() {
        val lines = Bridges.parseLines("obfs4 192.0.2.1:443 A\nscramblesuit 192.0.2.2:443 B\nwebtunnel [2001:db8::1]:443 C")
        assertEquals(setOf("scramblesuit"), Bridges.unsupported(lines))
        assertTrue(Bridges.unsupported(BUILTIN_MEEK).isEmpty())
    }

    @Test
    fun torrcAndSetconf() {
        val lines = listOf("obfs4 192.0.2.1:443 A cert=x", "webtunnel [2001:db8::1]:443 B url=https://example.com/")
        val ports = mapOf("webtunnel" to 41002L, "obfs4" to 41001L)
        assertEquals(
            "UseBridges 1\n" +
                "ClientTransportPlugin obfs4 socks5 127.0.0.1:41001\n" +
                "ClientTransportPlugin webtunnel socks5 127.0.0.1:41002\n" +
                "Bridge obfs4 192.0.2.1:443 A cert=x\n" +
                "Bridge webtunnel [2001:db8::1]:443 B url=https://example.com/\n",
            Bridges.torrc(lines, ports),
        )
        assertEquals("", Bridges.torrc(emptyList(), emptyMap()))
        assertEquals(
            listOf(
                "UseBridges 1",
                "ClientTransportPlugin obfs4 socks5 127.0.0.1:41001",
                "ClientTransportPlugin webtunnel socks5 127.0.0.1:41002",
                "Bridge obfs4 192.0.2.1:443 A cert=x",
                "Bridge webtunnel [2001:db8::1]:443 B url=https://example.com/",
            ),
            Bridges.setconf(lines, ports),
        )
        // Ohne Bridges: erst UseBridges 0, dann RESETCONF für die Listen.
        assertEquals(listOf("UseBridges 0"), Bridges.setconf(emptyList(), emptyMap()))
        assertEquals(listOf("Bridge", "ClientTransportPlugin"), Bridges.RESET)
    }
}
