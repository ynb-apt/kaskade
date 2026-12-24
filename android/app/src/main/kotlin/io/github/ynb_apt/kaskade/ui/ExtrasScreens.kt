package io.github.ynb_apt.kaskade.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.ynb_apt.kaskade.AppMode
import io.github.ynb_apt.kaskade.AppRules
import io.github.ynb_apt.kaskade.BridgeMode
import io.github.ynb_apt.kaskade.Profile
import io.github.ynb_apt.kaskade.R
import io.github.ynb_apt.kaskade.Selection

/** Eine installierte App für die Listen. */
data class AppInfo(val pkg: String, val label: String, val icon: ImageBitmap? = null) {
    /** [query] klein geschrieben; leer passt immer. */
    fun matches(query: String): Boolean = query.isEmpty() || label.lowercase().contains(query) || pkg.contains(query)
}

/** Die importierte WireGuard-Config für die Anzeige. */
data class WgInfo(val name: String, val endpoint: String, val addresses: List<String>)

/** Stand der Extras für die Startseite. */
data class ExtrasState(
    val profiles: Int = 0,
    val bridges: BridgeMode = BridgeMode.Off,
    val apps: AppRules = AppRules(),
    /** Name der WireGuard-Config, wenn WireGuard vor Tor eingeschaltet ist. */
    val wireguard: String? = null,
    /** So viele Apps haben ein eigenes Exit-Land. */
    val appExits: Int = 0,
)

/** Was die Extras an die Activity melden. */
class ExtrasActions(
    val openProfiles: () -> Unit,
    val openBridges: () -> Unit,
    val openApps: () -> Unit,
    val openLicenses: () -> Unit = {},
    val openWireguard: () -> Unit = {},
    val openAppExits: () -> Unit = {},
)

/** Kasten „Extras“ auf der Startseite: Profile, Bridges, WireGuard und Regeln für Apps mit ihrem Stand. */
@Composable
fun ExtrasPanel(state: ExtrasState, actions: ExtrasActions) {
    Panel(stringResource(R.string.extras), accent = K.Extras) {
        ExtrasRow(
            stringResource(R.string.profiles),
            pluralStringResource(R.plurals.profiles_count, state.profiles, state.profiles),
            K.Vpn,
            actions.openProfiles,
        )
        Divider()
        ExtrasRow(
            stringResource(R.string.bridges),
            bridgeLabel(state.bridges),
            if (state.bridges == BridgeMode.Off) K.Faint else K.Extras,
            actions.openBridges,
        )
        Divider()
        ExtrasRow(
            stringResource(R.string.wireguard),
            state.wireguard ?: stringResource(R.string.bridge_off),
            if (state.wireguard == null) K.Faint else K.Vpn,
            actions.openWireguard,
        )
        Divider()
        ExtrasRow(
            stringResource(R.string.apps),
            appsSummary(state.apps),
            if (state.apps.effective == AppMode.All) K.Faint else K.Warn,
            actions.openApps,
        )
        Divider()
        ExtrasRow(
            stringResource(R.string.app_exits),
            if (state.appExits == 0) stringResource(R.string.bridge_off) else pluralStringResource(R.plurals.app_exits_count, state.appExits, state.appExits),
            if (state.appExits == 0) K.Faint else Tab.Exit.color(),
            actions.openAppExits,
        )
    }
}

@Composable
private fun Divider() = Box(Modifier.fillMaxWidth().height(1.dp).background(K.Border.copy(alpha = 0.45f)))

@Composable
private fun ExtrasRow(title: String, value: String, color: Color, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(4.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            title.uppercase(),
            Modifier.weight(1f),
            color = K.Faint,
            fontWeight = FontWeight.Bold,
            style = spacedLabel(),
        )
        Text(value, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyMedium)
        Text("  ›", color = K.Dim, style = MaterialTheme.typography.titleMedium)
    }
}

@Composable
fun bridgeLabel(m: BridgeMode): String = when (m) {
    BridgeMode.Off -> stringResource(R.string.bridge_off)
    BridgeMode.Obfs4 -> "obfs4"
    BridgeMode.Snowflake -> "Snowflake"
    BridgeMode.Meek -> "meek"
    BridgeMode.Custom -> stringResource(R.string.bridge_custom)
}

