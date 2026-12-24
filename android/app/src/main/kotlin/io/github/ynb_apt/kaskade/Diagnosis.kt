package io.github.ynb_apt.kaskade

import android.Manifest
import android.app.AppOpsManager
import android.content.Context
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.os.Build
import android.os.PowerManager
import android.os.Process
import android.provider.Settings
import java.io.File
import java.util.Locale
import org.torproject.jni.GeoipUtils
import org.torproject.jni.TorService

enum class Mark(val sign: String) { Ok("✓"), Info("·"), Warn("!"), Bad("✗") }

data class Finding(val mark: Mark, val text: String)

data class DiagnosisSection(val title: String, val findings: List<Finding>)

/** Text-Bausteine der App; in Tests ohne Android kommen sie aus strings.xml. */
fun interface Texts {
    fun get(id: Int, args: Array<out Any>): String
}

/**
 * Diagnosebericht wie `kaskade --doctor` auf dem Desktop (src/doctor.rs), mit denselben Regeln:
 * keine Verbindung ins Netz, und im Bericht keine IP-Adressen, Schlüssel, Server-, Relay- und
 * App-Namen; Länder nur als Zahl.
 */
data class Diagnosis(
    val title: String,
    val sections: List<DiagnosisSection>,
    val result: String,
    /** Protokoll, geschwärzt und ohne Uhrzeiten. */
    val logTitle: String,
    val log: List<String>,
    /** Derselbe Bericht auf Englisch, wenn die App weder Deutsch noch Englisch spricht. */
    val english: Diagnosis? = null,
) {
    fun count(mark: Mark): Int = sections.sumOf { s -> s.findings.count { it.mark == mark } }

    /** Der Bericht als Text zum Teilen oder Kopieren; immer so, dass ihn im Issue jemand lesen kann. */
    fun text(): String = english?.text() ?: buildString {
        append(title).append('\n')
        for (s in sections) {
            append('\n').append(s.title).append('\n')
            for (f in s.findings) append("  ${f.mark.sign} ").append(f.text.replace("\n", "\n    ")).append('\n')
        }
        append('\n').append(result).append('\n')
        if (log.isNotEmpty()) {
            append('\n').append(logTitle).append('\n')
            for (l in log) append("  ").append(l.replace("\n", "\n  ")).append('\n')
        }
    }

    /** Alles, was der Bericht auswertet. Eigene Klasse, damit die Auswertung ohne Handy testbar ist. */
    data class Facts(
        val app: String,
        val tor: String,
        val android: String,
        val sdk: Int,
        val abi: String,
        val device: String,
        /** Darf kaskade das VPN sein? null = Android sagt es nicht. */
        val vpnAllowed: Boolean? = null,
        val alwaysOn: Boolean? = null,
        val lockdown: Boolean? = null,
        val notifications: Boolean = true,
        val batteryLimited: Boolean = false,
        /** Androids Wert: `off`, `opportunistic` oder `hostname`. */
        val privateDns: String? = null,
        val geoip: Boolean = true,
        val wgsocks: Boolean = true,
        val selection: Selection = Selection(),
        val relays: RelayStats = RelayStats(),
        val bridgeMode: BridgeMode = BridgeMode.Off,
        val customBridges: String = "",
        val wireguardOn: Boolean = false,
        val wireguard: String? = null,
        val apps: AppRules = AppRules(),
        val exitRules: ExitRules = ExitRules(),
        val status: Status = Status(),
        val log: List<EventLog.Entry> = emptyList(),
    )

    companion object {
        /** So viele Zeilen des Protokolls kommen in den Bericht: Ein Issue fasst 65536 Zeichen. */
        const val LOG_LINES = 200

        fun run(context: Context): Diagnosis {
            val facts = collect(context)
            val own = of(facts) { id, args -> context.getString(id, *args) }
            val config = context.resources.configuration
            if (config.locales[0].language in listOf("de", "en")) return own
            val english = context.createConfigurationContext(Configuration(config).apply { setLocale(Locale.ENGLISH) })
            return own.copy(english = of(facts) { id, args -> english.getString(id, *args) })
        }

        fun of(f: Facts, texts: Texts): Diagnosis {
            val b = Builder(f, texts)
            val sections = listOf(
                DiagnosisSection("Android", b.android()),
                DiagnosisSection(b.t(R.string.diag_connection), b.connection()),
                DiagnosisSection(b.t(R.string.countries), b.countries()),
                DiagnosisSection(b.t(R.string.bridges), b.bridges()),
                DiagnosisSection(b.t(R.string.wireguard), b.wireguard()),
                DiagnosisSection(b.t(R.string.apps), b.apps()),
            )
            fun count(m: Mark) = sections.sumOf { s -> s.findings.count { it.mark == m } }
            val (bad, warn) = count(Mark.Bad) to count(Mark.Warn)
            return Diagnosis(
                title = b.t(R.string.version, f.app, f.tor) + " · " + b.t(R.string.diag_title),
                sections = sections,
                result = if (bad + warn == 0) b.t(R.string.diag_result_ok) else b.t(R.string.diag_result, bad, warn),
                logTitle = b.t(R.string.log),
                log = EventLog.report(f.log.takeLast(LOG_LINES), b.hosts),
            )
        }

        private fun collect(context: Context): Facts {
            val store = Store(context)
            val status = VpnState.status.value
            return Facts(
                app = context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty(),
                tor = TorService.VERSION_NAME,
                android = Build.VERSION.RELEASE,
                sdk = Build.VERSION.SDK_INT,
                abi = Build.SUPPORTED_ABIS.firstOrNull().orEmpty(),
                device = "${Build.MANUFACTURER} ${Build.MODEL}",
                vpnAllowed = vpnAllowed(context),
                alwaysOn = VpnState.alwaysOn,
                lockdown = VpnState.lockdown,
                notifications = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
                    context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED,
                batteryLimited = context.getSystemService(PowerManager::class.java)?.isIgnoringBatteryOptimizations(context.packageName) == false,
                // Neuere Android-Versionen können das Lesen verweigern, dann fehlt die Zeile.
                privateDns = runCatching { Settings.Global.getString(context.contentResolver, "private_dns_mode") }.getOrNull(),
                geoip = GeoipUtils.getGeoIPFile(context).exists() && GeoipUtils.getGeoIP6File(context).exists(),
                wgsocks = File(context.applicationInfo.nativeLibraryDir, WireGuard.EXE).exists(),
                selection = store.selection,
                relays = VpnState.relays.value.takeUnless { it.isEmpty } ?: store.loadRelays() ?: RelayStats(),
                bridgeMode = store.bridgeMode,
                customBridges = store.customBridges,
                wireguardOn = store.wireguardOn,
                wireguard = store.wireguardText,
                apps = store.appRules,
                exitRules = store.exitRules,
                status = status,
                log = EventLog.entries.value,
            )
        }

        /**
         * Nicht mit VpnService.prepare(): Das würde ein gerade laufendes VPN einer anderen App
         * trennen, sobald kaskade die Erlaubnis schon hat.
         */
        private fun vpnAllowed(context: Context): Boolean? = runCatching {
            val ops = context.getSystemService(AppOpsManager::class.java)
            ops.unsafeCheckOpNoThrow("android:activate_vpn", Process.myUid(), context.packageName) == AppOpsManager.MODE_ALLOWED
        }.getOrNull()
    }

    /** Baut die Abschnitte aus den Fakten. */
    private class Builder(private val f: Facts, private val texts: Texts) {
        fun t(id: Int, vararg args: Any): String = texts.get(id, args)

        private val wg = f.wireguard?.let { runCatching { WireGuard.parse(it) }.getOrNull() }

        /** Der WireGuard-Server steht in Fehlern und im Protokoll; hier ist bekannt, wie er heißt. */
        val hosts: Set<String> = setOfNotNull(wg?.host)

        fun android() = buildList {
            add(Finding(Mark.Info, "Android ${f.android} (API ${f.sdk}) · ${f.abi} · ${f.device}"))
            when (f.vpnAllowed) {
                true -> add(Finding(Mark.Ok, t(R.string.diag_vpn_allowed)))
                false -> add(Finding(Mark.Info, t(R.string.diag_vpn_not_allowed)))
                null -> Unit
            }
            if (f.alwaysOn != null) {
                add(
                    when {
                        f.alwaysOn && f.lockdown == true -> Finding(Mark.Ok, t(R.string.diag_lockdown))
                        f.alwaysOn -> Finding(Mark.Info, t(R.string.diag_always_on))
                        else -> Finding(Mark.Info, t(R.string.diag_not_always_on))
                    },
                )
            }
            if (!f.notifications) add(Finding(Mark.Info, t(R.string.diag_no_notifications)))
            add(Finding(Mark.Info, t(if (f.batteryLimited) R.string.diag_battery_on else R.string.diag_battery_off)))
            when (f.privateDns) {
                "off" -> add(Finding(Mark.Info, t(R.string.diag_private_dns, t(R.string.diag_dns_off))))
                "opportunistic" -> add(Finding(Mark.Info, t(R.string.diag_private_dns, t(R.string.automatic))))
                "hostname" -> add(Finding(Mark.Info, t(R.string.diag_private_dns, t(R.string.diag_dns_host))))
            }
        }

        fun connection() = buildList {
            val s = f.status
            add(
                when (s.phase) {
                    Phase.Off -> Finding(Mark.Info, t(R.string.status_off))
                    Phase.Starting -> Finding(Mark.Info, t(R.string.status_starting, s.bootstrap))
                    Phase.Connected -> Finding(Mark.Ok, t(R.string.status_connected))
                    Phase.Stopping -> Finding(Mark.Info, t(R.string.status_stopping))
                },
            )
            s.error?.let { add(Finding(Mark.Bad, Redact.text(it, hosts))) }
            s.warning?.let { add(Finding(Mark.Warn, Redact.text(it, hosts))) }
            when (s.exitCheck?.verdict) {
                Verdict.Match -> add(Finding(Mark.Ok, t(R.string.diag_check_match)))
                Verdict.Mismatch -> add(Finding(Mark.Bad, t(R.string.diag_check_mismatch)))
                Verdict.Excluded -> add(Finding(Mark.Bad, t(R.string.diag_check_excluded)))
                Verdict.NotTor -> add(Finding(Mark.Bad, t(R.string.check_not_tor).removePrefix("✗ ")))
                Verdict.Failed -> add(Finding(Mark.Warn, t(R.string.check_failed)))
                null -> Unit
            }
        }

        fun countries() = buildList {
            // Die Dateien kommen beim ersten Verbinden aus der App.
            if (!f.geoip && f.status.phase != Phase.Off) add(Finding(Mark.Bad, t(R.string.diag_no_geoip)))
            if (f.relays.isEmpty) {
                add(Finding(Mark.Info, t(R.string.no_stats)))
            } else {
                add(Finding(Mark.Info, t(R.string.diag_relays, f.relays.total, f.relays.byCc.size)))
            }
            if (f.selection.isEmpty) add(Finding(Mark.Info, t(R.string.diag_all_automatic)))
            val names = mapOf(Role.Entry to R.string.role_entry, Role.Middle to R.string.role_middle, Role.Exit to R.string.role_exit)
            val bridges = f.bridgeMode != BridgeMode.Off
            val spread = if (f.relays.isEmpty || f.selection.isEmpty) null else Spread(f.selection, f.relays, bridges)
            for (r in Role.entries) {
                val n = f.selection.get(r).size
                if (n == 0) continue
                val role = t(names.getValue(r))
                // Keine genaue Relay-Zahl: Aus ihr ließe sich das Land ablesen.
                val relays = spread?.get(r)?.relays
                add(
                    when {
                        bridges && r == Role.Entry -> Finding(Mark.Info, t(R.string.diag_role_bridge, role, n))
                        relays == null -> Finding(Mark.Info, t(R.string.diag_role, role, n))
                        relays < MIN_RELAYS -> Finding(Mark.Warn, t(R.string.diag_role_few, role, n, MIN_RELAYS))
                        else -> Finding(Mark.Ok, t(R.string.diag_role_enough, role, n))
                    },
                )
            }
            if (f.selection.exclude.isNotEmpty()) add(Finding(Mark.Info, t(R.string.diag_excluded, f.selection.exclude.size)))
            if (spread != null) {
                val level = listOf(R.string.spread_1, R.string.spread_2, R.string.spread_3, R.string.spread_4, R.string.spread_5)[spread.level - 1]
                add(Finding(if (spread.level <= Spread.NARROW) Mark.Warn else Mark.Ok, t(R.string.diag_spread, t(level))))
            }
        }

        fun bridges() = buildList {
            val custom = Bridges.parseLines(f.customBridges)
            val own = f.bridgeMode == BridgeMode.Custom
            when {
                f.bridgeMode == BridgeMode.Off -> add(Finding(Mark.Info, t(R.string.bridge_off)))
                !own -> add(Finding(Mark.Ok, f.bridgeMode.key))
                custom.isEmpty() -> add(Finding(Mark.Bad, t(R.string.error_no_bridges)))
            }
            if (custom.isEmpty()) return@buildList
            // Nur Zahl und Art, nie die Zeilen; eine unbekannte Art könnte ein Tippfehler mit Inhalt sein.
            val kinds = custom.groupingBy { l ->
                val k = Bridges.transportOf(l)
                if (k == null) "vanilla" else if (k in Bridges.SUPPORTED) k else "?"
            }.eachCount()
            val problems = custom.map(Bridges::problem)
            val fine = own && problems.all { it == null }
            add(Finding(if (fine) Mark.Ok else Mark.Info, t(R.string.diag_bridges_custom, kinds.entries.joinToString(", ") { "${it.value}× ${it.key}" })))
            problems.forEachIndexed { i, p ->
                if (p != null) add(Finding(if (own) Mark.Bad else Mark.Warn, t(R.string.diag_bridge_line, i + 1, t(p))))
            }
        }

        fun wireguard() = buildList {
            if (!f.wgsocks) add(Finding(if (f.wireguardOn) Mark.Bad else Mark.Warn, t(R.string.error_wg_missing)))
            if (f.wireguard == null) {
                add(Finding(Mark.Info, t(R.string.diag_wg_none)))
                return@buildList
            }
            add(
                if (wg == null) {
                    // Ohne Grund: Der zitiert die kaputte Zeile, also vielleicht einen halben Schlüssel.
                    Finding(if (f.wireguardOn) Mark.Bad else Mark.Warn, t(R.string.diag_wg_broken))
                } else {
                    val ip = listOfNotNull("IPv4".takeIf { wg.ipv4 }, "IPv6".takeIf { wg.ipv6 }).joinToString(" + ")
                    Finding(if (f.wireguardOn) Mark.Ok else Mark.Info, t(if (f.wireguardOn) R.string.diag_wg_on else R.string.diag_wg_off, ip))
                },
            )
        }

        fun apps() = buildList {
            add(
                when (f.apps.effective) {
                    AppMode.All -> Finding(Mark.Info, t(R.string.apps_all))
                    AppMode.Exclude -> Finding(Mark.Info, t(R.string.diag_apps_exclude, f.apps.packages.size))
                    AppMode.Only -> Finding(Mark.Info, t(R.string.diag_apps_only, f.apps.packages.size))
                },
            )
            val rules = f.exitRules
            if (!rules.isEmpty) add(Finding(Mark.Info, t(R.string.diag_app_exits, rules.byPackage.size)))
            val excluded = rules.byPackage.size - rules.effective(f.selection).size
            if (excluded > 0) add(Finding(Mark.Warn, t(R.string.diag_app_exits_excluded, excluded)))
        }
    }
}
