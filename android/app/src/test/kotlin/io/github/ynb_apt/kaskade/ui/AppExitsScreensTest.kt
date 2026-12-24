package io.github.ynb_apt.kaskade.ui

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import io.github.ynb_apt.kaskade.AppMode
import io.github.ynb_apt.kaskade.AppRules
import io.github.ynb_apt.kaskade.Counts
import io.github.ynb_apt.kaskade.ExitRules
import io.github.ynb_apt.kaskade.RelayStats
import io.github.ynb_apt.kaskade.Selection
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], qualifiers = "en-w400dp-h860dp")
class AppExitsScreensTest {
    @get:Rule
    val compose = createComposeRule()

    private val apps = listOf("Bank", "Browser", "Chat", "Mail").map { AppInfo("org.example." + it.lowercase(), it) }
    private val selection = Selection(exclude = listOf("us"))

    private fun top(text: String) = compose.onNodeWithText(text).getUnclippedBoundsInRoot().top

    @Test
    fun appsWithRulesFirst() {
        var picked: String? = null
        val rules = ExitRules(mapOf("org.example.mail" to "ch", "org.example.chat" to "us", "org.example.gone" to "se"))
        compose.setContent {
            KaskadeTheme {
                AppExitsScreen(rules, apps, AppRules(AppMode.Exclude, setOf("org.example.bank")), selection, { picked = it }, {})
            }
        }
        assertEquals(listOf("Chat", "Mail", "Bank", "Browser"), listOf("Bank", "Browser", "Chat", "Mail").sortedBy { top(it) })
        compose.onNodeWithText("${flag("ch")} CH").assertIsDisplayed()
        compose.onNodeWithText("✕ ${flag("us")} US").assertIsDisplayed()
        compose.onNodeWithText("not through Tor").assertIsDisplayed()
        // Die Regel einer gelöschten App bleibt sichtbar, sonst ließe sie sich nicht entfernen.
        compose.onNodeWithText("${flag("se")} SE").performClick()
        assertEquals("org.example.gone", picked)
        compose.onNode(hasSetTextAction()).performTextInput("BRO")
        compose.onNodeWithText("Chat").assertDoesNotExist()
        compose.onNodeWithText("Browser").performClick()
        assertEquals("org.example.browser", picked)
    }

    @Test
    fun oneCountryOrAutomatic() {
        val picked = mutableListOf<String?>()
        val relays = RelayStats(
            mapOf("ch" to Counts(100, 50, 30, 1000, 400), "us" to Counts(900, 500, 300, 9000, 3000), "fr" to Counts(80, 40, 0, 800, 0)),
            1080, 0,
        )
        compose.setContent {
            KaskadeTheme { AppExitScreen(apps[1], null, selection, relays, Locale.ENGLISH, onChange = { picked += it }, onBack = {}) }
        }
        compose.onNodeWithText("Browser").assertIsDisplayed()
        // Gesperrt oder ohne Exits: nicht zur Wahl.
        for (name in listOf("United States", "France")) compose.onNode(hasText(name, substring = true)).assertDoesNotExist()
        compose.onNode(hasText("Switzerland", substring = true)).performClick()
        compose.onNodeWithText("[x]").performClick()
        assertEquals(listOf("ch", null), picked)
    }
}
