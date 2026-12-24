package io.github.ynb_apt.kaskade

import android.content.Context
import androidx.core.content.edit
import java.io.File

/** Gespeicherte Auswahl und der Cache der Relay-Zahlen. */
class Store(context: Context) {
    private val prefs = context.getSharedPreferences("kaskade", Context.MODE_PRIVATE)
    private val relayCache = File(context.filesDir, "relays.tsv")
    private val profileFile = File(context.filesDir, "profiles.conf")
    private val wgFile = File(context.filesDir, WireGuard.FILE)

    var selection: Selection
        get() = Selection.decode(prefs.getString("selection", null))
        set(v) = prefs.edit { putString("selection", v.encode()) }

    var bridgeMode: BridgeMode
        get() = BridgeMode.parse(prefs.getString("bridges", null)) ?: BridgeMode.Off
        set(v) = prefs.edit { putString("bridges", v.key) }

    /** Eigene Bridges, eine pro Zeile (für [BridgeMode.Custom]). */
    var customBridges: String
        get() = prefs.getString("custom_bridges", null).orEmpty()
        set(v) = prefs.edit { putString("custom_bridges", v) }

    var appRules: AppRules
        get() = AppRules.decode(prefs.getString("apps", null))
        set(v) = prefs.edit { putString("apps", v.encode()) }

    var exitRules: ExitRules
        get() = ExitRules.decode(prefs.getString("app_exits", null))
        set(v) = prefs.edit { putString("app_exits", v.encode()) }

    /** Profile im Format der Desktop-Version (profiles.conf). */
    var profiles: List<Profile>
        get() = runCatching { Profiles.parse(profileFile.readText()) }.getOrDefault(emptyList())
        set(v) = profileFile.writeText(Profiles.format(v))

    /** WireGuard vor Tor eingeschaltet (wirkt nur mit importierter Config). */
    var wireguardOn: Boolean
        get() = prefs.getBoolean("wireguard", false)
        set(v) = prefs.edit { putBoolean("wireguard", v) }

    /** Anzeigename der importierten Config (meist der Dateiname). */
    val wireguardName: String?
        get() = prefs.getString("wireguard_name", null)

    /** Die importierte WireGuard-Config; null, wenn keine da ist. */
    val wireguardText: String?
        get() = runCatching { wgFile.readText() }.getOrNull()

    /** Die Config, mit der verbunden werden soll: nur wenn eingeschaltet und vorhanden. */
    val activeWireguard: String?
        get() = if (wireguardOn) wireguardText else null

    fun saveWireguard(text: String, name: String) {
        // Erst vollständig schreiben, dann umbenennen: Nie eine halbe Config auf der Platte.
        val tmp = File(wgFile.parentFile, "${WireGuard.FILE}.tmp")
        tmp.writeText(text)
        check(tmp.renameTo(wgFile)) { "rename ${tmp.name}" }
        prefs.edit { putString("wireguard_name", name) }
    }

    fun removeWireguard() {
        wgFile.delete()
        prefs.edit {
            remove("wireguard_name")
            putBoolean("wireguard", false)
        }
    }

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
