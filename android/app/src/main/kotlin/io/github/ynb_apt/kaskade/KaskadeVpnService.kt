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
import android.net.ConnectivityManager
import android.net.VpnService
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.os.Process
import android.os.SystemClock
import android.service.quicksettings.TileService
import android.system.OsConstants
import android.util.Log
import androidx.core.content.ContextCompat
import IPtProxy.Controller
import IPtProxy.IPtProxy
import IPtProxy.OnTransportEvents
import kotlinx.coroutines.flow.update
import net.freehaven.tor.control.TorControlConnection
import org.torproject.jni.GeoipUtils
import org.torproject.jni.TorService
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.ServerSocket
import java.net.URL
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit

/**
 * Das VPN: leitet den Verkehr aller Apps über hev-socks5-tunnel an Tor, das im selben Prozess
 * läuft (TorService aus tor-android). Die App selbst ist vom VPN ausgenommen, sonst würde Tor
 * seine eigenen Verbindungen in sich selbst schicken. Mit WireGuard gehen Tors Verbindungen über
 * wgsocks ([WgSocks]), das als Kindprozess ebenfalls außerhalb des VPN läuft.
 *
 * Alles außer den Android-Aufrufen am Anfang und Ende läuft auf einem einzigen Arbeits-Thread.
 */
class KaskadeVpnService : VpnService() {
    companion object {
        const val ACTION_CONNECT = "io.github.ynb_apt.kaskade.CONNECT"
        const val ACTION_DISCONNECT = "io.github.ynb_apt.kaskade.DISCONNECT"
        const val ACTION_NEW_IDENTITY = "io.github.ynb_apt.kaskade.NEW_IDENTITY"
        const val ACTION_APPLY = "io.github.ynb_apt.kaskade.APPLY"

        /** App-Regeln geändert: VPN-Schnittstelle neu aufbauen, Tor läuft weiter. */
        const val ACTION_APPLY_APPS = "io.github.ynb_apt.kaskade.APPLY_APPS"
        private const val CHANNEL = "status"
        private const val NOTIFICATION_ID = 1
        private const val TAG = "kaskade"

        /** So lange darf der erste WireGuard-Handshake dauern (boringtun versucht es alle 5 s). */
        private const val WG_HANDSHAKE_MS = 15_000L

        /** Mit Exit-Ländern für einzelne Apps: so alt darf die Liste der Relays höchstens sein. */
        private const val RELAYS_MAX_AGE_MS = 3 * 3_600_000L

        fun intent(context: Context, action: String): Intent =
            Intent(context, KaskadeVpnService::class.java).setAction(action)
    }

    private val worker = Executors.newSingleThreadScheduledExecutor()
    private val main = Handler(Looper.getMainLooper())
    private var poller: ScheduledFuture<*>? = null
    private var tun: ParcelFileDescriptor? = null
    private var socksPort = 0

    /** Tors HTTP-Tunnel-Port: nur für die Exit-Prüfung, die App selbst läuft nicht durchs VPN. */
    private var httpPort = 0

    /** Bridge-Transporte (IPtProxy); gestartet werden nur die, die eine Bridge-Zeile braucht. */
    private var pt: Controller? = null

    /** Laufende Transporte und der Proxy, mit dem sie gestartet sind ("" = direkt ins Netz). */
    private val ptStarted = mutableMapOf<String, String>()

    /** Bridges, mit denen Tor gerade läuft (für das Protokoll und SETCONF). */
    private var bridgeLines: List<String> = emptyList()

    /** WireGuard vor Tor: wgsocks und die Config, mit der es läuft. */
    @Volatile
    private var wg: WgSocks? = null
    private var wgText: String? = null
    private var wgConf: WgConf? = null
    private var wgRestartAt = 0L

    /** Tor gerade ohne Netz (DisableNetwork), weil WireGuard gewechselt wird oder nicht startet. */
    private var torNetworkOff = false
    private var exitCheckPending: ScheduledFuture<*>? = null
    @Volatile
    private var running = false
    private var torConnection: ServiceConnection? = null

    @Volatile
    private var tor: TorService? = null

    /** Fingerprint → (IP, Land) der Relays, für die Länder der Pfad-Hops. */
    private val relayIndex = ConcurrentHashMap<String, Pair<String?, String?>>()
    private var relaysFetched = false

