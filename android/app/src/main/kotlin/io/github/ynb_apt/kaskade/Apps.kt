package io.github.ynb_apt.kaskade

/** Welche Apps durch Tor gehen. */
enum class AppMode(val key: String) {
    /** Alle Apps (Standard). */
    All("all"),

    /** Alle außer den gewählten; die gehen direkt ins Netz. */
    Exclude("exclude"),

    /** Nur die gewählten Apps; alle anderen gehen direkt ins Netz. */
    Only("only"),
}

/** Regeln für einzelne Apps: Modus und Paketnamen. Unveränderlich wie [Selection]. */
data class AppRules(val mode: AppMode = AppMode.All, val packages: Set<String> = emptySet()) {
    fun toggle(pkg: String): AppRules = copy(packages = if (pkg in packages) packages - pkg else packages + pkg)

    /**
     * Was wirklich gilt: Ohne gewählte Apps gehen alle durch Tor, auch bei „nur diese“, damit
     * eine leere Liste nie heimlich alles am Tor vorbei schickt.
     */
    val effective: AppMode get() = if (packages.isEmpty()) AppMode.All else mode

    /** Geht diese App durch Tor? */
    fun covers(pkg: String): Boolean = when (effective) {
        AppMode.All -> true
        AppMode.Exclude -> pkg !in packages
        AppMode.Only -> pkg in packages
    }

    /** Für die Einstellungen: "exclude:com.a,com.b". */
    fun encode(): String = mode.key + ":" + packages.sorted().joinToString(",")

    companion object {
        fun decode(s: String?): AppRules {
            if (s.isNullOrBlank()) return AppRules()
            val (m, list) = s.split(':', limit = 2).let { it[0] to it.getOrElse(1) { "" } }
            val mode = AppMode.entries.firstOrNull { it.key == m } ?: AppMode.All
            return AppRules(mode, list.split(',').map { it.trim() }.filter { it.isNotEmpty() }.toSet())
        }
    }
}
