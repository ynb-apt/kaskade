package io.github.ynb_apt.kaskade

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import androidx.compose.runtime.Composable
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import io.github.ynb_apt.kaskade.ui.AppExitScreen
import io.github.ynb_apt.kaskade.ui.AppExitsScreen
import io.github.ynb_apt.kaskade.ui.AppInfo
import io.github.ynb_apt.kaskade.ui.AppsScreen
import io.github.ynb_apt.kaskade.ui.BridgesScreen
import io.github.ynb_apt.kaskade.ui.CountryScreen
import io.github.ynb_apt.kaskade.ui.DiagnosisScreen
import io.github.ynb_apt.kaskade.ui.ExtrasState
import io.github.ynb_apt.kaskade.ui.KaskadeTheme
import io.github.ynb_apt.kaskade.ui.LogScreen
import io.github.ynb_apt.kaskade.ui.MainActions
import io.github.ynb_apt.kaskade.ui.MainScreen
import io.github.ynb_apt.kaskade.ui.ProfilesScreen
import io.github.ynb_apt.kaskade.ui.Tab
import io.github.ynb_apt.kaskade.ui.WgInfo
import io.github.ynb_apt.kaskade.ui.WireguardScreen
import java.io.File
import java.util.Locale
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Bilder der Oberfläche für README und App-Stores (fastlane/metadata/android), gerendert ohne
 * Handy (Robolectric). Läuft nur mit `./gradlew testDebugUnitTest -Pscreenshots --tests '*ScreenshotTest*'`.
 * Die Zahl vorn im Namen ist die Reihenfolge in F-Droid und IzzyOnDroid.
 * Alles Beispieldaten: Relay-Zahlen aus tools/demo-relays.tsv, Namen und Adressen erfunden
 * (Adressen aus den Dokumentations-Netzen), wie bei den Bildern der Desktop-Version.
 */