    /** Exit-Länder für einzelne Apps; beides null ohne Regeln, dann verbindet hev ohne zu fragen. */
    private var appExits: AppExits? = null
    private var exitServer: AppExitServer? = null

    /** Alle Exits nach Land aus Tors letztem Konsens und wann er gelesen wurde. */
    private var exitRelays: Map<String, List<ExitRelay>>? = null
    private var relaysAt = 0L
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

    /** Eine App wurde installiert: Neu installiert hat sie eine andere UID als vorher. */
    private val packageEvents = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (running) worker.execute { refreshAppExits(Store(this@KaskadeVpnService)) }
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
        val packages = IntentFilter(Intent.ACTION_PACKAGE_ADDED).apply { addDataScheme("package") }
        ContextCompat.registerReceiver(this, packageEvents, packages, ContextCompat.RECEIVER_NOT_EXPORTED)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_DISCONNECT -> {
                stop()
                return START_NOT_STICKY
            }
            ACTION_NEW_IDENTITY, ACTION_APPLY, ACTION_APPLY_APPS -> {
                if (!running) {
                    stopSelf(startId)
                    return START_NOT_STICKY
                }
                worker.execute {
                    when (intent.action) {
                        ACTION_APPLY -> applySelection()
                        ACTION_APPLY_APPS -> rebuildTunnel()
                        else -> newIdentity()
                    }
                }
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
        unregisterReceiver(packageEvents)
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
        refreshTile()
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
        httpPort = freePort()
        val sel = store.selection
        bridgeLines = bridgesFor(store)
        torNetworkOff = false
        // Erst WireGuard: Ohne Handshake starten weder Transporte noch Tor, damit nie etwas direkt
        // ins Netz geht.
        store.activeWireguard?.let(::startWireguard)
        writeTorrc(sel, bridgeLines, transportPorts(bridgeLines, torProxy()))
        logCountries(sel)
        if (bridgeLines.isNotEmpty()) EventLog.add(getString(R.string.log_bridges, describeBridges(store.bridgeMode)))

        exitRelays = null
        tun = establish(store.appRules)
        setupAppExits(store)
        startTunnel(tun!!)
        VpnState.alwaysOn = isAlwaysOn
        VpnState.lockdown = isLockdownEnabled
        EventLog.add(getString(R.string.log_vpn_up, socksPort))

        main.post { bindTor() }
        relaysFetched = false
        torEventsSet = 0
        lastAt = 0L
        wasReady = false
        lastPath = ""
        poller = worker.scheduleWithFixedDelay(::poll, 1, 1, TimeUnit.SECONDS)
    }

    /** Die VPN-Schnittstelle nach den App-Regeln; die App selbst bleibt immer draußen. */
    private fun establish(rules: AppRules): ParcelFileDescriptor {
        val configure = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val b = Builder()
            .setSession(getString(R.string.app_name))
            .setMtu(TorConfig.MTU)
            .addAddress(TorConfig.TUN_IPV4, 32)
            .addRoute("0.0.0.0", 0)
            // Auch IPv6 in den Tunnel, sonst ginge es an Tor vorbei.
            .addAddress(TorConfig.TUN_IPV6, 128)
            .addRoute("::", 0)
            .addDnsServer(TorConfig.MAPPED_DNS)
            .setBlocking(false)
            .setMetered(false)
            .setConfigureIntent(configure)
        // Erlaubte und ausgenommene Apps lassen sich nicht mischen. Bei „nur diese“ ist die App
        // selbst ohnehin draußen, sonst wird sie ausdrücklich ausgenommen.
        val installed = rules.packages.filter { installed(it) }
        when (rules.copy(packages = installed.toSet()).effective) {
            AppMode.Only -> installed.forEach { b.addAllowedApplication(it) }
            AppMode.Exclude -> (installed + packageName).distinct().forEach { b.addDisallowedApplication(it) }
            AppMode.All -> b.addDisallowedApplication(packageName)
        }
        if (rules.effective != AppMode.All) EventLog.add(getString(R.string.log_apps, describeApps(rules, installed.size)))
        return b.establish() ?: throw IllegalStateException(getString(R.string.error_no_permission))
    }

