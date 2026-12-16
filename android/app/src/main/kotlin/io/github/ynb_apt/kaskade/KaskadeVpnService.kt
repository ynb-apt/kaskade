package io.github.ynb_apt.kaskade

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.ServiceConnection
import android.content.pm.ServiceInfo
import android.net.VpnService
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.util.Log
import androidx.core.content.ContextCompat
import kotlinx.coroutines.flow.update
import net.freehaven.tor.control.TorControlConnection
import org.torproject.jni.GeoipUtils
import org.torproject.jni.TorService
import java.io.File
import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit

/**
 * Das VPN: leitet den Verkehr aller Apps über hev-socks5-tunnel an Tor, das im selben Prozess
 * läuft (TorService aus tor-android). Die App selbst ist vom VPN ausgenommen, sonst würde Tor
 * seine eigenen Verbindungen in sich selbst schicken.
 *
 * Alles außer den Android-Aufrufen am Anfang und Ende läuft auf einem einzigen Arbeits-Thread.
 */
class KaskadeVpnService : VpnService() {
    companion object {
        const val ACTION_CONNECT = "io.github.ynb_apt.kaskade.CONNECT"
        const val ACTION_DISCONNECT = "io.github.ynb_apt.kaskade.DISCONNECT"
        const val ACTION_NEW_IDENTITY = "io.github.ynb_apt.kaskade.NEW_IDENTITY"
        const val ACTION_APPLY = "io.github.ynb_apt.kaskade.APPLY"
        private const val CHANNEL = "status"
        private const val NOTIFICATION_ID = 1
        private const val TAG = "kaskade"

        fun intent(context: Context, action: String): Intent =
            Intent(context, KaskadeVpnService::class.java).setAction(action)
    }

    private val worker = Executors.newSingleThreadScheduledExecutor()
    private val main = Handler(Looper.getMainLooper())
    private var poller: ScheduledFuture<*>? = null
    private var tun: ParcelFileDescriptor? = null
    private var socksPort = 0
    @Volatile
    private var running = false
    private var torConnection: ServiceConnection? = null

    @Volatile
    private var tor: TorService? = null

    /** Fingerprint → (IP, Land) der Relays, für die Länder der Pfad-Hops. */
    private val relayIndex = ConcurrentHashMap<String, Pair<String?, String?>>()
    private var relaysFetched = false
    private var lastNotification = ""

    /** Fürs Protokoll: wie oft Tor-Meldungen abonniert, schon einmal verbunden, zuletzt gemeldeter Pfad. */
    private var torEventsSet = 0

    /** Letzter Zählerstand des Tunnels, für die Datenrate. */
    private var lastRx = 0L
    private var lastTx = 0L
    private var lastAt = 0L
    private var wasReady = false
    private var lastPath = ""

    /** Fehler und Statuswechsel von TorService. */
    private val torEvents = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            when (intent.action) {
                TorService.ACTION_ERROR -> {
                    val text = getString(R.string.error_tor, intent.getStringExtra(Intent.EXTRA_TEXT) ?: "?")
                    EventLog.add(text)
                    VpnState.status.update { it.copy(error = text) }
                }
                TorService.ACTION_STATUS -> {
                    val s = intent.getStringExtra(TorService.EXTRA_STATUS)
                    // Tor hat sich beendet, obwohl das VPN noch steht: Der Tunnel bleibt und sperrt
                    // damit den Verkehr, bis neu verbunden wird.
                    if (running && (s == TorService.STATUS_STOPPING || s == TorService.STATUS_OFF) &&
                        VpnState.status.value.phase != Phase.Stopping
                    ) {
                        EventLog.add(getString(R.string.tor_stopped))
                        VpnState.status.update { it.copy(error = getString(R.string.tor_stopped)) }
                    }
                }
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        val filter = IntentFilter().apply {
            addAction(TorService.ACTION_ERROR)
            addAction(TorService.ACTION_STATUS)
        }
        // TorService schickt seine Meldungen gezielt an dieses Paket.
        ContextCompat.registerReceiver(this, torEvents, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_DISCONNECT -> {
                stop()
                return START_NOT_STICKY
            }
            ACTION_NEW_IDENTITY, ACTION_APPLY -> {
                if (!running) {
                    stopSelf(startId)
                    return START_NOT_STICKY
                }
                worker.execute { if (intent.action == ACTION_APPLY) applySelection() else newIdentity() }
            }
            // CONNECT, „Durchgehend aktives VPN“ (android.net.VpnService) oder Neustart durch Android.
            else -> start()
        }
        return START_STICKY
    }

