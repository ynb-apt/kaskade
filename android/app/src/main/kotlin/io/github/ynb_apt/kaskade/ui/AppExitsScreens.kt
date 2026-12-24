package io.github.ynb_apt.kaskade.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.ynb_apt.kaskade.AppRules
import io.github.ynb_apt.kaskade.Countries
import io.github.ynb_apt.kaskade.ExitRules
import io.github.ynb_apt.kaskade.R
import io.github.ynb_apt.kaskade.RelayStats
import io.github.ynb_apt.kaskade.Selection
import java.util.Locale

/** „Exit pro App“: die Apps, solche mit eigenem Exit-Land zuerst. Antippen öffnet [AppExitScreen]. */
@Composable
fun AppExitsScreen(
    rules: ExitRules,
    apps: List<AppInfo>?,
    tor: AppRules,
    selection: Selection,
    onPick: (String) -> Unit,
    onBack: () -> Unit,
) {
    val color = Tab.Exit.color()
    val search = rememberTextFieldState()
    val query = search.text.toString().trim().lowercase()
    ScreenColumn(scroll = false) {
        ScreenHeader(stringResource(R.string.app_exits), color, onBack)
        Hint(stringResource(R.string.app_exits_hint))
        InputField(search, "⌕ " + stringResource(R.string.search_apps), color, singleLine = true)
        if (apps == null) {
            Hint(stringResource(R.string.apps_loading), color = K.Faint)
            return@ScreenColumn
        }
        val rows = remember(apps, query, rules) {
            // Auch Regeln für Apps, die es nicht mehr gibt, sonst ließen sie sich nicht löschen.
            val gone = (rules.byPackage.keys - apps.map { it.pkg }.toSet()).map { AppInfo(it, it) }
            (apps + gone).filter { it.matches(query) }
                .sortedWith(compareBy<AppInfo> { it.pkg !in rules.byPackage }.thenBy { it.label.lowercase() })
        }
        LazyColumn(Modifier.weight(1f).padding(top = 6.dp)) {
            items(rows, key = { it.pkg }) { app ->
                val cc = rules.byPackage[app.pkg]
                val covered = tor.covers(app.pkg)
                val excluded = cc != null && selection.isExcluded(cc)
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (cc != null) color.copy(alpha = 0.08f) else Color.Transparent)
                        .clickable { onPick(app.pkg) }
                        .padding(horizontal = 6.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    AppLabel(app, strong = cc != null, Modifier.weight(1f))
                    Text(
                        when {
                            !covered -> stringResource(R.string.app_exit_outside)
                            cc == null -> stringResource(R.string.automatic)
                            excluded -> "✕ ${flag(cc)} ${cc.uppercase()}"
                            else -> "${flag(cc)} ${cc.uppercase()}"
                        },
                        Modifier.padding(start = 10.dp),
                        color = if (!covered || cc == null) K.Dim else if (excluded) K.Red else color,
                        fontWeight = if (covered && cc != null) FontWeight.Bold else FontWeight.Normal,
                    )
                    Text("  ›", color = K.Dim)
                }
            }
        }
    }
}

/** Das Exit-Land einer App: automatisch wie alle anderen oder genau ein Land. */
@Composable
fun AppExitScreen(
    app: AppInfo,
    chosen: String?,
    selection: Selection,
    relays: RelayStats,
    locale: Locale,
    onChange: (String?) -> Unit,
    onBack: () -> Unit,
) {
    val haptics = LocalHapticFeedback.current
    val color = Tab.Exit.color()
    val search = rememberTextFieldState()
    val query = search.text.toString()
    val pick: (String?) -> Unit = {
        haptics.performHapticFeedback(HapticFeedbackType.Confirm)
        onChange(it)
    }
    ScreenColumn(scroll = false) {
        ScreenHeader(stringResource(R.string.app_exits), color, onBack)
        AppLabel(app, strong = true, Modifier.padding(horizontal = 6.dp, vertical = 8.dp))
        if (chosen != null && selection.isExcluded(chosen)) {
            Hint("⚠ " + stringResource(R.string.app_exit_excluded, Countries.name(chosen, locale)), color = K.Warn)
        }
        InputField(search, "⌕ " + stringResource(R.string.search), color, singleLine = true)
        // Gesperrte Länder und solche ohne Exits stehen nicht zur Wahl.
        val rows = remember(query, relays, selection, chosen) {
            sortedCountries(Tab.Exit, relays).filter { c ->
                val usable = !selection.isExcluded(c.code) && (relays.isEmpty || relays.get(c.code).exits > 0)
                (usable || c.code == chosen) && Countries.matches(c, query, locale)
            }
        }
        val shown = Selection(exit = listOfNotNull(chosen), exclude = selection.exclude)
        val most = remember(relays) { relays.byCc.values.maxOfOrNull { it.exits } ?: 0 }
        LazyColumn(Modifier.weight(1f).padding(top = 6.dp)) {
            if (query.isBlank()) {
                item {
                    val on = chosen == null
                    Row(
                        Modifier
                            .padding(vertical = 2.dp)
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(6.dp))
                            .background(if (on) color.copy(alpha = 0.12f) else Color.Transparent)
                            .clickable { pick(null) }
                            .padding(horizontal = 8.dp, vertical = 11.dp),
                    ) {
                        Text(if (on) "[x]" else "[ ]", color = if (on) color else K.Dim, fontWeight = FontWeight.Bold)
                        Text(" " + stringResource(R.string.automatic), color = K.Text)
                        Text(" · " + stringResource(R.string.app_exit_automatic), Modifier.weight(1f), color = K.Dim)
                    }
                }
            }
            items(rows, key = { it.code }) { c -> CountryRow(c, Tab.Exit, shown, relays, most, locale) { pick(c.code) } }
            item { Hint(stringResource(R.string.app_exit_limits)) }
        }
    }
}
