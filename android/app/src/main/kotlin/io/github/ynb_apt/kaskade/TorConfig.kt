package io.github.ynb_apt.kaskade

/**
 * Konfiguration für Tor und den Tunnel. Der Weg eines Pakets:
 * App → VPN-Schnittstelle → hev-socks5-tunnel → Tors SOCKS-Port → Tor-Netz.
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

    /** torrc für TorService. Control-Socket und Verzeichnisse setzt TorService selbst. */
    fun torrc(socksPort: Int, geoip: String, geoip6: String, sel: Selection): String = buildString {
        append("SOCKSPort 127.0.0.1:$socksPort IPv6Traffic\n")
        append("HTTPTunnelPort 0\n")
        // Mobilfunk ist oft nur IPv6 (mit IPv4 über 464XLAT): beides zulassen.
        append("ClientUseIPv6 1\n")
        append("AvoidDiskWrites 1\n")
        // Ziele und Adressen in Tors Meldungen schwärzen: Das Protokoll in der App zeigt sie an.
        append("SafeLogging 1\n")
        append("GeoIPFile $geoip\n")
        append("GeoIPv6File $geoip6\n")
        append(sel.torrc())
    }

    /** Konfiguration für hev-socks5-tunnel (YAML). */
    fun tunnel(socksPort: Int): String = """
        |tunnel:
        |  mtu: $MTU
        |  ipv4: $TUN_IPV4
        |  ipv6: '$TUN_IPV6'
        |socks5:
        |  port: $socksPort
        |  address: 127.0.0.1
        |  udp: 'udp'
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
