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
)

/** Zustand für die Oberfläche; Dienst und Oberfläche laufen im selben Prozess. */
object VpnState {
    val status = MutableStateFlow(Status())
    val relays = MutableStateFlow(RelayStats())
}
