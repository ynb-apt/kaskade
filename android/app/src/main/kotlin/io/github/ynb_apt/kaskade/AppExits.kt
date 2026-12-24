package io.github.ynb_apt.kaskade

import java.io.DataInputStream
import java.io.IOException
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.SynchronousQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.thread
import kotlin.concurrent.withLock
import kotlin.random.Random
import kotlin.random.asKotlinRandom

/*
 * Exit-Land pro App.
 *
 * Tor kennt nur eine Länderwahl für alles (ExitNodes). Eine App mit eigener Regel bekommt deshalb ein
 * anderes Ziel: aus example.org wird example.org.<Kennung>.kaskade, und per MapAddress bedeutet jede
 * Kennung „über genau dieses Exit-Relay“. Es bleibt dasselbe Tor mit denselben Guards; Entry, Middle,
 * Bridges und WireGuard gelten also auch für diese Apps.
 *
 * Der Weg einer Verbindung: hev-socks5-tunnel fragt vor dem Verbinden (app-exits.c) → [AppExitServer]
 * → [AppExits] bestimmt App und Regel → [ExitPool] wählt das Relay → hev verbindet mit dem neuen Ziel.
 * Was nicht klappt, wird abgelehnt: nie über ein anderes Land, und an Tor vorbei geht ohnehin nichts.
 */

/** Welche App über welches Land hinausgeht: Paketname → Land. Alle anderen nehmen die normale Auswahl. */
data class ExitRules(val byPackage: Map<String, String> = emptyMap()) {
    val isEmpty: Boolean get() = byPackage.isEmpty()

    /** Land für eine App festlegen; null = wie alle anderen. */
    fun with(pkg: String, cc: String?): ExitRules =
        ExitRules(if (cc == null) byPackage - pkg else byPackage + (pkg to cc))

    /** Was wirklich gilt: Sperren gehen vor, eine App mit gesperrtem Land nimmt die normale Auswahl. */
    fun effective(sel: Selection): Map<String, String> = byPackage.filterValues { !sel.isExcluded(it) }

    /** Für die Einstellungen: "com.a=ch,com.b=se". */
    fun encode(): String = byPackage.toSortedMap().entries.joinToString(",") { "${it.key}=${it.value}" }

    companion object {
        /** Liest [encode]; Unbekanntes fällt weg. */
        fun decode(s: String?): ExitRules = ExitRules(
            s.orEmpty().split(',').mapNotNull { e ->
                val pkg = e.substringBefore('=').trim()
                val cc = Countries.normalize(e.substringAfter('=', ""))
                if (pkg.isEmpty() || cc == null) null else pkg to cc
            }.toMap(),
        )
    }
}

/** Eine neue Verbindung im Tunnel. [host] ist leer, wenn die App eine Adresse statt eines Namens benutzt. */
class NewConnection(val local: InetSocketAddress, val remote: InetSocketAddress, val host: String)

