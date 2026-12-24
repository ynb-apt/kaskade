package io.github.ynb_apt.kaskade

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.provider.Settings
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.asImageBitmap
import androidx.core.graphics.drawable.toBitmap
import io.github.ynb_apt.kaskade.ui.AppExitScreen
import io.github.ynb_apt.kaskade.ui.AppExitsScreen
import io.github.ynb_apt.kaskade.ui.AppInfo
import io.github.ynb_apt.kaskade.ui.AppsScreen
import io.github.ynb_apt.kaskade.ui.BridgesScreen
import io.github.ynb_apt.kaskade.ui.CountryScreen
import io.github.ynb_apt.kaskade.ui.DiagnosisScreen
import io.github.ynb_apt.kaskade.ui.ExtrasActions
import io.github.ynb_apt.kaskade.ui.ExtrasState
import io.github.ynb_apt.kaskade.ui.KaskadeTheme
import io.github.ynb_apt.kaskade.ui.LicensesScreen
import io.github.ynb_apt.kaskade.ui.LogScreen
import io.github.ynb_apt.kaskade.ui.MainActions
import io.github.ynb_apt.kaskade.ui.MainScreen
import io.github.ynb_apt.kaskade.ui.ProfilesScreen
import io.github.ynb_apt.kaskade.ui.Tab
import io.github.ynb_apt.kaskade.ui.WgInfo
import io.github.ynb_apt.kaskade.ui.WireguardScreen
import io.github.ynb_apt.kaskade.ui.uiLocale
import kotlin.concurrent.thread
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import org.torproject.jni.TorService

class MainActivity : ComponentActivity() {
    private lateinit var store: Store
    private var selection by mutableStateOf(Selection())
    private var bridgeMode by mutableStateOf(BridgeMode.Off)
    private var customBridges by mutableStateOf("")
    private var appRules by mutableStateOf(AppRules())
    private var exitRules by mutableStateOf(ExitRules())
    private var profiles by mutableStateOf(emptyList<Profile>())
    private var wgOn by mutableStateOf(false)
    private var wgInfo by mutableStateOf<WgInfo?>(null)

    /** Installierte Apps mit Startsymbol; null, solange sie noch laden. */
    private var apps by mutableStateOf<List<AppInfo>?>(null)

    /** Auswahl oder Bridges geändert, aber Tor kennt sie noch nicht. */
    private var dirty = false

    /** Regeln für Apps geändert, aber der Tunnel kennt sie noch nicht. */
    private var appsDirty = false