    private fun installed(pkg: String): Boolean =
        pkg != packageName && runCatching { packageManager.getPackageInfo(pkg, 0) }.isSuccess

    private fun describeApps(rules: AppRules, n: Int): String = resources.getQuantityString(
        if (rules.mode == AppMode.Only) R.plurals.apps_only else R.plurals.apps_excluded, n, n,
    )

    private fun startTunnel(fd: ParcelFileDescriptor) {
        val conf = File(cacheDir, "tunnel.yml").apply {
            writeText(TorConfig.tunnel(socksPort, exitServer?.let { it.port to it.secret }))
        }
        check(Tunnel.TProxyStartService(conf.absolutePath, fd.fd)) { "hev-socks5-tunnel startet nicht" }
    }

    /**
     * Neue App-Regeln: neue Schnittstelle aufbauen, den Tunnel darauf umsetzen, dann die alte
     * schließen. Tor läuft dabei weiter. Läuft auf dem Arbeits-Thread.
     */
    private fun rebuildTunnel() {
        val old = tun ?: return
        try {
            val store = Store(this)
            val fd = establish(store.appRules)
            if (Tunnel.TProxyIsRunning()) Tunnel.TProxyStopService()
            setupAppExits(store)
            startTunnel(fd)
            tun = fd
            quietly { old.close() }
            lastAt = 0L
        } catch (e: Exception) {
            val text = getString(R.string.log_error, e.message ?: e.toString())
            EventLog.add(text)
            VpnState.status.update { it.copy(error = text) }
        }
    }

    /** Exit-Länder für einzelne Apps einrichten oder abschalten; danach muss hev neu starten. */
    private fun setupAppExits(store: Store) {
        val rules = store.exitRules
        if (rules.isEmpty) {
            stopAppExits()
            return
        }
        if (appExits == null) {
            val clock = SystemClock::elapsedRealtime
            val exits = AppExits(ExitPool(exitTor, clock = clock), ::ownerOf, clock, ::logRefusal)
            exitRelays?.let(exits.pool::setRelays)
            appExits = exits
            exitServer = AppExitServer(exits::target)
        }
        refreshAppExits(store)
        EventLog.add(resources.getQuantityString(R.plurals.log_app_exits, rules.byPackage.size, rules.byPackage.size))
    }

    /** Welche UID über welches Land geht, nach den Regeln und den gesperrten Ländern. */
    private fun refreshAppExits(store: Store) {
        val exits = appExits ?: return
        exits.countries = store.exitRules.effective(store.selection).mapNotNull { (pkg, cc) ->
            runCatching { packageManager.getPackageUid(pkg, 0) }.getOrNull()?.let { it to cc }
        }.toMap()
    }

    private fun stopAppExits() {
        exitServer?.close()
        exitServer = null
        appExits = null
    }

    private val exitTor = object : ExitPool.Tor {
        override fun policy(fp: String): String? =
            runCatching { tor?.torControlConnection?.getInfo("md/id/$fp") }.getOrNull()
                ?.lineSequence()?.firstOrNull { it.startsWith("p ") }?.removePrefix("p ")

        override fun map(entries: List<String>) {
            val ctl = tor?.torControlConnection ?: throw IOException("Tor läuft nicht")
            ctl.setConf(entries.map { "MapAddress $it" })
        }

        override fun chosen(cc: String, fp: String) = EventLog.add(
            getString(R.string.log_exit_app, cc.uppercase(), relayIndex[fp]?.first ?: "?"),
            report = getString(R.string.log_exit_app, "…", "…"),
        )
    }

    /** UID der App hinter einer Verbindung im Tunnel; Android sagt sie nur dem laufenden VPN. */
    private fun ownerOf(c: NewConnection): Int? = runCatching {
        getSystemService(ConnectivityManager::class.java).getConnectionOwnerUid(OsConstants.IPPROTO_TCP, c.local, c.remote)
    }.getOrNull()?.takeIf { it != Process.INVALID_UID }

    private fun logRefusal(r: AppExits.Refusal) = when (r) {
        AppExits.Refusal.UnknownApp -> EventLog.add(getString(R.string.log_exit_unknown_app))
        AppExits.Refusal.NotReady -> EventLog.add(getString(R.string.log_exit_not_ready))
        AppExits.Refusal.Ipv6 -> EventLog.add(getString(R.string.log_exit_ipv6))
        is AppExits.Refusal.NoExit -> EventLog.add(
            getString(R.string.log_exit_none, r.cc.uppercase(), r.port),
            report = getString(R.string.log_exit_none, "…", r.port),
        )
    }

