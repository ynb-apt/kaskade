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
    }
}