    private val vpnPermission = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        if (it.resultCode == RESULT_OK) {
            startVpn()
        } else {
            VpnState.status.update { s -> s.copy(error = getString(R.string.error_no_permission)) }
        }
    }

    private val notificationPermission = registerForActivityResult(ActivityResultContracts.RequestPermission()) {
        connect(askedNotifications = true)
    }

    /** WireGuard-Config wählen; .conf-Dateien haben keinen einheitlichen MIME-Typ. */
    private val wgPicker = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let(::importWireguard)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        store = Store(this)
        selection = store.selection
        bridgeMode = store.bridgeMode
        customBridges = store.customBridges
        appRules = store.appRules
        exitRules = store.exitRules
        profiles = store.profiles
        loadWireguard()
        if (VpnState.relays.value.isEmpty) store.loadRelays()?.let { VpnState.relays.value = it }
        EventLog.loadCrash(filesDir, getString(R.string.log_crash))
        val version = getString(
            R.string.version,
            packageManager.getPackageInfo(packageName, 0).versionName,
            TorService.VERSION_NAME.split('.').take(4).joinToString("."),
        )
        setContent {
            KaskadeTheme {
                val status by VpnState.status.collectAsState()
                val relays by VpnState.relays.collectAsState()
                val locale = uiLocale()
                var tab by rememberSaveable { mutableStateOf<Tab?>(null) }
                var showLog by rememberSaveable { mutableStateOf(false) }
                var showReport by rememberSaveable { mutableStateOf(false) }
                var extra by rememberSaveable { mutableStateOf<Screen?>(null) }
                // Die App, deren Exit-Land gerade gewählt wird.
                var exitApp by rememberSaveable { mutableStateOf<String?>(null) }
                val current = tab
                // Der zuletzt offene Reiter, damit die Länderansicht beim Hinausgleiten stehen bleibt.
                var lastTab by rememberSaveable { mutableStateOf(Tab.Exit) }
                var lastExitApp by rememberSaveable { mutableStateOf("") }
                SideEffect {
                    if (current != null) lastTab = current
                    exitApp?.let { lastExitApp = it }
                }
                val back = {
                    tab = null
                    applyIfNeeded()
                }
                val closeExtra = {
                    extra = null
                    applyIfNeeded()
                }
                when {
                    showReport -> BackHandler { showReport = false }
                    showLog -> BackHandler { showLog = false }
                    exitApp != null -> BackHandler { exitApp = null }
                    extra != null -> BackHandler(onBack = closeExtra)
                    current != null -> BackHandler(onBack = back)
                }
                val screen = when {
                    showReport -> Screen.Report
                    showLog -> Screen.Log
                    exitApp != null -> Screen.AppExit
                    extra != null -> extra!!
                    current == null -> Screen.Main
                    else -> Screen.Countries
                }
                AnimatedContent(
                    screen,
                    transitionSpec = {
                        // Vorwärts von rechts herein, zurück von links, dazu ein kurzes Überblenden.
                        val dir = if (targetState == Screen.Main || initialState == Screen.Report || initialState == Screen.AppExit) -1 else 1
                        (slideInHorizontally(tween(260)) { dir * it / 3 } + fadeIn(tween(260))) togetherWith
                            (slideOutHorizontally(tween(220)) { -dir * it / 3 } + fadeOut(tween(180)))
                    },
                    label = "screen",
                ) { s ->
                    when (s) {
                        Screen.Log -> {
                            val log by EventLog.entries.collectAsState()
                            LogScreen(
                                remember(log) { log.map { it.text } },
                                onReport = { showReport = true },
                                onClear = EventLog::clear,
                                onBack = { showLog = false },
                            )
                        }
                        Screen.Report -> {
                            var report by remember { mutableStateOf<Diagnosis?>(null) }
                            LaunchedEffect(Unit) { report = withContext(Dispatchers.IO) { Diagnosis.run(this@MainActivity) } }
                            DiagnosisScreen(report, onShare = ::shareReport, onCopy = ::copyReport, onBack = { showReport = false })
                        }
                        Screen.Main -> MainScreen(
                            status, selection, relays, version, locale,
                            MainActions(
                                connect = { connect(askedNotifications = false) },
                                disconnect = { send(KaskadeVpnService.ACTION_DISCONNECT) },
                                newIdentity = { send(KaskadeVpnService.ACTION_NEW_IDENTITY) },
                                openCountries = { tab = it },
                                openVpnSettings = { startActivity(Intent(Settings.ACTION_VPN_SETTINGS)) },
                                openLog = { showLog = true },
                            ),
                            ExtrasState(profiles.size, bridgeMode, appRules, wgInfo?.name?.takeIf { wgOn }, exitRules.byPackage.size),
                            ExtrasActions(
                                openProfiles = { extra = Screen.Profiles },
                                openBridges = { extra = Screen.Bridges },
                                openApps = { extra = Screen.Apps },
                                openLicenses = { extra = Screen.Licenses },
                                openWireguard = { extra = Screen.Wireguard },
                                openAppExits = { extra = Screen.AppExits },
                            ),
                        )
                        Screen.Profiles -> ProfilesScreen(
                            profiles,
                            onLoad = {
                                loadProfile(it)
                                extra = null
                            },
                            onSave = ::saveProfile,
                            onDelete = { p -> storeProfiles(profiles.filter { it.name != p.name }) },
                            onExport = ::shareProfiles,
                            onImport = ::importProfiles,
                            onBack = closeExtra,
                        )
                        Screen.Bridges -> BridgesScreen(
                            bridgeMode, customBridges,
                            onMode = {
                                bridgeMode = it
                                store.bridgeMode = it
                                dirty = true
                            },
                            onCustom = {
                                customBridges = it
                                store.customBridges = it
                                if (bridgeMode == BridgeMode.Custom) dirty = true
                            },
                            onBack = closeExtra,
                        )
                        Screen.Wireguard -> WireguardScreen(
                            wgOn, wgInfo,
                            onEnable = ::enableWireguard,
                            onImport = { wgPicker.launch(arrayOf("*/*")) },
                            onRemove = {
                                store.removeWireguard()
                                loadWireguard()
                                dirty = true
                            },
                            onBack = closeExtra,
                        )
                        Screen.Licenses -> LicensesScreen(
                            remember { assets.open("licenses.txt").bufferedReader().use { it.readLines() } },
                            onBack = closeExtra,
                        )
                        Screen.Apps -> {
                            LaunchedEffect(Unit) { if (apps == null) apps = withContext(Dispatchers.Default) { launcherApps() } }
                            AppsScreen(
                                appRules, apps,
                                onRules = {
                                    appRules = it
                                    store.appRules = it
                                    appsDirty = true
                                },
                                onBack = closeExtra,
                            )
                        }
                        Screen.AppExits -> {
                            LaunchedEffect(Unit) { if (apps == null) apps = withContext(Dispatchers.Default) { launcherApps() } }
                            AppExitsScreen(exitRules, apps, appRules, selection, onPick = { exitApp = it }, onBack = closeExtra)
                        }
                        Screen.AppExit -> {
                            val pkg = exitApp ?: lastExitApp
                            AppExitScreen(
                                apps?.firstOrNull { it.pkg == pkg } ?: AppInfo(pkg, pkg),
                                exitRules.byPackage[pkg], selection, relays, locale,
                                onChange = {
                                    val new = exitRules.with(pkg, it)
                                    if (new != exitRules) {
                                        exitRules = new
                                        store.exitRules = new
                                        appsDirty = true
                                    }
                                    exitApp = null
                                },
                                onBack = { exitApp = null },
                            )
                        }
                        Screen.Countries -> CountryScreen(
                            current ?: lastTab, selection, relays, bridgeMode != BridgeMode.Off, locale,
                            onTab = { tab = it },
                            onChange = {
                                selection = it
                                store.selection = it
                                dirty = true
                            },
                            onBack = back,
                        )
                    }
                }
            }
        }
    }

    private enum class Screen { Main, Countries, Log, Report, Profiles, Bridges, Wireguard, Apps, AppExits, AppExit, Licenses }

    override fun onStop() {
        super.onStop()
        // Auch wenn die App verlassen wird, ohne zurückzugehen.
        applyIfNeeded()
    }

    /** Neue Auswahl an das laufende Tor geben. Beim nächsten Verbinden gilt sie ohnehin. */
    private fun applyIfNeeded() {
        val phase = VpnState.status.value.phase
        val running = phase == Phase.Starting || phase == Phase.Connected
        if (appsDirty) {
            appsDirty = false
            if (running) {
                send(KaskadeVpnService.ACTION_APPLY_APPS)
                Toast.makeText(this, R.string.apps_applied, Toast.LENGTH_SHORT).show()
            }
        }
        if (!dirty) return
        dirty = false
        if (running) {
            send(KaskadeVpnService.ACTION_APPLY)
            Toast.makeText(this, R.string.applied, Toast.LENGTH_SHORT).show()
        }
    }

    /** Apps mit Startsymbol, ohne kaskade selbst, nach Namen sortiert. */
    private fun launcherApps(): List<AppInfo> {
        val pm = packageManager
        val launcher = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        val size = (28 * resources.displayMetrics.density).toInt().coerceAtLeast(16)
        return pm.queryIntentActivities(launcher, 0)
            .map { it.activityInfo.applicationInfo }
            .distinctBy { it.packageName }
            .filter { it.packageName != packageName }
            .map { info ->
                val icon = runCatching { pm.getApplicationIcon(info).toBitmap(size, size).asImageBitmap() }.getOrNull()
                AppInfo(info.packageName, pm.getApplicationLabel(info).toString(), icon)
            }
            .sortedBy { it.label.lowercase() }
    }

    private fun storeProfiles(list: List<Profile>) {
        profiles = list
        store.profiles = list
    }

    private fun saveProfile(name: String) {
        val clean = Profiles.cleanName(name)
        if (clean.isEmpty()) return
        // Desktop-Einträge (VPN-Server, Routen-Timer) eines gleichnamigen Profils bleiben erhalten.
        val old = profiles.firstOrNull { it.name.equals(clean, ignoreCase = true) }
        storeProfiles(Profiles.merge(profiles, listOf(Profile(clean, selection, bridgeMode, old?.extra.orEmpty()))))
        Toast.makeText(this, R.string.profile_saved, Toast.LENGTH_SHORT).show()
    }

    /** Profil laden: Länder und (falls angegeben) Bridges; dann übernehmen oder verbinden. */
    private fun loadProfile(p: Profile) {
        selection = p.selection
        store.selection = p.selection
        p.bridges?.let {
            bridgeMode = it
            store.bridgeMode = it
        }
        Toast.makeText(this, getString(R.string.profile_loaded, p.name), Toast.LENGTH_SHORT).show()
        when (VpnState.status.value.phase) {
            Phase.Off -> connect(askedNotifications = false)
            Phase.Stopping -> Unit
            else -> {
                dirty = true
                applyIfNeeded()
            }
        }
    }

    /** Stand der WireGuard-Config aus dem Speicher; eine kaputte Config gilt als keine. */
    private fun loadWireguard() {
        val text = store.wireguardText
        val conf = text?.let { runCatching { WireGuard.parse(it) }.getOrNull() }
        wgInfo = conf?.let { WgInfo(store.wireguardName ?: it.endpoint, it.endpoint, it.addresses) }
        wgOn = store.wireguardOn && conf != null
    }

    private fun enableWireguard(on: Boolean) {
        if (on == wgOn) return
        wgOn = on
        store.wireguardOn = on
        dirty = true
    }

    /**
     * Config lesen und prüfen, privat speichern und einschalten. Gelesen wird im Hintergrund:
     * Bei Cloud-Speichern lädt openInputStream() die Datei erst herunter.
     */
    private fun importWireguard(uri: Uri) {
        thread(name = "wireguard-import") {
            val bytes = runCatching { contentResolver.openInputStream(uri)?.use { WireGuard.readAtMost(it) } }.getOrNull()
            val fileName = runCatching {
                contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                    if (c.moveToFirst()) c.getString(0) else null
                }
            }.getOrNull()
            runOnUiThread { finishWireguardImport(bytes, fileName) }
        }
    }

    private fun finishWireguardImport(bytes: ByteArray?, fileName: String?) {
        if (bytes == null) {
            Toast.makeText(this, R.string.wg_read_error, Toast.LENGTH_LONG).show()
            return
        }
        val text = bytes.toString(Charsets.UTF_8)
        val conf = try {
            WireGuard.parse(text)
        } catch (e: WgConfException) {
            Toast.makeText(this, e.describe(this), Toast.LENGTH_LONG).show()
            return
        }
        try {
            store.saveWireguard(text, WireGuard.displayName(fileName, conf))
        } catch (e: Exception) {
            // Speicher voll o. Ä.: melden statt abstürzen.
            Toast.makeText(this, getString(R.string.wg_save_error, e.message ?: e.toString()), Toast.LENGTH_LONG).show()
            return
        }
        loadWireguard()
        Toast.makeText(this, R.string.wg_imported, Toast.LENGTH_SHORT).show()
        // Eine neue Config gilt beim Verlassen des Bildschirms, auch wenn WireGuard schon an war.
        if (wgOn) dirty = true else enableWireguard(true)
    }

    private fun shareProfiles() {
        val send = Intent(Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(Intent.EXTRA_SUBJECT, "profiles.conf")
            .putExtra(Intent.EXTRA_TEXT, Profiles.format(profiles))
        startActivity(Intent.createChooser(send, getString(R.string.share)))
    }

    /** Profile aus der Zwischenablage übernehmen (Text im Format von profiles.conf). */
    private fun importProfiles() {
        val clip = getSystemService(ClipboardManager::class.java)?.primaryClip
        val text = clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(this)?.toString().orEmpty()
        val found = Profiles.parse(text)
        if (found.isEmpty()) {
            Toast.makeText(this, R.string.profiles_import_none, Toast.LENGTH_LONG).show()
            return
        }
        storeProfiles(Profiles.merge(profiles, found))
        Toast.makeText(this, resources.getQuantityString(R.plurals.profiles_imported, found.size, found.size), Toast.LENGTH_SHORT).show()
    }

    private fun shareReport(text: String) {
        val send = Intent(Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(Intent.EXTRA_SUBJECT, "kaskade " + getString(R.string.diag_title))
            .putExtra(Intent.EXTRA_TEXT, text)
        startActivity(Intent.createChooser(send, getString(R.string.share)))
    }

    private fun copyReport(text: String) {
        getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("kaskade", text))
        // Ab Android 13 zeigt das System selbst an, dass etwas kopiert wurde.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) Toast.makeText(this, R.string.diag_copied, Toast.LENGTH_SHORT).show()
    }

    private fun send(action: String) {
        startService(KaskadeVpnService.intent(this, action))
    }

    private fun connect(askedNotifications: Boolean) {
        // Ohne Erlaubnis läuft das VPN trotzdem, nur ohne sichtbare Benachrichtigung.
        if (!askedNotifications && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            notificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
            return
        }
        val consent = VpnService.prepare(this)
        if (consent != null) vpnPermission.launch(consent) else startVpn()
    }

    private fun startVpn() {
        dirty = false
        appsDirty = false
        VpnState.status.update { it.copy(error = null) }
        startForegroundService(KaskadeVpnService.intent(this, KaskadeVpnService.ACTION_CONNECT))
    }
}
