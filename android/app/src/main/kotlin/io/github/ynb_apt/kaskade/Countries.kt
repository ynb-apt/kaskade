package io.github.ynb_apt.kaskade

/** Ein Land mit ungefährer Position für die Karte (meist Hauptstadt bzw. typischer Server-Standort). */
data class Country(
    val code: String,
    val nameDe: String,
    val nameEn: String,
    val lat: Double,
    val lon: Double,
)

/** Länder-Tabelle; die Daten erzeugt Gradle aus src/countries.rs der Desktop-Version. */
object Countries {
    val all: List<Country> get() = COUNTRY_TABLE

    private val byCode: Map<String, Country> by lazy { COUNTRY_TABLE.associateBy { it.code } }

    /** Normalisiert Codes (Groß/klein, "uk" → "gb"); null, wenn kein bekanntes Land. */
    fun normalize(code: String): String? {
        if (code.length != 2) return null
        val lower = code.lowercase().let { if (it == "uk") "gb" else it }
        return byCode[lower]?.code
    }

    fun byCode(code: String): Country? = normalize(code)?.let { byCode[it] }

    /** Name in der Sprache der Oberfläche; unbekannte Codes groß geschrieben. */
    fun name(code: String, german: Boolean): String =
        byCode(code)?.let { if (german) it.nameDe else it.nameEn } ?: code.uppercase()

    /** Andere Namen für die Suche (wie ALIASES in src/countries.rs). */
    private val aliases = listOf(
        "us" to "Vereinigte Staaten", "us" to "United States", "us" to "Amerika", "us" to "America",
        "gb" to "England", "gb" to "Vereinigtes Königreich", "gb" to "Great Britain", "gb" to "Britain",
        "nl" to "Holland", "cz" to "Tschechische Republik", "cz" to "Czech Republic",
        "ae" to "Vereinigte Arabische Emirate", "ae" to "United Arab Emirates", "kr" to "Korea",
        "tr" to "Türkiye", "ci" to "Côte d'Ivoire", "mk" to "Macedonia", "tl" to "East Timor",
    )

    /** Passt das Land zur Suche? Code, deutscher und englischer Name und Aliasse. */
    fun matches(c: Country, query: String): Boolean {
        val q = query.trim().lowercase()
        if (q.isEmpty()) return true
        return c.code == q || c.nameDe.lowercase().contains(q) || c.nameEn.lowercase().contains(q) ||
            aliases.any { it.first == c.code && it.second.lowercase().contains(q) }
    }
}
