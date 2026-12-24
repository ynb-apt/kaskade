package io.github.ynb_apt.kaskade

import kotlinx.coroutines.flow.MutableStateFlow

enum class Phase { Off, Starting, Connected, Stopping }

/** Ein Relay des aktuellen Pfads. */
data class Hop(val fp: String, val nick: String, val cc: String?, val ip: String?)

data class Status(
    val phase: Phase = Phase.Off,
    /** Bootstrap-Fortschritt von Tor in Prozent. */
    val bootstrap: Int = 0,
    val summary: String = "",
    /** Warnung von Tor beim Bootstrap, z. B. wenn kein Relay erreichbar ist. */
    val warning: String? = null,
    val error: String? = null,
    val circuit: List<Hop> = emptyList(),
    val rx: Long = 0,
    val tx: Long = 0,
    /** Bytes pro Sekunde der letzten [HISTORY] Sekunden, neueste zuletzt. */
    val rxRates: List<Long> = emptyList(),
    val txRates: List<Long> = emptyList(),
    /** Letzte Prüfung über check.torproject.org; null = noch keine. */
    val exitCheck: ExitCheck? = null,
)

/** So viele Sekunden zeigt die Verkehrskurve. */
const val HISTORY = 60

/** Neuen Messwert anhängen und nur die letzten [max] behalten. */
fun List<Long>.pushRate(v: Long, max: Int = HISTORY): List<Long> = (this + v.coerceAtLeast(0)).takeLast(max)

/** Bytes pro Sekunde aus zwei Zählerständen; ein zurückgesetzter Zähler ergibt 0. */
fun rate(before: Long, after: Long, nanos: Long): Long =
    if (after < before || nanos <= 0) 0 else ((after - before) * 1_000_000_000.0 / nanos).toLong()

/** Zustand für die Oberfläche; Dienst und Oberfläche laufen im selben Prozess. */
object VpnState {
    /**
     * „Durchgehend aktives VPN“ und „Verbindungen ohne VPN blockieren“, wie Android sie dem laufenden
     * Dienst meldet; null, solange er nicht läuft (dann verrät Android es nicht).
     */
    @Volatile
    var alwaysOn: Boolean? = null

    @Volatile
    var lockdown: Boolean? = null

    val status = MutableStateFlow(Status())
    val relays = MutableStateFlow(RelayStats())
}
