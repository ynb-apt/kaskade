plugins {
    alias(libs.plugins.android.application) apply false
    // Nur, damit diese Kotlin-Version geladen wird; AGP bringt Kotlin selbst mit.
    alias(libs.plugins.kotlin.android) apply false
    alias(libs.plugins.kotlin.compose) apply false
}
