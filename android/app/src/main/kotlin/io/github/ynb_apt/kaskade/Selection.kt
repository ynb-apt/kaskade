package io.github.ynb_apt.kaskade

/** Die drei Positionen eines Tor-Pfads. */
enum class Role(val torrcKey: String) {
    Entry("EntryNodes"),
    Middle("MiddleNodes"),
    Exit("ExitNodes"),
}

/** Unterhalb dieser Zahl passender Relays wird gewarnt (wie MIN_RELAYS in src/selection.rs). */
const val MIN_RELAYS = 5

/** Geheimdienst-Allianzen zum Sperren (Five, Nine, Fourteen Eyes). */
val PRESETS: List<Pair<String, List<String>>> = listOf(
    "Five Eyes" to listOf("us", "gb", "ca", "au", "nz"),
    "Nine Eyes" to listOf("us", "gb", "ca", "au", "nz", "dk", "fr", "nl", "no"),
    "Fourteen Eyes" to listOf("us", "gb", "ca", "au", "nz", "dk", "fr", "nl", "no", "de", "be", "it", "es", "se"),
)

/**
 * Welche Länder für Entry, Middle und Exit erlaubt sind; leer = automatisch (Tor wählt frei).
 * Dazu Länder, die Tor nie benutzen soll. Unveränderlich, jede Änderung liefert eine neue Auswahl.
 * Gleiche Regeln wie src/selection.rs der Desktop-Version.
 */
data class Selection(
    val entry: List<String> = emptyList(),
    val middle: List<String> = emptyList(),
    val exit: List<String> = emptyList(),
    val exclude: List<String> = emptyList(),
) {
    fun get(r: Role): List<String> = when (r) {
        Role.Entry -> entry
        Role.Middle -> middle
        Role.Exit -> exit
    }

    private fun with(r: Role, v: List<String>): Selection = when (r) {
        Role.Entry -> copy(entry = v)
        Role.Middle -> copy(middle = v)
        Role.Exit -> copy(exit = v)
    }

    fun has(r: Role, cc: String): Boolean = cc in get(r)

    fun rolesOf(cc: String): List<Role> = Role.entries.filter { has(it, cc) }

    fun isExcluded(cc: String): Boolean = cc in exclude

    val isEmpty: Boolean get() = entry.isEmpty() && middle.isEmpty() && exit.isEmpty() && exclude.isEmpty()

    /** Fügt das Land der Rolle hinzu oder nimmt es heraus. Ein gesperrtes Land wird dabei entsperrt. */
    fun toggle(r: Role, cc: String): Selection =
        if (has(r, cc)) with(r, get(r) - cc) else with(r, get(r) + cc).copy(exclude = exclude - cc)

    /** Land sperren (aus allen Rollen nehmen) oder wieder freigeben. */
    fun toggleExclude(cc: String): Selection =
        if (isExcluded(cc)) copy(exclude = exclude - cc) else without(cc).copy(exclude = exclude + cc)

    /** Aus allen Rollen nehmen (die Sperre bleibt). */
    private fun without(cc: String): Selection = copy(entry = entry - cc, middle = middle - cc, exit = exit - cc)

    /** Vorlage übernehmen: genau diese Länder sperren. */
    fun applyPreset(ccs: List<String>): Selection =
        ccs.fold(this) { s, cc -> s.without(cc) }.copy(exclude = ccs)

    /** Name der Vorlage, die genau den gesperrten Ländern entspricht. */
    fun presetName(): String? =
        PRESETS.firstOrNull { (_, ccs) -> ccs.size == exclude.size && ccs.all { it in exclude } }?.first

    /**
     * Optionen mit ihren Werten (leer = zurücksetzen). Mit Bridges ist die Bridge der Einstieg,
     * dann bleibt `EntryNodes` leer (wie in src/selection.rs).
     */
    private fun options(bridges: Boolean): List<Pair<String, String>> =
        Role.entries.map { it.torrcKey to if (bridges && it == Role.Entry) "" else nodeList(get(it)) } +
            ("ExcludeNodes" to nodeList(exclude))

    /** Zeilen für die torrc; ohne Auswahl leer. */
    fun torrc(bridges: Boolean = false): String = buildString {
        for ((k, v) in options(bridges)) if (v.isNotEmpty()) append("$k $v\n")
        if (!isEmpty) append("StrictNodes 1\n")
    }

    /**
     * Einträge "Schlüssel Wert" für einen einzigen SETCONF, damit Tor nie einen Zwischenzustand
     * sieht. Ein leerer Wert setzt die Option zurück (leer = automatisch).
     */
    fun setconf(bridges: Boolean = false): List<String> =
        options(bridges).map { (k, v) -> "$k $v" } + "StrictNodes ${if (isEmpty) 0 else 1}"

    /** Zahl passender Relays für eine Rolle (null = automatisch). */
    fun available(r: Role, stats: RelayStats): Int? {
        val v = get(r)
        if (v.isEmpty()) return null
        return v.sumOf { cc ->
            val c = stats.get(cc)
            when (r) {
                Role.Entry -> c.guards
                Role.Middle -> c.relays
                Role.Exit -> c.exits
            }
        }
    }

    /** Für die Einstellungen: "entry=de,nl;middle=;exit=ch;exclude=us". */
    fun encode(): String =
        "entry=${entry.joinToString(",")};middle=${middle.joinToString(",")};" +
            "exit=${exit.joinToString(",")};exclude=${exclude.joinToString(",")}"

    companion object {
        private fun nodeList(ccs: List<String>): String = ccs.joinToString(",") { "{$it}" }

        /** Liest [encode]; unbekannte Länder und Teile fallen weg. */
        fun decode(s: String?): Selection {
            if (s.isNullOrBlank()) return Selection()
            val parts = s.split(';').mapNotNull { p ->
                val (k, v) = p.split('=', limit = 2).takeIf { it.size == 2 } ?: return@mapNotNull null
                k to v.split(',').mapNotNull { Countries.normalize(it) }.distinct()
            }.toMap()
            return Selection(
                entry = parts["entry"].orEmpty(),
                middle = parts["middle"].orEmpty(),
                exit = parts["exit"].orEmpty(),
                exclude = parts["exclude"].orEmpty(),
            )
        }
    }
}