    /** Bridge-Zeilen nach der Einstellung; unbekannte Transporte ergeben einen Fehler. */
    private fun bridgesFor(store: Store): List<String> {
        val lines = Bridges.lines(store.bridgeMode, store.customBridges)
        if (store.bridgeMode == BridgeMode.Custom && lines.isEmpty()) {
            throw IllegalStateException(getString(R.string.error_no_bridges))
        }
        val bad = Bridges.unsupported(lines)
        if (bad.isNotEmpty()) throw IllegalStateException(getString(R.string.error_transport, bad.joinToString(", ")))
        return lines
    }

    private fun describeBridges(mode: BridgeMode): String =
        if (mode == BridgeMode.Custom) resources.getQuantityString(R.plurals.bridges_custom, bridgeLines.size, bridgeLines.size) else mode.key

    /**
     * Startet die nötigen Transporte in IPtProxy und liefert die lokalen Ports für Tor. Mit
     * WireGuard ([proxy]) gehen sie durch dessen Tunnel; wer noch auf einem anderen Weg läuft,
     * startet neu.
     */
    private fun transportPorts(lines: List<String>, proxy: TorConfig.Proxy?): Map<String, Long> {
        val ports = mutableMapOf<String, Long>()
        if (proxy != null && lines.any { Bridges.transportOf(it) == null }) ports[Bridges.TUNNEL] = proxy.port.toLong()
        val needed = Bridges.transports(lines)
        if (needed.isEmpty()) return ports
        val c = pt ?: IPtProxy.newController(
            File(filesDir, "pt").apply { mkdirs() }.absolutePath, false, false, "WARN", ptEvents,
        ).also { pt = it }
        // Snowflake liest seine Parameter auch aus der Bridge-Zeile; als Vorgabe trotzdem setzen.
        lines.firstOrNull { Bridges.transportOf(it) == "snowflake" }?.let { line ->
            val args = line.split(Regex("\\s+")).mapNotNull { it.split('=', limit = 2).takeIf { kv -> kv.size == 2 } }
                .associate { (k, v) -> k to v }
            args["url"]?.let { c.snowflakeBrokerUrl = it }
            (args["fronts"] ?: args["front"])?.let { c.snowflakeFrontDomains = it }
            args["ice"]?.let { c.snowflakeIceServers = it }
        }
        for (t in needed) {
            // Snowflake lehnt hier einen Proxy ab, er steht in der Bridge-Zeile.
            val via = if (proxy == null || t == "snowflake") "" else proxy.url
            if (ptStarted[t] != via) {
                if (ptStarted.remove(t) != null) c.stop(t)
                c.start(t, via)
                ptStarted[t] = via
            }
            ports[t] = c.port(t)
        }
        return ports
    }

    private val ptEvents = object : OnTransportEvents {
        override fun connected(transport: String) {}

        override fun error(transport: String, e: Exception) {
            EventLog.add(getString(R.string.log_transport_error, transport, e.message ?: e.toString()))
        }

        /** Kommt nach jeder beendeten Verbindung zu einer Bridge; der Transport läuft weiter. */
        override fun stopped(transport: String, e: Exception?) {
            if (e != null) EventLog.add(getString(R.string.log_transport_error, transport, e.message ?: e.toString()))
        }
    }

    /** wgsocks starten und auf den ersten Handshake warten; wirft mit einer Meldung für die Anzeige. */
    private fun startWireguard(text: String) {
        val conf = try {
            WireGuard.parse(text)
        } catch (e: WgConfException) {
            throw IllegalStateException(e.describe(this))
        }
        val exe = File(applicationInfo.nativeLibraryDir, WireGuard.EXE)
        if (!exe.exists()) throw IllegalStateException(getString(R.string.error_wg_missing))
        EventLog.add(getString(R.string.log_wg_start, conf.endpoint))
        VpnState.status.update { it.copy(summary = getString(R.string.wg_connecting)) }
        val w = WgSocks(exe, File(filesDir, WireGuard.FILE), ::onWireguardEvent)
        val ms = try {
            w.start(WG_HANDSHAKE_MS)
        } catch (e: WgSocks.NoHandshake) {
            w.stop()
            throw IllegalStateException(getString(R.string.error_wg_handshake, conf.endpoint))
        } catch (e: IOException) {
            w.stop()
            throw IllegalStateException(getString(R.string.error_wg_start, e.message ?: e.toString()))
        }
        EventLog.add(getString(R.string.log_wg_up, conf.endpoint, ms, w.port))
        wg = w
        wgText = text
        wgConf = conf
    }

