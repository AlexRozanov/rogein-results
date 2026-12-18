package ru.rogein.chip.parse

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class CpPenaltyTest {
    @Test
    fun parseJsonAndCsv() {
        assertEquals(listOf(1, 3), parseCpPenaltyMinutes("[1,3]"))
        assertEquals(listOf(1, 4), parseCpPenaltyMinutes("1, 4"))
        assertEquals(emptyList<Int>(), parseCpPenaltyMinutes(""))
        assertEquals(emptyList<Int>(), parseCpPenaltyMinutes("[7]"))
    }

    @Test
    fun formatRoundTrip() {
        assertEquals("[1,3]", formatCpPenaltyMinutes(listOf(3, 1, 3)))
        assertEquals(listOf(1, 3), parseCpPenaltyMinutes(formatCpPenaltyMinutes(listOf(1, 3))))
    }

    @Test
    fun resultSecondsAddsPenalty() {
        val calc = OrientCalc(STATUS_OK, 5, 600, emptyList(), penaltyMinutes = 3)
        assertEquals(780, calc.resultSeconds())
    }
}
