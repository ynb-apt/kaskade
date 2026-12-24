import com.android.build.api.variant.FilterConfiguration
import java.io.ByteArrayOutputStream
import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

// Eine Versionsnummer für Desktop und Android: die aus Cargo.toml.
val cargoVersion: String = providers.fileContents(rootProject.layout.projectDirectory.file("../Cargo.toml"))
    .asText.get().lineSequence()
    .first { it.startsWith("version = ") }
    .substringAfter('"').substringBefore('"')
val versionParts = cargoVersion.split('.').map { it.toInt() }

// Versionscode: 1.5.0 → 10500, dahinter hängt jede APK eine Ziffer für ihren Prozessor (105001, 105002,
// 105004). So hat jede APK ihren eigenen Code, wie ihn F-Droid-Paketquellen brauchen, und ein Handy, das
// beides kann, bekommt die 64-Bit-APK. Die Ziffern dürfen sich nie ändern. Die Änderungshinweise in
// fastlane/metadata/android/*/changelogs/ heißen nach dem Code ohne Ziffer (10500.txt).
val baseVersionCode = versionParts[0] * 10000 + versionParts[1] * 100 + versionParts[2]
val abiVersionDigits = mapOf("armeabi-v7a" to 1, "arm64-v8a" to 2, "x86_64" to 4)

// Signierschlüssel für Releases kommt aus Umgebungsvariablen (GitHub-Secrets), nie aus dem Repo.
val keystorePath: String? = providers.environmentVariable("KASKADE_KEYSTORE").orNull

/** Erzeugt die Länder-Tabelle aus src/countries.rs, damit es nur eine Quelle gibt. */
abstract class GenerateCountries : DefaultTask() {
    @get:InputFile
    abstract val source: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val row = Regex("""c!\("([a-z]{2})", "([^"]*)", "([^"]*)", (-?[0-9.]+), (-?[0-9.]+)\)""")
        val rows = row.findAll(source.get().asFile.readText()).map { m ->
            val (cc, de, en, lat, lon) = m.destructured
            "    Country(\"$cc\", \"$de\", \"$en\", $lat, $lon),"
        }.toList()
        check(rows.size > 200) { "Nur ${rows.size} Länder in ${source.get().asFile} gefunden" }
        val dir = outputDir.get().asFile.resolve("io/github/ynb_apt/kaskade")
        dir.deleteRecursively()
        dir.mkdirs()
        dir.resolve("CountryTable.kt").writeText(
            "// Erzeugt aus src/countries.rs (Gradle-Task generateCountries). Nicht von Hand ändern.\n" +
                "package io.github.ynb_apt.kaskade\n\n" +
                "internal val COUNTRY_TABLE: List<Country> = listOf(\n" +
                rows.joinToString("\n") + "\n)\n",
        )
    }
}

val generateCountries = tasks.register<GenerateCountries>("generateCountries") {
    source.set(rootProject.layout.projectDirectory.file("../src/countries.rs"))
    outputDir.set(layout.buildDirectory.dir("generated/countries"))
}

/** Erzeugt die eingebauten Bridges aus src/bridges.rs, damit Desktop und App dieselben nutzen. */
abstract class GenerateBridges : DefaultTask() {
    @get:InputFile
    abstract val source: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val text = source.get().asFile.readText()
        fun list(name: String): List<String> {
            val block = Regex("""pub const $name: &\[&str\] = &\[(.*?)\];""", RegexOption.DOT_MATCHES_ALL)
                .find(text)?.groupValues?.get(1) ?: error("$name fehlt in ${source.get().asFile}")
            return Regex("\"([^\"]+)\"").findAll(block).map { it.groupValues[1] }.toList()
                .also { check(it.isNotEmpty()) { "$name ist leer" } }
        }
        fun kotlin(name: String) = "internal val BUILTIN_$name: List<String> = listOf(\n" +
            list(name).joinToString("") { "    \"$it\",\n" } + ")\n"
        val dir = outputDir.get().asFile.resolve("io/github/ynb_apt/kaskade")
        dir.deleteRecursively()
        dir.mkdirs()
        dir.resolve("BridgeTable.kt").writeText(
            "// Erzeugt aus src/bridges.rs (Gradle-Task generateBridges). Nicht von Hand ändern.\n" +
                "package io.github.ynb_apt.kaskade\n\n" +
                listOf("OBFS4", "SNOWFLAKE", "MEEK").joinToString("\n") { kotlin(it) },
        )
    }
}