/** Entscheidet je Verbindung, wohin Tor sie bringt. */
class AppExits(
    val pool: ExitPool,
    /** UID der App hinter der Verbindung; null = unbekannt. */
    private val owner: (NewConnection) -> Int?,
    /** Millisekunden, die nur vorwärts laufen. */
    private val clock: () -> Long,
    /** Fürs Protokoll; kommt nicht für jede Verbindung, siehe [REPEAT]. */
    private val refused: (Refusal) -> Unit,
) {
    sealed interface Refusal {
        data object UnknownApp : Refusal

        /** Tor hat noch keine Relay-Liste. */
        data object NotReady : Refusal

        /** IPv6-Adressen lassen sich nicht mit einer Kennung verbinden; Apps nehmen dann IPv4. */
        data object Ipv6 : Refusal

        data class NoExit(val cc: String, val port: Int) : Refusal
    }

    /** UID → Land. */
    @Volatile
    var countries: Map<Int, String> = emptyMap()

    private val reported = ConcurrentHashMap<Any, Long>()

    /** Das Ziel für Tor, unverändert ([NewConnection.host]) ohne Regel; null = ablehnen. */
    fun target(c: NewConnection): String? {
        val uid = owner(c) ?: return refuse(Refusal.UnknownApp)
        val cc = countries[uid] ?: return c.host
        // Onion-Dienste liegen im Tor-Netz, da gibt es keinen Exit.
        if (c.host.trimEnd('.').endsWith(".onion", ignoreCase = true)) return c.host
        val host = c.host.trimEnd('.').ifEmpty {
            (c.remote.address as? Inet4Address)?.hostAddress ?: return refuse(Refusal.Ipv6)
        }
        return pool.target(cc, host, c.remote.port)
            ?: refuse(if (pool.ready) Refusal.NoExit(cc, c.remote.port) else Refusal.NotReady)
    }

    private fun refuse(r: Refusal): String? {
        val now = clock()
        var tell = false
        // Apps versuchen es immer wieder und manche auf vielen Ports: je Land nur eine Meldung. IPv6
        // nur einmal, denn die Apps nehmen dann IPv4.
        reported.compute(if (r is Refusal.NoExit) r.cc else r) { _, last ->
            tell = last == null || r != Refusal.Ipv6 && now - last >= REPEAT
            if (tell) now else last
        }
        if (tell) refused(r)
        return null
    }

    companion object {
        /** Dieselbe Ablehnung höchstens so oft melden. */
        const val REPEAT = 60_000L
    }
}

/** Ein Exit-Relay aus dem Konsens; [bw] ist die Bandbreite, nach der auch Tor wählt. */
data class ExitRelay(val fp: String, val bw: Long)

/** Alle Exits nach Land; [geo] ordnet jeder IP ein Land zu, wie bei [aggregate]. */
fun exitsByCountry(relays: List<Relay>, geo: Map<String, String?>): Map<String, List<ExitRelay>> =
    relays.filter { it.exit }
        .mapNotNull { r -> geo[r.ip]?.let(Countries::normalize)?.let { it to ExitRelay(r.fp, r.bw) } }
        .groupBy({ it.first }, { it.second })

/** Kurzfassung einer Exit-Policy aus dem Microdescriptor: „accept 80,443“ oder „reject 25,135-139“. */
class PortPolicy private constructor(private val accept: Boolean, private val ranges: List<IntRange>) {
    fun allows(port: Int): Boolean = ranges.any { port in it } == accept

    companion object {
        fun parse(s: String): PortPolicy? {
            val (kind, list) = s.trim().split(' ', limit = 2).takeIf { it.size == 2 } ?: return null
            if (kind != "accept" && kind != "reject") return null
            val ranges = list.split(',').map { r ->
                val from = r.substringBefore('-').toIntOrNull() ?: return null
                from..(r.substringAfter('-').toIntOrNull() ?: return null)
            }
            return PortPolicy(kind == "accept", ranges)
        }
    }
}

/**
 * Die Exit-Relays für die Regeln. Je Land gilt eines für alle Apps, nach [LIFETIME] ein neues, so wie
 * Tor selbst nach zehn Minuten den Circuit wechselt. Lässt es einen Port nicht zu, kommt für den ein
 * weiteres dazu. Mehrere Threads.
 */
