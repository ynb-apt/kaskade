package io.github.ynb_apt.kaskade.ui

import android.content.Context
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.ynb_apt.kaskade.WorldMap
import kotlin.math.max
import kotlin.math.min

/** Ein Land auf der Karte. */
data class MapMarker(
    val cc: String,
    val lon: Float,
    val lat: Float,
    val color: Color,
    val radius: Dp,
    /** Ländercode neben den Punkt schreiben (und pulsieren lassen). */
    val label: Boolean = false,
    /** Gesperrtes Land: Kreuz statt Punkt. */
    val excluded: Boolean = false,
)

/** Küsten, Grenzen und Gradnetz als Pfade in Kartenkoordinaten: x = Länge + 180, y = 90 − Breite. */
private object WorldPaths {
    private var cache: Triple<Path, Path, Path>? = null

    fun get(context: Context): Triple<Path, Path, Path> = cache ?: build(context).also { cache = it }

    private fun build(context: Context): Triple<Path, Path, Path> {
        val bytes = context.assets.open("world.bin").use { it.readBytes() }
        val coast = Path()
        val border = Path()
        for (l in WorldMap.parse(bytes).orEmpty()) {
            val p = if (l.kind == WorldMap.Kind.Coast) coast else border
            p.moveTo(l.pts[0] + 180f, 90f - l.pts[1])
            for (i in 1 until l.pts.size / 2) p.lineTo(l.pts[2 * i] + 180f, 90f - l.pts[2 * i + 1])
        }
        // Alle 30 Grad eine Linie, wie auf einer Seekarte.
        val grid = Path()
        for (lon in 0..360 step 30) {
            grid.moveTo(lon.toFloat(), 0f)
            grid.lineTo(lon.toFloat(), 180f)
        }
        for (lat in 0..180 step 30) {
            grid.moveTo(0f, lat.toFloat())
            grid.lineTo(360f, lat.toFloat())
        }
        return Triple(coast, border, grid)
    }
}

private fun mapPoint(lon: Float, lat: Float) = Offset(lon + 180f, 90f - lat)

/**
 * Weltkarte mit Ländern als Punkten. Mit [onTap] lässt sie sich verschieben, zoomen und ein Land
 * antippen; ohne ist sie fest und zeigt [focus] (Länge/Breite) möglichst groß. Ein [path] wird als
 * fließende Linie gezeichnet, Punkte mit Beschriftung pulsieren.
 */
