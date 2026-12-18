package ru.rogein.chip.parse

import org.json.JSONArray

const val CP_PENALTY = "cp_penalty"

val CP_PENALTY_CHOICES: List<Int> = listOf(1, 2, 3, 4, 5, 10)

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
            if (n in CP_PENALTY_CHOICES && n !in values) values += n
        }
        return values
    }
    for (part in text.split(',', ';', ' ', '\n')) {
        val n = part.trim().toIntOrNull() ?: continue
        if (n in CP_PENALTY_CHOICES && n !in values) values += n
    }
    return values
}

fun formatCpPenaltyMinutes(values: Collection<Int>): String {
    val arr = JSONArray()
    values.filter { it in CP_PENALTY_CHOICES }.distinct().sorted().forEach { arr.put(it) }
    return arr.toString()
}

fun OrientCalc.resultSeconds(): Int =
    elapsedSeconds.coerceAtLeast(0) + penaltyMinutes.coerceAtLeast(0) * 60
