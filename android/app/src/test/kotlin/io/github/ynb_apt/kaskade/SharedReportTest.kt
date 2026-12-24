package io.github.ynb_apt.kaskade

import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** Der kopierte Bericht soll im Issue lesbar sein, egal in welcher Sprache die App läuft. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class SharedReportTest {
    private fun report(lang: String): Diagnosis {
        RuntimeEnvironment.setQualifiers("+$lang")
        return Diagnosis.run(RuntimeEnvironment.getApplication())
    }

    @Test
    fun otherLanguagesAreCopiedInEnglish() {
        val fa = report("fa")
        assertTrue(fa.title, "گزارش عیب‌یابی" in fa.title)
        assertTrue(fa.text(), fa.text().lines().first().endsWith("Diagnostic report") && "\nCountries\n" in fa.text())
    }

    @Test
    fun germanAndEnglishStay() {
        val de = report("de")
        assertNull(de.english)
        assertTrue(de.text(), de.text().lines().first().endsWith("Diagnosebericht"))
        assertNull(report("en").english)
    }
}
