package io.github.ynb_apt.kaskade.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.ynb_apt.kaskade.Countries
import io.github.ynb_apt.kaskade.Phase
import io.github.ynb_apt.kaskade.R
import io.github.ynb_apt.kaskade.RelayStats
import io.github.ynb_apt.kaskade.Role
import io.github.ynb_apt.kaskade.Selection
import io.github.ynb_apt.kaskade.Status

/** Was die Hauptansicht an die Activity meldet. */
class MainActions(
    val connect: () -> Unit,
    val disconnect: () -> Unit,
    val newIdentity: () -> Unit,
    val openCountries: (Tab) -> Unit,
    val openVpnSettings: () -> Unit,
    val openLog: () -> Unit,
)

@Composable
fun MainScreen(
    status: Status,
    selection: Selection,
    relays: RelayStats,
    version: String,
    german: Boolean,
    actions: MainActions,
) {
    Column(
        Modifier
            .fillMaxSize()
            .background(K.Bg)
            .safeDrawingPadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("kaskade", color = K.Entry, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleLarge)
            Spacer(Modifier.weight(1f))
            Text(version, color = K.Dim, style = MaterialTheme.typography.labelSmall)
        }
        StatusPanel(status, german, actions)
        PathPanel(status, german)
        CountriesPanel(selection, relays, actions)
        Text(
            stringResource(R.string.lockdown_hint),
            Modifier.padding(top = 14.dp),
            color = K.Dim,
            style = MaterialTheme.typography.bodySmall,
        )
        Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            TuiButton(stringResource(R.string.vpn_settings), K.Extras, onClick = actions.openVpnSettings)
            TuiButton(stringResource(R.string.log), K.Faint, onClick = actions.openLog)
        }
        Spacer(Modifier.height(16.dp))
    }
}

