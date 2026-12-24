package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

class DiagnosisTest {
    /** Texte direkt aus strings.xml, damit der Test ohne Android auskommt. */
    private fun texts(folder: String): Texts {
        val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/main/res/$folder/strings.xml"))
        val nodes = doc.getElementsByTagName("string")
        val byName = (0 until nodes.length).associate { i ->
            nodes.item(i).attributes.getNamedItem("name").nodeValue to nodes.item(i).textContent.replace("\\'", "'")
        }
        val names = R.string::class.java.fields.associate { it.getInt(null) to it.name }
        return Texts { id, args -> byName.getValue(names.getValue(id)).format(*args) }
    }

    private val base = Diagnosis.Facts("1.5.0", "0.4.9.18.1", "16", 36, "arm64-v8a", "Google Pixel 8a", vpnAllowed = true)

    private val key = "aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE="
    private val fp = "D9A82D2F9C2F65A18407B1D2B764F130847F8B5D"

    private fun wg(key: String = this.key) =
        "[Interface]\nPrivateKey = $key\nAddress = 10.2.0.2/32\n[Peer]\nPublicKey = ${this.key}\nEndpoint = de-7.example.net:51820\n"

    @Test
    fun plainReport() {
        val d = Diagnosis.of(base, texts("values-de"))
        assertEquals(0, d.count(Mark.Bad))
        val text = d.text()
        assertTrue(text, text.startsWith("kaskade 1.5.0 · Tor 0.4.9.18.1 · Diagnosebericht\n\nAndroid\n  · Android 16 (API 36) · arm64-v8a · Google Pixel 8a\n"))
        assertTrue(text, "\nErgebnis: alles in Ordnung\n" in text)
        assertTrue(text, "Alle Positionen automatisch" in text)
        // Ohne Protokoll kein leerer Abschnitt.
        assertFalse(text, "Protokoll" in text)
        assertTrue(Diagnosis.of(base, texts("values")).text().contains("Result: everything is fine"))
    }

    /** Alles, was etwas verrät, einmal hineingesteckt: Im Bericht steht davon nichts. */
    @Test
    fun noSecrets() {
        EventLog.clear()
        EventLog.add("Länder: ExitNodes {ch}", report = "Länder: 0/0/1, ✗ 2")
        EventLog.add("Pfad: DE geheimguard → CH geheimexit", report = "Pfad: …")
        EventLog.add("WireGuard: verbinde mit de-7.example.net:51820")
        EventLog.add("Tor [WARN] Your Guard geheimguard ($$fp) is failing at 192.0.2.44:443")
        val facts = base.copy(
            selection = Selection(exit = listOf("ch"), exclude = listOf("us", "ru")),
            relays = RelayStats(mapOf("ch" to Counts(100, 50, 3, 1000, 40), "de" to Counts(900, 500, 300, 9000, 3000)), 1000, 0),
            bridgeMode = BridgeMode.Custom,
            customBridges = "obfs4 192.0.2.5:443 $fp cert=$key iat-mode=0\ngeheimtransport 192.0.2.6:1 $fp\nwebtunnel 192.0.2.7:443 $fp",
            wireguardOn = true,
            wireguard = wg(),
            apps = AppRules(AppMode.Exclude, setOf("org.geheim.bank")),
            exitRules = ExitRules(mapOf("org.geheim.browser" to "ch", "org.geheim.mail" to "se", "org.geheim.chat" to "us")),
            status = Status(phase = Phase.Starting, bootstrap = 10, error = "Server de-7.example.net:51820", warning = "$fp at 192.0.2.44"),
            log = EventLog.entries.value,
        )
        EventLog.clear()
        for (folder in listOf("values", "values-de", "values-es", "values-fr", "values-fa")) {
            val d = Diagnosis.of(facts, texts(folder))
            val text = d.text()
            for (secret in listOf("192.0.2", fp, key, "geheim", "de-7", "example", "{ch}", "Schweiz", "Switzerland", "Suiza", "Suisse", "سوئیس", "10.2.0")) {
                assertFalse("„$secret“ steht im Bericht:\n$text", secret in text)
            }
            assertEquals(text, 3, d.count(Mark.Bad))
            assertEquals(text, 3, d.count(Mark.Warn))
        }
        val text = Diagnosis.of(facts, texts("values-de")).text()
        for (want in listOf(
            "! Exit: Länder: 1, weniger als 5 passende Relays",
            "Spielraum der Auswahl: mittel",
            "· Gesperrte Länder: 2",
            "· Eigene: 1× obfs4, 1× ?, 1× webtunnel",
            "✗ Eigene Bridge 2: unbekannte Art",
            "✗ Eigene Bridge 3: „url=…“ fehlt",
            "✓ An, die Config ist in Ordnung (IPv4 im Tunnel)",
            "Apps am Tor vorbei: 1",
            "· Apps mit eigenem Exit-Land: 3",
            "! Davon mit gesperrtem Land, also ohne Wirkung: 1",
            "✗ Server [Host]:51820",
            "0:00 Pfad: …",
            "Your Guard [Relay] ([Fingerprint]) is failing at [IP]:443",
        )) {
            assertTrue("„$want“ fehlt:\n$text", want in text)
        }
    }

