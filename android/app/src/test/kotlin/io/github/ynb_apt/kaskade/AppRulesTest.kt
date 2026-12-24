package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Test

class AppRulesTest {
    @Test
    fun encodeDecode() {
        val r = AppRules(AppMode.Exclude, setOf("org.example.bank", "com.example.game"))
        assertEquals("exclude:com.example.game,org.example.bank", r.encode())
        assertEquals(r, AppRules.decode(r.encode()))
        assertEquals(AppRules(), AppRules.decode(null))
        assertEquals(AppRules(AppMode.Only), AppRules.decode("only:"))
        assertEquals(AppRules(AppMode.All, setOf("a.b")), AppRules.decode("kaputt:a.b, ,"))
    }

    @Test
    fun toggle() {
        val r = AppRules(AppMode.Only).toggle("a.b").toggle("c.d").toggle("a.b")
        assertEquals(setOf("c.d"), r.packages)
    }

    /** Eine leere Liste schickt nie heimlich alles am Tor vorbei. */
    @Test
    fun effective() {
        assertEquals(AppMode.All, AppRules(AppMode.Only).effective)
        assertEquals(AppMode.All, AppRules(AppMode.Exclude).effective)
        assertEquals(AppMode.Only, AppRules(AppMode.Only, setOf("a.b")).effective)
        assertEquals(AppMode.All, AppRules(AppMode.All, setOf("a.b")).effective)
    }

    @Test
    fun covers() {
        val chosen = setOf("a.b")
        fun through(mode: AppMode, packages: Set<String> = chosen) = listOf("a.b", "c.d").filter(AppRules(mode, packages)::covers)
        assertEquals(listOf("a.b", "c.d"), through(AppMode.All))
        assertEquals(listOf("c.d"), through(AppMode.Exclude))
        assertEquals(listOf("a.b"), through(AppMode.Only))
        assertEquals("leere Liste = alle", listOf("a.b", "c.d"), through(AppMode.Only, emptySet()))
    }
}
