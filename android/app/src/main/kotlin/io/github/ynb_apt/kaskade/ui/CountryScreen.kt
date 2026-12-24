package io.github.ynb_apt.kaskade.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.ynb_apt.kaskade.Countries
import io.github.ynb_apt.kaskade.Country
import io.github.ynb_apt.kaskade.MIN_RELAYS
import io.github.ynb_apt.kaskade.PRESETS
import io.github.ynb_apt.kaskade.R
import io.github.ynb_apt.kaskade.RelayStats
import io.github.ynb_apt.kaskade.Role
import io.github.ynb_apt.kaskade.Selection
import io.github.ynb_apt.kaskade.Spread
import io.github.ynb_apt.kaskade.shareText
import java.util.Locale
import kotlin.math.ln

/**
 * Länderauswahl für eine Rolle oder die Sperrliste: oben die Karte zum Antippen, darunter die
 * Liste mit Relay-Zahlen. Jede Änderung geht sofort an [onChange]; übernommen wird beim Verlassen.
 */
@Composable
fun CountryScreen(
    tab: Tab,
    selection: Selection,
    relays: RelayStats,
    bridges: Boolean,
    locale: Locale,
    onTab: (Tab) -> Unit,
    onChange: (Selection) -> Unit,
    onBack: () -> Unit,
) {
    val haptics = LocalHapticFeedback.current
    val search = rememberTextFieldState()
    val query = search.text.toString()
    val chosen = tab.list(selection)
    val toggle: (String) -> Unit = { cc ->
        haptics.performHapticFeedback(if (cc in chosen) HapticFeedbackType.ToggleOff else HapticFeedbackType.ToggleOn)
        onChange(tab.role?.let { selection.toggle(it, cc) } ?: selection.toggleExclude(cc))
    }

    Column(
        Modifier
            .fillMaxSize()
            .kaskadeBackground()
            .safeDrawingPadding()
            .padding(horizontal = 14.dp, vertical = 8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                "‹ " + stringResource(R.string.back),
                Modifier.clip(RoundedCornerShape(6.dp)).clickable(onClick = onBack).padding(vertical = 10.dp, horizontal = 4.dp),
                color = K.Faint,
            )
            Spacer(Modifier.weight(1f))
            Text(stringResource(R.string.countries).uppercase(), color = tab.color(), fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleMedium)
        }

        // Reiter als Segmente; die Zahl zeigt, wie viele Länder dort gewählt sind.
        Row(
            Modifier
                .padding(vertical = 6.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(K.Card)
                .border(1.dp, K.Border, RoundedCornerShape(8.dp))
                .padding(3.dp),
            horizontalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            for (t in Tab.entries) {
                val active = t == tab
                val bg by animateColorAsState(if (active) t.color() else Color.Transparent, tween(250), label = "tab")
                val n = t.list(selection).size
                Text(
                    t.label() + if (n > 0) " ${digits(n)}" else "",
                    Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(6.dp))
                        .background(bg)
                        .clickable { onTab(t) }
                        .padding(vertical = 10.dp),
                    color = if (active) Color.Black else t.color(),
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }

        val mapMarkers = remember(tab, selection, relays) { markers(tab, selection, relays) }
        WorldMapView(
            markers = mapMarkers,
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(2.2f)
                .clip(RoundedCornerShape(8.dp))
                .background(K.Card)
                .border(1.dp, K.Border, RoundedCornerShape(8.dp)),
            onTap = toggle,
        )

        // Gewählte Länder; Antippen nimmt sie wieder heraus.
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (chosen.isEmpty()) {
                Text(
                    stringResource(if (tab == Tab.Exclude) R.string.none else R.string.automatic),
                    Modifier.padding(vertical = 8.dp, horizontal = 2.dp),
                    color = K.Dim,
                )
            }
            for (cc in chosen) {
                Text(
                    "${flag(cc)} ${cc.uppercase()}  ✕",
                    Modifier
                        .clip(RoundedCornerShape(50))
                        .background(tab.color().copy(alpha = 0.16f))
                        .border(1.dp, tab.color(), RoundedCornerShape(50))
                        .clickable { toggle(cc) }
                        .padding(horizontal = 12.dp, vertical = 7.dp),
                    color = tab.color(),
                    fontWeight = FontWeight.Bold,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
            if (chosen.isNotEmpty()) {
                Text(
                    stringResource(R.string.clear),
                    Modifier
                        .clip(RoundedCornerShape(50))
                        .clickable { onChange(chosen.fold(selection) { s, cc -> tab.role?.let { s.toggle(it, cc) } ?: s.toggleExclude(cc) }) }
                        .padding(horizontal = 10.dp, vertical = 7.dp),
                    color = K.Faint,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }

        val spread = remember(selection, relays, bridges) { if (relays.isEmpty || selection.isEmpty) null else Spread(selection, relays, bridges) }
        if (relays.isEmpty) {
            Hint(stringResource(R.string.no_stats), K.Dim)
        } else if (spread != null) {
            // Links die ganze Auswahl, rechts, was für diese Position übrig bleibt.
            val left = tab.role?.let { spread[it] }
            Row(Modifier.fillMaxWidth().padding(bottom = 6.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                SpreadLine(spread, odds = false, style = MaterialTheme.typography.bodySmall)
                if (left != null && left.share < 1) {
                    Text(
                        pluralStringResource(countLabel(tab), left.relays, left.relays) + " · " + shareText(left.share, uiLocale()),
                        color = K.Faint,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
            if (left != null && chosen.isNotEmpty() && left.relays < MIN_RELAYS) {
                Hint("⚠ " + pluralStringResource(R.plurals.few_relays, left.relays, left.relays), K.Warn)
            }
        }

        if (tab == Tab.Exclude) {
            Row(
                Modifier.horizontalScroll(rememberScrollState()).padding(bottom = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(stringResource(R.string.presets) + ":", color = K.Faint)
                for ((name, ccs) in PRESETS) {
                    if (selection.presetName() == name) {
                        TuiButton(name, K.Red) { onChange(selection.applyPreset(ccs)) }
                    } else {
                        GhostButton(name, K.Faint) { onChange(selection.applyPreset(ccs)) }
                    }
                }
            }
        }

        BasicTextField(
            state = search,
            lineLimits = TextFieldLineLimits.SingleLine,
            textStyle = MaterialTheme.typography.bodyLarge.copy(color = K.Text),
            cursorBrush = SolidColor(tab.color()),
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(K.Card)
                .border(1.dp, if (query.isEmpty()) K.Border else tab.color(), RoundedCornerShape(8.dp))
                .padding(horizontal = 12.dp, vertical = 12.dp),
            decorator = { inner ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("⌕ ", color = if (query.isEmpty()) K.Dim else tab.color(), fontWeight = FontWeight.Bold)
                    Box(Modifier.weight(1f)) {
                        if (query.isEmpty()) Text(stringResource(R.string.search), color = K.Dim)
                        inner()
                    }
                }
            },
        )

        val rows = remember(query, relays, tab) { sortedCountries(tab, relays).filter { Countries.matches(it, query, locale) } }
        val most = remember(relays, tab) { Countries.all.maxOfOrNull { count(tab, relays, it.code) } ?: 0 }
        LazyColumn(Modifier.weight(1f).padding(top = 6.dp)) {
            items(rows, key = { it.code }) { c ->
                CountryRow(c, tab, selection, relays, most, locale) { toggle(c.code) }
            }
            item {
                Text(
                    stringResource(if (tab == Tab.Exclude) R.string.exclude_hint else R.string.anonymity_hint) + " " +
                        stringResource(R.string.tap_hint),
                    Modifier.padding(vertical = 12.dp),
                    color = K.Dim,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
}

@Composable
private fun Hint(text: String, color: Color) {
    Text(text, Modifier.padding(bottom = 6.dp), color = color, style = MaterialTheme.typography.bodySmall)
}

/**
 * Eine Zeile der Liste: Kästchen wie im Terminal, Flagge, Code, Name, Relay-Zahl und darunter ein
 * dünner Balken (logarithmisch, damit auch kleine Länder sichtbar bleiben).
 */
@Composable
internal fun CountryRow(c: Country, tab: Tab, sel: Selection, relays: RelayStats, most: Int, locale: Locale, onClick: () -> Unit) {
    val on = c.code in tab.list(sel)
    val n = count(tab, relays, c.code)
    val color = tab.color()
    val empty = !relays.isEmpty && n == 0
    Column(
        Modifier
            .padding(vertical = 2.dp)
            .fillMaxWidth()
            .clip(RoundedCornerShape(6.dp))
            .background(if (on) color.copy(alpha = 0.12f) else Color.Transparent)
            .border(1.dp, if (on) color.copy(alpha = 0.5f) else Color.Transparent, RoundedCornerShape(6.dp))
            .clickable(onClick = onClick)
            .padding(start = 8.dp, end = 8.dp, top = 9.dp, bottom = 7.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(if (on) "[x]" else "[ ]", color = if (on) color else K.Dim, fontWeight = FontWeight.Bold)
            Text(" ${flag(c.code)} ", style = MaterialTheme.typography.bodyLarge)
            Text(c.code.uppercase(), Modifier.width(30.dp), color = if (on) color else K.Text, fontWeight = FontWeight.Bold)
            Text(
                Countries.name(c.code, locale),
                Modifier.weight(1f),
                color = if (empty) K.Dim else K.Text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            // In anderen Rollen gewählt oder gesperrt: kleine Markierung.
            val others = sel.rolesOf(c.code).filter { it != tab.role }
            for (r in others) Text("●", color = r.color(), style = MaterialTheme.typography.bodySmall)
            if (tab != Tab.Exclude && sel.isExcluded(c.code)) Text("✕", color = K.Red, fontWeight = FontWeight.Bold)
            if (!relays.isEmpty) {
                Text(
                    pluralStringResource(countLabel(tab), n, n),
                    Modifier.padding(start = 8.dp),
                    color = if (on) color else K.Dim,
                    style = MaterialTheme.typography.labelSmall,
                )
            }
        }
        if (!relays.isEmpty && most > 0) {
            val share = if (n == 0) 0f else (ln(n + 1f) / ln(most + 1f)).coerceIn(0.03f, 1f)
            Canvas(Modifier.padding(top = 6.dp, start = 36.dp).fillMaxWidth().height(3.dp)) {
                drawRoundRect(K.Border.copy(alpha = 0.35f), cornerRadius = CornerRadius(2.dp.toPx()))
                inReadingDirection {
                    drawRoundRect(
                        (if (on) color else color.copy(alpha = 0.45f)),
                        size = Size(size.width * share, size.height),
                        cornerRadius = CornerRadius(2.dp.toPx()),
                    )
                }
            }
        }
    }
}

/** Die Zahl, auf die es für den Reiter ankommt: Guards für Entry, Exits für Exit, sonst alle Relays. */
private fun count(tab: Tab, relays: RelayStats, cc: String): Int {
    val c = relays.get(cc)
    return when (tab.role) {
        Role.Entry -> c.guards
        Role.Exit -> c.exits
        else -> c.relays
    }
}

/** Länder mit den meisten passenden Relays zuerst; ohne Relay-Zahlen alphabetisch nach Code. */
internal fun sortedCountries(tab: Tab, relays: RelayStats): List<Country> =
    if (relays.isEmpty) {
        Countries.all
    } else {
        Countries.all.sortedWith(compareByDescending<Country> { count(tab, relays, it.code) }.thenBy { it.code })
    }

/** Punkte für die Karte: gewählte Länder in der Farbe der Rolle, gesperrte als Kreuz, andere gedämpft. */
private fun markers(tab: Tab, sel: Selection, relays: RelayStats): List<MapMarker> =
    Countries.all.mapNotNull { c ->
        val n = count(tab, relays, c.code)
        val on = c.code in tab.list(sel)
        val excluded = sel.isExcluded(c.code)
        if (!on && !excluded && !relays.isEmpty && n == 0) return@mapNotNull null
        val color = when {
            on -> tab.color()
            excluded -> K.Red.copy(alpha = 0.75f)
            else -> sel.rolesOf(c.code).firstOrNull()?.color()?.copy(alpha = 0.6f) ?: K.Faint.copy(alpha = 0.5f)
        }
        val radius = if (on) 6.dp else if (excluded) 5.dp else markerRadius(n)
        MapMarker(c.code, c.lon.toFloat(), c.lat.toFloat(), color, radius, label = on, excluded = excluded)
    }.sortedBy { it.label }
