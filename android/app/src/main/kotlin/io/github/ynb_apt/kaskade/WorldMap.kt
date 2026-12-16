package io.github.ynb_apt.kaskade

import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Weltkarte als Linien: Küsten und Landesgrenzen aus Natural Earth 1:50m (Public Domain).
 * Dieselbe Datei wie in der Desktop-Version (assets/world.bin, Format aus tools/ne_to_bin.py).
 */
object WorldMap {
    enum class Kind { Coast, Border }

    /** Eine Linie; [pts] enthält abwechselnd Länge und Breite in Grad. */
    class Polyline(val kind: Kind, val pts: FloatArray)

    /** Liest world.bin; null bei kaputten Daten. */
    fun parse(bytes: ByteArray): List<Polyline>? {
        val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        fun need(n: Int) = b.remaining() >= n
        if (!need(5)) return null
        val magic = ByteArray(4).also { b.get(it) }
        if (String(magic, Charsets.US_ASCII) != "KMAP" || b.get().toInt() != 1) return null
        if (!need(4)) return null
        val count = b.int
        if (count < 0) return null
        val out = ArrayList<Polyline>(count)
        repeat(count) {
            if (!need(5)) return null
            val kind = when (b.get().toInt()) {
                0 -> Kind.Coast
                1 -> Kind.Border
                else -> return null
            }
            val n = b.int
            if (n < 0 || n > b.remaining() / 4) return null
            val pts = FloatArray(n * 2)
            for (i in 0 until n) {
                pts[2 * i] = b.short / 100f
                pts[2 * i + 1] = b.short / 100f
            }
            out += Polyline(kind, pts)
        }
        return out
    }
}
