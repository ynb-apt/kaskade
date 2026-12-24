package io.github.ynb_apt.kaskade

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import org.w3c.dom.NodeList
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/** Jede Sprache hat alle Texte, mit denselben Platzhaltern wie der englische. */
class TranslationsTest {
    private val res = File("src/main/res")

    private fun xml(file: File): Element =
        DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file).documentElement

    private fun NodeList.elements(): List<Element> = (0 until length).map { item(it) as Element }

    /** Name → Text; bei Mehrzahl-Texten zählt „other“, die übrigen Formen müssen dazu passen. */
    private fun texts(folder: String): Map<String, String> {
        val root = xml(File(res, "$folder/strings.xml"))
        val single = root.getElementsByTagName("string").elements()
            .filter { it.getAttribute("translatable") != "false" }
            .associate { it.getAttribute("name") to it.textContent }
        val plural = root.getElementsByTagName("plurals").elements().associate { p ->
            val forms = p.getElementsByTagName("item").elements().associate { it.getAttribute("quantity") to it.textContent }
            for (f in forms.values) assertEquals("$folder: $forms", holes(forms.getValue("other")), holes(f))
            p.getAttribute("name") to forms.getValue("other")
        }
        return single + plural
    }

    private fun holes(s: String): List<String> = Regex("%\\d\\$[sd]").findAll(s).map { it.value }.sorted().toList()

    @Test
    fun everyLanguageIsComplete() {
        val english = texts("values")
        val folders = res.list()!!.filter { it.startsWith("values-") }.sorted()
        assertEquals(listOf("values-de", "values-es", "values-fa", "values-fr"), folders)
        for (folder in folders) {
            val own = texts(folder)
            assertEquals(folder, english.keys, own.keys)
            assertEquals(folder, "values-${own["language_code"]}")
            for ((name, text) in english) {
                assertEquals("$folder/$name", holes(text), holes(own.getValue(name)))
                assertTrue("$folder/$name ist leer", own.getValue(name).isNotBlank())
            }
        }
    }

    /** Android bietet in den App-Einstellungen genau die Sprachen an, die es gibt. */
    @Test
    fun everyLanguageCanBeChosen() {
        val offered = xml(File(res, "xml/locales_config.xml")).getElementsByTagName("locale").elements()
            .map { it.getAttribute("android:name") }
        val there = listOf("en") + res.list()!!.filter { it.startsWith("values-") }.map { it.removePrefix("values-") }
        assertEquals(there.sorted(), offered.sorted())
    }
}