val generateBridges = tasks.register<GenerateBridges>("generateBridges") {
    source.set(rootProject.layout.projectDirectory.file("../src/bridges.rs"))
    outputDir.set(layout.buildDirectory.dir("generated/bridges"))
}

/**
 * Baut wgsocks (android/wgsocks: WireGuard für Tor) mit cargo für jeden Prozessor der APKs und
 * legt es als lib/<abi>/libwgsocks.so in die APK; die App startet es als eigenes Programm.
 * Braucht Rust (rustup) mit den Android-Zielen:
 *   rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
 * Fehlt ein Ziel, fehlt WireGuard nur in der APK dieses Prozessors (Warnung). In der CI
 * (Umgebungsvariable CI=true) ist das ein Fehler, damit kein Release ohne WireGuard entsteht.
 */
abstract class BuildWgsocks : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Internal
    abstract val crateDir: DirectoryProperty

    @get:Internal
    abstract val targetDir: DirectoryProperty

    /** cargo von rustup; anderes mit -Pcargo=/pfad/zu/cargo. */
    @get:Input
    abstract val cargo: Property<String>

    @get:Input
    abstract val ndkPath: Property<String>

    @get:Input
    abstract val minSdk: Property<Int>

    @get:Input
    abstract val strict: Property<Boolean>

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @get:Inject
    abstract val exec: ExecOperations

    @TaskAction
    fun build() {
        // ABI der APK, Rust-Ziel, Präfix der Compiler im NDK.
        val abis = listOf(
            Triple("arm64-v8a", "aarch64-linux-android", "aarch64-linux-android"),
            Triple("armeabi-v7a", "armv7-linux-androideabi", "armv7a-linux-androideabi"),
            Triple("x86_64", "x86_64-linux-android", "x86_64-linux-android"),
        )
        val os = System.getProperty("os.name").lowercase()
        val host = when {
            "mac" in os -> "darwin-x86_64"
            "windows" in os -> "windows-x86_64"
            else -> "linux-x86_64"
        }
        val (cmd, exe) = if ("windows" in os) ".cmd" to ".exe" else "" to ""
        val bin = File(ndkPath.get(), "toolchains/llvm/prebuilt/$host/bin")
        val crate = crateDir.get().asFile
        val out = outputDir.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        fun missing(text: String) {
            if (strict.get()) throw GradleException(text)
            logger.warn("w: $text")
        }
        // Welche Ziele hat die Rust-Installation? rustc neben cargo, damit es dieselbe ist.
        val cargoFile = File(cargo.get())
        val rustc = if (cargoFile.isAbsolute) cargoFile.resolveSibling("rustc$exe").path else "rustc"
        val sysroot = runCatching {
            ByteArrayOutputStream().also { buf ->
                exec.exec {
                    commandLine(rustc, "--print", "sysroot")
                    workingDir = crate
                    standardOutput = buf
                }
            }.toString().trim()
        }.getOrElse {
            missing("Rust nicht gefunden ($rustc): Die APKs bekommen kein WireGuard.")
            return
        }
        // Keine Pfade dieses Rechners im Programm (Fehlermeldungen von Rust enthalten Quellpfade).
        val cargoHome = System.getenv("CARGO_HOME") ?: File(System.getProperty("user.home"), ".cargo").path
        val rustflags = listOf(
            "--remap-path-prefix=${crate.absolutePath}=wgsocks",
            "--remap-path-prefix=$cargoHome=cargo",
            "-Clink-arg=-Wl,--build-id=none",
        ).joinToString("\u001f")
        for ((abi, triple, cc) in abis) {
            if (!File(sysroot, "lib/rustlib/$triple").isDirectory) {
                missing("Rust-Ziel $triple fehlt (rustup target add $triple): Die APK für $abi bekommt kein WireGuard.")
                continue
            }
            val clang = File(bin, "$cc${minSdk.get()}-clang$cmd").absolutePath
            val env = triple.replace('-', '_')
            exec.exec {
                commandLine(cargo.get(), "build", "--release", "--locked", "--target", triple)
                workingDir = crate
                environment("CARGO_TARGET_${env.uppercase()}_LINKER", clang)
                // ring übersetzt C und Assembler mit dem Compiler des NDK.
                environment("CC_$env", clang)
                environment("AR_$env", File(bin, "llvm-ar$exe").absolutePath)
                environment("CARGO_TARGET_DIR", targetDir.get().asFile.absolutePath)
                // Dasselbe rustc wie oben: Sonst nimmt cargo das erste im PATH, etwa Debians rustc
                // ohne Android-Ziele, wenn rustup nicht im PATH steht.
                environment("RUSTC", rustc)
                environment("CARGO_ENCODED_RUSTFLAGS", rustflags)
            }
            targetDir.get().asFile.resolve("$triple/release/wgsocks$exe")
                .copyTo(out.resolve("$abi/libwgsocks.so"), overwrite = true)
        }
    }
}