class ExitPool(
    private val tor: Tor,
    private val random: Random = SecureRandom().asKotlinRandom(),
    /** So lange wartet eine Verbindung auf die Relay-Liste, in Millisekunden. */
    private val wait: Long = WAIT,
    /** Millisekunden, die nur vorwärts laufen. */
    private val clock: () -> Long,
) {
    /** Was der Pool von Tor braucht (Control-Port). */
    interface Tor {
        /** „accept 80,443,…“; null, wenn Tor das Relay nicht oder noch nicht kennt. */
        fun policy(fp: String): String?

        /** Ersetzt alle MapAddress-Einträge. */
        @Throws(IOException::class)
        fun map(entries: List<String>)

        /** Neue Verbindungen in [cc] gehen ab jetzt über dieses Relay (fürs Protokoll). */
        fun chosen(cc: String, fp: String) {}
    }

    private class Pick(val cc: String, val fp: String, val policy: PortPolicy, val token: String, val since: Long) {
        /** Erste Verbindung darüber. */
        var asked: Long? = null

        /** Ein Circuit zu diesem Exit stand schon. */
        var works = false

        /** Nicht mehr für neue Verbindungen; die Kennung gilt noch für solche, die gerade entstehen. */
        var retired = false
    }

    private val lock = ReentrantLock()
    private val loaded = lock.newCondition()
    private var waiting = 0
    private var relays: Map<String, List<ExitRelay>>? = null
    private val policies = HashMap<String, PortPolicy>()
    private val failed = HashMap<String, Long>()
    private var picks = emptyList<Pick>()

    /** Exits aus dem Konsens nach Land; bis sie da sind, warten Verbindungen. */
    fun setRelays(byCc: Map<String, List<ExitRelay>>) = lock.withLock {
        relays = byCc
        policies.clear()
        loaded.signalAll()
    }

    /** Ist die Liste der Exits schon da? */
    val ready: Boolean get() = lock.withLock { relays != null }

    /** Fingerprints der gewählten Exits: Deren Circuits gehören einzelnen Apps. */
    val fingerprints: Set<String> get() = lock.withLock { picks.map { it.fp }.toSet() }

    /** Das Ziel für Tor, das [host] über einen Exit in [cc] erreicht; null, wenn es keinen gibt. */
    fun target(cc: String, host: String, port: Int): String? = lock.withLock {
        if (!awaitRelays()) return null
        val now = clock()
        val pick = picks.firstOrNull { it.cc == cc && !it.retired && now - it.since < LIFETIME && it.policy.allows(port) }
            ?: choose(cc, port, now) ?: return null
        if (pick.asked == null) pick.asked = now
        "$host.${pick.token}.$SUFFIX".takeIf { it.length <= MAX_NAME }
    }

    private fun awaitRelays(): Boolean {
        // Höchstens ein Teil der Threads von AppExitServer wartet, die übrigen Apps brauchen sie.
        if (relays == null && waiting >= MAX_WAITING) return false
        waiting++
        try {
            var left = TimeUnit.MILLISECONDS.toNanos(wait)
            while (relays == null && left > 0) left = loaded.awaitNanos(left)
        } finally {
            waiting--
        }
        return relays != null
    }

    private fun choose(cc: String, port: Int, now: Long): Pick? {
        failed.values.removeAll { now - it > FAILED_FOR }
        val all = relays?.get(cc).orEmpty()
        val left = all.filter { it.fp !in failed }.ifEmpty { all }.toMutableList()
        while (left.isNotEmpty()) {
            val r = draw(left)
            left -= r
            val policy = policies[r.fp] ?: tor.policy(r.fp)?.let(PortPolicy::parse)?.also { policies[r.fp] = it } ?: continue
            if (!policy.allows(port)) continue
            val pick = Pick(cc, r.fp, policy, randomHex(8), now)
            val next = listOf(pick) + picks.filter { now - it.since < LIFETIME + GRACE }
            try {
                tor.map(next.map { "*.${it.token}.$SUFFIX *.${it.fp}.exit" })
            } catch (_: IOException) {
                return null
            }
            picks = next
            tor.chosen(cc, r.fp)
            return pick
        }
        return null
    }

    private fun draw(from: List<ExitRelay>): ExitRelay {
        val sum = from.sumOf { it.bw }
        if (sum <= 0) return from.random(random)
        var x = random.nextLong(sum)
        for (r in from) {
            x -= r.bw
            if (x < 0) return r
        }
        return from.last()
    }

    /**
     * Jede Sekunde mit der Antwort auf `circuit-status`: Zu welchen Exits steht ein Circuit? Gibt es
     * [PROVE] nach der ersten Verbindung noch keinen, ist das Relay wohl weg oder überlastet, und die
     * nächste Verbindung nimmt ein anderes.
     */
    fun circuits(status: String): Unit = lock.withLock {
        val open = picks.filter { !it.works && !it.retired && it.asked != null }
        if (open.isEmpty()) return
        val ends = builtExits(status)
        val now = clock()
        for (p in open) {
            if (p.fp in ends) {
                p.works = true
            } else if (now - p.asked!! > PROVE) {
                p.retired = true
                failed[p.fp] = now
            }
        }
    }

    /** Neue Identität oder neue Auswahl: Neue Verbindungen bekommen andere Exits. */
    fun rotate() = lock.withLock { picks.forEach { it.retired = true } }

    companion object {
        /** Endung der Ziele. Mit der zufälligen Kennung davor kann keine Webseite so ein Ziel erraten. */
        const val SUFFIX = "kaskade"

        /** Wie MaxCircuitDirtiness in Tor. */
        const val LIFETIME = 10 * 60_000L

        /** So lange kennt Tor eine Kennung danach noch. */
        const val GRACE = 2 * 60_000L
        const val PROVE = 15_000L
        const val FAILED_FOR = 30 * 60_000L

        /** Kürzer als ANSWER_TIMEOUT in app-exits.c. */
        const val WAIT = 30_000L
        const val MAX_WAITING = 32

        /** Länger kann ein Name in SOCKS5 nicht sein. */
        const val MAX_NAME = 255
    }
}

