package io.github.ynb_apt.kaskade

import android.content.Context
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.security.SecureRandom
import java.util.Base64
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

/** Was die App aus einer WireGuard-Config zeigt und braucht; den Rest liest wgsocks selbst. */
data class WgConf(
    /** Server, wie in der Config: `203.0.113.7:51820` oder `de.example.net:51820`. */
    val endpoint: String,
    /** Adressen im Tunnel, z. B. `10.2.0.2/32`. */
    val addresses: List<String>,
) {
    val host: String get() = endpoint.substringBeforeLast(':').removePrefix("[").removeSuffix("]")
    val ipv4: Boolean get() = addresses.any { ':' !in it }
    val ipv6: Boolean get() = addresses.any { ':' in it }
}

/** Warum eine Config nicht passt; [WgConfException.detail] nennt den Schlüssel oder die Zahl. */
enum class WgProblem { Missing, BadKey, BadValue, BadLine, Peers, Amnezia }

class WgConfException(val problem: WgProblem, val detail: String = "") : Exception("$problem $detail") {
    /** Die Meldung in der Sprache der App. */
    fun describe(context: Context): String = when (problem) {
        WgProblem.Missing -> context.getString(R.string.wg_err_missing, detail)
        WgProblem.BadKey -> context.getString(R.string.wg_err_key, detail)
        WgProblem.BadValue -> context.getString(R.string.wg_err_value, detail)
        WgProblem.BadLine -> context.getString(R.string.wg_err_line, detail.toIntOrNull() ?: 0)
        WgProblem.Peers -> context.getString(R.string.wg_err_peers, detail.toIntOrNull() ?: 0)
        WgProblem.Amnezia -> context.getString(R.string.wg_err_amnezia)
    }
}

/**
 * WireGuard-Configs im Format von wg-quick, wie sie Proton VPN, Mullvad und andere anbieten.
 * Die App prüft beim Import so streng wie wgsocks (android/wgsocks/src/conf.rs), damit Fehler
 * gleich beim Import auffallen und nicht erst beim Verbinden.
 */
object WireGuard {
    /** Die importierte Config im privaten Speicher der App (nie in Sicherungen, siehe Manifest). */
    const val FILE = "wireguard.conf"

    /** wgsocks liegt als Bibliothek in der APK, damit Android es mit ausliefert und entpackt. */
    const val EXE = "libwgsocks.so"

    /** Größer ist keine WireGuard-Config. */
    const val MAX_SIZE = 64 * 1024

    private val AMNEZIA = setOf("jc", "jmin", "jmax", "s1", "s2", "s3", "s4", "h1", "h2", "h3", "h4", "i1", "i2", "i3", "i4", "i5")

    fun parse(text: String): WgConf {
        var section = ""
        var interfaces = 0
        var peers = 0
        val found = mutableSetOf<String>()
        val addresses = mutableListOf<String>()
        var endpoint: String? = null
        // Unter Windows gespeicherte Configs beginnen manchmal mit einer BOM.
        for ((i, raw) in text.removePrefix("\uFEFF").lineSequence().withIndex()) {
            val line = raw.substringBefore('#').trim()
            if (line.isEmpty()) continue
            if (line.startsWith("[") && line.endsWith("]")) {
                section = line.substring(1, line.length - 1).trim().lowercase()
                if (section == "interface") interfaces++
                if (section == "peer") peers++
                continue
            }
            val eq = line.indexOf('=')
            if (eq < 0) {
                // Vor dem ersten Abschnitt: gar keine Config, sonst eine kaputte Zeile.
                if (section.isEmpty()) throw WgConfException(WgProblem.Missing, "[Interface]")
                // Nur die Nummer: In der Zeile kann ein Stück eines Schlüssels stehen, und der Fehler landet im Protokoll.
                throw WgConfException(WgProblem.BadLine, "${i + 1}")
            }
            val key = line.substring(0, eq).trim().lowercase()
            val value = line.substring(eq + 1).trim()
            when (section to key) {
                "interface" to "privatekey" -> key(value, "PrivateKey")
                "interface" to "address" -> value.split(',').map { it.trim() }.filter { it.isNotEmpty() }.forEach {
                    addresses += address(it) ?: throw WgConfException(WgProblem.BadValue, "Address")
                }
                "interface" to "mtu" -> if (value.toIntOrNull() !in 576..9000) throw WgConfException(WgProblem.BadValue, "MTU")
                "peer" to "publickey" -> key(value, "PublicKey")
                "peer" to "presharedkey" -> key(value, "PresharedKey")
                "peer" to "endpoint" -> endpoint = endpoint(value) ?: throw WgConfException(WgProblem.BadValue, "Endpoint")
                "peer" to "persistentkeepalive" ->
                    if (!value.equals("off", ignoreCase = true) && value.toIntOrNull() !in 0..65535) {
                        throw WgConfException(WgProblem.BadValue, "PersistentKeepalive")
                    }
                else -> if (section == "interface" && key in AMNEZIA) throw WgConfException(WgProblem.Amnezia)
            }
            found += "$section.$key"
        }
        if (interfaces == 0) throw WgConfException(WgProblem.Missing, "[Interface]")
        if (peers != 1) throw WgConfException(WgProblem.Peers, peers.toString())
        for ((k, name) in listOf("interface.privatekey" to "PrivateKey", "peer.publickey" to "PublicKey")) {
            if (k !in found) throw WgConfException(WgProblem.Missing, name)
        }
        if (addresses.isEmpty()) throw WgConfException(WgProblem.Missing, "Address")
        return WgConf(endpoint ?: throw WgConfException(WgProblem.Missing, "Endpoint"), addresses)
    }