    override fun onRevoke() {
        // Ein anderes VPN hat übernommen oder die Berechtigung wurde entzogen.
        EventLog.add(getString(R.string.log_revoked))
        stop()
    }

    override fun onDestroy() {
        unregisterReceiver(torEvents)
        if (running) {
            worker.execute { teardown() }
            torConnection?.let { quietly { unbindService(it) } }
            torConnection = null
            VpnState.status.value = Status()
        }
        worker.shutdown()
        super.onDestroy()
    }

    private fun start() {
        if (running) return
        running = true
        VpnState.status.value = Status(phase = Phase.Starting)
        EventLog.add(
            getString(
                R.string.log_start,
                packageManager.getPackageInfo(packageName, 0).versionName,
                TorService.VERSION_NAME,
                Build.VERSION.RELEASE,
                Build.VERSION.SDK_INT,
            ),
        )
        createChannel()
        goForeground()
        worker.execute {
            try {
                connect()
            } catch (e: Exception) {
                Log.e(TAG, "Start fehlgeschlagen", e)
                EventLog.add(getString(R.string.log_error, e.message ?: e.toString()))
                VpnState.status.update { it.copy(error = e.message ?: e.toString()) }
                teardown()
                main.post { finish(keepError = true) }
            }
        }
    }

    /** Läuft auf dem Arbeits-Thread. */
    private fun connect() {
        val store = Store(this)
        installGeoip(store)
        socksPort = freePort()
        val sel = store.selection
        writeTorrc(sel)
        EventLog.add(getString(R.string.log_countries, describe(sel)))

        val configure = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val fd = Builder()
            .setSession(getString(R.string.app_name))
            .setMtu(TorConfig.MTU)
            .addAddress(TorConfig.TUN_IPV4, 32)
            .addRoute("0.0.0.0", 0)
            // Auch IPv6 in den Tunnel, sonst ginge es an Tor vorbei.
            .addAddress(TorConfig.TUN_IPV6, 128)
            .addRoute("::", 0)
            .addDnsServer(TorConfig.MAPPED_DNS)
            .addDisallowedApplication(packageName)
            .setBlocking(false)
            .setMetered(false)
            .setConfigureIntent(configure)
            .establish()
            ?: throw IllegalStateException(getString(R.string.error_no_permission))
        tun = fd

        val conf = File(cacheDir, "tunnel.yml").apply { writeText(TorConfig.tunnel(socksPort)) }
        check(Tunnel.TProxyStartService(conf.absolutePath, fd.fd)) { "hev-socks5-tunnel startet nicht" }
        EventLog.add(getString(R.string.log_vpn_up, socksPort))

        main.post { bindTor() }
        relaysFetched = false
        torEventsSet = 0
        lastAt = 0L
        wasReady = false
        lastPath = ""
        poller = worker.scheduleWithFixedDelay(::poll, 1, 1, TimeUnit.SECONDS)
    }

    private fun bindTor() {
        if (!running || torConnection != null) return
        val conn = object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName?, binder: IBinder) {
                tor = (binder as TorService.LocalBinder).service
            }

