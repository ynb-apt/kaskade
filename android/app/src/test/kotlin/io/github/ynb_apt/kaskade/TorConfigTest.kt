package io.github.ynb_apt.kaskade

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TorConfigTest {
    @Test
    fun torrc() {
        val t = TorConfig.torrc(19050, "/data/geoip", "/data/geoip6", Selection(exit = listOf("ch")))
        assertTrue(t, t.startsWith("SOCKSPort 127.0.0.1:19050 IPv6Traffic\n"))
        assertTrue(t, "HTTPTunnelPort 0\n" in t)
        assertTrue(t, "SafeLogging 1\n" in t)
        assertTrue(t, "GeoIPFile /data/geoip\nGeoIPv6File /data/geoip6\n" in t)
        assertTrue(t, t.endsWith("ExitNodes {ch}\nStrictNodes 1\n"))
        // Control-Socket und Verzeichnisse setzt TorService selbst auf der Kommandozeile.
        assertFalse(t, "ControlPort" in t || "DataDirectory" in t)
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
