package io.github.ynb_apt.kaskade

/**
 * Ein gespeichertes Profil: Länder je Rolle und optional Bridges. [extra] hält Zeilen, die nur
 * die Desktop-Version kennt (`vpn`, `neue_route_min`), damit sie beim Weitergeben nicht verloren gehen.
 */
data class Profile(
    val name: String,
    val selection: Selection,
    val bridges: BridgeMode? = null,
    val extra: List<Pair<String, String>> = emptyList(),
)

/**
 * profiles.conf im Format der Desktop-Version, damit Profile zwischen Rechner und Handy
 * hin- und hergehen (als Text über Teilen bzw. Einfügen):
 *
 *     [Schweiz raus]
 *     entry =
 *     middle = se
 *     exit = ch, at
 *     exclude = us, gb, ca, au, nz
 *     bridges = snowflake
 *
 * Gleiche Regeln wie parse_profiles/write_profiles in src/store.rs.
 */
object Profiles {
    /** Wie MAX_NAME in src/store.rs. */
    const val MAX_NAME = 24

    private val DESKTOP_ONLY = setOf("vpn", "neue_route_min")

    /** Keine Klammern (Abschnittsgrenzen), keine Steuerzeichen, höchstens [MAX_NAME] Zeichen. */
    fun cleanName(s: String): String {
        val t = s.filter { !it.isISOControl() && it != '[' && it != ']' }.trim()
        // Nach Zeichen kürzen, nicht nach UTF-16-Einheiten, damit kein Emoji zerbricht.
        val end = if (t.codePointCount(0, t.length) > MAX_NAME) t.offsetByCodePoints(0, MAX_NAME) else t.length
        return t.substring(0, end).trim()
    }

    fun parse(text: String): List<Profile> {
        val out = mutableListOf<Profile>()
        var inProfile = false
        for (raw in text.lineSequence()) {
            val line = raw.trim()
            if (line.isEmpty() || line.startsWith("#")) continue
            if (line.startsWith("[") && line.endsWith("]")) {
                val name = cleanName(line.substring(1, line.length - 1))
                inProfile = name.isNotEmpty()
                if (inProfile) out += Profile(name, Selection())
                continue
            }
            if (!inProfile) continue
            val eq = line.indexOf('=').takeIf { it > 0 } ?: continue
            val key = line.substring(0, eq).trim().lowercase()
            val value = line.substring(eq + 1).trim().trim('"').trim()
            val p = out.last()
            out[out.lastIndex] = when (key) {
                "entry" -> p.copy(selection = p.selection.copy(entry = codes(value)))
                "middle" -> p.copy(selection = p.selection.copy(middle = codes(value)))
                "exit" -> p.copy(selection = p.selection.copy(exit = codes(value)))
                "exclude", "nie" -> p.copy(selection = p.selection.copy(exclude = codes(value)))
                "bridges" -> p.copy(bridges = BridgeMode.parse(value))
                in DESKTOP_ONLY -> p.copy(extra = p.extra.filter { it.first != key } + (key to value))
                else -> p
            }
        }
        // Gleicher Name zweimal: der spätere gewinnt, an der Stelle des späteren.
        return out.asReversed().distinctBy { it.name.lowercase() }.asReversed()
    }

    fun format(list: List<Profile>): String = buildString {
        append("# kaskade-Profile: Länder je Rolle (ISO-Codes), optional VPN-Server, Bridges und Routen-Timer.\n")
        for (p in list) {
            append("\n[${p.name}]\n")
            append("entry = ${p.selection.entry.joinToString(", ")}\n")
            append("middle = ${p.selection.middle.joinToString(", ")}\n")
            append("exit = ${p.selection.exit.joinToString(", ")}\n")
            if (p.selection.exclude.isNotEmpty()) append("exclude = ${p.selection.exclude.joinToString(", ")}\n")
            p.extra.firstOrNull { it.first == "vpn" }?.let { append("vpn = ${it.second}\n") }
            p.bridges?.let { append("bridges = ${it.key}\n") }
            p.extra.firstOrNull { it.first == "neue_route_min" }?.let { append("neue_route_min = ${it.second}\n") }
        }
    }

    /** Neue Profile übernehmen; gleiche Namen ersetzen die alten an ihrer Stelle. */
    fun merge(old: List<Profile>, new: List<Profile>): List<Profile> {
        val byName = new.associateBy { it.name.lowercase() }
        val replaced = old.map { byName[it.name.lowercase()] ?: it }
        val oldNames = old.map { it.name.lowercase() }.toSet()
        return replaced + new.filter { it.name.lowercase() !in oldNames }
    }

    /** „de, nl ch“ → [de, nl, ch]; Unbekanntes und Doppeltes fällt weg. */
    private fun codes(v: String): List<String> =
        v.split(',', ' ', ';').filter { it.isNotEmpty() }.mapNotNull { Countries.normalize(it) }.distinct()
}
