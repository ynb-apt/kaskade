package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TorConfigTest {
    @Test
    fun torrc() {
        val t = TorConfig.torrc(19050, 19051, "/data/geoip", "/data/geoip6", Selection(exit = listOf("ch")))
        assertTrue(t, t.startsWith("SOCKSPort 127.0.0.1:19050 IPv6Traffic\n"))
        // Nur lokal, für die Exit-Prüfung.
        assertTrue(t, "HTTPTunnelPort 127.0.0.1:19051\n" in t)
        assertFalse(t, "UseBridges" in t)
        assertTrue(t, "SafeLogging 1\n" in t)
        assertTrue(t, "GeoIPFile /data/geoip\nGeoIPv6File /data/geoip6\n" in t)
        assertTrue(t, t.endsWith("ExitNodes {ch}\nStrictNodes 1\n"))
        // Control-Socket und Verzeichnisse setzt TorService selbst auf der Kommandozeile.
        assertFalse(t, "ControlPort" in t || "DataDirectory" in t)
    }

    @Test
    fun torrcWithBridges() {
        val bridges = Bridges.torrc(BUILTIN_SNOWFLAKE, mapOf("snowflake" to 41000L))
        val sel = Selection(entry = listOf("de"), exit = listOf("ch"))
        val t = TorConfig.torrc(19050, 19051, "/g", "/g6", sel, bridges)
        assertTrue(t, "UseBridges 1\nClientTransportPlugin snowflake socks5 127.0.0.1:41000\nBridge snowflake " in t)
        // Die Bridge ist der Einstieg: keine EntryNodes, der Exit bleibt.
        assertFalse(t, "EntryNodes" in t)
        assertTrue(t, t.endsWith("ExitNodes {ch}\nStrictNodes 1\n"))
    }

    @Test
    fun torrcThroughWireguard() {
        val proxy = TorConfig.Proxy(40123, "kaskade", "0123abcd", ipv4 = true, ipv6 = false)
        val t = TorConfig.torrc(19050, 19051, "/g", "/g6", Selection(exit = listOf("ch")), proxy = proxy)
        assertTrue(
            t,
            "Socks5Proxy 127.0.0.1:40123\nSocks5ProxyUsername kaskade\nSocks5ProxyPassword 0123abcd\n" +
                "ClientUseIPv4 1\nClientUseIPv6 0\n" in t,
        )
        // Nur einmal ClientUseIPv6, und zwar das vom Tunnel.
        assertEquals(t, 1, Regex("ClientUseIPv6").findAll(t).count())
        assertTrue(t, t.endsWith("ExitNodes {ch}\nStrictNodes 1\n"))
        // Ohne WireGuard: beide Adressarten, kein Proxy.
        val direct = TorConfig.torrc(19050, 19051, "/g", "/g6", Selection())
        assertTrue(direct, "ClientUseIPv6 1\n" in direct && "Socks5" !in direct && "ClientUseIPv4" !in direct)
    }

    @Test
    fun proxyLive() {
        // SETCONF im laufenden Tor: setzen und wieder auf die Vorgaben zurück.
        val on = TorConfig.proxySetconf(TorConfig.Proxy(40123, "kaskade", "pw", ipv4 = false, ipv6 = true))
        assertEquals(
            listOf("Socks5Proxy 127.0.0.1:40123", "Socks5ProxyUsername kaskade", "Socks5ProxyPassword pw", "ClientUseIPv4 0", "ClientUseIPv6 1"),
            on,
        )
        assertEquals(listOf("ClientUseIPv4 1", "ClientUseIPv6 1"), TorConfig.proxySetconf(null))
        assertEquals(listOf("Socks5Proxy", "Socks5ProxyUsername", "Socks5ProxyPassword"), TorConfig.PROXY_KEYS)
    }

    /**
     * jtorctls setConf() wirft bei einem Eintrag ohne Leerzeichen (substring(0, -1)), statt die
     * Option zurückzusetzen. Alles, was an SETCONF geht, muss also "Schlüssel Wert" sein.
     */
    @Test
    fun setconfEntriesHaveValues() {
        val sel = Selection(entry = listOf("de"), middle = listOf("se"), exit = listOf("ch"), exclude = listOf("us"))
        val lines = listOf("obfs4 192.0.2.1:443 A cert=x")
        val all = sel.setconf() + sel.setconf(bridges = true) + Selection().setconf() +
            Bridges.setconf(lines, mapOf("obfs4" to 41001L)) + Bridges.setconf(emptyList(), emptyMap()) +
            TorConfig.proxySetconf(TorConfig.Proxy(40123, "kaskade", "pw")) + TorConfig.proxySetconf(null)
        for (e in all) assertTrue("ohne Wert: '$e'", ' ' in e && e.substringBefore(' ').isNotEmpty())
    }

    @Test
    fun tunnel() {
        val y = TorConfig.tunnel(19050)
        assertTrue(y, "socks5:\n  port: 19050\n  address: 127.0.0.1\n" in y)
        assertTrue(y, "mapdns:\n  address: ${TorConfig.MAPPED_DNS}\n  port: 53\n" in y)
        assertTrue(y, "ipv6: '${TorConfig.TUN_IPV6}'" in y)
        assertFalse("keine Tabs in YAML", '\t' in y)
    }
}