    private fun key(value: String, name: String) {
        val bytes = try {
            Base64.getDecoder().decode(value)
        } catch (_: IllegalArgumentException) {
            null
        }
        if (bytes?.size != 32) throw WgConfException(WgProblem.BadKey, name)
    }

    /** `10.2.0.2/32` oder `fd00::2/128`, die Präfixlänge darf fehlen. */
    private fun address(v: String): String? {
        val ip = v.substringBefore('/').trim()
        val v6 = ':' in ip
        val ok = if (v6) {
            ip.all { it.isDigit() || it in 'a'..'f' || it in 'A'..'F' || it == ':' || it == '.' } && ip.count { it == ':' } >= 2
        } else {
            ip.split('.').let { p -> p.size == 4 && p.all { it.length in 1..3 && it.all(Char::isDigit) && it.toInt() <= 255 } }
        }
        if (!ok) return null
        if ('/' !in v) return v.trim()
        val prefix = v.substringAfter('/').trim().toIntOrNull() ?: return null
        return if (prefix in 0..(if (v6) 128 else 32)) "$ip/$prefix" else null
    }

    /** `host:port` oder `[2001:db8::1]:port`. */
    private fun endpoint(v: String): String? {
        val colon = v.lastIndexOf(':')
        if (colon <= 0) return null
        val host = v.substring(0, colon).removePrefix("[").removeSuffix("]")
        val port = v.substring(colon + 1).toIntOrNull()
        if (host.isEmpty() || host.any { it.isWhitespace() } || port !in 1..65535) return null
        return v
    }

    /** Name für die Anzeige: der Dateiname ohne `.conf`, sonst der Server. */
    fun displayName(fileName: String?, conf: WgConf): String =
        fileName?.trim()?.removeSuffix(".conf")?.take(40)?.takeIf { it.isNotBlank() } ?: conf.endpoint

    /** Höchstens [limit] Bytes lesen; null, wenn es mehr sind. */
    fun readAtMost(input: InputStream, limit: Int = MAX_SIZE): ByteArray? {
        val buf = ByteArray(limit + 1)
        var n = 0
        while (n < buf.size) {
            val r = input.read(buf, n, buf.size - n)
            if (r < 0) break
            n += r
        }
        return if (n > limit) null else buf.copyOf(n)
    }
}

/**
 * wgsocks als eigener Prozess (android/wgsocks): WireGuard im Userspace mit einem SOCKS5-Proxy
 * davor, den Tor als `Socks5Proxy` nutzt. Läuft mit den Rechten der App und damit außerhalb
 * ihres eigenen VPN. Der Proxy verlangt Name und Passwort, damit andere Apps auf dem Gerät nicht
 * über den Tunnel ins Netz können.
 */
