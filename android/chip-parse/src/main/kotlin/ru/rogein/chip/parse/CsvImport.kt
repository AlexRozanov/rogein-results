package ru.rogein.chip.parse

data class ProtocolCsvRow(
    val id: Int,
    val name: String,
    val course: String,
    val chipNumber: Int = 0,
)

data class RogaineProtocolCsvRow(
    val id: Int,
    val name: String,
    val format: String,
    val gender: String,
    val birth: String,
    val chipNumber: Int = 0,
)

data class CourseCsvRow(
    val name: String,
    val controls: List<Int>,
    val randomOrder: List<Int> = emptyList(),
    val lengthMeters: Int? = null,
    val climbMeters: Int? = null,
    val legMeters: List<Int?> = emptyList(),
)

data class FormatCsvRow(
    val name: String,
    val controlMinutes: Int?,
    val penaltyPerMinute: Int?,
    val dqMinutes: Int?,
)

data class AwardGroupCsvRow(
    val name: String,
    val gender: String,
    val minAge: Int?,
    val maxAge: Int? = null,
    val formats: List<String>,
)

data class LegendCsvRow(
    val cp: Int,
    val name: String,
    val type: String,
)

object CsvImport {
    fun detectProtocolKind(text: String): String {
        val lines = logicalLines(text)
        if (lines.isEmpty()) return SPORT_ORIENT
        val cols = split(lines.first(), detectDelimiter(lines.first())).map { it.trim().lowercase() }
        if (cols.any { it.contains("формат") || it == "пол" || it.contains("рождени") || it.contains("birth") }) {
            return SPORT_ROGAINE
        }
        if (cols.any { it.contains("дистанц") || it == "course" }) {
            return SPORT_ORIENT
        }
        return SPORT_ORIENT
    }

    fun protocol(text: String): List<ProtocolCsvRow> {
        val lines = logicalLines(text)
        if (lines.isEmpty()) error("Файл стартового протокола пуст")
        val delimiter = detectDelimiter(lines.first())
        val rows = ArrayList<ProtocolCsvRow>()
        var chipCol: Int? = null
        for ((index, line) in lines.withIndex()) {
            val cols = split(line, delimiter)
            if (cols.all { it.isBlank() }) continue
            val first = cols.getOrElse(0) { "" }.trim()
            if (index == 0 && first.matches(Regex("(?i)номер|id|номер чипа|chip"))) {
                chipCol = cols.indexOfFirst { isChipNumberHeader(it) }.takeIf { it >= 0 }
                continue
            }
            val id = first.toIntOrNull() ?: error("Строка ${index + 1}: некорректный номер «$first»")
            if (id <= 0) error("Строка ${index + 1}: номер должен быть > 0")
            val name = cols.getOrElse(1) { "" }.trim()
            if (name.isEmpty()) error("Строка ${index + 1}: не указано ФИО")
            val course = cols.getOrElse(2) { "" }.trim()
            val chipRaw = when {
                chipCol != null -> cols.getOrElse(chipCol) { "" }
                cols.size == 4 -> cols.getOrElse(3) { "" }
                else -> ""
            }
            rows += ProtocolCsvRow(
                id,
                name,
                course,
                parseChipNumberCell(chipRaw, index + 1) ?: id,
            )
        }
        if (rows.isEmpty()) error("В файле нет участников")
        requireUniqueChipNumbers(rows.map { it.id to it.chipNumber })
        return rows
    }

    fun rogaineProtocol(text: String): List<RogaineProtocolCsvRow> {
        val lines = logicalLines(text)
        if (lines.isEmpty()) error("Файл стартового протокола пуст")
        val delimiter = detectDelimiter(lines.first())
        val rows = ArrayList<RogaineProtocolCsvRow>()
        var chipCol: Int? = null
        for ((index, line) in lines.withIndex()) {
            val cols = split(line, delimiter)
            if (cols.all { it.isBlank() }) continue
            val first = cols.getOrElse(0) { "" }.trim()
            if (index == 0 && first.matches(Regex("(?i)номер|id|номер чипа|chip"))) {
                chipCol = cols.indexOfFirst { isChipNumberHeader(it) }.takeIf { it >= 0 }
                continue
            }
            val id = first.toIntOrNull() ?: error("Строка ${index + 1}: некорректный номер «$first»")
            if (id <= 0) error("Строка ${index + 1}: номер должен быть > 0")
            val name = cols.getOrElse(1) { "" }.trim()
            if (name.isEmpty()) error("Строка ${index + 1}: не указано ФИО")
            val chipRaw = when {
                chipCol != null -> cols.getOrElse(chipCol) { "" }
                cols.size >= 6 -> cols.getOrElse(5) { "" }
                else -> ""
            }
            rows += RogaineProtocolCsvRow(
                id = id,
                name = name,
                format = cols.getOrElse(2) { "" }.trim(),
                gender = cols.getOrElse(3) { "" }.trim(),
                birth = cols.getOrElse(4) { "" }.trim(),
                chipNumber = parseChipNumberCell(chipRaw, index + 1) ?: id,
            )
        }
        if (rows.isEmpty()) error("В файле нет участников")
        requireUniqueChipNumbers(rows.map { it.id to it.chipNumber })
        return rows
    }

