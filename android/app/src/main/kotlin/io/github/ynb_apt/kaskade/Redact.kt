package io.github.ynb_apt.kaskade

/**
 * Schwärzt Text für den Diagnosebericht: ohne IP-Adressen, Servernamen, URLs, Relays und Schlüssel.
 * Ports und Pfade bleiben stehen, die helfen bei der Suche. Dieselben Regeln wie `redact` in
 * src/doctor.rs, geprüft mit denselben Beispielen (tools/redact-cases.tsv).
 */
object Redact {
    /** [hosts]: Servernamen, die auf jeden Fall verschwinden, auch wenn sie nicht danach aussehen („nas“). */
    fun text(s: String, hosts: Set<String> = emptySet()): String = s.split('\n').joinToString("\n") { line(it, hosts) }

    private fun line(l: String, hosts: Set<String>): String {
        if (STACK_FRAME.matches(l)) return l
        val tokens = TOKENS.findAll(l).map { it.value }.toList()
        val nicks = relayNames(tokens)
        return tokens.joinToString("") { if (isWord(it)) word(it, nicks, hosts) else it }
    }

    /** „    at java.lang.Thread.run(Thread.java:1012)“: nur Namen aus dem Programm. */
    private val STACK_FRAME = Regex("""^\s+at [A-Za-z][\w.$<>/-]*\([\w.:$ -]*\)$""")

    /** Zeichen, die zu einem Wort gehören; alles andere trennt. */
    private const val WORD = """\p{L}\p{N}.:\-_+/=%@$~\[\]#&?"""
    private val TOKENS = Regex("[$WORD]+|[^$WORD]+")
    private val WORD_START = Regex("^[$WORD]")

    private fun isWord(token: String) = WORD_START.containsMatchIn(token)

    /** „$FINGERPRINT~nick“, „$FINGERPRINT=nick“ oder nur „FINGERPRINT“ → der Teil dahinter. */
    private val FINGERPRINT = Regex("""^\$*[0-9A-Fa-f]{40}(?:[~=](.*))?$""")

    /**
     * Namen von Relays in dieser Zeile: hinter ihrem Fingerprint oder direkt davor („nick ($FP)“).
     * Der eigene Guard bleibt monatelang derselbe, sein Name gehört nicht in ein Issue.
     */
    private fun relayNames(tokens: List<String>): Set<String> = buildSet {
        tokens.forEachIndexed { i, t ->
            val m = FINGERPRINT.find(t) ?: return@forEachIndexed
            add(m.groupValues[1])
            if (i >= 2 && tokens[i - 1] == " (") add(tokens[i - 2])
        }
        remove("")
    }

    private fun word(w: String, nicks: Set<String>, hosts: Set<String>): String {
        // Satzzeichen am Ende gehören nicht zum Wort, das „::“ einer IPv6-Adresse („2001:db8::“) schon.
        val core = w.trimEnd('.', ':', '?').let { if (w.startsWith("::", it.length)) "$it::" else it }
        val tail = w.substring(core.length)
        if (core.isEmpty()) return w
        // Auch „url=https://…“.
        if ("://" in core) {
            val key = core.substringBefore("://").let { if ('=' in it) it.substringBeforeLast('=') + "=" else "" }
            return "$key[URL]$tail"
        }
        if ('@' in core) return "[…]$tail"
        if (FINGERPRINT.matches(core)) return "[Fingerprint]$tail"
        if (core in nicks) return "[Relay]$tail"
        // „cert=…“: nur den Wert ansehen. „=“ am Ende gehört dagegen zu Base64.
        val eq = core.indexOf('=')
        if (eq > 0 && core.substring(eq + 1).any { it != '=' }) {
            return core.substring(0, eq + 1) + word(core.substring(eq + 1), nicks, hosts) + tail
        }
        if (looksLikeKey(core)) return "[Key]$tail"
        ip(core)?.let { return it + tail }
        val (host, port) = splitPort(core)
        if (host in hosts) return "[Host]$port$tail"
        // Namen von VPN-Configs verraten den Server.
        if ('/' in core) return core.split('/').joinToString("/") { it.replace(CONFIG_NAME, "….$1") } + tail
        return if (isHost(host)) "[Host]$port$tail" else w
    }

    /** `nl.example.net:443` → Name und `:443`; ohne Port bleibt der zweite Teil leer. */
    private fun splitPort(w: String): Pair<String, String> {
        val port = w.substringAfterLast(':', "")
        return if (port.isNotEmpty() && port.all { it in '0'..'9' }) w.substringBeforeLast(':') to ":$port" else w to ""
    }

