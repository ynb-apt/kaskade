package io.github.ynb_apt.kaskade

import java.text.NumberFormat
import java.util.Locale
import kotlin.math.roundToLong

/** Was für eine Position übrig bleibt: passende Relays und ihr Anteil an Tors Bandbreite dafür (0…1). */
data class RoleSpread(val relays: Int, val share: Double)

/**
 * Spielraum: wie viel von Tors Netz eine Länderwahl übrig lässt. Gleiche Rechnung wie in
 * src/spread.rs der Desktop-Version, dort steht auch, was das Maß nicht berücksichtigt.
 *
 * Mit [bridges] ist die Bridge der Einstieg, dann gelten die Entry-Länder nicht.
 */
class Spread(selection: Selection, stats: RelayStats, bridges: Boolean) {
    private val roles: Map<Role, RoleSpread> = Role.entries.filterNot { bridges && it == Role.Entry }.associateWith { r ->
        val free = selection.get(r).isEmpty()
        val fits = stats.byCc.filterKeys { !selection.isExcluded(it) && (free || selection.has(r, it)) }.values
        val relays = fits.sumOf { count(r, it) }
        val allBw = stats.byCc.values.sumOf { bandwidth(r, it) }
        val all = stats.byCc.values.sumOf { count(r, it) }
        // Alte Caches kennen keine Bandbreite: dann zählt die Anzahl.
        val share = when {
            allBw > 0 -> fits.sumOf { bandwidth(r, it) }.toDouble() / allBw
            all > 0 -> relays.toDouble() / all
            else -> 1.0
        }
        RoleSpread(relays, share)
    }

    /** null = die Auswahl gilt für diese Position nicht (Bridge als Einstieg). */
    operator fun get(r: Role): RoleSpread? = roles[r]

    /** Anteil der normalen Tor-Wege, die zur Auswahl passen (0…1). */
    val fraction: Double = roles.values.fold(1.0) { p, r -> p * r.share }

    /** 5 = breit … 1 = sehr eng, eine Stufe je Zehnerpotenz. */
    val level: Int = when {
        fraction >= 0.5 -> 5
        fraction >= 0.1 -> 4
        fraction >= 0.01 -> 3
        fraction >= 0.001 -> 2
        else -> 1
    }

    /** Die engste Position: Dort bringt ein weiteres Land am meisten. */
    val tightest: Role = roles.minBy { it.value.share }.key

    companion object {
        /** Ab dieser Stufe abwärts ist die Auswahl einen Hinweis wert. */
        const val NARROW = 2

        private fun count(r: Role, c: Counts): Int = when (r) {
            Role.Entry -> c.guards
            Role.Middle -> c.relays
            Role.Exit -> c.exits
        }

        /** Exits nimmt Tor nicht als Middle und nicht als Guard, solange sie knapp sind. */
        private fun bandwidth(r: Role, c: Counts): Long = when (r) {
            Role.Entry -> c.guardBw
            Role.Middle -> (c.bw - c.exitBw).coerceAtLeast(0)
            Role.Exit -> c.exitBw
        }
    }
}

/** Aus Anteil 0,0081 wird 120 (1 von 120), auf zwei Stellen gerundet: Genauer ist das Maß nicht. */
fun oneIn(fraction: Double): Long {
    val n = 1 / fraction
    var unit = 1.0
    while (n / unit >= 100) unit *= 10
    return ((n / unit).roundToLong() * unit).toLong()
}

/** Anteil mit einer Stelle, wo es darauf ankommt: „38 %“, „7,1 %“, „0,3 %“, „<0,1 %“. */
fun shareText(x: Double, locale: Locale, digits: Int = if (x < 0.0995) 1 else 0): String {
    val f = NumberFormat.getPercentInstance(locale)
    f.minimumFractionDigits = digits
    f.maximumFractionDigits = digits
    val text = if (x > 0 && x < 0.001) "<" + f.format(0.001) else f.format(x)
    // Auf Persisch steht das Prozentzeichen links von der Zahl. Allein, ohne arabische Buchstaben
    // davor, stünde es rechts; U+061C ist ein solcher Buchstabe ohne Aussehen.
    return if (locale.language == "fa") "\u061C$text" else text
}
