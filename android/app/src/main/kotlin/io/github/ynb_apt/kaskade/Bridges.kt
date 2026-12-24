package io.github.ynb_apt.kaskade

/** Wie Tor ins Netz kommt. Die Schlüssel sind dieselben wie in der Desktop-Version (profiles.conf). */
enum class BridgeMode(val key: String) {
    /** Direkt zu einem Guard (Standard). */
    Off("aus"),
    Obfs4("obfs4"),
    Snowflake("snowflake"),
    Meek("meek"),

    /** Eigene Bridges, z. B. WebTunnel von bridges.torproject.org. */
    Custom("eigene"),
    ;

    companion object {
        fun parse(s: String?): BridgeMode? {
            val v = s?.trim()?.lowercase() ?: return null
            return when (v) {
                "off" -> Off
                "custom" -> Custom
                else -> entries.firstOrNull { it.key == v }
            }
        }
    }
}

/**
 * Bridges verstecken, dass du Tor nutzt. Die Transporte (obfs4, meek, WebTunnel über lyrebird;
 * Snowflake) laufen in IPtProxy als lokale SOCKS-Proxys; Tor bekommt pro Transport eine
 * `ClientTransportPlugin`-Zeile mit deren Port. Die eingebauten Bridges stammen aus src/bridges.rs.
 */
object Bridges {
    /** Transporte, die IPtProxy mitbringt (Namen wie in den Bridge-Zeilen). */
    val SUPPORTED = setOf("obfs4", "meek_lite", "webtunnel", "snowflake")

    /** Der Transport, als der wgsocks einfache Bridges verbindet (siehe [viaTunnel]). */
    const val TUNNEL = "kaskade"

    /** So viele Zeichen Argumente nimmt Tor je Bridge an (SOCKS5-Name und -Passwort zusammen). */
    private const val MAX_ARGS = 510

    /** Zeilen einer Bridge-Liste: Kommentare, Leerzeilen und ein vorangestelltes „Bridge“ fallen weg. */
    fun parseLines(text: String): List<String> = text.lineSequence()
        .map { it.trim() }
        .filter { it.isNotEmpty() && !it.startsWith("#") }
        .map { if (it.startsWith("Bridge ", ignoreCase = true)) it.substring(7).trim() else it }
        .toList()

    /** Transport einer Zeile; null bei einer einfachen Bridge („1.2.3.4:443 FINGERPRINT“). */
    fun transportOf(line: String): String? {
        val first = line.trim().split(Regex("\\s+")).firstOrNull()?.takeIf { it.isNotEmpty() } ?: return null
        return first.takeIf { !it.contains(':') && !it.contains('.') }?.lowercase()
    }

    fun lines(mode: BridgeMode, custom: String): List<String> = when (mode) {
        BridgeMode.Off -> emptyList()
        BridgeMode.Obfs4 -> BUILTIN_OBFS4
        BridgeMode.Snowflake -> BUILTIN_SNOWFLAKE
        BridgeMode.Meek -> BUILTIN_MEEK
        BridgeMode.Custom -> parseLines(custom)
    }

    /** Transporte, die für diese Zeilen laufen müssen. */
    fun transports(lines: List<String>): Set<String> = lines.mapNotNull(::transportOf).toSortedSet()

    private val FINGERPRINT = Regex("[0-9A-Fa-f]{40}")

    /** `203.0.113.7:443` oder `[2001:db8::1]:443`. */
    private val ADDRESS = Regex("""(\d{1,3}(\.\d{1,3}){3}|\[[0-9A-Fa-f:.]+]):\d{1,5}""")

    /**
     * Was an einer Bridge-Zeile nicht stimmt: der Text-Baustein dazu; null, wenn sie brauchbar
     * aussieht. Dieselben Regeln wie `check_line` in src/bridges.rs.
     */
    fun problem(line: String): Int? {
        val words = line.trim().split(Regex("\\s+"))
        val transport = transportOf(line)
        val rest = if (transport == null) words else words.drop(1)
        fun has(key: String) = words.any { it.startsWith(key) }
        return when {
            transport != null && transport !in SUPPORTED -> R.string.bridge_bad_transport
            rest.firstOrNull()?.matches(ADDRESS) != true -> R.string.bridge_bad_address
            rest.getOrNull(1)?.matches(FINGERPRINT) == false && transport != "meek_lite" -> R.string.bridge_bad_fingerprint
            transport == "obfs4" && !has("cert=") && !has("node-id=") -> R.string.bridge_no_cert
            transport in setOf("webtunnel", "snowflake", "meek_lite") && !has("url=") -> R.string.bridge_no_url
            else -> null
        }
    }

    /**
     * Die Zeilen für Bridges hinter WireGuard; ohne [proxy] unverändert. Neben Transporten erlaubt
     * Tor keinen `Socks5Proxy`, der Weg durch den Tunnel hängt also an jeder Bridge selbst:
     * - obfs4, meek und WebTunnel bekommen den Proxy beim Start, ihre Zeilen bleiben gleich.
     * - Snowflake liest ihn aus der Bridge-Zeile.
     * - Einfache Bridges würde Tor direkt verbinden, am Tunnel vorbei. Sie laufen deshalb über
     *   wgsocks als Transport [TUNNEL], mit dessen Passwort als Argument.
     */
    fun viaTunnel(lines: List<String>, proxy: TorConfig.Proxy?): List<String> =
        if (proxy == null) lines else lines.map { line ->
            when (transportOf(line)) {
                null -> "$TUNNEL ${line.trim()} key=${proxy.password}"
                "snowflake" -> snowflakeVia(line, proxy.url)
                else -> line
            }
        }

    /** Wird die Zeile mit dem Proxy zu lang für Tor, fallen hinten STUN-Server weg. */
    private fun snowflakeVia(line: String, url: String): String {
        val words = line.trim().split(Regex("\\s+")).filterNot { it.startsWith("proxy=") }.toMutableList()
        words += "proxy=$url"
        val ice = words.indexOfFirst { it.startsWith("ice=") }
        // Tor verbindet die Argumente mit Strichpunkten.
        fun tooLong() = words.filter { '=' in it }.joinToString(";").length > MAX_ARGS
        while (ice >= 0 && ',' in words[ice] && tooLong()) words[ice] = words[ice].substringBeforeLast(',')
        return words.joinToString(" ")
    }

    /** Transporte, die weder Tor selbst noch IPtProxy kann. */
    fun unsupported(lines: List<String>): Set<String> = transports(lines) - SUPPORTED

    /** Zeilen für die torrc; ohne Bridges leer. [ports]: Transport → lokaler SOCKS-Port. */
    fun torrc(lines: List<String>, ports: Map<String, Long>): String = buildString {
        if (lines.isEmpty()) return@buildString
        append("UseBridges 1\n")
        for ((t, p) in ports.toSortedMap()) append("ClientTransportPlugin $t socks5 127.0.0.1:$p\n")
        for (l in lines) append("Bridge $l\n")
    }

    /**
     * Einträge "Schlüssel Wert" für ein SETCONF; mehrere gleiche Schlüssel ergeben eine Liste, ein
     * leerer Wert setzt zurück (das Leerzeichen am Ende braucht jtorctl).
     */
    fun setconf(lines: List<String>, ports: Map<String, Long>): List<String> =
        if (lines.isEmpty()) {
            listOf("UseBridges 0", "ClientTransportPlugin ", "Bridge ")
        } else {
            listOf("UseBridges 1") +
                ports.toSortedMap().map { (t, p) -> "ClientTransportPlugin $t socks5 127.0.0.1:$p" } +
                lines.map { "Bridge $it" }
        }
}