    @Test
    fun brokenConfigIsNotQuoted() {
        // „=“ vergessen.
        val d = Diagnosis.of(base.copy(wireguardOn = true, wireguard = "[Interface]\nPrivateKey $key\n"), texts("values"))
        assertEquals(1, d.count(Mark.Bad))
        assertTrue(d.text().contains("The saved config is broken"))
        assertFalse(d.text().contains(key.take(8)))
    }

    /** Ein Server ohne Punkt im Namen fällt keiner allgemeinen Regel auf. */
    @Test
    fun serverInTheHomeNetwork() {
        EventLog.clear()
        EventLog.add("WireGuard: verbinde mit geheimnas:51820")
        EventLog.add("wgsocks: cannot resolve geheimnas: Name or service not known")
        val text = Diagnosis.of(
            base.copy(
                wireguardOn = true,
                wireguard = wg().replace("de-7.example.net", "geheimnas"),
                status = Status(error = "Der WireGuard-Server geheimnas:51820 antwortet nicht."),
                log = EventLog.entries.value,
            ),
            texts("values-de"),
        ).text()
        EventLog.clear()
        assertFalse(text, "geheimnas" in text)
        assertTrue(text, "✗ Der WireGuard-Server [Host]:51820 antwortet nicht." in text)
        assertTrue(text, "wgsocks: cannot resolve [Host]: Name or service not known" in text)
    }

    @Test
    fun problems() {
        val t = texts("values")
        fun marks(f: Diagnosis.Facts, section: Int) = Diagnosis.of(f, t).sections[section].findings
        assertTrue(marks(base.copy(alwaysOn = true, lockdown = true), 0).contains(Finding(Mark.Ok, "Always-on VPN, connections without VPN are blocked")))
        assertTrue(marks(base.copy(notifications = false), 0).any { "Notifications are off" in it.text })
        assertTrue(marks(base.copy(privateDns = "hostname"), 0).any { it.text == "Private DNS: own provider" })
        assertEquals(Mark.Bad, marks(base.copy(bridgeMode = BridgeMode.Custom), 3).first().mark)
        val fine = "webtunnel 192.0.2.7:443 $fp url=https://x"
        assertEquals(listOf(Finding(Mark.Ok, "Custom: 1× webtunnel")), marks(base.copy(bridgeMode = BridgeMode.Custom, customBridges = fine), 3))
        assertEquals(
            listOf(Finding(Mark.Ok, "snowflake"), Finding(Mark.Info, "Custom: 1× webtunnel")),
            marks(base.copy(bridgeMode = BridgeMode.Snowflake, customBridges = fine), 3),
        )
        val long = List(500) { EventLog.Entry(it, "", "Zeile $it") }
        assertEquals("0:00 Zeile 300", Diagnosis.of(base.copy(log = long), t).log.first())
        assertEquals(Mark.Bad, marks(base.copy(wgsocks = false, wireguardOn = true, wireguard = wg()), 4).first().mark)
        val status = Status(phase = Phase.Connected, exitCheck = ExitCheck(Verdict.NotTor, "192.0.2.1", "ch"))
        assertEquals(
            listOf(Finding(Mark.Ok, "Connected"), Finding(Mark.Bad, "check.torproject.org says: not over Tor")),
            marks(base.copy(status = status), 1),
        )
        assertTrue(marks(base.copy(geoip = false, status = status), 2).any { it.mark == Mark.Bad })
        assertFalse("vor dem ersten Verbinden normal", marks(base.copy(geoip = false), 2).any { it.mark == Mark.Bad })
    }
}