/**
 * Beantwortet die Fragen von app-exits.c; das Format steht dort. [target] liefert das Ziel für Tor
 * (gleich dem bisherigen = unverändert) oder null = ablehnen.
 */
class AppExitServer(private val target: (NewConnection) -> String?) : AutoCloseable {
    /** Ohne das Geheimnis antwortet der Port nicht: Erreichen kann ihn jede App auf dem Gerät. */
    val secret: String = randomHex(SECRET_LEN / 2)
    private val socket = ServerSocket(0, 128, InetAddress.getByName("127.0.0.1"))
    val port: Int = socket.localPort
    private val workers = ThreadPoolExecutor(0, 2 * ExitPool.MAX_WAITING, 10, TimeUnit.SECONDS, SynchronousQueue())

    init {
        thread(name = "app-exits", isDaemon = true) { accept() }
    }

    private fun accept() {
        while (!socket.isClosed) {
            try {
                val s = socket.accept()
                try {
                    workers.execute { quietly { s.use(::answer) } }
                } catch (_: RejectedExecutionException) {
                    // Keine Antwort: hev lehnt die Verbindung ab, die App versucht es wieder.
                    s.close()
                }
            } catch (_: IOException) {
                // Geschlossen, oder es fehlen gerade Dateideskriptoren.
                if (!socket.isClosed) Thread.sleep(50)
            }
        }
    }

    private fun answer(s: Socket) {
        s.soTimeout = 2_000
        val q = DataInputStream(s.getInputStream().buffered(512))
        if (!MessageDigest.isEqual(q.bytes(SECRET_LEN), secret.toByteArray())) return
        val size = if (q.readUnsignedByte() == 4) 4 else 16
        val c = NewConnection(q.end(size), q.end(size), q.bytes(q.readUnsignedByte()).toString(Charsets.ISO_8859_1))
        val to = target(c)
        val name = to.orEmpty().toByteArray(Charsets.ISO_8859_1)
        s.getOutputStream().write(
            when {
                to == null || name.size > ExitPool.MAX_NAME -> byteArrayOf(REFUSE, 0)
                to == c.host -> byteArrayOf(KEEP, 0)
                else -> byteArrayOf(RENAME, name.size.toByte()) + name
            },
        )
    }

    private fun DataInputStream.bytes(n: Int) = ByteArray(n).also { readFully(it) }

    private fun DataInputStream.end(size: Int) = InetSocketAddress(InetAddress.getByAddress(bytes(size)), readUnsignedShort())

    override fun close() {
        quietly { socket.close() }
        workers.shutdownNow()
    }

    private companion object {
        const val SECRET_LEN = 32
        const val KEEP: Byte = 0
        const val RENAME: Byte = 1
        const val REFUSE: Byte = 2
    }
}

private val secureRandom = SecureRandom()

private fun randomHex(bytes: Int): String =
    ByteArray(bytes).also(secureRandom::nextBytes).joinToString("") { "%02x".format(it) }
