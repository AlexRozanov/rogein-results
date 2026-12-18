package ru.rogein.chip.parse

import org.json.JSONArray

const val CP_PENALTY = "cp_penalty"

const val CP_PENALTY_MIN = 1
const val CP_PENALTY_MAX = 99

val CP_PENALTY_PRESETS: List<Int> = listOf(1, 2, 3)

fun isValidCpPenaltyMinutes(n: Int): Boolean = n in CP_PENALTY_MIN..CP_PENALTY_MAX

fun parseCpPenaltyMinutes(raw: String?): List<Int> {
    val text = raw.orEmpty().trim()
    if (text.isEmpty()) return emptyList()
    val values = ArrayList<Int>()
    if (text.startsWith("[")) {
        val arr = try {
            JSONArray(text)
        } catch (_: Exception) {
            return emptyList()
        }
        for (i in 0 until arr.length()) {
            val n = arr.optInt(i, 0)
            if (isValidCpPenaltyMinutes(n) && n !in values) values += n
        }
        return values.sorted()
    }
    for (part in text.split(',', ';', ' ', '\n')) {
        val n = part.trim().toIntOrNull() ?: continue
        if (isValidCpPenaltyMinutes(n) && n !in values) values += n
    }
    return values.sorted()
}

fun formatCpPenaltyMinutes(values: Collection<Int>): String {
    val arr = JSONArray()
    values.filter { isValidCpPenaltyMinutes(it) }.distinct().sorted().forEach { arr.put(it) }
    return arr.toString()
}

fun OrientCalc.resultSeconds(): Int =
    elapsedSeconds.coerceAtLeast(0) + penaltyMinutes.coerceAtLeast(0) * 60
