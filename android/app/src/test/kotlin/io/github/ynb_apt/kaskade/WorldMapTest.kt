package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class WorldMapTest {
    /** Die Tests laufen im Ordner android/app. */
    private val root = File("../..")

    @Test
    fun loadsDesktopMap() {
        val w = WorldMap.parse(File(root, "assets/world.bin").readBytes())!!
        assertTrue("${w.size} Linien", w.size > 1000)
        assertTrue(w.any { it.kind == WorldMap.Kind.Border })
        assertTrue(w.all { it.pts.size >= 4 })
        assertNull("abgeschnittene Daten", WorldMap.parse("KMAP\u0001\u0005\u0000\u0000\u0000".toByteArray(Charsets.ISO_8859_1)))
        assertNull(WorldMap.parse("nope".toByteArray()))
    }

    /** Die Länder-Tabelle wird aus src/countries.rs erzeugt und enthält alle Einträge. */
    @Test
    fun countriesMatchDesktop() {
        val rows = File(root, "src/countries.rs").readLines().count { it.trimStart().startsWith("c!(\"") }
        assertEquals(rows, Countries.all.size)
        assertEquals("Deutschland", Countries.name("de", german = true))
        assertEquals("Germany", Countries.name("DE", german = false))
        assertEquals("gb", Countries.normalize("uk"))
        assertNull(Countries.normalize("xx"))
        assertTrue(Countries.matches(Countries.byCode("nl")!!, "holland"))
        assertTrue(Countries.matches(Countries.byCode("ch")!!, "schw"))
    }
}