    fun courses(text: String): List<CourseCsvRow> {
        if (looksLikeIofCourseXml(text)) return parseIofCourseXml(text)
        val lines = logicalLines(text)
        if (lines.isEmpty()) error("Файл дистанций пуст")
        val rows = ArrayList<CourseCsvRow>()
        val seen = HashSet<String>()
        for ((index, line) in lines.withIndex()) {
            val cols = splitCourseFields(line)
            if (cols.all { it.isBlank() }) continue
            val name = cols.getOrElse(0) { "" }.trim()
            if (index == 0 && name.matches(Regex("(?i)название|дистанция|course|name"))) continue
            if (name.isEmpty()) error("Строка ${index + 1}: не указано название дистанции")
            val key = courseKey(name)
            if (!seen.add(key)) error("Строка ${index + 1}: дистанция «$name» повторяется")
            val dashPath = cols.firstOrNull(::isDashCoursePath)
            val controls = if (dashPath != null) {
                parseDashCoursePath(dashPath, index + 1)
            } else {
                parseSimpleControls(cols.drop(1), index + 1)
            }
            if (controls.isEmpty()) error("Строка ${index + 1}: у дистанции «$name» нет КП")
            rows += CourseCsvRow(name, controls)
        }
        if (rows.isEmpty()) error("Файл дистанций пуст")
        return rows
    }

    fun formats(text: String): List<FormatCsvRow> {
        val lines = logicalLines(text)
        if (lines.isEmpty()) error("Файл форматов пуст")
        val delimiter = detectDelimiter(lines.first())
        val rows = ArrayList<FormatCsvRow>()
        val seen = HashSet<String>()
        for ((index, line) in lines.withIndex()) {
            val cols = split(line, delimiter)
            if (cols.all { it.isBlank() }) continue
            val name = cols.getOrElse(0) { "" }.trim()
            if (index == 0 && name.matches(Regex("(?i)название|формат|name|format"))) continue
            if (name.isEmpty()) error("Строка ${index + 1}: не указано название формата")
            val key = courseKey(name)
            if (!seen.add(key)) error("Строка ${index + 1}: формат «$name» повторяется")
            rows += FormatCsvRow(
                name = name,
                controlMinutes = optionalPositiveInt(cols.getOrElse(1) { "" }, index + 1, "контрольное время"),
                penaltyPerMinute = optionalPositiveInt(cols.getOrElse(2) { "" }, index + 1, "штраф"),
                dqMinutes = optionalPositiveInt(cols.getOrElse(3) { "" }, index + 1, "дисквалификация"),
            )
        }
        if (rows.isEmpty()) error("В файле нет форматов")
        return rows
    }

    fun awardGroups(text: String): List<AwardGroupCsvRow> {
        val lines = logicalLines(text)
        if (lines.isEmpty()) error("Файл групп пуст")
        val delimiter = detectDelimiter(lines.first())
        val rows = ArrayList<AwardGroupCsvRow>()
        val seen = HashSet<String>()
        for ((index, line) in lines.withIndex()) {
            val cols = split(line, delimiter)
            if (cols.all { it.isBlank() }) continue
            val name = cols.getOrElse(0) { "" }.trim()
            if (index == 0 && name.matches(Regex("(?i)название|группа|имя|name|group"))) continue
            if (name.isEmpty()) error("Строка ${index + 1}: не указано название группы")
            val key = name.lowercase()
            if (!seen.add(key)) error("Строка ${index + 1}: группа «$name» повторяется")
            val formatsRaw = cols.getOrElse(3) { "" }.trim()
            val formats = formatsRaw
                .split(',', ';', '|')
                .map { it.trim() }
                .filter { it.isNotEmpty() }
            rows += AwardGroupCsvRow(
                name = name,
                gender = cols.getOrElse(1) { "" }.trim(),
                minAge = optionalPositiveInt(cols.getOrElse(2) { "" }, index + 1, "возраст"),
                maxAge = optionalPositiveInt(cols.getOrElse(4) { "" }, index + 1, "макс. возраст"),
                formats = formats,
            )
        }
        if (rows.isEmpty()) error("В файле нет групп")
        return rows
    }

