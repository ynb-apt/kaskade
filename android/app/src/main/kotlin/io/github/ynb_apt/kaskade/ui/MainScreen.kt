package io.github.ynb_apt.kaskade.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.ynb_apt.kaskade.AppMode
import io.github.ynb_apt.kaskade.AppRules
import io.github.ynb_apt.kaskade.BridgeMode
import io.github.ynb_apt.kaskade.Countries
import io.github.ynb_apt.kaskade.ExitCheck
import io.github.ynb_apt.kaskade.HISTORY
import io.github.ynb_apt.kaskade.Hop
import io.github.ynb_apt.kaskade.MIN_RELAYS
import io.github.ynb_apt.kaskade.Phase
import io.github.ynb_apt.kaskade.R
import io.github.ynb_apt.kaskade.RelayStats
import io.github.ynb_apt.kaskade.Role
import io.github.ynb_apt.kaskade.Selection
import io.github.ynb_apt.kaskade.Spread
import io.github.ynb_apt.kaskade.Status
import io.github.ynb_apt.kaskade.Verdict
import io.github.ynb_apt.kaskade.shareText
import java.util.Locale
import kotlin.math.max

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
    locale: Locale,
    actions: MainActions,
    extras: ExtrasState = ExtrasState(),
    extrasActions: ExtrasActions = ExtrasActions({}, {}, {}),
) {
    Column(
        Modifier
            .fillMaxSize()
            .kaskadeBackground()
            .safeDrawingPadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 8.dp),
    ) {
        Header(version)
        StatusPanel(status, locale, extras.apps, actions)
        PathPanel(status, selection, locale, extras.wireguard)
        CountriesPanel(selection, relays, extras.bridges != BridgeMode.Off, actions)
        ExtrasPanel(extras, extrasActions)
        Row(
            Modifier
                .padding(top = 14.dp)
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(K.Extras.copy(alpha = 0.07f))
                .border(1.dp, K.Extras.copy(alpha = 0.25f), RoundedCornerShape(8.dp))
                .padding(12.dp),
        ) {
            Text("ⓘ ", color = K.Extras, fontWeight = FontWeight.Bold)
            Text(stringResource(R.string.lockdown_hint), color = K.Faint, style = MaterialTheme.typography.bodySmall)
        }
        Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            GhostButton(stringResource(R.string.vpn_settings), K.Extras, Modifier.weight(1.4f), onClick = actions.openVpnSettings)
            GhostButton(stringResource(R.string.log), K.Faint, Modifier.weight(1f), onClick = actions.openLog)
        }
        Text(
            stringResource(R.string.licenses_link),
            Modifier
                .align(Alignment.CenterHorizontally)
                .padding(top = 10.dp)
                .clip(RoundedCornerShape(6.dp))
                .clickable(onClick = extrasActions.openLicenses)
                .padding(horizontal = 10.dp, vertical = 8.dp),
            color = K.Dim,
            style = MaterialTheme.typography.labelSmall,
        )
        Spacer(Modifier.height(8.dp))
    }
}

/** Kopfzeile: kleine Kaskade als Logo, Name im Farbverlauf der Rollen, Versionen. */
@Composable
private fun Header(version: String) {
    Row(Modifier.padding(top = 4.dp, bottom = 2.dp), verticalAlignment = Alignment.CenterVertically) {
        Canvas(Modifier.size(26.dp)) {
            val pts = listOf(Offset(0.18f, 0.2f), Offset(0.5f, 0.5f), Offset(0.82f, 0.8f)).map { Offset(it.x * size.width, it.y * size.height) }
            val stairs = Path().apply {
                moveTo(pts[0].x, pts[0].y)
                lineTo(pts[0].x, pts[1].y)
                lineTo(pts[1].x, pts[1].y)
                lineTo(pts[1].x, pts[2].y)
                lineTo(pts[2].x, pts[2].y)
            }
            drawPath(stairs, K.Faint.copy(alpha = 0.7f), style = Stroke(1.6.dp.toPx(), join = StrokeJoin.Round))
            for ((i, p) in pts.withIndex()) drawCircle(K.Cascade[i], 3.6.dp.toPx(), p)
        }
        Text(
            "kaskade",
            Modifier.padding(start = 8.dp),
            style = MaterialTheme.typography.titleLarge.copy(
                brush = Brush.linearGradient(K.Cascade),
                fontWeight = FontWeight.Bold,
            ),
        )
        Spacer(Modifier.weight(1f))
        Text(version, color = K.Dim, style = MaterialTheme.typography.labelSmall)
    }
}

