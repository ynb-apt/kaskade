package io.github.ynb_apt.kaskade

/** Relay-Zahlen eines Landes. */
data class Counts(
    val relays: Int = 0,
    val guards: Int = 0,
    val exits: Int = 0,
    /** Konsens-Bandbreite aller Relays und der Exits; 0 in alten Caches. */
    val bw: Long = 0,
    val exitBw: Long = 0,
    /** Bandbreite der Guards ohne Exit-Flag: Nur die nimmt Tor als Einstieg, solange Exits knapp sind. */
    val guardBw: Long = 0,
)

/** Relay-Zahlen pro Land aus dem Tor-Konsens (wie RelayStats in src/relays.rs). */
data class RelayStats(
    val byCc: Map<String, Counts> = emptyMap(),
    val total: Int = 0,
    /** Relays ohne bekanntes Land (GeoIP "??"). */
    val unknown: Int = 0,
) {
    fun get(cc: String): Counts = byCc[cc] ?: Counts()

    val isEmpty: Boolean get() = byCc.isEmpty()

    /** Einfaches TSV für den Cache, wie in der Desktop-Version (Tab-getrennt). */
    fun toTsv(): String = buildString {
        append("# kaskade relay-cache: cc relays guards exits bw exit_bw guard_bw\n")
        for ((cc, c) in byCc.toSortedMap()) append("$cc\t${c.relays}\t${c.guards}\t${c.exits}\t${c.bw}\t${c.exitBw}\t${c.guardBw}\n")
        append("??\t$unknown\t0\t0\t0\t0\t0\n")
    }

    companion object {
        /** Liest [toTsv]; null bei kaputten Daten. In alten Caches fehlen die Spalten mit der Bandbreite. */
        fun fromTsv(s: String): RelayStats? {
            val by = mutableMapOf<String, Counts>()
            var total = 0
            var unknown = 0
            for (line in s.lineSequence().filter { it.isNotBlank() && !it.startsWith('#') }) {
                val f = line.split('\t')
                if (f.size < 4) return null
                val n = (1..3).map { f[it].toIntOrNull() ?: return null }
                val bw = (4..6).map { (f.getOrNull(it) ?: "0").toLongOrNull() ?: return null }
                total += n[0]
                val cc = Countries.normalize(f[0])
                if (cc == null) unknown += n[0] else by[cc] = Counts(n[0], n[1], n[2], bw[0], bw[1], bw[2])
            }
            return if (by.isEmpty()) null else RelayStats(by, total, unknown)
        }
    }
}

/** Ein Relay aus `ns/all`. */
data class Relay(
    /** Identity-Fingerprint, Hex in Großbuchstaben (wie in `circuit-status`). */
    val fp: String,
    val nick: String,
    val ip: String,
    var guard: Boolean = false,
    var exit: Boolean = false,
    /** Bandbreite im Konsens: Danach wählt Tor. */
    var bw: Long = 0,
)

/** Parser für die Zeilen von `GETINFO ns/all` (r-Zeile, s-Zeile mit Flags, w-Zeile mit Bandbreite). */
class NsParser {
    val relays = mutableListOf<Relay>()

    /** Relay der letzten r-Zeile; null nach einer kaputten, deren Flags dann niemandem gehören. */
    private var current: Relay? = null

    fun feed(line: String) {
        when {
            line.startsWith("r ") -> {
                // r <nick> <identity b64> <digest> <date> <time> <ip> <orport> <dirport>
                val f = line.split(' ')
                val fp = f.getOrNull(2)?.let(::b64ToHex)
                val ip = f.getOrNull(6)
                current = if (fp != null && ip != null) Relay(fp, f[1], ip).also { relays += it } else null
            }
            line.startsWith("s ") -> current?.let { r ->
                val flags = line.split(' ')
                r.guard = "Guard" in flags
                r.exit = "Exit" in flags && "BadExit" !in flags
            }
            line.startsWith("w ") -> current?.let { r ->
                r.bw = line.split(' ').firstOrNull { it.startsWith("Bandwidth=") }?.substringAfter('=')?.toLongOrNull() ?: 0
            }
        }
    }
}

/** Zählt Relays, Guards und Exits pro Land; [geo] ordnet jeder IP ein Land zu. */
fun aggregate(relays: List<Relay>, geo: Map<String, String?>): RelayStats {
    val by = mutableMapOf<String, Counts>()
    var unknown = 0
    for (r in relays) {
        val cc = geo[r.ip]?.let(Countries::normalize)
        if (cc == null) {
            unknown++
            continue
        }
        val c = by[cc] ?: Counts()
        by[cc] = Counts(
            relays = c.relays + 1,
            guards = c.guards + if (r.guard) 1 else 0,
            exits = c.exits + if (r.exit) 1 else 0,
            bw = c.bw + r.bw,
            exitBw = c.exitBw + if (r.exit) r.bw else 0,
            guardBw = c.guardBw + if (r.guard && !r.exit) r.bw else 0,
        )
    }
    return RelayStats(by, relays.size, unknown)
}