    fun legends(text: String): List<LegendCsvRow> {
        val lines = logicalLines(text)
        if (lines.isEmpty()) error("Файл легенд пуст")
        val delimiter = detectDelimiter(lines.first())
        val rows = ArrayList<LegendCsvRow>()
        val seen = HashSet<Int>()
        for ((index, line) in lines.withIndex()) {
            val cols = split(line, delimiter)
            if (cols.all { it.isBlank() }) continue
            val first = cols.getOrElse(0) { "" }.trim()
            if (index == 0 && first.matches(Regex("(?i)номер|кп|cp|n"))) continue
            val cp = first.toIntOrNull() ?: error("Строка ${index + 1}: некорректный номер КП «$first»")
            if (cp <= 0) error("Строка ${index + 1}: номер КП должен быть > 0")
            if (!seen.add(cp)) error("Строка ${index + 1}: КП $cp повторяется")
            rows += LegendCsvRow(
                cp = cp,
                name = cols.getOrElse(1) { "" }.trim(),
                type = cols.getOrElse(2) { "" }.trim(),
            )
        }
        if (rows.isEmpty()) error("В файле нет легенд")
        return rows
    }

    fun finishDump(text: String): List<FinishCsvRow> {
        val lines = logicalLines(text)
        if (lines.isEmpty()) error("Файл финиша пуст")
        val delimiter = detectDelimiter(lines.first())
        val rows = LinkedHashMap<String, FinishCsvRow>()
        var seenHeader = false
        for ((index, line) in lines.withIndex()) {
            val cols = splitQuoted(line, delimiter)
            if (cols.all { it.isBlank() }) continue
            val first = cols.getOrElse(0) { "" }.trim()
            if (first.startsWith("---")) continue
            if (!seenHeader && isFinishHeader(cols)) {
                seenHeader = true
                continue
            }
            if (cols.size < 10) {
                if (!seenHeader && index == 0) {
                    error("Это не финишный CSV. Нужен файл с колонками system, chip raw id, id, course и отметками.")
                }
                continue
            }
            val bib = cols.getOrElse(2) { "" }.trim()
            val name = cols.getOrElse(3) { "" }.trim()
            if (bib.isEmpty() && name.isEmpty()) continue
            val punches = ArrayList<FinishCsvPunch>()
            var i = 9
            while (i + 1 < cols.size) {
                val cpRaw = cols[i].trim()
                val tsRaw = cols[i + 1].trim()
                i += 2
                if (cpRaw.isEmpty() && tsRaw.isEmpty()) continue
                val cp = cpRaw.toIntOrNull() ?: continue
                if (cp <= 0) continue
                val clock = clockFromCsvTime(tsRaw) ?: continue
                punches += FinishCsvPunch(cp, clock)
            }
            if (punches.isEmpty()) continue
            val id = bib.toIntOrNull()
            if (id == null || id <= 0) error("Строка ${index + 1}: некорректный номер «$bib»")
            val course = cols.getOrElse(4) { "" }.trim()
            val key = "$id|${courseKey(course)}"
            rows[key] = FinishCsvRow(
                chipRawId = cols.getOrElse(1) { "" }.trim(),
                bibId = id.toString(),
                name = name.ifBlank { "без ФИО" },
                course = course,
                punches = punches,
            )
        }
        if (rows.isEmpty()) {
            error("В файле нет финишных отметок. Нужен CSV финиша, как при экспорте с телефона.")
        }
        return rows.values.toList()
    }

    private fun logicalLines(text: String): List<String> =
        text.removePrefix("\uFEFF")
            .split('\n')
            .map { it.trimEnd('\r').removePrefix("\uFEFF") }
            .filter { it.isNotBlank() }

    private fun detectDelimiter(line: String): Char {
        val tabs = line.count { it == '\t' }
        if (tabs > 0) return '\t'
        return if (line.count { it == ';' } >= line.count { it == ',' }) ';' else ','
    }

    private fun split(line: String, delimiter: Char): List<String> =
        line.split(delimiter).map { it.trim() }

    private fun isFinishHeader(cols: List<String>): Boolean {
        val first = cols.getOrElse(0) { "" }.trim().lowercase()
        val second = cols.getOrElse(1) { "" }.trim().lowercase()
        return first == "system" || second.contains("chip")
    }