@Composable
private fun bridgeDescription(m: BridgeMode): String = stringResource(
    when (m) {
        BridgeMode.Off -> R.string.bridge_off_desc
        BridgeMode.Obfs4 -> R.string.bridge_obfs4_desc
        BridgeMode.Snowflake -> R.string.bridge_snowflake_desc
        BridgeMode.Meek -> R.string.bridge_meek_desc
        BridgeMode.Custom -> R.string.bridge_custom_desc
    },
)

@Composable
fun appsSummary(r: AppRules): String = when (r.effective) {
    AppMode.All -> stringResource(R.string.apps_all)
    AppMode.Exclude -> pluralStringResource(R.plurals.apps_excluded, r.packages.size, r.packages.size)
    AppMode.Only -> pluralStringResource(R.plurals.apps_only, r.packages.size, r.packages.size)
}

/** Kopfzeile der Unteransichten: zurück links, Titel rechts in der Farbe des Bereichs. */
@Composable
fun ScreenHeader(title: String, color: Color, onBack: () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(
            "‹ " + stringResource(R.string.back),
            Modifier.clip(RoundedCornerShape(6.dp)).clickable(onClick = onBack).padding(vertical = 10.dp, horizontal = 4.dp),
            color = K.Faint,
        )
        Spacer(Modifier.weight(1f))
        Text(title.uppercase(), color = color, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleMedium)
    }
}

@Composable
internal fun ScreenColumn(scroll: Boolean = true, content: @Composable ColumnScope.() -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .kaskadeBackground()
            .safeDrawingPadding()
            .then(if (scroll) Modifier.verticalScroll(rememberScrollState()) else Modifier)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        content = content,
    )
}

@Composable
internal fun Hint(text: String, modifier: Modifier = Modifier, color: Color = K.Dim) {
    Text(text, modifier.padding(vertical = 8.dp), color = color, style = MaterialTheme.typography.bodySmall)
}

/** Ein- oder mehrzeiliges Eingabefeld im Stil der Suche. */
@Composable
internal fun InputField(state: TextFieldState, placeholder: String, color: Color, singleLine: Boolean, modifier: Modifier = Modifier) {
    val empty = state.text.isEmpty()
    BasicTextField(
        state = state,
        lineLimits = if (singleLine) TextFieldLineLimits.SingleLine else TextFieldLineLimits.MultiLine(minHeightInLines = 5),
        textStyle = (if (singleLine) MaterialTheme.typography.bodyLarge else MaterialTheme.typography.bodySmall).copy(color = K.Text),
        cursorBrush = SolidColor(color),
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(8.dp))
            .background(K.Card)
            .border(1.dp, if (empty) K.Border else color, RoundedCornerShape(8.dp))
            .padding(horizontal = 12.dp, vertical = 12.dp),
        decorator = { inner ->
            Box {
                if (empty) Text(placeholder, color = K.Dim, style = if (singleLine) MaterialTheme.typography.bodyLarge else MaterialTheme.typography.bodySmall)
                inner()
            }
        },
    )
}

// ---------------------------------------------------------------- Profile