            override fun onServiceDisconnected(name: ComponentName?) {
                tor = null
            }
        }
        torConnection = conn
        bindService(Intent(this, TorService::class.java), conn, BIND_AUTO_CREATE)
    }

    /** GeoIP-Dateien für die Länder-Codes in der torrc; neu nach einem Update von tor-android. */
    private fun installGeoip(store: Store) {
        if (store.geoipVersion != TorService.VERSION_NAME || !GeoipUtils.getGeoIPFile(this).exists()) {
            GeoipUtils.overwriteGeoIPFiles(this)
            store.geoipVersion = TorService.VERSION_NAME
        }
    }

    private fun writeTorrc(sel: Selection) {
        TorService.getTorrc(this).writeText(
            TorConfig.torrc(
                socksPort,
                GeoipUtils.getGeoIPFile(this).absolutePath,
                GeoipUtils.getGeoIP6File(this).absolutePath,
                sel,
            ),
        )
    }

    /** Länderwahl fürs Protokoll, so wie sie in der torrc steht. */
    private fun describe(sel: Selection): String =
        sel.torrc().trim().replace("\n", "; ").ifEmpty { getString(R.string.automatic) }

    private fun freePort(): Int = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).use { it.localPort }

    /** Jede Sekunde: Bootstrap, Pfad und Verkehr. Läuft auf dem Arbeits-Thread. */
    private fun poll() {
        val ctl = tor?.torControlConnection ?: return
        try {
            val boot = parseBootstrap(ctl.getInfo("status/bootstrap-phase"))
            subscribeTorLog(ctl)
            val ready = boot.progress >= 100
            if (ready && !wasReady) {
                wasReady = true
                EventLog.add(getString(R.string.status_connected))
            }
            if (ready && !relaysFetched) {
                relaysFetched = true
                fetchRelays(ctl)
            }
            val circuit = if (ready) currentCircuit(ctl) else emptyList()
            val path = circuit.joinToString(" → ") { "${(it.cc ?: "??").uppercase()} ${it.nick}" }
            if (path.isNotEmpty() && path != lastPath) {
                lastPath = path
                EventLog.add(getString(R.string.log_path, path))
            }
            val stats = Tunnel.TProxyGetStats()
            val tx = stats.getOrElse(1) { 0 }
            val rx = stats.getOrElse(3) { 0 }
            val now = System.nanoTime()
            val first = lastAt == 0L
            val rxRate = if (first) 0 else rate(lastRx, rx, now - lastAt)
            val txRate = if (first) 0 else rate(lastTx, tx, now - lastAt)
            lastRx = rx
            lastTx = tx
            lastAt = now
            VpnState.status.update {
                if (it.phase == Phase.Stopping) return@update it
                it.copy(
                    phase = if (ready) Phase.Connected else Phase.Starting,
                    bootstrap = boot.progress,
                    summary = boot.summary,
                    warning = boot.warning,
                    circuit = circuit,
                    tx = tx,
                    rx = rx,
                    rxRates = if (first) it.rxRates else it.rxRates.pushRate(rxRate),
                    txRates = if (first) it.txRates else it.txRates.pushRate(txRate),
                )
            }
            main.post { updateNotification() }
        } catch (e: IOException) {
            Log.w(TAG, "Abfrage an Tor fehlgeschlagen", e)
        }
    }

    /**
     * Tors Meldungen ins Protokoll holen. TorService setzt gleich nach der Anmeldung seine eigene
     * Liste (nur STATUS_CLIENT) und ersetzt damit eine frühere; deshalb eine Abfrage später noch einmal.
     * STATUS_CLIENT braucht TorService selbst, SETEVENTS ersetzt immer die ganze Liste.
     */
    private fun subscribeTorLog(ctl: TorControlConnection) {
        if (torEventsSet >= 2) return
        if (torEventsSet == 0) {
            ctl.addRawEventListener { keyword, data ->
                if (keyword == "NOTICE" || keyword == "WARN" || keyword == "ERR") EventLog.add("Tor [$keyword] $data")
            }
        }
        torEventsSet++
        ctl.setEvents(listOf("STATUS_CLIENT", "NOTICE", "WARN", "ERR"))
    }

    private fun currentCircuit(ctl: TorControlConnection): List<Hop> =
        pickCircuit(ctl.getInfo("circuit-status").orEmpty()).map { (fp, nick) ->
            val (ip, cc) = relayIndex.getOrPut(fp) {
                val ip = ipFromNs(runCatching { ctl.getInfo("ns/id/$fp") }.getOrNull())
                val cc = ip?.let { runCatching { ctl.getInfo("ip-to-country/$it") }.getOrNull() }
                ip to cc?.let(Countries::normalize)
            }
            Hop(fp, nick, cc, ip)
        }

    /** Liest den Konsens und zählt Relays pro Land (für die Länderauswahl). */
    private fun fetchRelays(ctl: TorControlConnection) {
        val parser = NsParser()
        ctl.getInfo("ns/all")?.lineSequence()?.forEach(parser::feed)
        if (parser.relays.isEmpty()) {
            relaysFetched = false
            return
        }
        val geo = HashMap<String, String?>()
        for (chunk in parser.relays.map { it.ip }.distinct().chunked(500)) {
            for ((k, v) in ctl.getInfo(chunk.map { "ip-to-country/$it" })) {
                geo[k.removePrefix("ip-to-country/")] = v
            }
        }
        for (r in parser.relays) relayIndex[r.fp] = r.ip to geo[r.ip]?.let(Countries::normalize)
        val stats = aggregate(parser.relays, geo)
        VpnState.relays.value = stats
        Store(this).saveRelays(stats)
    }

    /**
     * Neue Länderauswahl sofort übernehmen: ein SETCONF, dann alle Circuits für normalen Verkehr
     * schließen, damit neue Verbindungen die neue Auswahl nutzen (wie in der Desktop-Version).
     */
    private fun applySelection() {
        val ctl = tor?.torControlConnection ?: return
        val sel = Store(this).selection
        try {
            writeTorrc(sel)
            ctl.setConf(sel.setconf())
            for (id in generalCircuitIds(ctl.getInfo("circuit-status").orEmpty())) {
                // Kann schon zu sein, dann ist es auch gut.
                quietly { ctl.closeCircuit(id, false) }
            }
            ctl.signal("NEWNYM")
            EventLog.add(getString(R.string.log_countries, describe(sel)))
            VpnState.status.update { it.copy(circuit = emptyList(), error = null) }
        } catch (e: IOException) {
            val text = getString(R.string.error_tor, e.message ?: e.toString())
            EventLog.add(text)
            VpnState.status.update { it.copy(error = text) }
        }
    }

    private fun newIdentity() {
        val ctl = tor?.torControlConnection ?: return
        quietly {
            ctl.signal("NEWNYM")
            EventLog.add(getString(R.string.new_identity))
            VpnState.status.update { it.copy(circuit = emptyList()) }
        }
    }

    private fun stop() {
        if (!running) {
            finish(keepError = false)
            return
        }
        VpnState.status.update { it.copy(phase = Phase.Stopping) }
        worker.execute {
            teardown()
            main.post { finish(keepError = false) }
        }
    }

    /** Tunnel abbauen. Läuft auf dem Arbeits-Thread. */
    private fun teardown() {
        poller?.cancel(false)
        poller = null
        if (Tunnel.TProxyIsRunning()) Tunnel.TProxyStopService()
        quietly { tun?.close() }
        tun = null
    }

    /** Tor beenden (TorService endet mit der letzten Bindung) und den Dienst stoppen. */
    private fun finish(keepError: Boolean) {
        if (running) EventLog.add(getString(R.string.status_off))
        running = false
        torConnection?.let { quietly { unbindService(it) } }
        torConnection = null
        tor = null
        val error = VpnState.status.value.error
        VpnState.status.value = Status(error = if (keepError) error else null)
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun createChannel() {
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(
            NotificationChannel(CHANNEL, getString(R.string.notif_channel), NotificationManager.IMPORTANCE_LOW),
        )
    }

    private fun goForeground() {
        val n = notification(getString(R.string.status_starting_short))
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                startForeground(NOTIFICATION_ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
            } else {
                startForeground(NOTIFICATION_ID, n)
            }
        } catch (e: RuntimeException) {
            // Start im Hintergrund (z. B. als dauerhaftes VPN nach dem Booten): Das VPN läuft
            // trotzdem, Android hält einen aktiven VPN-Dienst ohnehin am Leben.
            Log.w(TAG, "Kein Vordergrund-Dienst möglich", e)
        }
    }

    private fun updateNotification() {
        if (!running) return
        val s = VpnState.status.value
        val text = when (s.phase) {
            Phase.Connected -> {
                val path = s.circuit.joinToString(" → ") { (it.cc ?: "??").uppercase() }
                if (path.isEmpty()) getString(R.string.status_connected) else "${getString(R.string.status_connected)} · $path"
            }
            else -> getString(R.string.status_starting, s.bootstrap)
        }
        if (text == lastNotification) return
        lastNotification = text
        getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, notification(text))
    }

    private fun notification(text: String): Notification {
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        fun action(label: Int, action: String, code: Int) = Notification.Action.Builder(
            null, getString(label),
            PendingIntent.getService(this, code, intent(this, action), PendingIntent.FLAG_IMMUTABLE),
        ).build()
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(getString(R.string.app_name))
            .setContentText(text)
            .setContentIntent(open)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .addAction(action(R.string.disconnect, ACTION_DISCONNECT, 1))
            .addAction(action(R.string.new_identity, ACTION_NEW_IDENTITY, 2))
            .build()
    }
}
