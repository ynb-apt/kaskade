package io.github.ynb_apt.kaskade

import android.graphics.Bitmap
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import io.github.ynb_apt.kaskade.ui.KaskadeTheme
import io.github.ynb_apt.kaskade.ui.LogScreen
import io.github.ynb_apt.kaskade.ui.MainActions
import io.github.ynb_apt.kaskade.ui.MainScreen
import io.github.ynb_apt.kaskade.ui.CountryScreen
import io.github.ynb_apt.kaskade.ui.Tab
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * Bilder der Oberfläche für das README, gerendert ohne Handy (Robolectric). Läuft nur mit
 * `./gradlew testDebugUnitTest -Pscreenshots --tests '*ScreenshotTest*'`.
 * Alles Beispieldaten: Relay-Zahlen aus tools/demo-relays.tsv, Namen und Adressen erfunden
 * (Adressen aus den Dokumentations-Netzen), wie bei den Bildern der Desktop-Version.
 */
@RunWith(ParameterizedRobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w400dp-h860dp-xhdpi")
class ScreenshotTest(private val lang: String) {
    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun langs() = listOf(arrayOf("en"), arrayOf("de"))
    }

    @get:Rule
    val compose = createComposeRule()

    private val german get() = lang == "de"

    private val relays by lazy {
        RelayStats.fromTsv(File("../../tools/demo-relays.tsv").readText()) ?: error("demo-relays.tsv")
    }

    private val selection = Selection(middle = listOf("se"), exit = listOf("ch"), exclude = PRESETS.first().second)

    private val circuit = listOf(
        Hop("A".repeat(40), "Wiesel", "de", "192.0.2.17"),
        Hop("B".repeat(40), "nordlicht", "se", "198.51.100.4"),
        Hop("C".repeat(40), "alpenexit", "ch", "203.0.113.47"),
    )

    private val actions = MainActions({}, {}, {}, {}, {}, {})

    /** Erfundener Verkehr der letzten Minute: Grundlast mit zwei Spitzen (eine Seite lädt). */
    private fun rates(scale: Double, seed: Int): List<Long> = (0 until HISTORY).map { i ->
        val wave = 0.55 + 0.35 * kotlin.math.sin((i + seed) / 4.0) + 0.1 * kotlin.math.sin((i * 7 + seed) / 3.0)
        val burst = if (i in 38..44 || i in 12..15) 2.4 else 1.0
        (scale * wave * burst).toLong()
    }

    @Before
    fun locale() {
        RuntimeEnvironment.setQualifiers("+$lang")
    }

    private fun shoot(name: String, content: @Composable () -> Unit) {
        val dir = System.getProperty("kaskade.screenshots") ?: return
        // Animationen laufen endlos; die Uhr bleibt stehen und springt auf einen festen Zeitpunkt.
        compose.mainClock.autoAdvance = false
        compose.setContent { KaskadeTheme(content) }
        compose.mainClock.advanceTimeBy(1_200)
        val bitmap = compose.onRoot().captureToImage().asAndroidBitmap()
        val out = File(dir, if (german) "de/$name.png" else "$name.png")
        out.parentFile?.mkdirs()
        out.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test
    fun connected() = shoot("connected") {
        MainScreen(
            Status(
                phase = Phase.Connected, bootstrap = 100, circuit = circuit, rx = 48_600_000, tx = 3_900_000,
                rxRates = rates(520_000.0, 0), txRates = rates(48_000.0, 9),
            ),
            selection, relays, "1.3.1 · Tor 0.4.9.18", german, actions,
        )
    }

    @Test
    fun connecting() = shoot("connecting") {
        MainScreen(
            Status(phase = Phase.Starting, bootstrap = 75, summary = "Connecting to a relay to build circuits"),
            selection, relays, "1.3.1 · Tor 0.4.9.18", german, actions,
        )
    }

    @Test
    fun countries() = shoot("countries") {
        CountryScreen(Tab.Exit, selection, relays, german, onTab = {}, onChange = {}, onBack = {})
    }

    @Test
    fun log() = shoot("log") {
        LogScreen(
            listOf(
                "14:02:11 " + (if (german) "Start: kaskade 1.3.1, Tor 0.4.9.18.1, Android 16 (API 36)" else "Starting: kaskade 1.3.1, Tor 0.4.9.18.1, Android 16 (API 36)"),
                "14:02:11 " + (if (german) "Länder: MiddleNodes {se}; ExitNodes {ch}" else "Countries: MiddleNodes {se}; ExitNodes {ch}"),
                "14:02:12 Tor [NOTICE] Bootstrapped 5% (conn): Connecting to a relay",
                "14:02:14 Tor [NOTICE] Bootstrapped 75% (enough_dirinfo): Loaded enough directory info to build circuits",
                "14:02:16 Tor [NOTICE] Bootstrapped 100% (done): Done",
                "14:02:17 " + (if (german) "Pfad: DE Wiesel → SE nordlicht → CH alpenexit" else "Path: DE Wiesel → SE nordlicht → CH alpenexit"),
            ),
            onShare = {}, onClear = {}, onBack = {},
        )
    }
}