    private fun stopWireguard() {
        wg?.stop()
        wg = null
        wgText = null
        wgConf = null
    }

    /** Meldungen von wgsocks nach dem Start; kommen auf dessen Lese-Thread. */
    private fun onWireguardEvent(e: WgSocks.Event) {
        when (e) {
            WgSocks.Event.Handshake -> EventLog.add(getString(R.string.log_wg_back))
            WgSocks.Event.Expired -> EventLog.add(getString(R.string.log_wg_expired))
            is WgSocks.Event.Error -> EventLog.add("wgsocks: ${e.text}")
            is WgSocks.Event.Output -> EventLog.add("wgsocks: ${e.line}")
            is WgSocks.Event.Exited -> if (running) EventLog.add(getString(R.string.log_wg_exited, e.code))
            is WgSocks.Event.Listen -> Unit
        }
    }

    /** Proxy für Tor, solange WireGuard läuft. */
    private fun torProxy(): TorConfig.Proxy? {
        val w = wg ?: return null
        val c = wgConf ?: return null
        return TorConfig.Proxy(w.port, w.user, w.password, c.ipv4, c.ipv6)
    }

    /** Transporte beenden, außer denen in [keep]. */
    private fun stopTransports(keep: Set<String> = emptySet()) {
        val c = pt ?: return
        for (t in ptStarted.keys - keep) {
            quietly { c.stop(t) }
            ptStarted -= t
        }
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

    /** [lines] sind die Bridges, wie sie eingestellt sind, [ports] die ihrer Transporte. */
    private fun writeTorrc(sel: Selection, lines: List<String>, ports: Map<String, Long>) {
        TorService.getTorrc(this).writeText(
            TorConfig.torrc(
                socksPort,
                httpPort,
                GeoipUtils.getGeoIPFile(this).absolutePath,
                GeoipUtils.getGeoIP6File(this).absolutePath,
                sel,
                Bridges.torrc(Bridges.viaTunnel(lines, torProxy()), ports),
                torProxy().takeIf { lines.isEmpty() },
            ),
        )
    }

    /** Länderwahl fürs Protokoll, so wie sie in der torrc steht. */
    private fun describe(sel: Selection): String =
        sel.torrc(bridges = bridgeLines.isNotEmpty()).trim().replace("\n", "; ").ifEmpty { getString(R.string.automatic) }

    /** Im Diagnosebericht stehen Länder nur als Zahl. */
    private fun logCountries(sel: Selection) = EventLog.add(
        getString(R.string.log_countries, describe(sel)),
        report = getString(R.string.log_countries, "${sel.entry.size}/${sel.middle.size}/${sel.exit.size}, ✗ ${sel.exclude.size}"),
    )

    private fun freePort(): Int = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).use { it.localPort }