    internal fun splitQuoted(line: String, delimiter: Char): List<String> {
        val out = ArrayList<String>()
        val cur = StringBuilder()
        var inQuotes = false
        var i = 0
        while (i < line.length) {
            val ch = line[i]
            when {
                ch == '"' -> {
                    if (inQuotes && i + 1 < line.length && line[i + 1] == '"') {
                        cur.append('"')
                        i += 1
                    } else {
                        inQuotes = !inQuotes
                    }
                }
                ch == delimiter && !inQuotes -> {
                    out += cur.toString().trim()
                    cur.clear()
                }
                else -> cur.append(ch)
            }
            i += 1
        }
        out += cur.toString().trim()
        if (inQuotes) {
            return line.split(delimiter).map { it.trim().trim('"') }
        }
        return out
    }

    internal fun clockFromCsvTime(raw: String): String? {
        val token = raw.trim().substringAfterLast(' ').trim()
        val parts = token.split(':')
        if (parts.size < 2) return null
        val hour = parts[0].toIntOrNull() ?: return null
        val minute = parts[1].toIntOrNull() ?: return null
        val second = if (parts.size >= 3) parts[2].toIntOrNull() ?: return null else 0
        if (hour !in 0..23 || minute !in 0..59 || second !in 0..59) return null
        return "%02d:%02d:%02d".format(hour, minute, second)
    }

    private fun splitCourseFields(line: String): List<String> {
        val delimiter = detectDelimiter(line)
        val cols = split(line, delimiter).filter { it.isNotEmpty() }
        if (cols.isNotEmpty()) return cols
        return line.split(Regex("\\s+")).map { it.trim() }.filter { it.isNotEmpty() }
    }

    private fun isDashCoursePath(value: String): Boolean {
        val parts = value.split('-').map { it.trim() }.filter { it.isNotEmpty() }
        if (parts.size < 3) return false
        return isStartOrFinishToken(parts.first()) || isStartOrFinishToken(parts.last())
    }

    private fun isStartOrFinishToken(token: String): Boolean {
        if (token.length < 2) return false
        val kind = token.first().lowercaseChar()
        return (kind == 's' || kind == 'f') && token.drop(1).all { it.isDigit() }
    }

    private fun parseDashCoursePath(path: String, lineNo: Int): List<Int> {
        val controls = ArrayList<Int>()
        for (token in path.split('-')) {
            val part = token.trim()
            if (part.isEmpty() || isStartOrFinishToken(part)) continue
            val cp = part.toIntOrNull()
                ?: error("Строка $lineNo: некорректный номер КП «$part»")
            if (cp <= 0) error("Строка $lineNo: номер КП должен быть > 0")
            controls += cp
        }
        return controls
    }

    private fun optionalPositiveInt(raw: String, lineNo: Int, label: String): Int? {
        val value = raw.trim()
        if (value.isEmpty()) return null
        val number = value.toIntOrNull()
            ?: error("Строка $lineNo: некорректное значение $label «$value»")
        if (number < 0) error("Строка $lineNo: $label не может быть отрицательным")
        return number
    }

    private fun parseSimpleControls(cols: List<String>, lineNo: Int): List<Int> {
        val controls = ArrayList<Int>()
        for (raw in cols) {
            for (token in raw.split(',', ' ', '\t')) {
                val part = token.trim()
                if (part.isEmpty()) continue
                val cp = part.toIntOrNull()
                    ?: error("Строка $lineNo: некорректный номер КП «$part»")
                if (cp <= 0) error("Строка $lineNo: номер КП должен быть > 0")
                controls += cp
            }
        }
        return controls
    }
}

fun FinishCsvRow.toChipDump(): ChipDump {
    val bib = bibId.trim().toIntOrNull() ?: error("некорректный номер «$bibId»")
    if (bib <= 0) error("номер должен быть > 0")
    val marks = punches.map { punch ->
        val clock = CsvImport.clockFromCsvTime(punch.clock) ?: punch.clock
        val parts = clock.split(':')
        val hour = parts.getOrNull(0)?.toIntOrNull() ?: 0
        val minute = parts.getOrNull(1)?.toIntOrNull() ?: 0
        val second = parts.getOrNull(2)?.toIntOrNull() ?: 0
        Punch(punch.cp, hour, minute, second)
    }
    return ChipDump(
        uid = chipRawId.trim(),
        logicalId = bib,
        clearedAt = null,
        punches = marks,
        blockOrder = BlockOrder.Hid,
        pointerEnd = 4 + marks.size,
        blockCount = marks.size + 4,
        chipNumber = bib,
    )
}