    private val CONFIG_NAME = Regex("""^(?!profiles\.).+\.(conf|ovpn)$""")

    /**
     * `1.2.3.4`, `1.2.3.4:443`, `1.2.3.0/24`, `[2001:db8::1]:443`, `fe80::1%wlan0` → `[IP]` mit dem Rest.
     * Loopback und 0.x bleiben: Das ist das eigene Gerät bzw. eine Tor-Version wie 0.4.9.15.
     */
    private fun ip(w: String): String? {
        fun done(ip: String, rest: String) = if (harmless(ip)) w else "[IP]$rest"
        if (w.startsWith('[') && ']' in w) {
            val inner = w.substring(1, w.indexOf(']'))
            val rest = w.substring(w.indexOf(']') + 1)
            val ip = inner.substringBefore('%')
            if (isIpv6(ip)) return done(ip, rest)
            // „[1zOHpg…]“: der Ed25519-Schlüssel eines Relays.
            return if (inner.length >= 32 && inner.all(::base64Char)) "[Key]$rest" else null
        }
        val addr = w.substringBefore('/')
        val net = w.substring(addr.length)
        val bare = addr.substringBefore('%')
        if (isIpv4(bare) || isIpv6(bare)) return done(bare, net)
        val host = addr.substringBeforeLast(':', "")
        return if (isIpv4(host)) done(host, addr.substring(host.length) + net) else null
    }

    private fun harmless(ip: String) = ip.startsWith("127.") || ip.startsWith("0.") || ip == "::1" || ip == "::"

    private fun isIpv4(s: String): Boolean = s.split('.').let { p ->
        // Führende Nullen gibt es in Adressen nicht, in Versionsnummern schon.
        p.size == 4 && p.all { it.length in 1..3 && it.all { c -> c in '0'..'9' } && it.toInt() <= 255 && (it == "0" || it[0] != '0') }
    }

    /** Ohne InetAddress: Das würde einen Namen im Zweifel über das DNS auflösen. */
    private fun isIpv6(s: String): Boolean {
        if (s.count { it == ':' } < 2 || ":::" in s) return false
        val halves = s.split("::")
        if (halves.size > 2) return false
        fun groups(part: String): Int? {
            if (part.isEmpty()) return 0
            val g = part.split(':')
            var n = 0
            g.forEachIndexed { i, x ->
                n += when {
                    x.length in 1..4 && x.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' } -> 1
                    i == g.lastIndex && isIpv4(x) -> 2
                    else -> return null
                }
            }
            return n
        }
        val counts = halves.map { groups(it) ?: return false }
        return if (halves.size == 1) counts[0] == 8 else counts.sum() <= 7
    }

    private fun base64Char(c: Char) = c in 'a'..'z' || c in 'A'..'Z' || c in '0'..'9' || c in "+/=_-"

    /**
     * Base64 mit mindestens 32 Zeichen, mit „=“ am Ende oder allem gemischt: Schlüssel, Zertifikate,
     * Cookies. Ein Pfad kann auch so aussehen; er hat aber kurze Teile zwischen den Schrägstrichen.
     */
    private fun looksLikeKey(w: String): Boolean {
        val mixed = w.endsWith('=') || w.any { it in '0'..'9' } && w.any { it in 'a'..'z' } && w.any { it in 'A'..'Z' }
        val path = (w[0] == '/' || w[0] == '~') && !w.endsWith('=') && w.split('/').all { it.length < 32 }
        return w.length >= 32 && w.all(::base64Char) && mixed && !path
    }

    private val FILES = setOf(
        "log", "conf", "sock", "toml", "txt", "ovpn", "exe", "sh", "torrc", "out", "service", "so", "tsv", "wg", "rs", "yml",
    )

    /**
     * Sieht das wie ein Name im Netz aus (`nl.example.net`)? Dateinamen, Java-Ausnahmen und die
     * Adressen des Tor-Projekts nicht.
     */
    private fun isHost(host: String): Boolean {
        val labels = host.split('.')
        val last = labels.last()
        return labels.size >= 2 &&
            labels.all { l -> l.isNotEmpty() && l.all { it.isLetterOrDigit() || it == '-' || it == '_' } } &&
            last.length >= 2 && last.all { it in 'a'..'z' || it in 'A'..'Z' } &&
            last !in FILES && !last.endsWith("Exception") && !last.endsWith("Error") && !host.endsWith(".torproject.org")
    }
}