    /** Jede Sekunde: Bootstrap, Pfad und Verkehr. Läuft auf dem Arbeits-Thread. */
    private fun poll() {
        // wgsocks abgestürzt: wieder starten (Tor kommt so lange nicht ins Netz, nie direkt).
        wg?.let { w ->
            val now = System.currentTimeMillis()
            if (running && !w.alive && now >= wgRestartAt) {
                wgRestartAt = now + 5_000
                EventLog.add(getString(R.string.log_wg_restart))
                try {
                    w.restart()
                } catch (e: IOException) {
                    EventLog.add(getString(R.string.error_wg_start, e.message ?: e.toString()))
                }
            }
        }
        val ctl = tor?.torControlConnection ?: return
        try {
            val boot = parseBootstrap(ctl.getInfo("status/bootstrap-phase"))
            subscribeTorLog(ctl)
            val ready = boot.progress >= 100
            if (ready && !wasReady) {
                wasReady = true
                EventLog.add(getString(R.string.status_connected))
                scheduleExitCheck(0)
                main.post { refreshTile() }
            }
            if (ready && (!relaysFetched || appExits != null && SystemClock.elapsedRealtime() - relaysAt > RELAYS_MAX_AGE_MS)) {
                relaysFetched = true
                fetchRelays(ctl)
            }
            val circuit = if (ready) currentCircuit(ctl) else emptyList()
            val path = circuit.joinToString(" → ") { "${(it.cc ?: "??").uppercase()} ${it.nick}" }
            if (path.isNotEmpty() && path != lastPath) {
                lastPath = path
                EventLog.add(getString(R.string.log_path, path), report = getString(R.string.log_path, "…"))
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

    private fun currentCircuit(ctl: TorControlConnection): List<Hop> {
        val status = ctl.getInfo("circuit-status").orEmpty()
        val pool = appExits?.pool
        pool?.circuits(status)
        return pickCircuit(status, skip = pool?.fingerprints.orEmpty()).map { (fp, nick) ->
            val (ip, cc) = relayIndex.getOrPut(fp) {
                val ip = ipFromNs(runCatching { ctl.getInfo("ns/id/$fp") }.getOrNull())
                val cc = ip?.let { runCatching { ctl.getInfo("ip-to-country/$it") }.getOrNull() }
                ip to cc?.let(Countries::normalize)
            }
            Hop(fp, nick, cc, ip)
        }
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
        relaysAt = SystemClock.elapsedRealtime()
        exitRelays = exitsByCountry(parser.relays, geo).also { appExits?.pool?.setRelays(it) }
        val stats = aggregate(parser.relays, geo)
        VpnState.relays.value = stats
        Store(this).saveRelays(stats)
    }

    /**
     * Neue Länderauswahl und Bridges sofort übernehmen: ein SETCONF, dann alle Circuits für
     * normalen Verkehr schließen, damit neue Verbindungen die neue Auswahl nutzen (wie in der
     * Desktop-Version).
     */
    private fun applySelection() {
        val ctl = tor?.torControlConnection ?: return
        val store = Store(this)
        val sel = store.selection
        try {
            val lines = bridgesFor(store)
            val wgWanted = store.activeWireguard
            val wgChanged = wgWanted != wgText || torNetworkOff
            if (wgChanged) {
                // Erst alle Verbindungen trennen, auch die der Transporte: Keine bleibt am neuen Weg
                // vorbei offen, und startet WireGuard nicht, bleibt Tor ohne Netz statt direkt zu
                // verbinden.
                ctl.setConf(listOf("DisableNetwork 1"))
                torNetworkOff = true
                stopTransports()
                stopWireguard()
                if (wgWanted != null) startWireguard(wgWanted) else EventLog.add(getString(R.string.log_wg_off))
            }
            val bridgesChanged = lines != bridgeLines
            val proxy = torProxy()
            val ports = transportPorts(lines, proxy)
            writeTorrc(sel, lines, ports)
            // Hinter WireGuard hat Tor entweder einen Proxy oder Transporte. Alles in einem SETCONF,
            // damit es dazwischen nie ohne beides ist und direkt verbindet.
            val wiring = if (bridgesChanged || wgChanged) {
                Bridges.setconf(Bridges.viaTunnel(lines, proxy), ports) +
                    TorConfig.proxySetconf(proxy.takeIf { lines.isEmpty() }) + "DisableNetwork 0"
            } else {
                emptyList()
            }
            ctl.setConf(sel.setconf(bridges = lines.isNotEmpty()) + wiring)
            torNetworkOff = false
            bridgeLines = lines
            stopTransports(keep = Bridges.transports(lines))
            refreshAppExits(store)
            appExits?.pool?.rotate()
            for (id in generalCircuitIds(ctl.getInfo("circuit-status").orEmpty())) {
                // Kann schon zu sein, dann ist es auch gut.
                quietly { ctl.closeCircuit(id, false) }
            }
            ctl.signal("NEWNYM")
            logCountries(sel)
            if (bridgesChanged) {
                EventLog.add(
                    if (lines.isEmpty()) getString(R.string.log_bridges_off) else getString(R.string.log_bridges, describeBridges(store.bridgeMode)),
                )
            }
            VpnState.status.update { it.copy(circuit = emptyList(), error = null, exitCheck = null) }
            scheduleExitCheck(4)
        } catch (e: IllegalStateException) {
            EventLog.add(e.message.orEmpty())
            VpnState.status.update { it.copy(error = e.message) }
        } catch (e: IOException) {
            val text = getString(R.string.error_tor, e.message ?: e.toString())
            EventLog.add(text)
            VpnState.status.update { it.copy(error = text) }
        } catch (e: Exception) {
            // Z. B. IPtProxy (wirft java.lang.Exception): Der Executor würde sie sonst verschlucken.
            Log.e(TAG, "Übernehmen fehlgeschlagen", e)
            val text = getString(R.string.log_error, e.message ?: e.toString())
            EventLog.add(text)
            VpnState.status.update { it.copy(error = text) }
        }
    }

    private fun newIdentity() {
        val ctl = tor?.torControlConnection ?: return
        quietly {
            appExits?.pool?.rotate()
            ctl.signal("NEWNYM")
            EventLog.add(getString(R.string.new_identity))
            VpnState.status.update { it.copy(circuit = emptyList(), exitCheck = null) }
            scheduleExitCheck(4)
        }
    }

    /** Exit prüfen, nach [delay] Sekunden, damit neue Circuits stehen. Ersetzt eine geplante Prüfung. */
    private fun scheduleExitCheck(delay: Long) {
        exitCheckPending?.cancel(false)
        exitCheckPending = worker.schedule(::checkExit, delay, TimeUnit.SECONDS)
    }

    /**
     * Wie in der Desktop-Version: check.torproject.org fragen (über Tors HTTP-Tunnel-Port, also
     * auch der Name wird erst am Exit aufgelöst), dann das Land der Exit-IP aus Tors GeoIP.
     * Läuft auf dem Arbeits-Thread.
     */
    private fun checkExit() {
        if (!running || httpPort == 0) return
        val result = try {
            val conn = URL(ExitChecks.URL).openConnection(
                Proxy(Proxy.Type.HTTP, InetSocketAddress(InetAddress.getByName("127.0.0.1"), httpPort)),
            ) as HttpURLConnection
            conn.connectTimeout = 30_000
            conn.readTimeout = 30_000
            conn.useCaches = false
            val body = try {
                conn.inputStream.bufferedReader().use { it.readText().take(4096) }
            } finally {
                conn.disconnect()
            }
            val (isTor, ip) = ExitChecks.parse(body) ?: throw IOException("?")
            val cc = ip?.let { runCatching { tor?.torControlConnection?.getInfo("ip-to-country/$it") }.getOrNull() }
                ?.let(Countries::normalize)
            ExitCheck(ExitChecks.judge(Store(this).selection, isTor, cc), ip, cc)
        } catch (e: IOException) {
            ExitCheck(Verdict.Failed)
        }
        if (!running) return
        val where = result.cc?.let { Countries.name(it, textLocale()) } ?: "??"
        EventLog.add(describeCheck(result.verdict, result.ip ?: "?", where), report = describeCheck(result.verdict, "…", "…"))
        VpnState.status.update { it.copy(exitCheck = result) }
    }

    private fun describeCheck(v: Verdict, ip: String, where: String): String = when (v) {
        Verdict.Match -> getString(R.string.check_match, ip, where)
        Verdict.Mismatch -> getString(R.string.check_mismatch, ip, where)
        Verdict.Excluded -> getString(R.string.check_excluded, ip, where)
        Verdict.NotTor -> getString(R.string.check_not_tor)
        Verdict.Failed -> getString(R.string.check_failed)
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
        exitCheckPending?.cancel(false)
        exitCheckPending = null
        stopTransports()
        stopWireguard()
        torNetworkOff = false
        if (Tunnel.TProxyIsRunning()) Tunnel.TProxyStopService()
        stopAppExits()
        quietly { tun?.close() }
        tun = null
        VpnState.alwaysOn = null
        VpnState.lockdown = null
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
        refreshTile()
    }

    /** Die Schnellkachel neu zeichnen lassen. */
    private fun refreshTile() {
        quietly { TileService.requestListeningState(this, ComponentName(this, KaskadeTileService::class.java)) }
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