/** Base64 (ohne Padding, wie im Konsens) → Hex in Großbuchstaben. */
fun b64ToHex(s: String): String? {
    val alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    val out = StringBuilder(s.length * 3 / 2)
    var buf = 0
    var bits = 0
    for (c in s.trimEnd('=')) {
        val v = alphabet.indexOf(c)
        if (v < 0) return null
        buf = (buf shl 6) or v
        bits += 6
        if (bits >= 8) {
            bits -= 8
            out.append("%02X".format((buf shr bits) and 0xff))
        }
    }
    return out.toString()
}

/** Zwecke von Circuits, über die normaler Verkehr läuft (seit Tor 0.4.8 meist Conflux). */
private val TRAFFIC_PURPOSES = listOf("PURPOSE=GENERAL", "PURPOSE=CONFLUX_LINKED", "PURPOSE=CONFLUX_UNLINKED")

/** Zeilen einer `circuit-status`-Antwort; die erste kann direkt hinter "circuit-status=" stehen. */
private fun circuitLines(status: String): List<String> =
    status.lines().map { it.removePrefix("circuit-status=") }.filter { it.isNotBlank() }

/** IDs aller Circuits für normalen Verkehr (auch noch im Aufbau). */
fun generalCircuitIds(status: String): List<String> =
    circuitLines(status)
        .filter { l -> l.split(' ').any { it in TRAFFIC_PURPOSES } }
        .mapNotNull { it.split(' ').firstOrNull() }

/**
 * Fertige Circuits für normalen Verkehr, die neuesten zuerst (höchste ID; die Reihenfolge in
 * circuit-status ist nicht sortiert), je als (Fingerprint, Nick) der Relays.
 */
private fun builtCircuits(status: String): List<List<Pair<String, String>>> =
    circuitLines(status)
        .filter {
            " BUILT " in it && ("PURPOSE=GENERAL" in it || "PURPOSE=CONFLUX_LINKED" in it) &&
                "IS_INTERNAL" !in it && "ONEHOP_TUNNEL" !in it
        }
        .mapNotNull { l -> l.split(' ').first().toLongOrNull()?.let { it to l } }
        .sortedByDescending { it.first }
        .mapNotNull { (_, l) ->
            val path = l.split(' ').getOrNull(2) ?: return@mapNotNull null
            val hops = path.split(',').map { h ->
                val hop = h.removePrefix("$")
                val i = hop.indexOfAny(charArrayOf('~', '='))
                if (i < 0) hop to "" else hop.substring(0, i) to hop.substring(i + 1)
            }
            hops.takeIf { it.size >= 3 }
        }

/**
 * (Fingerprint, Nick) der Relays im jüngsten fertigen Circuit. Circuits zu einem Exit aus [skip]
 * gehören einzelnen Apps (siehe [ExitPool]) und zählen nicht.
 */
fun pickCircuit(status: String, skip: Set<String> = emptySet()): List<Pair<String, String>> =
    builtCircuits(status).firstOrNull { it.last().first !in skip }.orEmpty()

/** Fingerprints aller Exits, zu denen gerade ein fertiger Circuit führt. */
fun builtExits(status: String): Set<String> = builtCircuits(status).map { it.last().first }.toSet()

/** Fortschritt und Warnung aus `status/bootstrap-phase`. */
data class Bootstrap(val progress: Int, val summary: String, val warning: String?)

fun parseBootstrap(s: String?): Bootstrap {
    if (s == null) return Bootstrap(0, "", null)
    fun field(key: String): String? {
        val i = s.indexOf("$key=")
        if (i < 0) return null
        val rest = s.substring(i + key.length + 1)
        return if (rest.startsWith('"')) rest.drop(1).substringBefore('"') else rest.substringBefore(' ')
    }
    val warn = if (s.startsWith("WARN")) field("WARNING") ?: field("REASON") else null
    return Bootstrap(field("PROGRESS")?.toIntOrNull() ?: 0, field("SUMMARY").orEmpty(), warn)
}

/** IP aus einer `ns/id/<fp>`-Antwort (r-Zeile). */
fun ipFromNs(ns: String?): String? =
    ns?.lines()?.firstOrNull { it.startsWith("r ") }?.split(' ')?.getOrNull(6)
