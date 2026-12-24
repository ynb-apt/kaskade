package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.File
import java.io.IOException
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

class WireGuardTest {
    // Erfundene Schlüssel: 32 Bytes 0x01, 0x02, 0x03 (dieselben wie in android/wgsocks/src/conf.rs).
    private val k1 = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE="
    private val k2 = "AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI="
    private val k3 = "AwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwM="

    private val proton = """
        [Interface]
        # Key for kaskade
        # Bouncing = 7
        PrivateKey = $k1
        Address = 10.2.0.2/32
        DNS = 10.2.0.1

        [Peer]
        # DE#123
        PublicKey = $k2
        AllowedIPs = 0.0.0.0/0, ::/0
        Endpoint = 203.0.113.7:51820
    """.trimIndent()

    private fun problem(text: String): WgConfException = assertThrows(WgConfException::class.java) { WireGuard.parse(text) }

    @Test
    fun readsProviderConfigs() {
        val c = WireGuard.parse(proton)
        assertEquals(WgConf("203.0.113.7:51820", listOf("10.2.0.2/32")), c)
        assertTrue(c.ipv4)
        assertFalse(c.ipv6)
        // Mullvad-Art: IPv6 dazu, Preshared Key, Keepalive, andere Schreibweise.
        val mullvad = "[interface]\nprivatekey=$k1\naddress = 10.64.1.2/32,fc00:bbbb::2/128\nMTU = 1280\n" +
            "[PEER]\nPublicKey = $k2\nPresharedKey = $k3\nEndpoint = [2001:db8::1]:443\nPersistentKeepalive = 25\n"
        val m = WireGuard.parse(mullvad)
        assertEquals(listOf("10.64.1.2/32", "fc00:bbbb::2/128"), m.addresses)
        assertEquals("[2001:db8::1]:443", m.endpoint)
        assertEquals("2001:db8::1", m.host)
        assertEquals("203.0.113.7", c.host)
        assertTrue(m.ipv4 && m.ipv6)
        assertEquals("de.example.net:51820", WireGuard.parse(proton.replace("203.0.113.7", "de.example.net")).endpoint)
        // Unter Windows gespeichert: BOM und CRLF.
        assertEquals(c, WireGuard.parse("﻿" + proton.replace("\n", "\r\n")))
        // Ohne Präfixlänge.
        assertEquals(listOf("10.2.0.2"), WireGuard.parse(proton.replace("/32", "")).addresses)
    }

    @Test
    fun saysWhatIsWrong() {
        problem(proton.replace("PrivateKey = $k1\n", "")).let {
            assertEquals(WgProblem.Missing, it.problem)
            assertEquals("PrivateKey", it.detail)
        }
        assertEquals("Endpoint", problem(proton.replace("Endpoint = 203.0.113.7:51820", "")).detail)
        assertEquals("Address", problem(proton.replace("Address = 10.2.0.2/32\n", "")).detail)
        problem(proton.replace(k2, "kein-base64!")).let {
            assertEquals(WgProblem.BadKey, it.problem)
            assertEquals("PublicKey", it.detail)
        }
        assertEquals(WgProblem.BadKey, problem(proton.replace(k2, "AQID")).problem)
        assertEquals("Endpoint", problem(proton.replace(":51820", "")).detail)
        assertEquals("Endpoint", problem(proton.replace(":51820", ":0")).detail)
        assertEquals("Address", problem(proton.replace("10.2.0.2/32", "10.2.0.300/32")).detail)
        assertEquals("Address", problem(proton.replace("10.2.0.2/32", "10.2.0.2/33")).detail)
        assertEquals("MTU", problem(proton.replace("DNS = 10.2.0.1", "MTU = 70000")).detail)
        problem("$proton\n[Peer]\nPublicKey = $k3\n").let {
            assertEquals(WgProblem.Peers, it.problem)
            assertEquals("2", it.detail)
        }
        assertEquals("0", problem(proton.substringBefore("[Peer]")).detail)
        assertEquals(WgProblem.Amnezia, problem(proton.replace("DNS = 10.2.0.1", "Jc = 4\nH1 = 1234")).problem)
        // Gar keine Config (falsche Datei gewählt).
        assertEquals("[Interface]", problem("Hallo Welt").detail)
        assertEquals("[Interface]", problem("a = b\n[Peer]\nPublicKey = $k2\n").detail)
        // Umgebrochene Zeile: nur die Nummer nennen, nicht das Stück Schlüssel.
        problem("[Interface]\n\n${k1.trimEnd('=')}\n").let {
            assertEquals(WgProblem.BadLine, it.problem)
            assertEquals("3", it.detail)
        }
    }