android {
    namespace = "io.github.ynb_apt.kaskade"
    compileSdk {
        // tor-android und Compose verlangen mindestens 37.1.
        version = release(37) {
            minorApiLevel = 2
        }
    }
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "io.github.ynb_apt.kaskade"
        minSdk = 29
        targetSdk = 36
        // Gilt nur für eine APK ohne Prozessor (die es mit den Splits unten nicht gibt).
        versionCode = baseVersionCode * 10
        versionName = cargoVersion

        externalNativeBuild {
            ndkBuild {
                // hev-jni.c registriert seine Funktionen an der Klasse PKGNAME/CLSNAME.
                arguments += listOf(
                    "APP_CFLAGS+=-O3 -DPKGNAME=io/github/ynb_apt/kaskade -DCLSNAME=Tunnel -ffile-prefix-map=${rootDir}=.",
                    "APP_LDFLAGS+=-Wl,--build-id=none",
                )
                // Nur unsere Bibliothek (siehe Android.mk), nicht die beiden Ziele von hev.
                targets += "kaskade-tunnel"
            }
        }
    }

    externalNativeBuild {
        ndkBuild {
            path = file("src/main/jni/Android.mk")
        }
    }

    // Eine APK je Prozessor: aktuelle Handys (arm64), ältere 32-Bit-Handys (armeabi-v7a) sowie
    // Chromebooks und Emulatoren (x86_64). Eine APK für alle wäre dreimal so groß, weil Tor und
    // die Bridge-Bibliothek je Prozessor dabei sind. 32-Bit-x86 gibt es bei IPtProxy nicht.
    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "armeabi-v7a", "x86_64")
            isUniversalApk = false
        }
    }

    signingConfigs {
        if (keystorePath != null) {
            create("release") {
                storeFile = file(keystorePath)
                storePassword = providers.environmentVariable("KASKADE_KEYSTORE_PASSWORD").get()
                keyAlias = providers.environmentVariable("KASKADE_KEY_ALIAS").get()
                keyPassword = providers.environmentVariable("KASKADE_KEY_PASSWORD").get()
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (keystorePath != null) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }

    androidResources {
        localeFilters += listOf("en", "de", "es", "fr", "fa")
    }

    bundle {
        // Der Diagnosebericht braucht die englischen Texte auch auf einem persischen Handy.
        language { enableSplit = false }
    }

    packaging {
        jniLibs {
            // Komprimiert packen: Die Bridge-Bibliothek (Go) ist 25 MB groß, gepackt etwa 9 MB.
            // So bleibt der Download klein (wichtig, wo Tor gebraucht wird und das Netz langsam
            // ist); Android entpackt die Bibliotheken bei der Installation.
            useLegacyPackaging = true
        }
    }

    dependenciesInfo {
        // Nur für den Play Store gedacht und mit Googles Schlüssel verschlüsselt.
        includeInApk = false
        includeInBundle = false
    }

    lint {
        abortOnError = true
        checkReleaseBuilds = false
    }

    testOptions {
        // Für die Screenshot-Tests mit Robolectric: Ressourcen, Schrift und Weltkarte.
        unitTests.isIncludeAndroidResources = true
    }
}

// Screenshots für README und App-Stores (fastlane/metadata/android) nur auf Wunsch:
//   ./gradlew testDebugUnitTest -Pscreenshots --tests '*ScreenshotTest*'
// Mit -Pscreenshots=/ordner landen sie dort, samt Bildern, die nicht in die Stores gehören.
// Robolectric lädt dafür beim ersten Mal ein Android-Abbild (~150 MB) von Maven Central.
val screenshots = providers.gradleProperty("screenshots").isPresent
val screenshotCheck = providers.gradleProperty("screenshots").orNull?.takeIf { it.isNotBlank() }
val screenshotDir = screenshotCheck ?: rootProject.layout.projectDirectory.dir("../fastlane/metadata/android").asFile.absolutePath
tasks.withType<Test>().configureEach {
    if (screenshots) {
        systemProperty("kaskade.screenshots", screenshotDir)
        systemProperty("kaskade.screenshots.all", screenshotCheck != null)
        systemProperty("robolectric.pixelCopyRenderMode", "hardware")
        outputs.upToDateWhen { false }
    } else {
        exclude("**/ScreenshotTest*")
    }
}

val buildWgsocks = tasks.register<BuildWgsocks>("buildWgsocks") {
    val crate = rootProject.layout.projectDirectory.dir("wgsocks")
    crateDir.set(crate)
    sources.from(crate.dir("src"), crate.file("Cargo.toml"), crate.file("Cargo.lock"))
    targetDir.set(layout.buildDirectory.dir("wgsocks"))
    val rustup = File(System.getProperty("user.home"), ".cargo/bin/cargo")
    cargo.set(providers.gradleProperty("cargo").orElse(if (rustup.canExecute()) rustup.path else "cargo"))
    ndkPath.set(androidComponents.sdkComponents.ndkDirectory.map { it.asFile.absolutePath })
    minSdk.set(android.defaultConfig.minSdk ?: 29)
    strict.set(providers.environmentVariable("CI").map { it == "true" }.orElse(false))
    outputDir.set(layout.buildDirectory.dir("generated/wgsocks"))
}

androidComponents {
    onVariants { variant ->
        variant.sources.kotlin?.addGeneratedSourceDirectory(generateCountries, GenerateCountries::outputDir)
        variant.sources.kotlin?.addGeneratedSourceDirectory(generateBridges, GenerateBridges::outputDir)
        variant.sources.jniLibs?.addGeneratedSourceDirectory(buildWgsocks, BuildWgsocks::outputDir)
        // Dieselbe Weltkarte wie in der Desktop-Version.
        variant.sources.assets?.addStaticSourceDirectory("../../assets")
        // Eigener Versionscode je APK, siehe abiVersionDigits.
        for (output in variant.outputs) {
            val abi = output.filters.find { it.filterType == FilterConfiguration.FilterType.ABI }?.identifier ?: continue
            val digit = abiVersionDigits[abi] ?: throw GradleException("Keine Versionsziffer für $abi in abiVersionDigits")
            output.versionCode.set(baseVersionCode * 10 + digit)
        }
    }
}

dependencies {
    implementation(libs.tor.android)
    implementation(libs.iptproxy)
    implementation(libs.androidx.activity.compose)
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    testImplementation(libs.junit)
    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.compose.ui.test.junit4)
    testImplementation(libs.robolectric)
    debugImplementation(libs.compose.ui.test.manifest)
}
