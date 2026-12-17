package io.github.ynb_apt.kaskade

/** Ergebnis der Prüfung über check.torproject.org, wie in der Desktop-Version. */
enum class Verdict {
    /** Über Tor, und das Exit-Land passt zur Auswahl (oder Exit ist automatisch). */
    Match,

    /** Über Tor, aber das Exit-Land ist keins der gewählten. */
    Mismatch,

    /** Über Tor, aber der Exit liegt in einem gesperrten Land. */
    Excluded,

    /** check.torproject.org sagt: nicht über Tor. */
    NotTor,

    /** Prüfung ging nicht (Zeitüberschreitung, keine Antwort). */
    Failed,
}

data class ExitCheck(val verdict: Verdict, val ip: String? = null, val cc: String? = null)

object ExitChecks {
    const val URL = "https://check.torproject.org/api/ip"

    /** Antwort `{"IsTor":true,"IP":"203.0.113.47"}` → (über Tor?, IP); null, wenn unlesbar. */
    fun parse(json: String): Pair<Boolean, String?>? {
        val tor = Regex("\"IsTor\"\\s*:\\s*(true|false)").find(json)?.groupValues?.get(1) ?: return null
        val ip = Regex("\"IP\"\\s*:\\s*\"([^\"]+)\"").find(json)?.groupValues?.get(1)
        return (tor == "true") to ip
    }

    fun judge(sel: Selection, isTor: Boolean, cc: String?): Verdict = when {
        !isTor -> Verdict.NotTor
        cc != null && sel.isExcluded(cc) -> Verdict.Excluded
        sel.exit.isNotEmpty() && (cc == null || cc !in sel.exit) -> Verdict.Mismatch
        else -> Verdict.Match
    }
}
