package io.github.ynb_apt.kaskade

import android.content.Context
import androidx.core.content.edit
import java.io.File

/** Gespeicherte Auswahl und der Cache der Relay-Zahlen. */
class Store(context: Context) {
    private val prefs = context.getSharedPreferences("kaskade", Context.MODE_PRIVATE)
    private val relayCache = File(context.filesDir, "relays.tsv")

    var selection: Selection
        get() = Selection.decode(prefs.getString("selection", null))
        set(v) = prefs.edit { putString("selection", v.encode()) }

    /** Version von tor-android, deren GeoIP-Dateien installiert sind. */
    var geoipVersion: String?
        get() = prefs.getString("geoip_version", null)
        set(v) = prefs.edit { putString("geoip_version", v) }

    fun loadRelays(): RelayStats? = runCatching { RelayStats.fromTsv(relayCache.readText()) }.getOrNull()

    fun saveRelays(s: RelayStats) {
        // Nur ein Cache: Geht das Schreiben schief, fehlen beim nächsten Start bloß die Zahlen.
        quietly { relayCache.writeText(s.toTsv()) }
    }
}

/** Fehler ignorieren, wo ein Fehlschlag nichts ändert. */
internal inline fun quietly(block: () -> Unit) {
    try {
        block()
    } catch (_: Exception) {
    }
}