@Composable
fun WorldMapView(
    markers: List<MapMarker>,
    modifier: Modifier = Modifier,
    path: List<Pair<Offset, Color>> = emptyList(),
    focus: List<Offset> = emptyList(),
    onTap: ((String) -> Unit)? = null,
) {
    val context = LocalContext.current
    val (coast, border, grid) = remember { WorldPaths.get(context) }
    val measurer = rememberTextMeasurer()
    var size by remember { mutableStateOf(IntSize.Zero) }
    // Ansicht: Mittelpunkt in Kartenkoordinaten und Zoom (1 = ganze Erde in der Breite).
    // Leicht vergrößert und etwas nach Norden, dort liegen fast alle Relays; die Antarktis fehlt ohnehin.
    var center by remember { mutableStateOf(mapPoint(8f, 16f)) }
    var zoom by remember { mutableFloatStateOf(1.1f) }

    val motion = rememberInfiniteTransition(label = "map")
    // Phase der Strichelung: Die Linie scheint vom Entry zum Exit zu fließen.
    val flow by motion.animateFloat(0f, 1f, infiniteRepeatable(tween(900, easing = LinearEasing)), label = "flow")
    val pulse by motion.animateFloat(0f, 1f, infiniteRepeatable(tween(1800, easing = LinearEasing), RepeatMode.Restart), label = "pulse")

    fun view(): Pair<Offset, Float> {
        val base = size.width / 360f
        if (onTap != null || focus.isEmpty()) return center to base * zoom
        // Feste Karte: alle Punkte aus focus mit Rand zeigen.
        val pts = focus.map { mapPoint(it.x, it.y) }
        val minX = pts.minOf { it.x } - 15f
        val maxX = pts.maxOf { it.x } + 15f
        val minY = pts.minOf { it.y } - 10f
        val maxY = pts.maxOf { it.y } + 10f
        val s = min(size.width / (maxX - minX), size.height / (maxY - minY)).coerceIn(base, base * 6f)
        return Offset((minX + maxX) / 2f, (minY + maxY) / 2f) to s
    }

    fun origin(c: Offset, scale: Float) = c - Offset(size.width / 2f / scale, size.height / 2f / scale)

    var gestures: Modifier = Modifier
    if (onTap != null) {
        gestures = Modifier
            .pointerInput(Unit) {
                detectTransformGestures { centroid, pan, gestureZoom, _ ->
                    val base = size.width / 360f
                    val old = base * zoom
                    val newZoom = (zoom * gestureZoom).coerceIn(1f, 30f)
                    val new = base * newZoom
                    // Der Punkt unter den Fingern bleibt stehen.
                    val under = origin(center, old) + centroid / old
                    val o = under - centroid / new - pan / new
                    val c = o + Offset(size.width / 2f / new, size.height / 2f / new)
                    center = Offset(c.x.coerceIn(0f, 360f), c.y.coerceIn(0f, 180f))
                    zoom = newZoom
                }
            }
            .pointerInput(markers) {
                detectTapGestures { pos ->
                    val (c, scale) = view()
                    val o = origin(c, scale)
                    val hit = markers.minByOrNull {
                        val p = (mapPoint(it.lon, it.lat) - o) * scale
                        (p - pos).getDistanceSquared()
                    }
                    if (hit != null) {
                        val p = (mapPoint(hit.lon, hit.lat) - o) * scale
                        val reach = 28.dp.toPx()
                        if ((p - pos).getDistanceSquared() <= reach * reach) onTap(hit.cc)
                    }
                }
            }
    }

    Canvas(
        modifier
            .clipToBounds()
            .onSizeChanged { size = it }
            .then(gestures),
    ) {
        if (size.width == 0) return@Canvas
        val (c, scale) = view()
        val o = origin(c, scale)
        withTransform({
            scale(scale, scale, pivot = Offset.Zero)
            translate(-o.x, -o.y)
        }) {
            drawPath(grid, K.Border.copy(alpha = 0.28f), style = Stroke(width = 0.7.dp.toPx() / scale))
            drawPath(border, K.Border, style = Stroke(width = 0.8.dp.toPx() / scale))
            drawPath(coast, K.Coast, style = Stroke(width = 1.2.dp.toPx() / scale))
        }
        fun screen(lon: Float, lat: Float) = (mapPoint(lon, lat) - o) * scale

        // Pfad: weicher Schein, darauf eine fließende Strichlinie in der Farbe der Rolle, zu der sie führt.
        val dash = 7.dp.toPx()
        for (i in 1 until path.size) {
            val a = screen(path[i - 1].first.x, path[i - 1].first.y)
            val b = screen(path[i].first.x, path[i].first.y)
            val color = path[i].second
            drawLine(color.copy(alpha = 0.18f), a, b, strokeWidth = 7.dp.toPx(), cap = StrokeCap.Round)
            drawLine(color.copy(alpha = 0.45f), a, b, strokeWidth = 1.dp.toPx(), cap = StrokeCap.Round)
            drawLine(
                color, a, b,
                strokeWidth = 2.2.dp.toPx(),
                cap = StrokeCap.Round,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(dash, dash), -flow * 2 * dash),
            )
        }
        val label = TextStyle(fontFamily = Hack, fontSize = 10.sp, fontWeight = FontWeight.Bold)
        for (m in markers) {
            val p = screen(m.lon, m.lat)
            if (p.x < -20 || p.y < -20 || p.x > size.width + 20 || p.y > size.height + 20) continue
            val r = m.radius.toPx()
            if (m.excluded) {
                val d = r * 0.8f
                val w = 1.6.dp.toPx()
                drawLine(m.color, p + Offset(-d, -d), p + Offset(d, d), w, StrokeCap.Round)
                drawLine(m.color, p + Offset(-d, d), p + Offset(d, -d), w, StrokeCap.Round)
            } else {
                if (m.label) {
                    // Ring, der sich ausbreitet und verblasst.
                    drawCircle(m.color.copy(alpha = 0.5f * (1f - pulse)), r * (1f + 2.2f * pulse), p, style = Stroke(1.5.dp.toPx()))
                    drawCircle(m.color.copy(alpha = 0.25f), r * 1.9f, p)
                }
                drawCircle(m.color, r, p)
                if (m.label) drawCircle(K.Bg, r * 0.38f, p)
            }
            if (m.label) {
                val text = measurer.measure(m.cc.uppercase(), label.copy(color = m.color))
                val pad = 3.dp.toPx()
                val tl = p + Offset(r + 4.dp.toPx(), -text.size.height / 2f)
                drawRoundRect(
                    K.Bg.copy(alpha = 0.85f),
                    topLeft = tl - Offset(pad, 1.dp.toPx()),
                    size = androidx.compose.ui.geometry.Size(text.size.width + 2 * pad, text.size.height + 2.dp.toPx()),
                    cornerRadius = CornerRadius(3.dp.toPx()),
                )
                drawText(text, topLeft = tl)
            }
        }
    }
}

/** Punktgröße nach Relay-Zahl: mehr Relays, größerer Punkt. */
fun markerRadius(relays: Int): Dp =
    (2.5f + max(0f, kotlin.math.ln(relays.toFloat() + 1f)) * 0.9f).dp
