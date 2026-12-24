package io.github.ynb_apt.kaskade

import android.content.Context
import java.text.Normalizer
import java.util.Locale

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

    /**
     * Name in der Sprache der Oberfläche; unbekannte Codes groß geschrieben. Deutsch und Englisch
     * wie in der Desktop-Version (kurz), alle anderen Sprachen kennt Android selbst.
     */
    fun name(code: String, locale: Locale): String {
        val c = byCode(code) ?: return code.uppercase()
        return when (locale.language) {
            "de" -> c.nameDe
            "en" -> c.nameEn
            else -> Locale.Builder().setRegion(c.code.uppercase()).build().getDisplayCountry(locale).ifEmpty { c.nameEn }
        }
    }

    /** Andere Namen für die Suche (wie ALIASES in src/countries.rs). */
    private val aliases = listOf(
        "us" to "Vereinigte Staaten", "us" to "United States", "us" to "Amerika", "us" to "America",
        "gb" to "England", "gb" to "Vereinigtes Königreich", "gb" to "Great Britain", "gb" to "Britain",
        "nl" to "Holland", "cz" to "Tschechische Republik", "cz" to "Czech Republic",
        "ae" to "Vereinigte Arabische Emirate", "ae" to "United Arab Emirates", "kr" to "Korea",
        "tr" to "Türkiye", "ci" to "Côte d'Ivoire", "mk" to "Macedonia", "tl" to "East Timor",
    )

    /** Kleinbuchstaben ohne Akzente: „mexico“ findet auch „México“. */
    private fun fold(s: String): String =
        Normalizer.normalize(s.lowercase(), Normalizer.Form.NFD).filterNot { it.category == CharCategory.NON_SPACING_MARK }

    /** Passt das Land zur Suche? Code, Name auf Deutsch, Englisch und in [locale] und Aliasse. */
    fun matches(c: Country, query: String, locale: Locale): Boolean {
        val q = fold(query.trim())
        if (q.isEmpty()) return true
        return c.code == q || listOf(c.nameDe, c.nameEn, name(c.code, locale)).any { q in fold(it) } ||
            aliases.any { it.first == c.code && q in fold(it.second) }
    }
}

/**
 * Sprache der Texte, für Ländernamen und Zahlen. Auf einem italienischen Handy ist kaskade
 * englisch, dann sollen auch die Länder englisch heißen.
 */
fun textLocale(device: Locale, code: String): Locale =
    if (device.language == code) device else Locale.forLanguageTag(code)

fun Context.textLocale(): Locale = textLocale(resources.configuration.locales[0], getString(R.string.language_code))