@Composable
fun ProfilesScreen(
    profiles: List<Profile>,
    onLoad: (Profile) -> Unit,
    onSave: (String) -> Unit,
    onDelete: (Profile) -> Unit,
    onExport: () -> Unit,
    onImport: () -> Unit,
    onBack: () -> Unit,
) {
    val haptics = LocalHapticFeedback.current
    val name = rememberTextFieldState()
    // Löschen braucht zwei Tipps auf ✕, wie in der Desktop-Version.
    var armed by remember { mutableStateOf<String?>(null) }
    ScreenColumn {
        ScreenHeader(stringResource(R.string.profiles), K.Vpn, onBack)
        Panel(stringResource(R.string.profiles), accent = K.Vpn) {
            if (profiles.isEmpty()) Hint(stringResource(R.string.profiles_empty), color = K.Faint)
            for ((i, p) in profiles.withIndex()) {
                if (i > 0) Divider()
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(4.dp))
                        .clickable {
                            haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                            onLoad(p)
                        }
                        .padding(vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        if (i < 9) digits(i + 1) else " ",
                        Modifier.width(22.dp),
                        color = K.Vpn,
                        fontWeight = FontWeight.Bold,
                    )
                    Column(Modifier.weight(1f)) {
                        Text(p.name, color = K.Text, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(
                            profileSummary(p),
                            color = K.Faint,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                    val danger = armed == p.name
                    Text(
                        "✕",
                        Modifier
                            .clip(CircleShape)
                            .background(if (danger) K.Red.copy(alpha = 0.2f) else Color.Transparent)
                            .clickable {
                                if (danger) {
                                    armed = null
                                    onDelete(p)
                                } else {
                                    armed = p.name
                                }
                            }
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        color = if (danger) K.Red else K.Dim,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
            if (armed != null) Hint(stringResource(R.string.profile_delete_again), color = K.Red)
        }
        Panel(stringResource(R.string.profile_save), accent = K.Extras) {
            InputField(name, stringResource(R.string.profile_name), K.Vpn, singleLine = true)
            TuiButton(
                stringResource(R.string.profile_save),
                K.Vpn,
                Modifier.padding(top = 10.dp).fillMaxWidth(),
                enabled = name.text.isNotBlank(),
            ) {
                haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                onSave(name.text.toString())
                name.edit { replace(0, length, "") }
            }
        }
        Row(Modifier.padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            GhostButton(stringResource(R.string.profiles_export), K.Extras, Modifier.weight(1f), enabled = profiles.isNotEmpty(), onClick = onExport)
            GhostButton(stringResource(R.string.profiles_import), K.Extras, Modifier.weight(1f), onClick = onImport)
        }
        Hint(stringResource(R.string.profiles_hint))
        Spacer(Modifier.height(16.dp))
    }
}

/** „Exit 🇨🇭 CH · Middle 🇸🇪 SE · nie 5 · Snowflake“. */
@Composable
private fun profileSummary(p: Profile): String {
    val s: Selection = p.selection
    val parts = buildList {
        for ((label, list) in listOf(
            stringResource(R.string.role_entry) to s.entry,
            stringResource(R.string.role_middle) to s.middle,
            stringResource(R.string.role_exit) to s.exit,
        )) {
            if (list.isNotEmpty()) add("$label " + list.joinToString(" ") { "${flag(it)} ${it.uppercase()}" })
        }
        if (s.exclude.isNotEmpty()) add(stringResource(R.string.role_exclude) + " " + (s.presetName() ?: digits(s.exclude.size)))
        if (p.bridges != null && p.bridges != BridgeMode.Off) add(bridgeLabel(p.bridges))
    }
    return parts.joinToString(" · ").ifEmpty { stringResource(R.string.automatic) }
}

// ---------------------------------------------------------------- Bridges

@Composable
fun BridgesScreen(mode: BridgeMode, custom: String, onMode: (BridgeMode) -> Unit, onCustom: (String) -> Unit, onBack: () -> Unit) {
    val haptics = LocalHapticFeedback.current
    val text = rememberTextFieldState(custom)
    LaunchedEffect(text) { snapshotFlow { text.text.toString() }.collect { if (it != custom) onCustom(it) } }
    ScreenColumn {
        ScreenHeader(stringResource(R.string.bridges), K.Extras, onBack)
        Panel(stringResource(R.string.bridges), accent = K.Extras) {
            for ((i, m) in BridgeMode.entries.withIndex()) {
                if (i > 0) Divider()
                val active = m == mode
                val dot by animateColorAsState(if (active) K.Extras else Color.Transparent, tween(200), label = "bridge")
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(4.dp))
                        .clickable {
                            haptics.performHapticFeedback(HapticFeedbackType.ToggleOn)
                            onMode(m)
                        }
                        .padding(vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        Modifier.size(18.dp).clip(CircleShape).border(1.5.dp, if (active) K.Extras else K.Border, CircleShape).padding(4.dp),
                    ) { Box(Modifier.fillMaxSize().clip(CircleShape).background(dot)) }
                    Column(Modifier.padding(start = 12.dp)) {
                        Text(bridgeLabel(m), color = if (active) K.Text else K.Faint, fontWeight = FontWeight.Bold)
                        Text(bridgeDescription(m), color = K.Dim, style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
        }
        if (mode == BridgeMode.Custom) {
            Panel(stringResource(R.string.bridge_custom), accent = K.Extras) {
                InputField(text, stringResource(R.string.bridges_custom_placeholder), K.Extras, singleLine = false, modifier = Modifier.heightIn(min = 120.dp))
                Hint(stringResource(R.string.bridges_custom_hint))
            }
        }
        Hint(stringResource(R.string.bridges_hint), modifier = Modifier.padding(top = 8.dp))
        Spacer(Modifier.height(16.dp))
    }
}

// ---------------------------------------------------------------- WireGuard

@Composable
fun WireguardScreen(
    on: Boolean,
    info: WgInfo?,
    onEnable: (Boolean) -> Unit,
    onImport: () -> Unit,
    onRemove: () -> Unit,
    onBack: () -> Unit,
) {
    val haptics = LocalHapticFeedback.current
    // Entfernen braucht zwei Tipps auf ✕, wie bei den Profilen.
    var armed by remember { mutableStateOf(false) }
    ScreenColumn {
        ScreenHeader(stringResource(R.string.wireguard), K.Vpn, onBack)
        Panel(stringResource(R.string.wireguard), accent = K.Vpn) {
            val options = listOf(
                Triple(false, stringResource(R.string.bridge_off), stringResource(R.string.wg_off_desc)),
                Triple(true, stringResource(R.string.wg_on), stringResource(R.string.wg_on_desc)),
            )
            for ((i, option) in options.withIndex()) {
                val (value, title, desc) = option
                if (i > 0) Divider()
                val active = value == (on && info != null)
                val enabled = !value || info != null
                val dot by animateColorAsState(if (active) K.Vpn else Color.Transparent, tween(200), label = "wireguard")
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(4.dp))
                        .clickable(enabled = enabled) {
                            haptics.performHapticFeedback(HapticFeedbackType.ToggleOn)
                            onEnable(value)
                        }
                        .padding(vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        Modifier.size(18.dp).clip(CircleShape).border(1.5.dp, if (active) K.Vpn else K.Border, CircleShape).padding(4.dp),
                    ) { Box(Modifier.fillMaxSize().clip(CircleShape).background(dot)) }
                    Column(Modifier.padding(start = 12.dp)) {
                        Text(title, color = if (active) K.Text else if (enabled) K.Faint else K.Dim, fontWeight = FontWeight.Bold)
                        Text(desc, color = K.Dim, style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
        }
        Panel(stringResource(R.string.wg_config), accent = K.Vpn) {
            if (info == null) {
                Hint(stringResource(R.string.wg_none), color = K.Faint)
            } else {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(info.name, color = K.Text, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(
                            (listOf(info.endpoint) + info.addresses).joinToString(" · "),
                            color = K.Faint,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                    Text(
                        "✕",
                        Modifier
                            .clip(CircleShape)
                            .background(if (armed) K.Red.copy(alpha = 0.2f) else Color.Transparent)
                            .clickable {
                                if (armed) {
                                    armed = false
                                    onRemove()
                                } else {
                                    armed = true
                                }
                            }
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        color = if (armed) K.Red else K.Dim,
                        fontWeight = FontWeight.Bold,
                    )
                }
                if (armed) Hint(stringResource(R.string.wg_remove_again), color = K.Red)
            }
            TuiButton(
                stringResource(if (info == null) R.string.wg_import else R.string.wg_replace),
                K.Vpn,
                Modifier.padding(top = 10.dp).fillMaxWidth(),
            ) {
                haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                onImport()
            }
        }
        Hint(stringResource(R.string.wg_hint), modifier = Modifier.padding(top = 8.dp))
        Spacer(Modifier.height(16.dp))
    }
}

// ---------------------------------------------------------------- Apps

@Composable
fun AppsScreen(rules: AppRules, apps: List<AppInfo>?, onRules: (AppRules) -> Unit, onBack: () -> Unit) {
    val haptics = LocalHapticFeedback.current
    val search = rememberTextFieldState()
    val query = search.text.toString().trim().lowercase()
    ScreenColumn(scroll = false) {
        ScreenHeader(stringResource(R.string.apps), K.Warn, onBack)
        // Modus als Segmente wie die Reiter der Länderauswahl.
        Row(
            Modifier
                .padding(vertical = 6.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(K.Card)
                .border(1.dp, K.Border, RoundedCornerShape(8.dp))
                .padding(3.dp),
            horizontalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            for (m in AppMode.entries) {
                val active = m == rules.mode
                val bg by animateColorAsState(if (active) K.Warn else Color.Transparent, tween(250), label = "mode")
                Text(
                    stringResource(
                        when (m) {
                            AppMode.All -> R.string.apps_mode_all
                            AppMode.Exclude -> R.string.apps_mode_exclude
                            AppMode.Only -> R.string.apps_mode_only
                        },
                    ),
                    Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(6.dp))
                        .background(bg)
                        .clickable { onRules(rules.copy(mode = m)) }
                        .padding(vertical = 10.dp),
                    color = if (active) Color.Black else K.Warn,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
        Hint(
            stringResource(
                when (rules.mode) {
                    AppMode.All -> R.string.apps_hint_all
                    AppMode.Exclude -> R.string.apps_hint_exclude
                    AppMode.Only -> R.string.apps_hint_only
                },
            ) + if (rules.mode != AppMode.All) " " + stringResource(R.string.apps_lockdown_hint) else "",
            color = if (rules.mode == AppMode.All) K.Dim else K.Warn,
        )
        if (rules.mode != AppMode.All) {
            InputField(search, "⌕ " + stringResource(R.string.search_apps), K.Warn, singleLine = true)
            if (apps == null) {
                Hint(stringResource(R.string.apps_loading), color = K.Faint)
            } else {
                // Gewählte zuerst, dann alphabetisch.
                val rows = remember(apps, query, rules.packages) {
                    apps.filter { it.matches(query) }
                        .sortedWith(compareBy<AppInfo> { it.pkg !in rules.packages }.thenBy { it.label.lowercase() })
                }
                LazyColumn(Modifier.weight(1f).padding(top = 6.dp)) {
                    items(rows, key = { it.pkg }) { app ->
                        val on = app.pkg in rules.packages
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(6.dp))
                                .background(if (on) K.Warn.copy(alpha = 0.08f) else Color.Transparent)
                                .clickable {
                                    haptics.performHapticFeedback(if (on) HapticFeedbackType.ToggleOff else HapticFeedbackType.ToggleOn)
                                    onRules(rules.toggle(app.pkg))
                                }
                                .padding(horizontal = 6.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(if (on) "[x]" else "[ ]", color = if (on) K.Warn else K.Dim, fontWeight = FontWeight.Bold)
                            AppLabel(app, strong = on, Modifier.weight(1f).padding(start = 10.dp))
                        }
                    }
                }
            }
        } else {
            Spacer(Modifier.weight(1f))
        }
    }
}

/** Symbol, Name und Paketname einer App. */
@Composable
internal fun AppLabel(app: AppInfo, strong: Boolean, modifier: Modifier = Modifier) {
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.padding(end = 10.dp).size(28.dp)) {
            app.icon?.let { Image(it, null, Modifier.fillMaxSize()) }
                ?: Box(Modifier.fillMaxSize().clip(RoundedCornerShape(7.dp)).background(K.RowBg))
        }
        Column {
            Text(app.label, color = if (strong) K.Text else K.Faint, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(app.pkg, color = K.Dim, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.labelSmall)
        }
    }
}

// ---------------------------------------------------------------- Lizenzen

/** Lizenzen der Bibliotheken (assets/licenses.txt, erzeugt von tools/android-licenses.py). */
@Composable
fun LicensesScreen(lines: List<String>, onBack: () -> Unit) {
    ScreenColumn(scroll = false) {
        ScreenHeader(stringResource(R.string.licenses), K.Faint, onBack)
        LazyColumn(
            Modifier
                .weight(1f)
                .padding(top = 6.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(K.Card)
                .border(1.dp, K.Border, RoundedCornerShape(8.dp))
                .padding(horizontal = 10.dp, vertical = 8.dp),
        ) {
            items(lines) { line ->
                Text(line, color = if (line.startsWith("====")) K.Dim else K.Faint, style = MaterialTheme.typography.labelSmall)
            }
        }
    }
}
