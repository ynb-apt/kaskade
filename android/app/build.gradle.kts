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
        versionCode = versionParts[0] * 10000 + versionParts[1] * 100 + versionParts[2]
        versionName = cargoVersion

        ndk {
            // Pixel und andere aktuelle Handys; 32-Bit-ARM und x86 lohnen sich nicht.
            abiFilters += "arm64-v8a"
        }
        externalNativeBuild {
            ndkBuild {
                // hev-jni.c registriert seine Funktionen an der Klasse PKGNAME/CLSNAME.
                arguments += listOf(
                    "APP_CFLAGS+=-O3 -DPKGNAME=io/github/ynb_apt/kaskade -DCLSNAME=Tunnel -ffile-prefix-map=${rootDir}=.",
                    "APP_LDFLAGS+=-Wl,--build-id=none",
                )
                // Nur die Bibliothek, nicht das eigenständige Programm aus hev.
                targets += "hev-socks5-tunnel"
            }
        }
    }

    externalNativeBuild {
        ndkBuild {
            path = file("src/main/jni/Android.mk")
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
        localeFilters += listOf("en", "de")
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

// Screenshots für das README (docs/screenshots/android) nur auf Wunsch:
//   ./gradlew testDebugUnitTest -Pscreenshots --tests '*ScreenshotTest*'
// Robolectric lädt dafür beim ersten Mal ein Android-Abbild (~150 MB) von Maven Central.
val screenshots = providers.gradleProperty("screenshots").isPresent
val screenshotDir = rootProject.layout.projectDirectory.dir("../docs/screenshots/android").asFile.absolutePath
tasks.withType<Test>().configureEach {
    if (screenshots) {
        systemProperty("kaskade.screenshots", screenshotDir)
        systemProperty("robolectric.pixelCopyRenderMode", "hardware")
        outputs.upToDateWhen { false }
    } else {
        exclude("**/ScreenshotTest*")
    }
}

androidComponents {
    onVariants { variant ->
        variant.sources.kotlin?.addGeneratedSourceDirectory(generateCountries, GenerateCountries::outputDir)
        // Dieselbe Weltkarte wie in der Desktop-Version.
        variant.sources.assets?.addStaticSourceDirectory("../../assets")
    }
}

dependencies {
    implementation(libs.tor.android)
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
