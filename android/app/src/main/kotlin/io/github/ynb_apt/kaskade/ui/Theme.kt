package io.github.ynb_apt.kaskade.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.ynb_apt.kaskade.R
import io.github.ynb_apt.kaskade.Role
import java.util.Locale

/** Farben der Terminal-Oberfläche (src/ui.rs), damit die App aussieht wie kaskade. */
object K {
    val Bg = Color(0xFF12141C)
    /** Grund der Kästen, eine Spur heller als der Hintergrund. */
    val Card = Color(0xFF171A25)
    val Text = Color(0xFFE6E8F0)
    val Dim = Color(110, 115, 135)
    val Faint = Color(150, 160, 180)
    val RowBg = Color(55, 60, 85)
    val Entry = Color(90, 200, 255)
    val Middle = Color(255, 200, 80)
    val Exit = Color(230, 110, 255)
    val Vpn = Color(80, 220, 120)
    val Red = Color(240, 100, 100)
    val Warn = Color(255, 190, 70)
    val Coast = Color(95, 140, 185)
    val Border = Color(72, 82, 104)
    val Extras = Color(120, 180, 200)

    /** Verlauf durch die drei Rollen, für Ring, Fortschritt und Logo. */
    val Cascade = listOf(Entry, Middle, Exit)
}

fun Role.color(): Color = when (this) {
    Role.Entry -> K.Entry
    Role.Middle -> K.Middle
    Role.Exit -> K.Exit
}

/** Farbe an Stelle [t] (0…1) im Verlauf Entry → Middle → Exit. */
fun cascadeColor(t: Float): Color {
    val x = t.coerceIn(0f, 1f) * 2f
    return if (x <= 1f) lerp(K.Entry, K.Middle, x) else lerp(K.Middle, K.Exit, x - 1f)
}

/** Hack: Programmierschrift (MIT/Bitstream Vera, Lizenz in assets/licenses), auf jedem Gerät gleich. */
val Hack = FontFamily(
    Font(R.font.hack_regular, FontWeight.Normal),
    Font(R.font.hack_bold, FontWeight.Bold),
)

private fun TextStyle.mono() = copy(fontFamily = Hack)

private val Mono = typography { mono() }

/** Für Persisch: Die Buchstaben eines Wortes hängen zusammen, Abstände dazwischen reißen es auseinander. */
private val MonoJoined = typography { mono().copy(letterSpacing = 0.sp) }

private fun typography(style: TextStyle.() -> TextStyle) = Typography().run {
    Typography(
        displayLarge = displayLarge.style(), displayMedium = displayMedium.style(), displaySmall = displaySmall.style(),
        headlineLarge = headlineLarge.style(), headlineMedium = headlineMedium.style(), headlineSmall = headlineSmall.style(),
        titleLarge = titleLarge.style(), titleMedium = titleMedium.style(), titleSmall = titleSmall.style(),
        bodyLarge = bodyLarge.style(), bodyMedium = bodyMedium.style(), bodySmall = bodySmall.style(),
        labelLarge = labelLarge.style(), labelMedium = labelMedium.style(), labelSmall = labelSmall.style(),
    )
}

@Composable
fun KaskadeTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = K.Entry,
            onPrimary = Color.Black,
            secondary = K.Middle,
            tertiary = K.Exit,
            background = K.Bg,
            onBackground = K.Text,
            surface = K.Bg,
            onSurface = K.Text,
            surfaceVariant = K.RowBg,
            onSurfaceVariant = K.Faint,
            outline = K.Border,
            error = K.Red,
        ),
        typography = if (LocalLayoutDirection.current == LayoutDirection.Rtl) MonoJoined else Mono,
        content = content,
    )
}

/** Kleine, gesperrte Beschriftung über einem Wert; auf Persisch ohne Abstände (siehe [MonoJoined]). */
@Composable
internal fun spacedLabel(): TextStyle = MaterialTheme.typography.labelSmall.let {
    if (LocalLayoutDirection.current == LayoutDirection.Rtl) it else it.copy(letterSpacing = 1.2.sp)
}

/** Zeichnet gespiegelt, wenn die Sprache von rechts nach links läuft. */
internal fun DrawScope.inReadingDirection(draw: DrawScope.() -> Unit) =
    if (layoutDirection == LayoutDirection.Rtl) scale(-1f, 1f) { draw() } else draw()

/**
 * Hintergrund aller Ansichten: dunkel mit feinem Punktraster wie Millimeterpapier und einem
 * schwachen Schimmer in den Rollenfarben oben.
 */
