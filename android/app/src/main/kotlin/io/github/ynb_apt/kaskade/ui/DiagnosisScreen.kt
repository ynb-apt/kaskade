package io.github.ynb_apt.kaskade.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.ynb_apt.kaskade.Diagnosis
import io.github.ynb_apt.kaskade.Finding
import io.github.ynb_apt.kaskade.Mark
import io.github.ynb_apt.kaskade.R

/** Diagnosebericht zum Teilen: was geprüft wurde, darunter das geschwärzte Protokoll. */
@Composable
fun DiagnosisScreen(report: Diagnosis?, onShare: (String) -> Unit, onCopy: (String) -> Unit, onBack: () -> Unit) {
    ScreenColumn(scroll = false) {
        ScreenHeader(stringResource(R.string.diag_title), K.Entry, onBack)
        SelectionContainer(Modifier.weight(1f)) {
            Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState())) {
                Hint(stringResource(R.string.diag_hint))
                if (report == null) {
                    Hint(stringResource(R.string.diag_running))
                } else {
                    Text(
                        report.result,
                        Modifier.padding(top = 8.dp),
                        color = when {
                            report.count(Mark.Bad) > 0 -> K.Red
                            report.count(Mark.Warn) > 0 -> K.Warn
                            else -> K.Vpn
                        },
                        fontWeight = FontWeight.Bold,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    for (s in report.sections) {
                        Panel(s.title) { for (f in s.findings) FindingRow(f) }
                    }
                    if (report.log.isNotEmpty()) {
                        val errors = errorWords()
                        Panel(report.logTitle) {
                            for (l in report.log) {
                                Text(l, Modifier.padding(vertical = 1.dp), color = lineColor(l, errors), style = MaterialTheme.typography.labelSmall.ownDirection())
                            }
                        }
                    }
                }
            }
        }
        Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            TuiButton(stringResource(R.string.diag_copy), K.Entry, Modifier.weight(1f), enabled = report != null) { report?.let { onCopy(it.text()) } }
            GhostButton(stringResource(R.string.share), K.Entry, Modifier.weight(1f), enabled = report != null) { report?.let { onShare(it.text()) } }
        }
    }
}

@Composable
private fun FindingRow(f: Finding) {
    Row(Modifier.padding(vertical = 2.dp)) {
        Text(f.mark.sign, Modifier.width(18.dp), color = f.mark.color(), fontWeight = FontWeight.Bold, style = MaterialTheme.typography.bodySmall)
        Text(f.text, color = if (f.mark == Mark.Info) K.Faint else K.Text, style = MaterialTheme.typography.bodySmall)
    }
}

private fun Mark.color(): Color = when (this) {
    Mark.Ok -> K.Vpn
    Mark.Info -> K.Dim
    Mark.Warn -> K.Warn
    Mark.Bad -> K.Red
}