@Composable
private fun StatusPanel(status: Status, locale: Locale, apps: AppRules, actions: MainActions) {
    val haptics = LocalHapticFeedback.current
    val target = when (status.phase) {
        Phase.Off -> K.Faint
        Phase.Starting, Phase.Stopping -> K.Warn
        Phase.Connected -> K.Vpn
    }
    val color by animateColorAsState(target, tween(500), label = "status")
    Panel(stringResource(R.string.status), accent = color) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            StatusRing(status, Modifier.size(88.dp))
            Column(Modifier.weight(1f).padding(start = 14.dp)) {
                val text = when (status.phase) {
                    Phase.Off -> stringResource(R.string.status_off)
                    Phase.Starting -> stringResource(R.string.status_starting, status.bootstrap)
                    Phase.Connected -> stringResource(R.string.status_connected)
                    Phase.Stopping -> stringResource(R.string.status_stopping)
                }
                Text(text, color = color, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleMedium)
                val hint = when (status.phase) {
                    Phase.Off -> stringResource(R.string.status_off_hint)
                    Phase.Starting -> status.summary
                    Phase.Connected ->
                        if (apps.effective == AppMode.All) stringResource(R.string.status_connected_hint) else appsSummary(apps)
                    Phase.Stopping -> ""
                }
                if (hint.isNotEmpty()) {
                    Text(hint, Modifier.padding(top = 4.dp), color = K.Faint, style = MaterialTheme.typography.bodySmall)
                }
                val exit = status.circuit.getOrNull(2)?.cc
                if (status.phase == Phase.Connected && exit != null) {
                    Text(
                        "${flag(exit)} ${Countries.name(exit, locale)}",
                        Modifier.padding(top = 6.dp),
                        color = K.Exit,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
        }
        if (status.phase == Phase.Starting) {
            SegmentBar(status.bootstrap, Modifier.padding(top = 12.dp))
        }
        if (status.phase == Phase.Connected) {
            Traffic(status, locale, Modifier.padding(top = 12.dp))
        }
        if (status.phase == Phase.Connected) ExitCheckLine(status.exitCheck, locale)
        status.warning?.let { Text("⚠ $it", Modifier.padding(top = 8.dp), color = K.Warn, style = MaterialTheme.typography.bodySmall) }
        status.error?.let { Text("✕ $it", Modifier.padding(top = 8.dp), color = K.Red, style = MaterialTheme.typography.bodySmall) }
        Row(Modifier.padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            when (status.phase) {
                Phase.Off -> TuiButton(stringResource(R.string.connect), K.Vpn, Modifier.weight(1f), glow = 10.dp) {
                    haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                    actions.connect()
                }
                Phase.Stopping -> TuiButton(stringResource(R.string.status_stopping), K.Faint, Modifier.weight(1f), enabled = false) {}
                else -> {
                    TuiButton(stringResource(R.string.disconnect), K.Red, Modifier.weight(1f)) {
                        haptics.performHapticFeedback(HapticFeedbackType.Reject)
                        actions.disconnect()
                    }
                    GhostButton(
                        stringResource(R.string.new_identity),
                        K.Extras,
                        Modifier.weight(1.2f),
                        enabled = status.phase == Phase.Connected,
                    ) {
                        haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                        actions.newIdentity()
                    }
                }
            }
        }
    }
}

/** Ergebnis von check.torproject.org: grün bei Treffer, rot bei falschem Land oder ohne Tor. */
@Composable
private fun ExitCheckLine(check: ExitCheck?, locale: Locale) {
    val where = check?.cc?.let { "${flag(it)} ${Countries.name(it, locale)}" } ?: "??"
    val ip = check?.ip ?: "?"
    val (text, color) = when (check?.verdict) {
        null -> stringResource(R.string.check_running) to K.Dim
        Verdict.Match -> stringResource(R.string.check_match, ip, where) to K.Vpn
        Verdict.Mismatch -> stringResource(R.string.check_mismatch, ip, where) to K.Red
        Verdict.Excluded -> stringResource(R.string.check_excluded, ip, where) to K.Red
        Verdict.NotTor -> stringResource(R.string.check_not_tor) to K.Red
        Verdict.Failed -> stringResource(R.string.check_failed) to K.Warn
    }
    Text(text, Modifier.padding(top = 8.dp), color = color, style = MaterialTheme.typography.bodySmall)
}

/**
 * Ring in den Farben der Rollen: aus = grau mit Ein-Symbol, beim Verbinden wächst er mit Tors
 * Fortschritt und ein Bogen kreist, verbunden ist er geschlossen, leuchtet und trägt einen Haken.
 */
@Composable
private fun StatusRing(status: Status, modifier: Modifier) {
    val motion = rememberInfiniteTransition(label = "ring")
    val spin by motion.animateFloat(0f, 360f, infiniteRepeatable(tween(1500, easing = LinearEasing)), label = "spin")
    val breathe by motion.animateFloat(0.4f, 1f, infiniteRepeatable(tween(1700), RepeatMode.Reverse), label = "breathe")
    val progress by animateFloatAsState(
        when (status.phase) {
            Phase.Connected -> 1f
            Phase.Starting -> status.bootstrap / 100f
            else -> 0f
        },
        tween(700),
        label = "progress",
    )
    Box(modifier, contentAlignment = Alignment.Center) {
        Canvas(Modifier.size(88.dp)) {
            val stroke = 7.dp.toPx()
            val inset = stroke / 2 + 7.dp.toPx()
            val arc = Size(size.width - 2 * inset, size.height - 2 * inset)
            val tl = Offset(inset, inset)
            val sweep = Brush.sweepGradient(K.Cascade + K.Cascade.first(), center)
            if (status.phase == Phase.Connected) {
                drawCircle(
                    Brush.radialGradient(listOf(K.Vpn.copy(alpha = 0.28f * breathe), Color.Transparent), center, size.minDimension / 2),
                    size.minDimension / 2,
                )
            }
            drawArc(K.RowBg, 0f, 360f, false, tl, arc, style = Stroke(stroke))
            // Der Verlauf beginnt oben: Zeichnung um −90° drehen und bei 0° anfangen.
            rotate(-90f) {
                if (progress > 0f) {
                    drawArc(sweep, 0f, 360f * progress, false, tl, arc, style = Stroke(stroke, cap = if (progress >= 1f) StrokeCap.Butt else StrokeCap.Round))
                }
                if (status.phase == Phase.Starting || status.phase == Phase.Stopping) {
                    val inner = 5.dp.toPx() + stroke
                    rotate(spin) {
                        drawArc(
                            Color.White.copy(alpha = 0.55f), 0f, 70f, false,
                            Offset(inset + inner, inset + inner), Size(arc.width - 2 * inner, arc.height - 2 * inner),
                            style = Stroke(2.dp.toPx(), cap = StrokeCap.Round),
                        )
                    }
                }
            }
            when (status.phase) {
                Phase.Off -> powerGlyph(K.Dim)
                Phase.Connected -> checkGlyph(K.Vpn)
                else -> {}
            }
        }
        if (status.phase == Phase.Starting) {
            Text(shareText(status.bootstrap / 100.0, uiLocale(), digits = 0), color = K.Text, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.labelLarge)
        }
    }
}

private fun DrawScope.powerGlyph(color: Color) {
    val r = size.minDimension * 0.16f
    val w = 3.dp.toPx()
    drawArc(color, -60f, 300f, false, center - Offset(r, r), Size(2 * r, 2 * r), style = Stroke(w, cap = StrokeCap.Round))
    drawLine(color, center - Offset(0f, r * 1.3f), center - Offset(0f, r * 0.25f), w, StrokeCap.Round)
}

private fun DrawScope.checkGlyph(color: Color) {
    val s = size.minDimension
    val p = Path().apply {
        moveTo(center.x - s * 0.15f, center.y)
        lineTo(center.x - s * 0.04f, center.y + s * 0.11f)
        lineTo(center.x + s * 0.16f, center.y - s * 0.11f)
    }
    drawPath(p, color, style = Stroke(4.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
}

/** Tors Bootstrap als Balken aus Segmenten im Farbverlauf, wie eine Fortschrittsanzeige im Terminal. */
@Composable
private fun SegmentBar(progress: Int, modifier: Modifier = Modifier) {
    val motion = rememberInfiniteTransition(label = "bar")
    val blink by motion.animateFloat(0.25f, 1f, infiniteRepeatable(tween(650), RepeatMode.Reverse), label = "blink")
    Canvas(modifier.fillMaxWidth().height(10.dp)) {
        val n = 30
        val gap = 2.5.dp.toPx()
        val w = (size.width - gap * (n - 1)) / n
        val filled = (progress.coerceIn(0, 100) * n + 50) / 100
        inReadingDirection {
            for (i in 0 until n) {
                val color = when {
                    i < filled -> cascadeColor(i / (n - 1f))
                    i == filled -> cascadeColor(i / (n - 1f)).copy(alpha = 0.6f * blink)
                    else -> K.RowBg
                }
                drawRoundRect(color, Offset(i * (w + gap), 0f), Size(w, size.height), CornerRadius(2.dp.toPx()))
            }
        }
    }
}

/** Aktuelle Datenraten und die Kurve der letzten Minute (↓ Empfangen, ↑ Gesendet). */
@Composable
private fun Traffic(status: Status, locale: Locale, modifier: Modifier = Modifier) {
    Column(modifier) {
        Row(verticalAlignment = Alignment.Bottom) {
            Rate("↓", status.rxRates.lastOrNull() ?: 0, status.rx, K.Entry, locale, Modifier.weight(1f))
            Rate("↑", status.txRates.lastOrNull() ?: 0, status.tx, K.Exit, locale, Modifier.weight(1f))
        }
        TrafficGraph(status.rxRates, status.txRates, Modifier.padding(top = 8.dp).fillMaxWidth().height(52.dp))
    }
}

@Composable
private fun Rate(arrow: String, rate: Long, total: Long, color: Color, locale: Locale, modifier: Modifier) {
    Column(modifier) {
        Text("$arrow ${formatRate(rate, locale)}", color = color, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.bodyMedium)
        Text(formatBytes(total, locale), color = K.Dim, style = MaterialTheme.typography.labelSmall)
    }
}

@Composable
private fun TrafficGraph(rx: List<Long>, tx: List<Long>, modifier: Modifier) {
    Canvas(modifier.clip(RoundedCornerShape(4.dp)).background(K.Bg.copy(alpha = 0.6f))) {
        // Hilfslinien
        for (i in 1..3) {
            val y = size.height * i / 4f
            drawLine(K.Border.copy(alpha = 0.35f), Offset(0f, y), Offset(size.width, y), 0.7.dp.toPx())
        }
        val top = max(1L, max(rx.maxOrNull() ?: 0, tx.maxOrNull() ?: 0)) * 1.15f
        val step = size.width / (HISTORY - 1)
        fun line(values: List<Long>, color: Color, fillAlpha: Float) {
            if (values.size < 2) return
            val pts = values.mapIndexed { i, v ->
                Offset(size.width - (values.size - 1 - i) * step, size.height - v / top * size.height)
            }
            val stroke = Path().apply {
                moveTo(pts[0].x, pts[0].y)
                for (p in pts.drop(1)) lineTo(p.x, p.y)
            }
            val area = Path().apply {
                addPath(stroke)
                lineTo(pts.last().x, size.height)
                lineTo(pts.first().x, size.height)
                close()
            }
            drawPath(area, Brush.verticalGradient(listOf(color.copy(alpha = fillAlpha), Color.Transparent)))
            drawPath(stroke, color, style = Stroke(1.6.dp.toPx(), join = StrokeJoin.Round))
        }
        line(tx, K.Exit, 0.18f)
        line(rx, K.Entry, 0.35f)
    }
}

/**
 * Der Pfad als Kaskade: Du → Entry → Middle → Exit → Internet, jede Stufe ein Stück weiter rechts,
 * dazwischen Treppen, über die kleine Pakete nach unten fließen. Darüber die Karte mit dem Weg.
 * Mit WireGuard steht dessen Config hinter „Du“.
 */
@Composable
private fun PathPanel(status: Status, selection: Selection, locale: Locale, wireguard: String? = null) {
    Panel(stringResource(R.string.path), accent = K.Exit) {
        val hops = status.circuit
        val roles = Role.entries
        val known = hops.zip(roles).mapNotNull { (h, r) -> h.cc?.let(Countries::byCode)?.let { it to r } }
        // Noch kein Pfad: die gewählten Länder zeigen, durch die er gehen wird.
        val planned = if (known.isNotEmpty()) emptyList() else roles.flatMap { r -> selection.get(r).mapNotNull { cc -> Countries.byCode(cc)?.let { it to r } } }
        val shown = known.ifEmpty { planned }
        WorldMapView(
            markers = shown.map { (c, r) -> MapMarker(c.code, c.lon.toFloat(), c.lat.toFloat(), r.color(), 5.dp, label = true) },
            path = known.map { (c, r) -> Offset(c.lon.toFloat(), c.lat.toFloat()) to r.color() },
            focus = shown.map { (c, _) -> Offset(c.lon.toFloat(), c.lat.toFloat()) },
            modifier = Modifier
                .fillMaxWidth()
                .height(180.dp)
                .clip(RoundedCornerShape(6.dp))
                .background(K.Bg.copy(alpha = 0.7f)),
        )
        Cascade(status, selection, locale, wireguard, Modifier.padding(top = 10.dp))
        when {
            status.phase == Phase.Off -> Text(stringResource(R.string.path_off), Modifier.padding(top = 6.dp), color = K.Dim, style = MaterialTheme.typography.bodySmall)
            hops.isEmpty() -> Text(stringResource(R.string.path_waiting), Modifier.padding(top = 6.dp), color = K.Dim, style = MaterialTheme.typography.bodySmall)
        }
    }
}

private val EndRow = 30.dp
private val HopRow = 52.dp
private val Indent = 15.dp
private val Rail = 14.dp

@Composable
private fun Cascade(status: Status, selection: Selection, locale: Locale, wireguard: String?, modifier: Modifier = Modifier) {
    val hops = status.circuit
    val live = status.phase == Phase.Connected && hops.isNotEmpty()
    val motion = rememberInfiniteTransition(label = "cascade")
    val flow by motion.animateFloat(0f, 1f, infiniteRepeatable(tween(1600, easing = LinearEasing)), label = "packets")
    Box(modifier.fillMaxWidth()) {
        Canvas(Modifier.matchParentSize()) { inReadingDirection { drawCascade(live, flow) } }
        Column {
            EndLine(0, stringResource(R.string.you), wireguard?.let { stringResource(R.string.via_wireguard, it) })
            for ((i, r) in Role.entries.withIndex()) {
                HopLine(i + 1, r, hops.getOrNull(i), selection.get(r), locale)
            }
            EndLine(4, stringResource(R.string.internet))
        }
    }
}

/** Die Treppe neben den Zeilen: je Station ein Kreis, dazwischen Linien, auf denen Pakete fließen. */
private fun DrawScope.drawCascade(live: Boolean, flow: Float) {
    val colors = listOf(K.Faint) + K.Cascade + K.Vpn
    val heights = listOf(EndRow, HopRow, HopRow, HopRow, EndRow)
    val ys = heights.runningFold(0f) { acc, h -> acc + h.toPx() }
    val nodes = heights.indices.map { i -> Offset((Rail / 2 + Indent * i).toPx(), (ys[i] + ys[i + 1]) / 2f) }
    for (i in 0 until nodes.size - 1) {
        val a = nodes[i]
        val b = nodes[i + 1]
        val corner = Offset(a.x, b.y)
        val stairs = Path().apply {
            moveTo(a.x, a.y)
            lineTo(corner.x, corner.y)
            lineTo(b.x, b.y)
        }
        val c = colors[i + 1]
        drawPath(stairs, (if (live) c else K.Border).copy(alpha = if (live) 0.55f else 0.8f), style = Stroke(1.6.dp.toPx(), join = StrokeJoin.Round))
        if (live) {
            // Zwei Pakete je Stufe, versetzt, damit es wie ein Strom aussieht.
            val down = corner.y - a.y
            val across = b.x - corner.x
            for (k in 0..1) {
                val t = (flow + k * 0.5f + i * 0.17f) % 1f
                val d = t * (down + across)
                val p = if (d <= down) Offset(a.x, a.y + d) else Offset(corner.x + (d - down), b.y)
                drawCircle(c.copy(alpha = 0.35f), 4.dp.toPx(), p)
                drawCircle(c, 2.dp.toPx(), p)
            }
        }
    }
    for ((i, p) in nodes.withIndex()) {
        val c = colors[i]
        val on = live || i == 0
        if (i in 1..3 && live) drawCircle(c.copy(alpha = 0.22f), 8.dp.toPx(), p)
        drawCircle(K.Card, 5.5.dp.toPx(), p)
        drawCircle(if (on) c else K.Border, 5.5.dp.toPx(), p, style = Stroke(2.dp.toPx()))
        if (on && i in 1..3) drawCircle(c, 2.8.dp.toPx(), p)
    }
}

private fun textStart(level: Int): Dp = Rail + Indent * level + 8.dp

@Composable
private fun EndLine(level: Int, text: String, via: String? = null) {
    Row(Modifier.height(EndRow).padding(start = textStart(level)), verticalAlignment = Alignment.CenterVertically) {
        Text(text, color = K.Faint, style = MaterialTheme.typography.bodySmall)
        if (via != null) {
            Text("  ·  $via", color = K.Vpn, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall)
        }
    }
}

@Composable
private fun HopLine(level: Int, role: Role, hop: Hop?, planned: List<String>, locale: Locale) {
    Column(
        Modifier.height(HopRow).fillMaxWidth().padding(start = textStart(level)),
        verticalArrangement = Arrangement.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                roleLabel(role).uppercase(),
                color = role.color(),
                fontWeight = FontWeight.Bold,
                style = spacedLabel(),
            )
            if (hop != null) {
                Text(
                    "  ${hop.nick}" + (hop.ip?.let { " · $it" } ?: ""),
                    Modifier.widthIn(max = 230.dp),
                    color = K.Dim,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.labelSmall,
                )
            }
        }
        val cc = hop?.cc
        Text(
            when {
                // Noch kein Pfad: die gewählten Länder dieser Rolle, gedämpft.
                hop == null && planned.isEmpty() -> stringResource(R.string.automatic)
                hop == null -> planned.joinToString("  ") { "${flag(it)} ${it.uppercase()}" }
                cc == null -> "?"
                else -> "${flag(cc)} ${cc.uppercase()}  ${Countries.name(cc, locale)}"
            },
            color = if (hop == null) K.Dim else K.Text,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}

@Composable
private fun CountriesPanel(selection: Selection, relays: RelayStats, bridges: Boolean, actions: MainActions) {
    val spread = remember(selection, relays, bridges) { if (relays.isEmpty || selection.isEmpty) null else Spread(selection, relays, bridges) }
    Panel(stringResource(R.string.countries), accent = K.Middle) {
        for ((i, tab) in Tab.entries.withIndex()) {
            if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(K.Border.copy(alpha = 0.45f)))
            val list = tab.list(selection)
            val color = tab.color()
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(4.dp))
                    .clickable { actions.openCountries(tab) }
                    .padding(vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.width(3.dp).height(32.dp).clip(RoundedCornerShape(2.dp)).background(color))
                Column(Modifier.weight(1f).padding(start = 10.dp)) {
                    Text(
                        tab.label().uppercase(),
                        color = color,
                        fontWeight = FontWeight.Bold,
                        style = spacedLabel(),
                    )
                    val preset = if (tab == Tab.Exclude) selection.presetName() else null
                    val summary = when {
                        preset != null -> preset
                        list.isEmpty() -> stringResource(if (tab == Tab.Exclude) R.string.none else R.string.automatic)
                        else -> list.joinToString("  ") { "${flag(it)} ${it.uppercase()}" }
                    }
                    Text(
                        summary,
                        color = if (list.isEmpty()) K.Dim else K.Text,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                // Was übrig bleibt: passende Relays und ihr Anteil an Tors Kapazität.
                val left = tab.role?.let { spread?.get(it) }?.takeIf { it.share < 1 }
                if (left != null) {
                    val few = list.isNotEmpty() && left.relays < MIN_RELAYS
                    Column(Modifier.padding(start = 8.dp), horizontalAlignment = Alignment.End) {
                        Text(
                            (if (few) "⚠ " else "") + pluralStringResource(countLabel(tab), left.relays, left.relays),
                            color = if (few) K.Warn else K.Dim,
                            style = MaterialTheme.typography.labelSmall,
                        )
                        Text(shareText(left.share, uiLocale()), color = K.Faint, style = MaterialTheme.typography.labelSmall)
                    }
                } else if (tab == Tab.Entry && bridges) {
                    Text(stringResource(R.string.bridge), Modifier.padding(start = 8.dp), color = K.Entry, style = MaterialTheme.typography.labelSmall)
                }
                Text("  ›", color = K.Dim, style = MaterialTheme.typography.titleMedium)
            }
        }
        if (spread != null) {
            Box(Modifier.fillMaxWidth().height(1.dp).background(K.Border.copy(alpha = 0.45f)))
            Column(Modifier.padding(top = 10.dp)) {
                Text(
                    stringResource(R.string.spread).uppercase(),
                    color = K.Faint,
                    fontWeight = FontWeight.Bold,
                    style = spacedLabel(),
                )
                SpreadLine(spread)
                spreadHint(spread, selection)?.let {
                    Text(it, Modifier.padding(top = 4.dp), color = K.Warn, style = MaterialTheme.typography.bodySmall)
                }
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

/** Welche Zahl zählt: Guards für Entry, Exits für Exit, sonst alle Relays. */
fun countLabel(tab: Tab): Int = when (tab.role) {
    Role.Entry -> R.plurals.count_guards
    Role.Exit -> R.plurals.count_exits
    else -> R.plurals.count_relays
}
