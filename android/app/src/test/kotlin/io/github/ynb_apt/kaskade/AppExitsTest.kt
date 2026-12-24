package io.github.ynb_apt.kaskade

import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.IOException
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.util.concurrent.atomic.AtomicReference
import kotlin.concurrent.thread
import kotlin.random.Random
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AppExitsTest {
    private fun fp(c: Char) = c.toString().repeat(40)

    /** Tor mit festen Policies, das sich die Zuordnungen merkt. */
    private class FakeTor(private val policies: Map<String, String>) : ExitPool.Tor {
        val asked = mutableListOf<String>()
        var maps = emptyList<String>()
        val chosen = mutableListOf<String>()
        var broken = false

        override fun policy(fp: String): String? = policies[fp].also { asked += fp }

        override fun map(entries: List<String>) {
            if (broken) throw IOException("weg")
            maps = entries
        }

        override fun chosen(cc: String, fp: String) {
            chosen += "$cc ${fp.first()}"
        }

        /** Das Relay, zu dem Tor dieses Ziel bringt. */
        fun exitOf(target: String?): String {
            val token = target!!.removeSuffix(".kaskade").substringAfterLast('.')
            return maps.single { it.startsWith("*.$token.kaskade *.") }.substringAfter(" *.").removeSuffix(".exit")
        }
    }

    private val web = "accept 80,443"

    @Test
    fun rules() {
        val r = ExitRules().with("org.b", "se").with("org.a", "ch")
        assertEquals("org.a=ch,org.b=se", r.encode())
        assertEquals(r, ExitRules.decode(r.encode()))
        assertEquals("org.a=ch", r.with("org.b", null).encode())
        assertEquals("org.a=de,org.b=se", r.with("org.a", "de").encode())
        assertEquals("Sperren gehen vor", mapOf("org.a" to "ch"), r.effective(Selection(exclude = listOf("se", "us"))))
        assertTrue(ExitRules.decode(null).isEmpty)
        assertEquals("Unbekanntes fällt weg", ExitRules(mapOf("ok" to "gb")), ExitRules.decode("a=zz,=ch,b,,ok=uk"))
    }

    @Test
    fun policies() {
        val p = PortPolicy.parse("accept 80,443,1000-2000")!!
        assertEquals(listOf(true, true, true, true, false, false), listOf(80, 443, 1000, 2000, 81, 2001).map(p::allows))
        val r = PortPolicy.parse("reject 25,135-139")!!
        assertEquals(listOf(false, false, true, true), listOf(25, 137, 443, 24).map(r::allows))
        assertFalse(PortPolicy.parse("reject 1-65535")!!.allows(443))
        for (bad in listOf("", "accept", "accept x", "accept 1-", "erlaubt 80")) assertNull(bad, PortPolicy.parse(bad))
    }

    @Test
    fun exitsFromTheConsensus() {
        fun relay(c: Char, ip: String, exit: Boolean, bw: Long) = Relay(fp(c), "n", ip, exit = exit, bw = bw)
        val relays = listOf(relay('A', "1", true, 5), relay('B', "2", false, 9), relay('C', "3", true, 7), relay('D', "4", true, 1), relay('E', "5", true, 1))
        assertEquals(
            mapOf("ch" to listOf(ExitRelay(fp('A'), 5), ExitRelay(fp('C'), 7)), "se" to listOf(ExitRelay(fp('E'), 1))),
            exitsByCountry(relays, mapOf("1" to "ch", "2" to "ch", "3" to "CH", "4" to "??", "5" to "se")),
        )
    }

    @Test
    fun oneExitPerCountryForTenMinutes() {
        var now = 0L
        val tor = FakeTor(mapOf(fp('A') to web, fp('B') to web, fp('C') to web))
        val pool = ExitPool(tor, Random(1)) { now }
        pool.setRelays(mapOf("ch" to listOf(ExitRelay(fp('A'), 5), ExitRelay(fp('B'), 5)), "se" to listOf(ExitRelay(fp('C'), 1))))
        val first = pool.target("ch", "example.org", 443)!!
        assertTrue(first, Regex("example\\.org\\.[0-9a-f]{16}\\.kaskade").matches(first))
        assertEquals("derselbe Exit, auch für andere Namen", first.replace("example.org", "192.0.2.7"), pool.target("ch", "192.0.2.7", 80))
        assertEquals(fp('C'), tor.exitOf(pool.target("se", "example.org", 443)))
        assertEquals("beide Länder bleiben zugeordnet", 2, tor.maps.size)
        assertEquals(setOf(tor.exitOf(first), fp('C')), pool.fingerprints)
        now += ExitPool.LIFETIME
        val second = pool.target("ch", "example.org", 443)!!
        assertNotEquals("neue Kennung", first, second)
        assertEquals("die alten gelten noch kurz", 3, tor.maps.size)
        tor.exitOf(first)
        now += ExitPool.GRACE
        pool.target("se", "example.org", 443)
        assertEquals(2, tor.maps.size)
        assertNull("Land ohne Exits", pool.target("at", "example.org", 443))
        assertNull("zu lang für SOCKS", pool.target("ch", "a".repeat(240), 443))
    }

    @Test
    fun anotherExitForAnotherPort() {
        val tor = FakeTor(mapOf(fp('A') to web, fp('B') to "accept 1-65535"))
        val pool = ExitPool(tor, Random(1)) { 0 }
        pool.setRelays(mapOf("ch" to listOf(ExitRelay(fp('A'), 1_000_000), ExitRelay(fp('B'), 1))))
        val a = pool.target("ch", "example.org", 443)
        val b = pool.target("ch", "example.org", 5222)
        assertEquals(listOf(fp('A'), fp('B')), listOf(tor.exitOf(a), tor.exitOf(b)))
        assertEquals("fürs Protokoll", listOf("ch A", "ch B"), tor.chosen)
        assertNull("kein Exit für Port 25", ExitPool(FakeTor(mapOf(fp('A') to web)), Random(1)) { 0 }.run {
            setRelays(mapOf("ch" to listOf(ExitRelay(fp('A'), 1))))
            target("ch", "example.org", 25)
        })
    }

    @Test
    fun drawnByBandwidth() {
        val tor = FakeTor(mapOf(fp('A') to web, fp('B') to web, fp('C') to web))
        val pool = ExitPool(tor, Random(7)) { 0 }
        pool.setRelays(mapOf("ch" to listOf(ExitRelay(fp('A'), 90), ExitRelay(fp('B'), 10), ExitRelay(fp('C'), 0))))
        val n = (1..1000).map {
            pool.rotate()
            tor.exitOf(pool.target("ch", "example.org", 443))
        }.groupingBy { it }.eachCount()
        assertTrue(n.toString(), n[fp('A')]!! in 860..940 && fp('C') !in n)
    }

    /** Ein Relay, das Tor nicht mehr kennt, wird übersprungen; ein Fehler beim Zuordnen lehnt ab. */
    @Test
    fun unknownRelaysAndBrokenControl() {
        val tor = FakeTor(mapOf(fp('B') to web))
        val pool = ExitPool(tor, Random(1)) { 0 }
        pool.setRelays(mapOf("ch" to listOf(ExitRelay(fp('A'), 1_000), ExitRelay(fp('B'), 1))))
        tor.broken = true
        assertNull(pool.target("ch", "example.org", 443))
        tor.broken = false
        assertEquals(fp('B'), tor.exitOf(pool.target("ch", "example.org", 443)))
        assertTrue(fp('A') in tor.asked)
    }

    @Test
    fun deadExitIsReplaced() {
        var now = 0L
        val tor = FakeTor(mapOf(fp('A') to web, fp('B') to web))
        val pool = ExitPool(tor, Random(1)) { now }
        pool.setRelays(mapOf("ch" to listOf(ExitRelay(fp('A'), 1), ExitRelay(fp('B'), 1))))
        fun built(exit: String) = "7 BUILT \$${fp('1')}~g,\$${fp('2')}~m,\$$exit~x BUILD_FLAGS=NEED_CAPACITY PURPOSE=GENERAL"
        val dead = tor.exitOf(pool.target("ch", "example.org", 443))
        val other = if (dead == fp('A')) fp('B') else fp('A')
        now += ExitPool.PROVE
        pool.circuits(built(other))
        assertEquals("noch in der Frist", dead, tor.exitOf(pool.target("ch", "example.org", 443)))
        now += 1
        pool.circuits(built(other).replace("BUILT", "EXTENDED"))
        assertEquals(other, tor.exitOf(pool.target("ch", "example.org", 443)))
        pool.circuits(built(other))
        now += ExitPool.PROVE + 1
        pool.circuits("")
        assertEquals("einmal erreichbar genügt", other, tor.exitOf(pool.target("ch", "example.org", 443)))
        // Gibt es nur noch gescheiterte, sind sie besser als keine.
        now += ExitPool.LIFETIME
        assertEquals("der tote bleibt außen vor", other, tor.exitOf(pool.target("ch", "example.org", 443)))
        now += ExitPool.PROVE + 1
        pool.circuits("")
        assertNotNull(pool.target("ch", "example.org", 443))
    }

    @Test
    fun waitsForTheConsensus() {
        val tor = FakeTor(mapOf(fp('A') to web))
        val pool = ExitPool(tor, Random(1)) { 0 }
        val got = AtomicReference<String?>()
        val t = thread { got.set(pool.target("ch", "example.org", 443)) }
        Thread.sleep(100)
        assertTrue("wartet", t.isAlive && got.get() == null)
        pool.setRelays(mapOf("ch" to listOf(ExitRelay(fp('A'), 1))))
        t.join(5_000)
        assertEquals(fp('A'), tor.exitOf(got.get()))
    }

    private fun connection(host: String, remote: String = "100.64.0.9", port: Int = 443) =
        NewConnection(InetSocketAddress("198.18.0.1", 40000), InetSocketAddress(remote, port), host)

    @Test
    fun onlyAppsWithARule() {
        val tor = FakeTor(mapOf(fp('A') to web))
        val pool = ExitPool(tor, Random(1)) { 0 }
        pool.setRelays(mapOf("ch" to listOf(ExitRelay(fp('A'), 1))))
        var uid: Int? = 10_001
        val refused = mutableListOf<AppExits.Refusal>()
        val exits = AppExits(pool, { uid }, { 0 }, { refused += it })
        exits.countries = mapOf(10_001 to "ch", 10_002 to "at")
        assertEquals(fp('A'), tor.exitOf(exits.target(connection("example.org"))))
        assertTrue(exits.target(connection("example.org."))!!.startsWith("example.org."))
        assertTrue("Adresse statt Name", exits.target(connection("", "192.0.2.7"))!!.startsWith("192.0.2.7."))
        assertEquals("Onion hat keinen Exit", "abc.ONION", exits.target(connection("abc.ONION")))
        assertNull(exits.target(connection("", "2001:db8::7")))
        uid = 10_002
        assertNull(exits.target(connection("example.org", port = 853)))
        uid = null
        assertNull(exits.target(connection("example.org")))
        assertEquals(listOf(AppExits.Refusal.Ipv6, AppExits.Refusal.NoExit("at", 853), AppExits.Refusal.UnknownApp), refused)
        uid = 10_003
        assertEquals("ohne Regel unverändert", "example.org", exits.target(connection("example.org")))
        assertEquals("", exits.target(connection("", "2001:db8::7")))
    }

    @Test
    fun refusalsDoNotFloodTheLog() {
        var now = 0L
        val refused = mutableListOf<AppExits.Refusal>()
        val pool = ExitPool(FakeTor(emptyMap()), Random(1), wait = 20) { now }
        val exits = AppExits(pool, { 10_001 }, { now }, { refused += it })
        exits.countries = mapOf(10_001 to "ch")
        assertNull(exits.target(connection("example.org")))
        assertEquals("vor der Relay-Liste", listOf(AppExits.Refusal.NotReady), refused)
        refused.clear()
        pool.setRelays(emptyMap())
        for (port in 1..50) exits.target(connection("example.org", port = port))
        repeat(3) { exits.target(connection("", "2001:db8::7")) }
        assertEquals(listOf(AppExits.Refusal.NoExit("ch", 1), AppExits.Refusal.Ipv6), refused)
        now += AppExits.REPEAT
        exits.target(connection("example.org", port = 7))
        exits.target(connection("", "2001:db8::7"))
        assertEquals("nach einer Minute wieder, IPv6 nicht", AppExits.Refusal.NoExit("ch", 7), refused.last())
        assertEquals(3, refused.size)
    }

    /** Dieselben Bytes wie in app-exits.c. */
    private fun ask(server: AppExitServer, secret: String, host: String, v6: Boolean = false): ByteArray =
        Socket(InetAddress.getByName("127.0.0.1"), server.port).use { s ->
            s.soTimeout = 5_000
            val buf = ByteArrayOutputStream()
            DataOutputStream(buf).run {
                writeBytes(secret)
                writeByte(if (v6) 6 else 4)
                write(InetAddress.getByName(if (v6) "fc00::1" else "198.18.0.1").address)
                writeShort(40000)
                write(InetAddress.getByName(if (v6) "2001:db8::7" else "100.64.0.9").address)
                writeShort(443)
                writeByte(host.length)
                writeBytes(host)
            }
            s.getOutputStream().write(buf.toByteArray())
            s.getInputStream().readBytes()
        }

    @Test
    fun protocol() {
        val seen = mutableListOf<NewConnection>()
        AppExitServer { c ->
            seen += c
            when (c.host) {
                "gleich.example" -> c.host
                "nein.example" -> null
                else -> c.host + ".k.kaskade"
            }
        }.use { server ->
            assertEquals(32, server.secret.length)
            assertArrayEquals(byteArrayOf(0, 0), ask(server, server.secret, "gleich.example"))
            assertArrayEquals(byteArrayOf(2, 0), ask(server, server.secret, "nein.example"))
            assertArrayEquals(byteArrayOf(1, 11) + "a.k.kaskade".toByteArray(), ask(server, server.secret, "a"))
            assertArrayEquals("Länge über 127", byteArrayOf(1, 210.toByte()), ask(server, server.secret, "b".repeat(200)).copyOf(2))
            ask(server, server.secret, "", v6 = true)
            assertEquals("ohne Geheimnis keine Antwort", 0, ask(server, "0".repeat(32), "a").size)
        }
        assertEquals(5, seen.size)
        assertEquals(InetSocketAddress("198.18.0.1", 40000), seen[0].local)
        assertEquals(InetSocketAddress("100.64.0.9", 443), seen[0].remote)
        assertEquals(InetSocketAddress("2001:db8::7", 443), seen[4].remote)
        assertEquals("", seen[4].host)
    }

    @Test
    fun circuitsOfAppsAreNotShown() {
        val app = "9 BUILT \$${fp('1')}~g,\$${fp('2')}~m,\$${fp('A')}~x PURPOSE=GENERAL"
        val normal = "8 BUILT \$${fp('1')}~g,\$${fp('2')}~m,\$${fp('B')}~y PURPOSE=CONFLUX_LINKED"
        val hidden = "10 BUILT \$${fp('1')}~g,\$${fp('2')}~m,\$${fp('C')}~z PURPOSE=HS_CLIENT_REND"
        val status = listOf(normal, app, hidden).joinToString("\n")
        assertEquals("x", pickCircuit(status).last().second)
        assertEquals("y", pickCircuit(status, skip = setOf(fp('A'))).last().second)
        assertEquals(emptyList<Pair<String, String>>(), pickCircuit(app, skip = setOf(fp('A'))))
        assertEquals(setOf(fp('A'), fp('B')), builtExits(status))
    }

    @Test
    fun tunnelConfig() {
        assertFalse("ohne Regeln fragt hev nicht", "username" in TorConfig.tunnel(19050))
        val t = TorConfig.tunnel(19050, 41234 to "ab".repeat(16))
        assertTrue(t, "  udp: 'udp'\n  username: '41234'\n  password: '${"ab".repeat(16)}'\nmapdns:\n" in t)
    }
}
