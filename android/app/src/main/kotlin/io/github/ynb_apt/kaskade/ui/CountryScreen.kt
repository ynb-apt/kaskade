package io.github.ynb_apt.kaskade.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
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

/**
 * Länderauswahl für eine Rolle oder die Sperrliste: oben die Karte zum Antippen, darunter die
 * Liste mit Relay-Zahlen. Jede Änderung geht sofort an [onChange]; übernommen wird beim Verlassen.
 */
@Composable
fun CountryScreen(
    tab: Tab,
    selection: Selection,
    relays: RelayStats,
    german: Boolean,
    onTab: (Tab) -> Unit,
    onChange: (Selection) -> Unit,
    onBack: () -> Unit,
) {
    val search = rememberTextFieldState()
    val query = search.text.toString()
    val toggle: (String) -> Unit = { cc ->
        onChange(tab.role?.let { selection.toggle(it, cc) } ?: selection.toggleExclude(cc))
    }
    val chosen = tab.list(selection)

    Column(
        Modifier
            .fillMaxSize()
            .background(K.Bg)
            .safeDrawingPadding()
            .padding(horizontal = 14.dp, vertical = 8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                "‹ " + stringResource(R.string.back),
                Modifier.clip(RoundedCornerShape(3.dp)).clickable(onClick = onBack).padding(vertical = 10.dp, horizontal = 4.dp),
                color = K.Faint,
            )
            Spacer(Modifier.weight(1f))
            Text(stringResource(R.string.countries), color = K.Entry, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleMedium)
        }
        Row(Modifier.padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for (t in Tab.entries) {
                val active = t == tab
                Text(
                    t.label(),
                    Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(3.dp))
                        .background(if (active) t.color() else K.RowBg)
                        .clickable { onTab(t) }
                        .padding(vertical = 10.dp),
                    color = if (active) Color.Black else t.color(),
                    fontWeight = FontWeight.Bold,
                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                    maxLines = 1,
                )
            }
        }

        val mapMarkers = remember(tab, selection, relays) { markers(tab, selection, relays) }
        WorldMapView(
            markers = mapMarkers,
            modifier = Modifier
                .fillMaxWidth()
                .height(230.dp)
                .border(1.dp, K.Border, RoundedCornerShape(3.dp)),
            onTap = toggle,
        )

        // Gewählte Länder; Antippen nimmt sie wieder heraus.
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (chosen.isEmpty()) {
                Text(
                    stringResource(if (tab == Tab.Exclude) R.string.none else R.string.automatic),
                    Modifier.padding(vertical = 8.dp),
                    color = K.Dim,
                )
            }
            for (cc in chosen) {
                Text(
                    "${cc.uppercase()} ✕",
                    Modifier
                        .clip(RoundedCornerShape(3.dp))
                        .background(tab.color())
                        .clickable { toggle(cc) }
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                    color = Color.Black,
                    fontWeight = FontWeight.Bold,
                )
            }
            if (chosen.isNotEmpty()) {
                Text(
                    stringResource(R.string.clear),
                    Modifier
                        .clip(RoundedCornerShape(3.dp))
                        .clickable { onChange(chosen.fold(selection) { s, cc -> tab.role?.let { s.toggle(it, cc) } ?: s.toggleExclude(cc) }) }
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                    color = K.Faint,
                )
            }
        }

        val available = tab.role?.let { selection.available(it, relays) }
        when {
            relays.isEmpty -> Hint(stringResource(R.string.no_stats), K.Dim)
            available != null && available < MIN_RELAYS -> Hint("⚠ " + pluralStringResource(R.plurals.few_relays, available, available), K.Warn)
        }

        if (tab == Tab.Exclude) {
            Row(
                Modifier.horizontalScroll(rememberScrollState()).padding(bottom = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(stringResource(R.string.presets) + ":", color = K.Faint)
                for ((name, ccs) in PRESETS) {
                    TuiButton(name, if (selection.presetName() == name) K.Red else K.Faint) { onChange(selection.applyPreset(ccs)) }
                }
            }
        }

        BasicTextField(
            state = search,
            lineLimits = TextFieldLineLimits.SingleLine,
            textStyle = MaterialTheme.typography.bodyLarge.copy(color = K.Text),
            cursorBrush = SolidColor(K.Entry),
            modifier = Modifier
                .fillMaxWidth()
                .border(1.dp, K.Border, RoundedCornerShape(3.dp))
                .padding(12.dp),
            decorator = { inner ->
                if (query.isEmpty()) Text("⌕ " + stringResource(R.string.search), color = K.Dim)
                inner()
            },
        )

        val rows = remember(query, relays, tab) { sortedCountries(tab, relays).filter { Countries.matches(it, query) } }
        LazyColumn(Modifier.weight(1f).padding(top = 4.dp)) {
            items(rows, key = { it.code }) { c ->
                CountryRow(c, tab, selection, relays, german) { toggle(c.code) }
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

@Composable
private fun CountryRow(c: Country, tab: Tab, sel: Selection, relays: RelayStats, german: Boolean, onClick: () -> Unit) {
    val on = c.code in tab.list(sel)
    val n = count(tab, relays, c.code)
    val color = tab.color()
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(3.dp))
            .background(if (on) K.RowBg else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(if (on) "[x] " else "[ ] ", color = if (on) color else K.Dim, fontWeight = FontWeight.Bold)
        Text(c.code.uppercase(), Modifier.width(32.dp), color = if (on) color else K.Text, fontWeight = FontWeight.Bold)
        Text(
            if (german) c.nameDe else c.nameEn,
            Modifier.weight(1f),
            color = if (!relays.isEmpty && n == 0) K.Dim else K.Text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        // In anderen Rollen gewählt oder gesperrt: kleine Markierung.
        val others = sel.rolesOf(c.code).filter { it != tab.role }
        for (r in others) Text("●", color = r.color(), style = MaterialTheme.typography.bodySmall)
        if (tab != Tab.Exclude && sel.isExcluded(c.code)) Text("✕", color = K.Red)
        if (!relays.isEmpty) {
            Text(
                pluralStringResource(countLabel(tab), n, n),
                Modifier.padding(start = 8.dp),
                color = K.Dim,
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}

private fun countLabel(tab: Tab): Int = when (tab.role) {
    Role.Entry -> R.plurals.count_guards
    Role.Exit -> R.plurals.count_exits
    else -> R.plurals.count_relays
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
private fun sortedCountries(tab: Tab, relays: RelayStats): List<Country> =
    if (relays.isEmpty) {
        Countries.all
    } else {
        Countries.all.sortedWith(compareByDescending<Country> { count(tab, relays, it.code) }.thenBy { it.code })
    }

/** Punkte für die Karte: gewählte Länder in der Farbe der Rolle, andere gedämpft. */
private fun markers(tab: Tab, sel: Selection, relays: RelayStats): List<MapMarker> =
    Countries.all.mapNotNull { c ->
        val n = count(tab, relays, c.code)
        val on = c.code in tab.list(sel)
        if (!on && !relays.isEmpty && n == 0) return@mapNotNull null
        val color = when {
            on -> tab.color()
            sel.isExcluded(c.code) -> K.Red.copy(alpha = 0.6f)
            else -> sel.rolesOf(c.code).firstOrNull()?.color()?.copy(alpha = 0.6f) ?: K.Faint.copy(alpha = 0.55f)
        }
        MapMarker(c.code, c.lon.toFloat(), c.lat.toFloat(), color, if (on) 6.dp else markerRadius(n), label = on)
    }.sortedBy { it.label }
