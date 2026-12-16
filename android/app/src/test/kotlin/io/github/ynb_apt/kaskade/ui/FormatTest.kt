package io.github.ynb_apt.kaskade.ui

import org.junit.Assert.assertEquals
import org.junit.Test

class FormatTest {
    @Test
    fun bytes() {
        assertEquals("512 B", formatBytes(512, german = false))
        assertEquals("1.5 KB", formatBytes(1536, german = false))
        assertEquals("1,5 KB", formatBytes(1536, german = true))
        assertEquals("120 MB", formatBytes(120L * 1024 * 1024, german = true))
        assertEquals("1,5 KB/s", formatRate(1536, german = true))
    }

    @Test
    fun flags() {
        assertEquals("\uD83C\uDDE8\uD83C\uDDED", flag("ch"))
        assertEquals(flag("de"), flag("DE"))
        assertEquals("", flag("??"))
        assertEquals("", flag("deu"))
    }

    @Test
    fun cascadeColors() {
        assertEquals(K.Entry, cascadeColor(0f))
        assertEquals(K.Middle, cascadeColor(0.5f))
        assertEquals(K.Exit, cascadeColor(1f))
        assertEquals(K.Exit, cascadeColor(3f))
    }
}
