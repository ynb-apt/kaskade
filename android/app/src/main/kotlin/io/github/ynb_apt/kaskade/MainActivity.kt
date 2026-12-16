package io.github.ynb_apt.kaskade

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.VpnService
import android.os.Build
import android.os.Bundle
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
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalConfiguration
import io.github.ynb_apt.kaskade.ui.CountryScreen
import io.github.ynb_apt.kaskade.ui.LogScreen
import io.github.ynb_apt.kaskade.ui.KaskadeTheme
import io.github.ynb_apt.kaskade.ui.MainActions
import io.github.ynb_apt.kaskade.ui.MainScreen
import io.github.ynb_apt.kaskade.ui.Tab
import kotlinx.coroutines.flow.update
import org.torproject.jni.TorService

class MainActivity : ComponentActivity() {
    private lateinit var store: Store
    private var selection by mutableStateOf(Selection())

    /** Auswahl geändert, aber Tor kennt sie noch nicht. */
    private var dirty = false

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

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        store = Store(this)
        selection = store.selection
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
                val german = LocalConfiguration.current.locales[0].language == "de"
                var tab by rememberSaveable { mutableStateOf<Tab?>(null) }
                var showLog by rememberSaveable { mutableStateOf(false) }
                val current = tab
                // Der zuletzt offene Reiter, damit die Länderansicht beim Hinausgleiten stehen bleibt.
                var lastTab by rememberSaveable { mutableStateOf(Tab.Exit) }
                SideEffect { if (current != null) lastTab = current }
                val back = {
                    tab = null
                    applyIfNeeded()
                }
                when {
                    showLog -> BackHandler { showLog = false }
                    current != null -> BackHandler(onBack = back)
                }
                val screen = when {
                    showLog -> Screen.Log
                    current == null -> Screen.Main
                    else -> Screen.Countries
                }
                AnimatedContent(
                    screen,
                    transitionSpec = {
                        // Vorwärts von rechts herein, zurück von links, dazu ein kurzes Überblenden.
                        val dir = if (targetState == Screen.Main) -1 else 1
                        (slideInHorizontally(tween(260)) { dir * it / 3 } + fadeIn(tween(260))) togetherWith
                            (slideOutHorizontally(tween(220)) { -dir * it / 3 } + fadeOut(tween(180)))
                    },
                    label = "screen",
                ) { s ->
                    when (s) {
                        Screen.Log -> {
                            val lines by EventLog.lines.collectAsState()
                            LogScreen(
                                lines,
                                onShare = { shareLog() },
                                onClear = EventLog::clear,
                                onBack = { showLog = false },
                            )
                        }
                        Screen.Main -> MainScreen(
                            status, selection, relays, version, german,
                            MainActions(
                                connect = { connect(askedNotifications = false) },
                                disconnect = { send(KaskadeVpnService.ACTION_DISCONNECT) },
                                newIdentity = { send(KaskadeVpnService.ACTION_NEW_IDENTITY) },
                                openCountries = { tab = it },
                                openVpnSettings = { startActivity(Intent(Settings.ACTION_VPN_SETTINGS)) },
                                openLog = { showLog = true },
                            ),
                        )
                        Screen.Countries -> CountryScreen(
                            current ?: lastTab, selection, relays, german,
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

    private enum class Screen { Main, Countries, Log }

    override fun onStop() {
        super.onStop()
        // Auch wenn die App verlassen wird, ohne zurückzugehen.
        applyIfNeeded()
    }

    /** Neue Auswahl an das laufende Tor geben. Beim nächsten Verbinden gilt sie ohnehin. */
    private fun applyIfNeeded() {
        if (!dirty) return
        dirty = false
        val phase = VpnState.status.value.phase
        if (phase == Phase.Starting || phase == Phase.Connected) {
            send(KaskadeVpnService.ACTION_APPLY)
            Toast.makeText(this, R.string.applied, Toast.LENGTH_SHORT).show()
        }
    }

    private fun shareLog() {
        val send = Intent(Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(Intent.EXTRA_SUBJECT, "kaskade " + getString(R.string.log))
            .putExtra(Intent.EXTRA_TEXT, EventLog.text())
        startActivity(Intent.createChooser(send, getString(R.string.share)))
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
        VpnState.status.update { it.copy(error = null) }
        startForegroundService(KaskadeVpnService.intent(this, KaskadeVpnService.ACTION_CONNECT))
    }
}
