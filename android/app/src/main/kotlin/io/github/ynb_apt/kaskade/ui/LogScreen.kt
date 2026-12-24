package io.github.ynb_apt.kaskade.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import io.github.ynb_apt.kaskade.R

/**
 * Protokoll, damit Fehler auch ohne USB-Debugging sichtbar werden. Geteilt wird es nur geschwärzt,
 * als Teil des Diagnoseberichts.
 */
@Composable
fun LogScreen(lines: List<String>, onReport: () -> Unit, onClear: () -> Unit, onBack: () -> Unit) {
    val list = rememberLazyListState()
    // Immer die neueste Zeile zeigen.
    LaunchedEffect(lines.size) {
        if (lines.isNotEmpty()) list.scrollToItem(lines.lastIndex)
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
                Modifier.clip(RoundedCornerShape(3.dp)).clickable(onClick = onBack).padding(vertical = 10.dp, horizontal = 4.dp),
                color = K.Faint,
            )
            Spacer(Modifier.weight(1f))
            Text(stringResource(R.string.log).uppercase(), color = K.Entry, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleMedium)
        }
        Text(
            stringResource(R.string.log_hint),
            Modifier.padding(vertical = 4.dp),
            color = K.Dim,
            style = MaterialTheme.typography.bodySmall,
        )
        SelectionContainer(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .padding(vertical = 6.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(K.Card)
                .border(1.dp, K.Border, RoundedCornerShape(8.dp)),
        ) {
            if (lines.isEmpty()) {
                Text(stringResource(R.string.log_empty), Modifier.padding(10.dp), color = K.Dim)
            } else {
                val errors = errorWords()
                LazyColumn(state = list, contentPadding = PaddingValues(10.dp)) {
                    items(lines) { line ->
                        Text(
                            line,
                            Modifier.padding(vertical = 2.dp),
                            color = lineColor(line, errors),
                            style = MaterialTheme.typography.bodySmall.ownDirection(),
                        )
                    }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            TuiButton(stringResource(R.string.diag_title), K.Entry, Modifier.weight(1.6f), onClick = onReport)
            GhostButton(stringResource(R.string.clear), K.Faint, Modifier.weight(1f), enabled = lines.isNotEmpty(), onClick = onClear)
        }
    }
}

/** Tor schreibt englisch: Auf Persisch läuft jede Zeile in ihrer eigenen Richtung. */
internal fun TextStyle.ownDirection(): TextStyle = copy(textDirection = TextDirection.Content)

/** Woran man eigene Fehlermeldungen in der Sprache der Oberfläche erkennt, für [lineColor]. */
@Composable
internal fun errorWords(): List<String> =
    listOf(stringResource(R.string.log_error, ""), stringResource(R.string.log_crash)).map { it.trim() }

/** Warnungen gelb, Fehler rot, sonst normal. */
internal fun lineColor(line: String, errors: List<String>): Color = when {
    "[ERR]" in line || errors.any { it in line } -> K.Red
    "[WARN]" in line -> K.Warn
    else -> K.Text
}