fun Modifier.kaskadeBackground(): Modifier = background(K.Bg).drawBehind {
    val step = 18.dp.toPx()
    val dot = 0.9.dp.toPx()
    val color = K.Border.copy(alpha = 0.22f)
    var y = step / 2
    while (y < size.height) {
        var x = step / 2
        while (x < size.width) {
            drawCircle(color, dot, Offset(x, y))
            x += step
        }
        y += step
    }
    drawRect(
        Brush.radialGradient(
            listOf(K.Entry.copy(alpha = 0.10f), Color.Transparent),
            center = Offset(size.width * 0.15f, 0f),
            radius = size.width * 0.9f,
        ),
    )
    drawRect(
        Brush.radialGradient(
            listOf(K.Exit.copy(alpha = 0.07f), Color.Transparent),
            center = Offset(size.width, size.height * 0.05f),
            radius = size.width * 0.8f,
        ),
    )
}

/** Kasten mit Titel im oberen Rahmen, wie ein Block in der Terminal-Oberfläche. */
@Composable
fun Panel(
    title: String,
    modifier: Modifier = Modifier,
    titleColor: Color = K.Faint,
    /** Farbiger Strich vor dem Titel. */
    accent: Color? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    Box(modifier.padding(top = 12.dp)) {
        Column(
            Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(K.Card.copy(alpha = 0.92f))
                .border(1.dp, K.Border, RoundedCornerShape(8.dp))
                .padding(start = 14.dp, end = 14.dp, top = 18.dp, bottom = 14.dp),
            content = content,
        )
        // Der Titel sitzt im Rahmen: obere Hälfte auf dem Hintergrund, untere auf dem Kasten.
        Row(
            Modifier
                .offset(x = 12.dp, y = (-9).dp)
                .background(Brush.verticalGradient(0.5f to K.Bg, 0.5f to K.Card))
                .padding(horizontal = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (accent != null) {
                Box(
                    Modifier
                        .padding(end = 6.dp)
                        .clip(RoundedCornerShape(1.dp))
                        .background(accent)
                        .defaultMinSize(minWidth = 3.dp, minHeight = 12.dp),
                )
            }
            Text(
                title.uppercase(),
                color = titleColor,
                style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold, letterSpacing = MaterialTheme.typography.labelLarge.letterSpacing * 1.5f),
            )
        }
    }
}

/** Knopf wie in der Terminal-Oberfläche: schwarze Schrift auf farbigem Grund. */
@Composable
fun TuiButton(
    text: String,
    color: Color,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    /** Farbiger Schein um den Knopf, für die Hauptaktion. */
    glow: Dp = 0.dp,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(6.dp)
    Box(
        modifier
            .then(if (enabled && glow > 0.dp) Modifier.shadow(glow, shape, ambientColor = color, spotColor = color) else Modifier)
            .defaultMinSize(minHeight = 46.dp)
            .clip(shape)
            .background(
                if (enabled) Brush.verticalGradient(listOf(lerp(color, Color.White, 0.12f), color)) else Brush.linearGradient(listOf(K.RowBg, K.RowBg)),
            )
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text,
            color = if (enabled) Color.Black else K.Dim,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

/** Zweitrangiger Knopf: nur Rahmen und Schrift in der Farbe. */
@Composable
fun GhostButton(
    text: String,
    color: Color,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(6.dp)
    val c = if (enabled) color else K.Dim
    Box(
        modifier
            .defaultMinSize(minHeight = 46.dp)
            .clip(shape)
            .background(c.copy(alpha = 0.07f))
            .border(1.dp, c.copy(alpha = 0.6f), shape)
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text,
            color = c,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

/** Flagge als Emoji aus dem Ländercode (zwei Regional-Indicator-Zeichen). */
fun flag(cc: String): String {
    if (cc.length != 2 || !cc.all { it in 'a'..'z' || it in 'A'..'Z' }) return ""
    return cc.uppercase().map { Character.toChars(0x1F1E6 + (it - 'A')).concatToString() }.joinToString("")
}

/** Bytes lesbar: 512 B, 1,5 KB, 12 MB. */
fun formatBytes(b: Long, locale: Locale): String {
    val units = listOf("B", "KB", "MB", "GB", "TB")
    var v = b.toDouble()
    var i = 0
    while (v >= 1024 && i < units.size - 1) {
        v /= 1024
        i++
    }
    return String.format(locale, if (i == 0 || v >= 100) "%.0f" else "%.1f", v) + " " + units[i]
}

/** Datenrate pro Sekunde, z. B. 1,2 MB/s. */
fun formatRate(bytesPerSecond: Long, locale: Locale): String = formatBytes(bytesPerSecond, locale) + "/s"
