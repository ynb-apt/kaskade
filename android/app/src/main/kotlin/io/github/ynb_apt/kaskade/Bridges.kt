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

    /**
     * Listen, die ohne Bridges per RESETCONF leer werden. Nicht per SETCONF: jtorctl baut aus
     * einem Eintrag ohne Wert eine Ausnahme (substring(0, -1)) statt eines Zurücksetzens.
     */
    val RESET = listOf("Bridge", "ClientTransportPlugin")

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
     * Einträge "Schlüssel Wert" für einen SETCONF; mehrere gleiche Schlüssel ergeben eine Liste.
     * Ohne Bridges danach [RESET] mit RESETCONF zurücksetzen (erst UseBridges 0, sonst lehnt Tor
     * das Zurücksetzen ab, weil UseBridges ohne Bridge nicht geht).
     */
    fun setconf(lines: List<String>, ports: Map<String, Long>): List<String> =
        if (lines.isEmpty()) {
            listOf("UseBridges 0")
        } else {
            listOf("UseBridges 1") +
                ports.toSortedMap().map { (t, p) -> "ClientTransportPlugin $t socks5 127.0.0.1:$p" } +
                lines.map { "Bridge $it" }
        }
}