class WgSocks(private val exe: File, private val conf: File, private val onEvent: (Event) -> Unit) {
    sealed interface Event {
        data class Listen(val port: Int) : Event
        data object Handshake : Event
        data object Expired : Event
        data class Error(val text: String) : Event
        /** Andere Ausgabe, z. B. die Meldung eines Absturzes. */
        data class Output(val line: String) : Event
        data class Exited(val code: Int) : Event
    }

    /** Kein Handshake in der vorgegebenen Zeit: Server weg, UDP gesperrt oder Config veraltet. */
    class NoHandshake : IOException("no handshake")

    companion object {
        fun parse(line: String): Event? {
            val text = line.trim()
            if (text.isEmpty()) return null
            return when {
                text == "HANDSHAKE" -> Event.Handshake
                text == "EXPIRED" -> Event.Expired
                text.startsWith("LISTEN ") -> text.removePrefix("LISTEN ").toIntOrNull()?.let { Event.Listen(it) }
                text.startsWith("ERROR ") -> Event.Error(text.removePrefix("ERROR ").trim())
                else -> null
            } ?: Event.Output(text.take(300))
        }

        private fun secret(): String {
            val b = ByteArray(16)
            SecureRandom().nextBytes(b)
            return b.joinToString("") { "%02x".format(it) }
        }
    }

    val user = "kaskade"
    val password = secret()

    @Volatile
    var port = 0
        private set

    @Volatile
    private var process: Process? = null

    @Volatile
    private var stopped = false

    /** Meldungen für [start], solange es wartet (geschützt durch [lock]). */
    private var waiting: LinkedBlockingQueue<Event>? = null
    private val lock = Any()

    val alive: Boolean get() = process?.isAlive == true

    /**
     * Startet wgsocks und wartet auf den ersten Handshake mit dem Server; liefert die Dauer in
     * Millisekunden. Wirft [NoHandshake] nach [timeoutMs] oder eine IOException mit der Meldung
     * von wgsocks.
     */
    fun start(timeoutMs: Long): Long {
        val queue = LinkedBlockingQueue<Event>()
        synchronized(lock) { waiting = queue }
        val t0 = System.nanoTime()
        var ms = -1L
        try {
            launch()
            val deadline = t0 + timeoutMs * 1_000_000
            while (ms < 0) {
                val left = deadline - System.nanoTime()
                when (val e = queue.poll(left.coerceAtLeast(0), TimeUnit.NANOSECONDS) ?: throw NoHandshake()) {
                    is Event.Listen -> port = e.port
                    Event.Handshake -> ms = (System.nanoTime() - t0) / 1_000_000
                    is Event.Error -> throw IOException(e.text)
                    is Event.Exited -> throw IOException("wgsocks: exit ${e.code}")
                    else -> Unit
                }
            }
            return ms
        } finally {
            synchronized(lock) { waiting = null }
            // Was nach dem Handshake schon kam, geht an die normalen Meldungen.
            if (ms >= 0) queue.forEach(onEvent)
        }
    }

    /** Nach einem Absturz wieder starten, auf demselben Port (Tor kennt ihn). */
    fun restart() {
        if (!stopped && !alive) launch()
    }

    fun stop() {
        stopped = true
        val p = process ?: return
        process = null
        // stdin zu: wgsocks beendet sich selbst; sonst hart.
        quietly { p.outputStream.close() }
        if (!p.waitFor(1, TimeUnit.SECONDS)) p.destroyForcibly()
    }

    private fun launch() {
        val args = mutableListOf(exe.path, "--config", conf.path, "--exit-with-stdin")
        if (port != 0) args += listOf("--listen", "127.0.0.1:$port")
        val pb = ProcessBuilder(args).redirectErrorStream(true)
        pb.environment()["WGSOCKS_AUTH"] = "$user:$password"
        val p = pb.start()
        process = p
        thread(name = "wgsocks", isDaemon = true) {
            quietly {
                p.inputStream.bufferedReader().useLines { lines -> lines.forEach { line -> parse(line)?.let(::deliver) } }
            }
            val code = try {
                p.waitFor()
            } catch (_: InterruptedException) {
                -1
            }
            if (!stopped) deliver(Event.Exited(code))
        }
    }

    private fun deliver(e: Event) {
        synchronized(lock) {
            waiting?.let {
                it.offer(e)
                return
            }
        }
        onEvent(e)
    }
}
