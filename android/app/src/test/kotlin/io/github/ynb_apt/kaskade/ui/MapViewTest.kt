package io.github.ynb_apt.kaskade.ui

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MapViewTest {
    private val map = Size(400f, 200f)
    private val box = Size(20f, 14f)

    private fun point(x: Float, y: Float) = Rect(Offset(x, y), 5f)

    @Test
    fun labelsAvoidEachOther() {
        // Schweiz und Österreich liegen auf der Weltkarte 7 Punkte auseinander.
        val (ch, at) = Offset(200f, 100f) to Offset(207f, 99f)
        val taken = mutableListOf(point(ch.x, ch.y), point(at.x, at.y))
        val left = placeLabel(ch, 6f, box, taken, map)
        assertEquals("rechts ist Österreich", Rect(Offset(174f, 93f), box), left)
        taken += left!!
        assertEquals(Rect(Offset(213f, 92f), box), placeLabel(at, 6f, box, taken, map))
    }

    @Test
    fun labelsStayOnTheMap() {
        val none = emptyList<Rect>()
        assertEquals("normal rechts", Rect(Offset(106f, 93f), box), placeLabel(Offset(100f, 100f), 6f, box, none, map))
        assertEquals("am rechten Rand links", Rect(Offset(364f, 93f), box), placeLabel(Offset(390f, 100f), 6f, box, none, map))
        assertEquals("in der Ecke darunter", Rect(Offset(5f, 9f), box), placeLabel(Offset(15f, 3f), 6f, box, none, map))
        assertNull("alles belegt", placeLabel(Offset(100f, 100f), 6f, box, listOf(Rect(0f, 0f, 400f, 200f)), map))
    }
}
