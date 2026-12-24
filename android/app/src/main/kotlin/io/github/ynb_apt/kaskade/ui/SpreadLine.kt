package io.github.ynb_apt.kaskade.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import io.github.ynb_apt.kaskade.R
import io.github.ynb_apt.kaskade.Selection
import io.github.ynb_apt.kaskade.Spread
import io.github.ynb_apt.kaskade.oneIn
import io.github.ynb_apt.kaskade.shareText
import io.github.ynb_apt.kaskade.textLocale
import java.text.NumberFormat
import java.util.Locale

/** Sprache der Oberfläche, für Zahlen: „0,8 %“ oder “0.8%”. */
@Composable
internal fun uiLocale(): Locale = textLocale(LocalConfiguration.current.locales[0], stringResource(R.string.language_code))

/** Eine Zahl mit den Ziffern der Sprache, wie sie `%1$d` in den Texten schreibt (Persisch: ۷۵). */
@Composable
internal fun digits(n: Int): String = String.format(uiLocale(), "%d", n)

internal fun spreadColor(level: Int): Color = when {
    level >= 4 -> K.Vpn
    level == 3 -> K.Faint
    level == 2 -> K.Warn
    else -> K.Red
}

@Composable
internal fun spreadLabel(level: Int): String = stringResource(
    when (level) {
        5 -> R.string.spread_5
        4 -> R.string.spread_4
        3 -> R.string.spread_3
        2 -> R.string.spread_2
        else -> R.string.spread_1
    },
)

/** „38 % der Wege“, „1 von 110 Wegen“ */
@Composable
private fun spreadOdds(fraction: Double): String = when {
    fraction <= 0 -> stringResource(R.string.spread_no_route)
    fraction >= 0.1 -> stringResource(R.string.spread_percent, shareText(fraction, uiLocale()))
    fraction < 1e-6 -> stringResource(R.string.spread_million)
    else -> stringResource(R.string.spread_one_in, NumberFormat.getIntegerInstance(uiLocale()).format(oneIn(fraction)))
}

/** „●●○○○ eng · 1 von 110 Wegen“: wie viele der normalen Tor-Wege zur Auswahl passen. */
@Composable
internal fun SpreadLine(
    spread: Spread,
    modifier: Modifier = Modifier,
    odds: Boolean = true,
    style: TextStyle = MaterialTheme.typography.bodyMedium,
) {
    val color = spreadColor(spread.level)
    val label = spreadLabel(spread.level)
    val rest = if (odds) " · " + spreadOdds(spread.fraction) else ""
    Text(
        buildAnnotatedString {
            withStyle(SpanStyle(color)) { append("●".repeat(spread.level)) }
            withStyle(SpanStyle(K.Dim)) { append("○".repeat(5 - spread.level)) }
            withStyle(SpanStyle(color, fontWeight = FontWeight.Bold)) { append(" $label") }
            withStyle(SpanStyle(K.Faint)) { append(rest) }
        },
        modifier,
        style = style,
    )
}

/** Hinweis zu einer engen Auswahl: die engste Position und was hilft; null, solange genug bleibt. */
@Composable
internal fun spreadHint(spread: Spread, selection: Selection): String? {
    if (spread.level > Spread.NARROW) return null
    val role = spread.tightest
    val share = shareText(spread[role]?.share ?: return null, uiLocale())
    return "⚠ " + if (selection.get(role).isEmpty()) {
        stringResource(R.string.spread_blocked, share, roleLabel(role))
    } else {
        stringResource(R.string.spread_role, roleLabel(role), share)
    }
}