    @Test
    fun namesAndLimits() {
        val c = WireGuard.parse(proton)
        assertEquals("proton-de-123", WireGuard.displayName("proton-de-123.conf", c))
        assertEquals("203.0.113.7:51820", WireGuard.displayName(null, c))
        assertEquals("203.0.113.7:51820", WireGuard.displayName(" .conf", c))
        assertEquals(40, WireGuard.displayName("x".repeat(80) + ".conf", c).length)
        assertEquals(5, WireGuard.readAtMost(ByteArrayInputStream(ByteArray(5)), 10)?.size)
        assertEquals(10, WireGuard.readAtMost(ByteArrayInputStream(ByteArray(10)), 10)?.size)
        assertNull("zu groß", WireGuard.readAtMost(ByteArrayInputStream(ByteArray(11)), 10))
    }

    @Test
    fun protocolLines() {
        assertEquals(WgSocks.Event.Listen(40123), WgSocks.parse("LISTEN 40123"))
        assertEquals(WgSocks.Event.Handshake, WgSocks.parse("HANDSHAKE"))
        assertEquals(WgSocks.Event.Expired, WgSocks.parse("EXPIRED"))
        assertEquals(WgSocks.Event.Error("bad Endpoint"), WgSocks.parse("ERROR bad Endpoint"))
        assertEquals(WgSocks.Event.Output("thread 'main' panicked"), WgSocks.parse("thread 'main' panicked"))
        assertNull(WgSocks.parse(""))
        assertEquals(WgSocks.Event.Output("LISTEN x"), WgSocks.parse("LISTEN x"))
    }

    // ------------------------------------------------ Prozess, mit einem Shell-Skript statt wgsocks

    private fun fake(script: String): File {
        assumeTrue("braucht /bin/sh", File("/bin/sh").canExecute())
        return File.createTempFile("wgsocks", ".sh").apply {
            writeText("#!/bin/sh\n$script\n")
            setExecutable(true)
            deleteOnExit()
        }
    }

    @Test
    fun startWaitsForTheHandshake() {
        // Wie wgsocks: Port melden, Handshake melden, laufen, bis stdin zugeht.
        val exe = fake("echo LISTEN 40123\nsleep 0.2\necho HANDSHAKE\ncat > /dev/null")
        val w = WgSocks(exe, File("/dev/null")) {}
        val ms = w.start(5_000)
        assertEquals(40123, w.port)
        assertTrue("$ms ms", ms in 150..5_000)
        assertTrue(w.alive)
        assertEquals("kaskade", w.user)
        assertTrue(w.password, Regex("[0-9a-f]{32}").matches(w.password))
        w.stop()
        assertFalse(w.alive)
    }

    @Test
    fun loginGoesThroughTheEnvironment() {
        // Das Passwort steht nicht in der Befehlszeile (die andere Apps sehen könnten).
        val exe = fake("echo \"ERROR \$WGSOCKS_AUTH \$*\"\nexit 1")
        val w = WgSocks(exe, File("/data/wg.conf")) {}
        val e = assertThrows(IOException::class.java) { w.start(5_000) }
        assertEquals("kaskade:${w.password} --config /data/wg.conf --exit-with-stdin", e.message)
        w.stop()
    }

    @Test
    fun failures() {
        val silent = WgSocks(fake("echo LISTEN 40123\ncat > /dev/null"), File("/dev/null")) {}
        assertThrows(WgSocks.NoHandshake::class.java) { silent.start(300) }
        silent.stop()
        val crash = WgSocks(fake("echo LISTEN 40123\nexit 3"), File("/dev/null")) {}
        assertEquals("wgsocks: exit 3", assertThrows(IOException::class.java) { crash.start(5_000) }.message)
        crash.stop()
    }

    @Test
    fun eventsAfterStartAndRestart() {
        val events = LinkedBlockingQueue<WgSocks.Event>()
        val exe = fake("echo LISTEN 40123\necho HANDSHAKE\nsleep 0.2\necho EXPIRED\necho HANDSHAKE\necho \"ERROR \$*\"\nexit 4")
        val w = WgSocks(exe, File("/dev/null")) { events.offer(it) }
        w.start(5_000)
        fun next() = events.poll(5, TimeUnit.SECONDS)
        assertEquals(WgSocks.Event.Expired, next())
        assertEquals(WgSocks.Event.Handshake, next())
        assertEquals(WgSocks.Event.Error("--config /dev/null --exit-with-stdin"), next())
        assertEquals(WgSocks.Event.Exited(4), next())
        assertFalse(w.alive)
        // Neustart auf demselben Port, den Tor kennt.
        w.restart()
        assertEquals(WgSocks.Event.Listen(40123), next())
        assertEquals(WgSocks.Event.Handshake, next())
        next()
        assertEquals(WgSocks.Event.Handshake, next())
        assertEquals(WgSocks.Event.Error("--config /dev/null --exit-with-stdin --listen 127.0.0.1:40123"), next())
        w.stop()
    }
}