@Composable
private fun StatusPanel(status: Status, german: Boolean, actions: MainActions) {
    Panel(stringResource(R.string.status)) {
        val (text, color) = when (status.phase) {
            Phase.Off -> stringResource(R.string.status_off) to K.Faint
            Phase.Starting -> stringResource(R.string.status_starting, status.bootstrap) to K.Warn
            Phase.Connected -> stringResource(R.string.status_connected) to K.Vpn
            Phase.Stopping -> stringResource(R.string.status_stopping) to K.Warn
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(if (status.phase == Phase.Off) "○ " else "● ", color = color, style = MaterialTheme.typography.titleMedium)
            Text(text, color = color, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleMedium)
        }
        if (status.phase == Phase.Starting && status.summary.isNotEmpty()) {
            Text(status.summary, color = K.Dim, style = MaterialTheme.typography.bodySmall)
        }
        if (status.phase == Phase.Connected) {
            Text(
                stringResource(R.string.traffic, formatBytes(status.rx, german), formatBytes(status.tx, german)),
                color = K.Faint,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        status.warning?.let { Text("⚠ $it", color = K.Warn, style = MaterialTheme.typography.bodySmall) }
        status.error?.let { Text("✕ $it", color = K.Red, style = MaterialTheme.typography.bodySmall) }
        Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            when (status.phase) {
                Phase.Off -> TuiButton(stringResource(R.string.connect), K.Vpn, onClick = actions.connect)
                Phase.Stopping -> TuiButton(stringResource(R.string.status_stopping), K.Faint, enabled = false) {}
                else -> {
                    TuiButton(stringResource(R.string.disconnect), K.Red, onClick = actions.disconnect)
                    TuiButton(
                        stringResource(R.string.new_identity),
                        K.Extras,
                        enabled = status.phase == Phase.Connected,
                        onClick = actions.newIdentity,
                    )
                }
            }
        }
    }
}

@Composable
private fun PathPanel(status: Status, german: Boolean) {
    Panel(stringResource(R.string.path)) {
        val hops = status.circuit
        val roles = Role.entries
        val known = hops.zip(roles).mapNotNull { (h, r) -> h.cc?.let(Countries::byCode)?.let { Triple(it, r, h) } }
        WorldMapView(
            markers = known.map { (c, r, _) -> MapMarker(c.code, c.lon.toFloat(), c.lat.toFloat(), r.color(), 5.dp, label = true) },
            path = known.map { (c, r, _) -> Offset(c.lon.toFloat(), c.lat.toFloat()) to r.color() },
            focus = known.map { (c, _, _) -> Offset(c.lon.toFloat(), c.lat.toFloat()) },
            modifier = Modifier.fillMaxWidth().height(170.dp),
        )
        when {
            status.phase == Phase.Off -> Text(stringResource(R.string.path_off), color = K.Dim, style = MaterialTheme.typography.bodySmall)
            hops.isEmpty() -> Text(stringResource(R.string.path_waiting), color = K.Dim, style = MaterialTheme.typography.bodySmall)
            else -> {
                Text(stringResource(R.string.you), color = K.Faint, style = MaterialTheme.typography.bodySmall)
                for ((h, r) in hops.zip(roles)) {
                    Row(Modifier.padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("│ ", color = K.Dim)
                        Text(roleLabel(r), Modifier.width(64.dp), color = r.color(), fontWeight = FontWeight.Bold)
                        Text((h.cc ?: "??").uppercase(), Modifier.width(30.dp), color = K.Text, fontWeight = FontWeight.Bold)
                        Text(
                            h.cc?.let { Countries.name(it, german) } ?: "?",
                            Modifier.weight(1f),
                            color = K.Text,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(h.nick, Modifier.widthIn(max = 110.dp), color = K.Dim, maxLines = 1, overflow = TextOverflow.Ellipsis,
                            style = MaterialTheme.typography.bodySmall)
                    }
                }
                Text(stringResource(R.string.internet), color = K.Faint, style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}

@Composable
private fun CountriesPanel(selection: Selection, relays: RelayStats, actions: MainActions) {
    Panel(stringResource(R.string.countries)) {
        for (tab in Tab.entries) {
            val list = tab.list(selection)
            val color = tab.color()
            Row(
                Modifier
                    .fillMaxWidth()
                    .clickable { actions.openCountries(tab) }
                    .padding(vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(tab.label(), Modifier.width(72.dp), color = color, fontWeight = FontWeight.Bold)
                val summary = when {
                    tab == Tab.Exclude && selection.presetName() != null -> selection.presetName()!!
                    list.isEmpty() -> stringResource(if (tab == Tab.Exclude) R.string.none else R.string.automatic)
                    else -> list.joinToString(", ") { it.uppercase() }
                }
                Text(
                    summary,
                    Modifier.weight(1f),
                    color = if (list.isEmpty()) K.Dim else K.Text,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                val few = tab.role?.let { selection.available(it, relays) }?.takeIf { !relays.isEmpty && it < io.github.ynb_apt.kaskade.MIN_RELAYS }
                if (few != null) Text(" ⚠", color = K.Warn)
                Text(" ›", color = K.Dim)
            }
        }
    }
}

/** Reiter der Länderauswahl: die drei Rollen und die gesperrten Länder. */
enum class Tab(val role: Role?) {
    Entry(Role.Entry),
    Middle(Role.Middle),
    Exit(Role.Exit),
    Exclude(null),
    ;

    fun list(s: Selection): List<String> = role?.let { s.get(it) } ?: s.exclude

    fun color(): Color = role?.color() ?: K.Red

    @Composable
    fun label(): String = role?.let { roleLabel(it) } ?: stringResource(R.string.role_exclude)
}

@Composable
fun roleLabel(r: Role): String = stringResource(
    when (r) {
        Role.Entry -> R.string.role_entry
        Role.Middle -> R.string.role_middle
        Role.Exit -> R.string.role_exit
    },
)
