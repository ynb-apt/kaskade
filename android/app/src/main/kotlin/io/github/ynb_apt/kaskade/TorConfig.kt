package io.github.ynb_apt.kaskade

/**
 * Konfiguration für Tor und den Tunnel. Der Weg eines Pakets:
 * App → VPN-Schnittstelle → hev-socks5-tunnel → Tors SOCKS-Port → Tor-Netz,
 * mit WireGuard geht Tor dabei über wgsocks ([Proxy]) statt direkt ins Netz; mit Bridges
 * benutzen deren Transporte diesen Proxy (siehe [Bridges.viaTunnel]).
 *
 * DNS bleibt im Tunnel: hev beantwortet DNS-Anfragen an [MAPPED_DNS] mit Platzhalter-Adressen aus
 * [MAPPED_NET] und reicht Verbindungen dorthin mit dem Namen an Tor weiter. Aufgelöst wird also
 * erst am Exit, und .onion-Adressen funktionieren. UDP kann Tor nicht und wird verworfen.
 */
object TorConfig {
    const val TUN_IPV4 = "198.18.0.1"
    const val TUN_IPV6 = "fc00::1"
    const val MAPPED_DNS = "198.18.0.2"
    const val MAPPED_NET = "100.64.0.0"
    const val MAPPED_MASK = "255.192.0.0"
    const val MTU = 8500

    /**
     * SOCKS5-Proxy für alle Verbindungen von Tor ins Netz: wgsocks, also WireGuard. [ipv4] und
     * [ipv6] sagen, welche Adressen der Tunnel hat; Relays über die andere Art wären unerreichbar.
     */
    data class Proxy(val port: Int, val user: String, val password: String, val ipv4: Boolean = true, val ipv6: Boolean = true) {
        /** So bekommen ihn die Transporte. */
        val url: String get() = "socks5://$user:$password@127.0.0.1:$port"
    }

    /**
     * torrc für TorService. Control-Socket und Verzeichnisse setzt TorService selbst. [proxy] nur
     * ohne [bridges]: Beides zusammen lehnt Tor ab.
     */
    fun torrc(
        socksPort: Int,
        httpPort: Int,
        geoip: String,
        geoip6: String,
        sel: Selection,
        bridges: String = "",
        proxy: Proxy? = null,
    ): String = buildString {
        require(proxy == null || bridges.isEmpty()) { "Tor kann nicht Socks5Proxy und Transporte zugleich" }
        append("SOCKSPort 127.0.0.1:$socksPort IPv6Traffic\n")
        // Nur für die Exit-Prüfung der App: der Name geht an Tor, nicht an das DNS des Handys.
        append("HTTPTunnelPort 127.0.0.1:$httpPort\n")
        // Mobilfunk ist oft nur IPv6 (mit IPv4 über 464XLAT): beides zulassen. Mit WireGuard
        // zählt, welche Adressen der Tunnel hat.
        if (proxy == null) append("ClientUseIPv6 1\n")
        append("AvoidDiskWrites 1\n")
        // Ziele und Adressen in Tors Meldungen schwärzen: Das Protokoll in der App zeigt sie an.
        append("SafeLogging 1\n")
        append("GeoIPFile $geoip\n")
        append("GeoIPv6File $geoip6\n")
        proxy?.let { p -> proxySetconf(p).forEach { append(it).append('\n') } }
        append(bridges)
        append(sel.torrc(bridges = bridges.isNotEmpty()))
    }

    /**
     * Einträge "Schlüssel Wert" für den Proxy, für die torrc und für SETCONF im laufenden Tor.
     * Ohne Proxy (null) leere Werte, die ihn zurücksetzen, und beide Adressarten wieder an.
     */
    fun proxySetconf(proxy: Proxy?): List<String> =
        if (proxy == null) {
            listOf("Socks5Proxy ", "Socks5ProxyUsername ", "Socks5ProxyPassword ", "ClientUseIPv4 1", "ClientUseIPv6 1")
        } else {
            listOf(
                "Socks5Proxy 127.0.0.1:${proxy.port}",
                "Socks5ProxyUsername ${proxy.user}",
                "Socks5ProxyPassword ${proxy.password}",
                "ClientUseIPv4 ${if (proxy.ipv4) 1 else 0}",
                "ClientUseIPv6 ${if (proxy.ipv6) 1 else 0}",
            )
        }

    /**
     * Konfiguration für hev-socks5-tunnel (YAML). Mit Exit-Ländern für einzelne Apps steht darin, wo
     * app-exits.c vor jeder Verbindung fragt: der Port als Benutzername, das Geheimnis als Kennwort.
     */
    fun tunnel(socksPort: Int, appExits: Pair<Int, String>? = null): String = """
        |tunnel:
        |  mtu: $MTU
        |  ipv4: $TUN_IPV4
        |  ipv6: '$TUN_IPV6'
        |socks5:
        |  port: $socksPort
        |  address: 127.0.0.1
        |  udp: 'udp'${appExits?.let { (port, secret) -> "\n|  username: '$port'\n|  password: '$secret'" }.orEmpty()}
        |mapdns:
        |  address: $MAPPED_DNS
        |  port: 53
        |  network: $MAPPED_NET
        |  netmask: $MAPPED_MASK
        |  cache-size: 10000
        |misc:
        |  log-level: warn
        |
    """.trimMargin()
}
