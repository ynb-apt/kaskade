package io.github.ynb_apt.kaskade.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.ynb_apt.kaskade.Role

/** Farben der Terminal-Oberfläche (src/ui.rs), damit die App aussieht wie kaskade. */
object K {
    val Bg = Color(0xFF12141C)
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
}

fun Role.color(): Color = when (this) {
    Role.Entry -> K.Entry
    Role.Middle -> K.Middle
    Role.Exit -> K.Exit
}

private fun TextStyle.mono() = copy(fontFamily = FontFamily.Monospace)

private val Mono = Typography().run {
    Typography(
        displayLarge = displayLarge.mono(), displayMedium = displayMedium.mono(), displaySmall = displaySmall.mono(),
        headlineLarge = headlineLarge.mono(), headlineMedium = headlineMedium.mono(), headlineSmall = headlineSmall.mono(),
        titleLarge = titleLarge.mono(), titleMedium = titleMedium.mono(), titleSmall = titleSmall.mono(),
        bodyLarge = bodyLarge.mono(), bodyMedium = bodyMedium.mono(), bodySmall = bodySmall.mono(),
        labelLarge = labelLarge.mono(), labelMedium = labelMedium.mono(), labelSmall = labelSmall.mono(),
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
        typography = Mono,
        content = content,
    )
}

/** Kasten mit Titel im oberen Rahmen, wie ein Block in der Terminal-Oberfläche. */
@Composable
fun Panel(
    title: String,
    modifier: Modifier = Modifier,
    titleColor: Color = K.Faint,
    content: @Composable ColumnScope.() -> Unit,
) {
    Box(modifier.padding(top = 10.dp)) {
        Column(
            Modifier
                .fillMaxWidth()
                .border(1.dp, K.Border, RoundedCornerShape(3.dp))
                .padding(start = 12.dp, end = 12.dp, top = 16.dp, bottom = 12.dp),
            content = content,
        )
        Text(
            " $title ",
            Modifier.offset(x = 10.dp, y = (-10).dp).background(K.Bg),
            color = titleColor,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
        )
    }
}

/** Knopf wie in der Terminal-Oberfläche: schwarze Schrift auf farbigem Grund. */
@Composable
fun TuiButton(
    text: String,
    color: Color,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    Box(
        modifier
            .defaultMinSize(minHeight = 44.dp)
            .clip(RoundedCornerShape(3.dp))
            .background(if (enabled) color else K.RowBg)
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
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

/** Bytes lesbar: 512 B, 1,5 KB, 12 MB. */
fun formatBytes(b: Long, german: Boolean): String {
    val units = listOf("B", "KB", "MB", "GB", "TB")
    var v = b.toDouble()
    var i = 0
    while (v >= 1024 && i < units.size - 1) {
        v /= 1024
        i++
    }
    val s = String.format(java.util.Locale.ROOT, if (i == 0 || v >= 100) "%.0f" else "%.1f", v)
    return (if (german) s.replace('.', ',') else s) + " " + units[i]
}