@RunWith(ParameterizedRobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w400dp-h860dp-xhdpi")
class ScreenshotTest(private val lang: String) {
    companion object {
        private const val VERSION = "1.5.0 · Tor 0.4.9.18"

        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun langs() =
            (listOf("en", "de") + if (System.getProperty("kaskade.screenshots.all") == "true") listOf("es", "fr", "fa") else emptyList())
                .map { arrayOf(it) }
    }

    @get:Rule
    val compose = createComposeRule()

    private val german get() = lang == "de"

    private val locale: Locale get() = Locale.forLanguageTag(lang)

    private val relays by lazy {
        RelayStats.fromTsv(File("../../tools/demo-relays.tsv").readText()) ?: error("demo-relays.tsv")
    }

    private val selection = Selection(exit = listOf("ch", "at"), exclude = PRESETS.first().second)

    private val circuit = listOf(
        Hop("A".repeat(40), "Wiesel", "de", "192.0.2.17"),
        Hop("B".repeat(40), "nordlicht", "se", "198.51.100.4"),
        Hop("C".repeat(40), "alpenexit", "ch", "203.0.113.47"),
    )

    private val actions = MainActions({}, {}, {}, {}, {}, {})

    private val profiles = listOf(
        Profile(if (german) "Alpen ohne 5 Eyes" else "Alps, no 5 Eyes", selection, BridgeMode.Off),
        Profile(if (german) "Unterwegs" else "Travel", Selection(exit = listOf("nl", "de")), BridgeMode.Snowflake),
        Profile(if (german) "Nordisch" else "Nordic", Selection(entry = listOf("de"), middle = listOf("fi"), exit = listOf("is", "no"), exclude = PRESETS[1].second)),
    )

    /** Erfundene Apps mit einfarbigen Symbolen; Paketnamen aus example.org/example.com. */
    private val demoApps by lazy {
        listOf(
            "Bank" to 0xFF2E7D5B, "Browser" to 0xFF3D6FD1, "Chat" to 0xFF5A9BE0, "Karten" to 0xFF3BAF6A,
            "Mail" to 0xFFD0533F, "Musik" to 0xFFE0A030, "News" to 0xFF8E6AD8, "Spiel" to 0xFFD8578E,
            "Wetter" to 0xFF45B5C9,
        ).map { (name, color) ->
            val bmp = Bitmap.createBitmap(84, 84, Bitmap.Config.ARGB_8888)
            Canvas(bmp).drawRoundRect(0f, 0f, 84f, 84f, 22f, 22f, Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = color.toInt() })
            AppInfo("org.example." + name.lowercase(), name, bmp.asImageBitmap())
        }
    }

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

    private fun shoot(name: String, store: Boolean = true, content: @Composable () -> Unit) {
        val dir = System.getProperty("kaskade.screenshots") ?: return
        if (!store && System.getProperty("kaskade.screenshots.all") != "true") return
        // Animationen laufen endlos; die Uhr bleibt stehen und springt auf einen festen Zeitpunkt.
        compose.mainClock.autoAdvance = false
        compose.setContent { KaskadeTheme(content) }
        compose.mainClock.advanceTimeBy(1_200)
        val bitmap = compose.onRoot().captureToImage().asAndroidBitmap()
        val out = File(dir, "${mapOf("de" to "de-DE", "en" to "en-US")[lang] ?: lang}/images/phoneScreenshots/$name.png")
        out.parentFile?.mkdirs()
        out.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test
    fun connected() = shoot("1_connected") {
        MainScreen(
            Status(
                phase = Phase.Connected, bootstrap = 100, circuit = circuit, rx = 48_600_000, tx = 3_900_000,
                rxRates = rates(520_000.0, 0), txRates = rates(48_000.0, 9),
                exitCheck = ExitCheck(Verdict.Match, "203.0.113.47", "ch"),
            ),
            selection, relays, VERSION, locale, actions,
            ExtrasState(profiles.size, BridgeMode.Off, AppRules()),
        )
    }

    /** Die ganze Startseite in einem Bild mit allen Extras, nur zum Ansehen. */
    @Test
    fun wholeMainScreen() {
        RuntimeEnvironment.setQualifiers("+h1500dp")
        shoot("main_full", store = false) {
            MainScreen(
                Status(phase = Phase.Connected, bootstrap = 100, circuit = circuit), selection, relays, VERSION, locale, actions,
                ExtrasState(profiles.size, BridgeMode.Snowflake, AppRules(AppMode.Exclude, setOf("org.example.bank")), "proton-ch-42", 3),
            )
        }
    }

    @Test
    fun connecting() = shoot("6_connecting") {
        MainScreen(
            Status(phase = Phase.Starting, bootstrap = 75, summary = "Connecting to a relay to build circuits"),
            selection, relays, VERSION, locale, actions,
        )
    }

    @Test
    fun countries() = shoot("2_countries") {
        CountryScreen(Tab.Exit, selection, relays, bridges = false, locale, onTab = {}, onChange = {}, onBack = {})
    }

    /**
     * Symbol für die Stores (512 × 512): wie auf dem Startbildschirm, als abgerundetes Quadrat.
     * Über Compose gezeichnet; Robolectrics VectorDrawable rundet die Kreisbögen falsch.
     */
    @Test
    fun icon() {
        val dir = System.getProperty("kaskade.screenshots") ?: return
        if (german) return
        var painter: Painter? = null
        compose.setContent { painter = rememberVectorPainter(ImageVector.vectorResource(R.drawable.ic_launcher_foreground)) }
        compose.waitForIdle()
        val size = 512f
        val img = ImageBitmap(size.toInt(), size.toInt())
        CanvasDrawScope().draw(Density(1f), LayoutDirection.Ltr, androidx.compose.ui.graphics.Canvas(img), Size(size, size)) {
            drawRoundRect(Color(0xFF12141C), cornerRadius = CornerRadius(size * 0.22f))
            // Adaptive Symbole sind 108 dp groß, sichtbar sind die inneren 72 dp.
            val margin = size * 18f / 72f
            translate(-margin, -margin) { with(painter!!) { draw(Size(size + 2 * margin, size + 2 * margin)) } }
        }
        val out = File(dir, "en-US/images/icon.png")
        out.parentFile?.mkdirs()
        out.outputStream().use { img.asAndroidBitmap().compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test
    fun profiles() = shoot("3_profiles") {
        ProfilesScreen(profiles, onLoad = {}, onSave = {}, onDelete = {}, onExport = {}, onImport = {}, onBack = {})
    }

    @Test
    fun bridges() = shoot("4_bridges") {
        BridgesScreen(BridgeMode.Snowflake, "", onMode = {}, onCustom = {}, onBack = {})
    }

    @Test
    fun wireguard() = shoot("8_wireguard") {
        WireguardScreen(true, WgInfo("proton-ch-42", "203.0.113.80:51820", listOf("10.2.0.2/32")), onEnable = {}, onImport = {}, onRemove = {}, onBack = {})
    }

    @Test
    fun apps() = shoot("5_apps") {
        AppsScreen(AppRules(AppMode.Exclude, setOf("org.example.bank", "org.example.spiel")), demoApps, onRules = {}, onBack = {})
    }

    private val exitRules = ExitRules(mapOf("org.example.browser" to "ch", "org.example.musik" to "se", "org.example.news" to "us"))

    @Test
    fun appExits() = shoot("app_exits", store = false) {
        AppExitsScreen(exitRules, demoApps, AppRules(AppMode.Exclude, setOf("org.example.bank")), selection, onPick = {}, onBack = {})
    }

    @Test
    fun appExit() = shoot("app_exit", store = false) {
        AppExitScreen(demoApps[1], "ch", selection, relays, locale, onChange = {}, onBack = {})
    }

    /** Nicht für die Stores, nur zum Ansehen (-Pscreenshots=/ordner). */
    @Test
    fun diagnosis() = shoot("diagnosis", store = false) {
        val resources = LocalResources.current
        val facts = Diagnosis.Facts(
            "1.5.0", "0.4.9.18.1", "16", 36, "arm64-v8a", "Google Pixel 8a",
            vpnAllowed = true, alwaysOn = true, lockdown = false, batteryLimited = true, privateDns = "opportunistic",
            selection = selection.copy(exit = listOf("is")), relays = relays,
            bridgeMode = BridgeMode.Custom, customBridges = "webtunnel 192.0.2.7:443",
            status = Status(phase = Phase.Connected, exitCheck = ExitCheck(Verdict.Match)),
            log = listOf(EventLog.Entry(0, "", "Start: kaskade 1.5.0"), EventLog.Entry(65, "", "Tor [WARN] Problem at 192.0.2.7:443")),
        )
        DiagnosisScreen(Diagnosis.of(facts) { id, args -> resources.getString(id, *args) }, onShare = {}, onCopy = {}, onBack = {})
    }

    @Test
    fun log() = shoot("7_log") {
        LogScreen(
            listOf(
                "14:02:11 " + (if (german) "Start: kaskade 1.5.0, Tor 0.4.9.18.1, Android 16 (API 36)" else "Starting: kaskade 1.5.0, Tor 0.4.9.18.1, Android 16 (API 36)"),
                (if (german) "14:02:11 Länder: " else "14:02:11 Countries: ") + selection.torrc().trim().replace("\n", "; "),
                "14:02:12 Tor [NOTICE] Bootstrapped 5% (conn): Connecting to a relay",
                "14:02:14 Tor [NOTICE] Bootstrapped 75% (enough_dirinfo): Loaded enough directory info to build circuits",
                "14:02:16 Tor [NOTICE] Bootstrapped 100% (done): Done",
                "14:02:17 " + (if (german) "Pfad: DE Wiesel → SE nordlicht → CH alpenexit" else "Path: DE Wiesel → SE nordlicht → CH alpenexit"),
            ),
            onReport = {}, onClear = {}, onBack = {},
        )
    }
}
