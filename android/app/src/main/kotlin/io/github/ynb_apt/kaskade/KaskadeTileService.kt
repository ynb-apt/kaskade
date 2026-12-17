package io.github.ynb_apt.kaskade

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * Schnellkachel: Verbinden und Trennen aus dem Benachrichtigungsbereich. Fehlt die
 * VPN-Erlaubnis noch, öffnet sie die App, die danach fragt.
 */
class KaskadeTileService : TileService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var watch: Job? = null

    override fun onStartListening() {
        watch?.cancel()
        watch = scope.launch { VpnState.status.collect(::show) }
    }

    override fun onStopListening() {
        watch?.cancel()
        watch = null
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    override fun onClick() {
        when (VpnState.status.value.phase) {
            Phase.Off -> connect()
            Phase.Starting, Phase.Connected -> startService(KaskadeVpnService.intent(this, KaskadeVpnService.ACTION_DISCONNECT))
            Phase.Stopping -> Unit
        }
    }

    private fun connect() {
        if (VpnService.prepare(this) != null) {
            openApp()
            return
        }
        try {
            startForegroundService(KaskadeVpnService.intent(this, KaskadeVpnService.ACTION_CONNECT))
        } catch (_: RuntimeException) {
            // Android erlaubt den Start gerade nicht (z. B. aus dem Hintergrund): über die App.
            openApp()
        }
    }

    private fun openApp() {
        val intent = Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, intent, PendingIntent.FLAG_IMMUTABLE))
        } else {
            collapseOld(intent)
        }
    }

    /** Vor Android 14 gibt es nur die Variante mit Intent; ab 14 wird nur die mit PendingIntent aufgerufen. */
    @SuppressLint("StartActivityAndCollapseDeprecated")
    @Suppress("DEPRECATION")
    private fun collapseOld(intent: Intent) = startActivityAndCollapse(intent)

    private fun show(s: Status) {
        val tile = qsTile ?: return
        tile.state = if (s.phase == Phase.Off) Tile.STATE_INACTIVE else Tile.STATE_ACTIVE
        tile.label = getString(R.string.app_name)
        val exit = s.circuit.getOrNull(2)?.cc
        tile.subtitle = when (s.phase) {
            Phase.Off -> getString(R.string.status_off)
            Phase.Starting -> getString(R.string.status_starting, s.bootstrap)
            Phase.Connected -> exit?.let { Countries.name(it, resources.configuration.locales[0].language == "de") }
                ?: getString(R.string.status_connected)
            Phase.Stopping -> getString(R.string.status_stopping)
        }
        tile.updateTile()
    }
}
