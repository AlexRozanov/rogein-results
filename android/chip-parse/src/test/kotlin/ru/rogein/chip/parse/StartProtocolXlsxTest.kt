package ru.rogein.chip.parse

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

class StartProtocolXlsxTest {
    @Test
    fun readsNumberNameAndCourseAndIgnoresOtherColumns() {
        val csv = StartProtocolXlsx.toProtocolCsv(sampleWorkbook())
        val rows = CsvImport.protocol(csv)
        assertEquals(2, rows.size)
        assertEquals(1, rows[0].id)
        assertEquals("Иванов Иван", rows[0].name)
        assertEquals("D1", rows[0].course)
        assertEquals(2, rows[1].id)
        assertEquals("Петрова Анна", rows[1].name)
        assertEquals("D2", rows[1].course)
        assertFalse(csv.contains("чип"))
        assertFalse(csv.contains("9000000000"))
        assertFalse(csv.contains("a@example.com"))
        assertTrue(csv.startsWith("номер;ФИО;дистанция"))
    }

    @Test
    fun readsGolovinskyWhenPathSet() {
        val path = System.getenv("START_PROTOCOL_XLSX") ?: return
        val csv = StartProtocolXlsx.toProtocolCsv(java.io.File(path).readBytes())
        val rows = CsvImport.protocol(csv)
        assertEquals(32, rows.size)
        assertEquals(1, rows.first().id)
        assertEquals("Авдеенко Александр", rows.first().name)
        assertEquals("D1", rows.first().course)
        assertEquals(32, rows.last().id)
        assertEquals("Хижняк Тамара", rows.last().name)
        assertEquals("D1", rows.last().course)
        assertFalse(csv.contains("@"))
    }

    @Test
    fun missingNumberColumnFails() {
        val error = runCatching {
            StartProtocolXlsx.toProtocolCsv(sampleWorkbook(numberHeader = "чип"))
        }.exceptionOrNull()
        assertEquals("В файле нет колонки «№»", error?.message)
    }

    private fun sampleWorkbook(numberHeader: String = "№"): ByteArray {
        val strings = listOf(
            numberHeader,
            "Фамилия имя",
            "Дистанция",
            "чип",
            "Телефон",
            "Email",
            "Иванов Иван",
            "D1",
            "Петрова Анна",
            "D2",
            "a@example.com",
        )
        val shared = buildString {
            append("""<?xml version="1.0" encoding="UTF-8"?><sst>""")
            for (text in strings) append("<si><t>").append(text).append("</t></si>")
            append("</sst>")
        }
        val sheet = """
            <?xml version="1.0" encoding="UTF-8"?>
            <worksheet><sheetData>
              <row r="1">
                <c r="A1" t="s"><v>0</v></c>
                <c r="B1" t="s"><v>1</v></c>
                <c r="C1" t="s"><v>2</v></c>
                <c r="D1" t="s"><v>3</v></c>
                <c r="E1" t="s"><v>4</v></c>
                <c r="F1" t="s"><v>5</v></c>
              </row>
              <row r="2">
                <c r="A2"><v>1</v></c>
                <c r="B2" t="s"><v>6</v></c>
                <c r="C2" t="s"><v>7</v></c>
                <c r="E2"><v>9000000000</v></c>
                <c r="F2" t="s"><v>10</v></c>
              </row>
              <row r="3">
                <c r="A3"><v>2.0</v></c>
                <c r="B3" t="s"><v>8</v></c>
                <c r="C3" t="s"><v>9</v></c>
              </row>
            </sheetData></worksheet>
        """.trimIndent()
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { zip ->
            fun put(name: String, text: String) {
                zip.putNextEntry(ZipEntry(name))
                zip.write(text.toByteArray())
                zip.closeEntry()
            }
            put(
                "xl/workbook.xml",
                """<?xml version="1.0"?><workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Слоты" sheetId="1" r:id="rId1"/></sheets></workbook>""",
            )
            put(
                "xl/_rels/workbook.xml.rels",
                """<?xml version="1.0"?><Relationships><Relationship Id="rId1" Type="worksheet" Target="worksheets/sheet1.xml"/></Relationships>""",
            )
            put("xl/sharedStrings.xml", shared)
            put("xl/worksheets/sheet1.xml", sheet)
        }
        return out.toByteArray()
    }
}
