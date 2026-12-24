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
        // Ohne Bridges werden auch die Listen leer.
        assertEquals(listOf("UseBridges 0", "ClientTransportPlugin ", "Bridge "), Bridges.setconf(emptyList(), emptyMap()))
    }

    @Test
    fun viaTunnel() {
        val proxy = TorConfig.Proxy(40123, "kaskade", "0123456789abcdef0123456789abcdef")
        val fp = "D9A82D2F9C2F65A18407B1D2B764F130847F8B5D"
        val obfs4 = "obfs4 192.0.2.1:443 $fp cert=x iat-mode=0"
        val webtunnel = "webtunnel [2001:db8::1]:443 $fp url=https://example.com/"
        assertEquals("ohne WireGuard", listOf(obfs4, "192.0.2.9:9001 $fp"), Bridges.viaTunnel(listOf(obfs4, "192.0.2.9:9001 $fp"), null))
        // Diese Transporte bekommen den Proxy beim Start, die Zeile bleibt gleich.
        assertEquals(listOf(obfs4, webtunnel) + BUILTIN_MEEK, Bridges.viaTunnel(listOf(obfs4, webtunnel) + BUILTIN_MEEK, proxy))
        // Eine einfache Bridge verbände Tor sonst direkt, am Tunnel vorbei.
        assertEquals(
            listOf("kaskade 192.0.2.9:9001 $fp key=${proxy.password}", "kaskade [2001:db8::9]:443 key=${proxy.password}"),
            Bridges.viaTunnel(listOf("192.0.2.9:9001 $fp", "[2001:db8::9]:443"), proxy),
        )
        // Nie eine Zeile, die ohne Tunnel hinausginge.
        val all = BUILTIN_OBFS4 + BUILTIN_SNOWFLAKE + BUILTIN_MEEK + "192.0.2.9:9001"
        for (l in Bridges.viaTunnel(all, proxy)) {
            val t = Bridges.transportOf(l)
            assertTrue(l, t != null && (t != "snowflake" || "proxy=" in l) && (t != Bridges.TUNNEL || "key=" in l))
        }
    }

    @Test
    fun snowflakeFitsIntoTorsLimit() {
        val proxy = TorConfig.Proxy(65535, "kaskade", "0123456789abcdef0123456789abcdef")
        fun args(line: String) = line.split(' ').filter { '=' in it }
        for (l in BUILTIN_SNOWFLAKE) {
            val out = Bridges.viaTunnel(listOf(l), proxy).single()
            assertEquals("nichts fällt weg", "$l proxy=${proxy.url}", out)
            assertTrue(args(out).joinToString(";").length <= 510)
        }
        // Lange Zeilen verlieren STUN-Server von hinten, nie den Proxy; ein alter Proxy wird ersetzt.
        val servers = (1..30).map { "stun:stun$it.example.org:3478" }
        val long = "snowflake 192.0.2.3:80 url=https://x.example/ ice=${servers.joinToString(",")} proxy=socks5://192.0.2.66:1"
        val out = args(Bridges.viaTunnel(listOf(long), proxy).single())
        assertTrue(out.toString(), out.joinToString(";").length <= 510)
        assertEquals(listOf("proxy=${proxy.url}"), out.filter { it.startsWith("proxy=") })
        val ice = out.single { it.startsWith("ice=") }.removePrefix("ice=").split(',')
        assertTrue(ice.toString(), ice.size in 5..29 && ice == servers.take(ice.size))
    }

    /** Dieselben Beispiele wie `lines_are_checked` in src/bridges.rs. */
    @Test
    fun linesAreChecked() {
        for (l in BUILTIN_OBFS4 + BUILTIN_SNOWFLAKE + BUILTIN_MEEK) assertNull(l, Bridges.problem(l))
        val fp = "D9A82D2F9C2F65A18407B1D2B764F130847F8B5D"
        assertNull(Bridges.problem("192.0.2.8:9001 $fp"))
        assertNull("der Fingerprint darf fehlen", Bridges.problem("192.0.2.8:9001"))
        assertNull(Bridges.problem("webtunnel [2001:db8::1]:443 $fp url=https://x"))
        assertEquals(R.string.bridge_no_cert, Bridges.problem("obfs4 192.0.2.8:443 $fp iat-mode=0"))
        assertEquals(R.string.bridge_no_url, Bridges.problem("webtunnel 192.0.2.8:443 $fp"))
        assertEquals(R.string.bridge_bad_fingerprint, Bridges.problem("obfs4 192.0.2.8:443 ABCD cert=x"))
        assertEquals(R.string.bridge_bad_address, Bridges.problem("obfs4 192.0.2.8 $fp cert=x"))
        assertEquals(R.string.bridge_bad_transport, Bridges.problem("conjure 192.0.2.8:443 $fp"))
    }
}
