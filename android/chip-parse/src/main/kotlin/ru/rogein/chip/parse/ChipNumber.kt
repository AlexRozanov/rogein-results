package ru.rogein.chip.parse

/** Номер чипа на старте: 1…65535 (Sportiduino). У SFR обычно совпадает со стартовым номером. */
const val MAX_CHIP_NUMBER = 65_535

fun resolvedChipNumber(startId: Int, chipNumber: Int?): Int =
    chipNumber?.takeIf { it > 0 } ?: startId

fun isChipNumberHeader(raw: String): Boolean {
    val header = raw.trim().lowercase()
    return header.contains("чип") || header == "chip" || header == "chip_number" || header == "chipnumber"
}

fun parseChipNumberCell(raw: String, lineNo: Int): Int? {
    val text = raw.trim()
    if (text.isEmpty()) return null
    val value = text.toIntOrNull() ?: error("Строка $lineNo: некорректный номер чипа «$text»")
    if (value !in 1..MAX_CHIP_NUMBER) {
        error("Строка $lineNo: номер чипа должен быть от 1 до $MAX_CHIP_NUMBER")
    }
    return value
}

fun requireUniqueChipNumbers(rows: List<Pair<Int, Int>>) {
    val seen = HashMap<Int, Int>()
    for ((startId, chipNumber) in rows) {
        val chip = resolvedChipNumber(startId, chipNumber)
        val other = seen.put(chip, startId)
        if (other != null && other != startId) {
            error("Номер чипа $chip стоит у № $other и у № $startId")
        }
    }
}
