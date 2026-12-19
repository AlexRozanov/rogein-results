package ru.rogein.chip.parse

import java.io.ByteArrayInputStream
import java.util.zip.ZipInputStream
import javax.xml.parsers.DocumentBuilderFactory
import org.w3c.dom.Element

/**
 * Стартовый протокол ориентирования и маркировки из xlsx.
 * Номер только из колонки «№». ФИО и дистанция — по заголовкам.
 */
object StartProtocolXlsx {
    fun looksLike(bytes: ByteArray): Boolean =
        bytes.size >= 4 && bytes[0] == 'P'.code.toByte() && bytes[1] == 'K'.code.toByte()

    fun toProtocolCsv(bytes: ByteArray): String {
        val files = unzip(bytes)
        val shared = files["xl/sharedStrings.xml"]?.let(::sharedStrings).orEmpty()
        val sheetPath = firstSheetPath(files)
        val sheet = files[sheetPath] ?: error("В файле нет листа")
        val rows = sheetRows(sheet, shared)
        if (rows.isEmpty()) error("Файл стартового протокола пуст")
        val header = rows.first()
        val numberCol = header.indexOfFirst {
            val h = normalizeHeader(it)
            h == "№" || h == "n"
        }
        val nameCol = header.indexOfFirst {
            val h = normalizeHeader(it)
            h == "фамилия имя" || h == "фио"
        }
        val courseCol = header.indexOfFirst { normalizeHeader(it) == "дистанция" }
        if (numberCol < 0) error("В файле нет колонки «№»")
        if (nameCol < 0) error("В файле нет колонки «Фамилия имя»")
        if (courseCol < 0) error("В файле нет колонки «Дистанция»")
        val out = StringBuilder("номер;ФИО;дистанция\n")
        var count = 0
        for (index in 1 until rows.size) {
            val row = rows[index]
            val number = row.getOrElse(numberCol) { "" }.trim()
            val name = row.getOrElse(nameCol) { "" }.trim()
            val course = row.getOrElse(courseCol) { "" }.trim()
            if (number.isEmpty() && name.isEmpty() && course.isEmpty()) continue
            val id = wholeNumber(number) ?: error("Строка ${index + 1}: некорректный номер «$number»")
            if (id <= 0) error("Строка ${index + 1}: номер должен быть > 0")
            if (name.isEmpty()) error("Строка ${index + 1}: не указано ФИО")
            out.append(id).append(';').append(name.replace(';', ' ')).append(';')
                .append(course.replace(';', ' ')).append('\n')
            count += 1
        }
        if (count == 0) error("В файле нет участников")
        return out.toString()
    }

    private fun normalizeHeader(raw: String): String =
        raw.trim().lowercase().replace('ё', 'е').replace(Regex("\\s+"), " ")

    private fun wholeNumber(raw: String): Int? {
        val text = raw.trim().replace(',', '.')
        text.toIntOrNull()?.let { return it }
        val value = text.toDoubleOrNull() ?: return null
        if (!value.isFinite()) return null
        val asInt = value.toInt()
        return if (asInt.toDouble() == value) asInt else null
    }

    private fun unzip(bytes: ByteArray): Map<String, ByteArray> {
        val out = LinkedHashMap<String, ByteArray>()
        ZipInputStream(ByteArrayInputStream(bytes)).use { zip ->
            while (true) {
                val entry = zip.nextEntry ?: break
                if (!entry.isDirectory) out[entry.name] = zip.readBytes()
                zip.closeEntry()
            }
        }
        if (out.isEmpty()) error("Это не файл Excel")
        return out
    }

    private fun firstSheetPath(files: Map<String, ByteArray>): String {
        val workbook = files["xl/workbook.xml"] ?: error("В файле нет книги Excel")
        val rels = files["xl/_rels/workbook.xml.rels"] ?: error("В файле нет листа")
        val doc = parseXml(workbook)
        val sheet = doc.getElementsByTagName("sheet").item(0) as? Element
            ?: error("В файле нет листа")
        val relId = sheet.getAttribute("r:id").ifBlank {
            sheet.getAttributeNS(
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
                "id",
            )
        }
        val relDoc = parseXml(rels)
        val nodes = relDoc.getElementsByTagName("Relationship")
        for (i in 0 until nodes.length) {
            val rel = nodes.item(i) as? Element ?: continue
            if (rel.getAttribute("Id") != relId) continue
            val target = rel.getAttribute("Target").removePrefix("/")
            return if (target.startsWith("xl/")) target else "xl/$target"
        }
        error("В файле нет листа")
    }

    private fun sharedStrings(xml: ByteArray): List<String> {
        val doc = parseXml(xml)
        val items = doc.getElementsByTagName("si")
        return (0 until items.length).map { index ->
            textOf(items.item(index) as Element)
        }
    }

    private fun sheetRows(xml: ByteArray, shared: List<String>): List<List<String>> {
        val doc = parseXml(xml)
        val rowNodes = doc.getElementsByTagName("row")
        val rows = ArrayList<List<String>>()
        for (i in 0 until rowNodes.length) {
            val row = rowNodes.item(i) as? Element ?: continue
            val cells = row.getElementsByTagName("c")
            val values = HashMap<Int, String>()
            var maxCol = -1
            for (j in 0 until cells.length) {
                val cell = cells.item(j) as? Element ?: continue
                val col = columnIndex(cell.getAttribute("r"))
                if (col < 0) continue
                values[col] = cellValue(cell, shared)
                if (col > maxCol) maxCol = col
            }
            if (maxCol < 0) continue
            rows += (0..maxCol).map { values[it].orEmpty() }
        }
        return rows
    }

    private fun cellValue(cell: Element, shared: List<String>): String {
        val type = cell.getAttribute("t")
        if (type == "inlineStr") return textOf(cell)
        val raw = cell.getElementsByTagName("v").item(0)?.textContent.orEmpty()
        if (type == "s") {
            val index = raw.toIntOrNull() ?: return ""
            return shared.getOrElse(index) { "" }
        }
        return raw
    }

    private fun textOf(node: Element): String {
        val texts = node.getElementsByTagName("t")
        return (0 until texts.length).joinToString("") { texts.item(it).textContent.orEmpty() }
    }

    private fun columnIndex(ref: String): Int {
        var index = 0
        var seen = false
        for (ch in ref) {
            if (!ch.isLetter()) break
            seen = true
            index = index * 26 + (ch.uppercaseChar() - 'A' + 1)
        }
        return if (seen) index - 1 else -1
    }

    private fun parseXml(bytes: ByteArray) =
        DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }
            .newDocumentBuilder()
            .parse(ByteArrayInputStream(bytes))
}
