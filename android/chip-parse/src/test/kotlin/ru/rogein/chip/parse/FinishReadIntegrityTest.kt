package ru.rogein.chip.parse

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class FinishReadIntegrityTest {
    @Test
    fun completeChipIsOk() {
        val blocks = course(pointer = 7, punches = mapOf(5 to 241, 6 to 31, 7 to 240))
        val check = FinishReadIntegrity.check(blocks, 64)
        assertTrue(check.ok)
        assertTrue(check.retryBlocks.isEmpty())
    }

    @Test
    fun issuedBlankChipIsOk() {
        val blocks = course(pointer = 5, punches = emptyMap())
        val check = FinishReadIntegrity.check(blocks, 64)
        assertTrue(check.ok)
    }

    @Test
    fun shortReadAsksToRetryTheTail() {
        val blocks = course(pointer = 10, punches = mapOf(5 to 241, 6 to 31, 7 to 32)).take(8)
        val check = FinishReadIntegrity.check(blocks, 64)
        assertEquals(listOf(FinishReadIntegrity.Fault.Short), check.faults)
        assertEquals((8..10).toList(), check.retryBlocks)
        assertTrue(check.message.contains("Не дошли до указателя: указатель 10, последний прочитанный блок 7."))
    }

    @Test
    fun holeAndBadTimeNameTheBlocks() {
        val blocks = course(
            pointer = 8,
            punches = mapOf(5 to 241, 8 to 240),
            bad = setOf(7),
        )
        val check = FinishReadIntegrity.check(blocks, 64)
        assertEquals(
            listOf(FinishReadIntegrity.Fault.Hole, FinishReadIntegrity.Fault.BadTime),
            check.faults,
        )
        assertEquals(listOf(6, 7), check.retryBlocks)
        assertTrue(check.message.contains("Дыра: блок 6."))
        assertTrue(check.message.contains("Битое время: блок 7."))
    }

    @Test
    fun dataPastThePointerIsNotAFault() {
        val blocks = course(pointer = 6, punches = mapOf(5 to 241, 6 to 240, 9 to 45))
        val check = FinishReadIntegrity.check(blocks, 64)
        assertTrue(check.ok)
    }

    @Test
    fun flippedBytesStillFindTheHole() {
        val hid = course(pointer = 7, punches = mapOf(5 to 241, 7 to 240))
        val raw = hid.map { it.reversed4() }
        val check = FinishReadIntegrity.check(raw, 64)
        assertEquals(listOf(FinishReadIntegrity.Fault.Hole), check.faults)
        assertEquals(listOf(6), check.retryBlocks)
        assertTrue(check.message.contains("Дыра: блок 6."))
    }

    @Test
    fun stationChipIsNotChecked() {
        val blocks = MutableList(16) { ByteArray(BLOCK_SIZE) }
        blocks[4] = STATION_PASSIVE_BLOCK.copyOf()
        val check = FinishReadIntegrity.check(blocks, 64)
        assertTrue(check.ok)
    }

    @Test
    fun retryFillsTheTailAndAHoleWithoutPaddingAFailedTail() {
        val blocks = course(pointer = 8, punches = mapOf(5 to 241, 8 to 240)).take(7)
        val check = FinishReadIntegrity.check(blocks, 64)
        assertEquals(listOf(6, 7, 8), check.retryBlocks)
        val fixed = FinishReadIntegrity.applyRetry(blocks, check.retryBlocks) { index ->
            when (index) {
                6 -> punch(31)
                7 -> null
                else -> punch(240)
            }
        }
        assertEquals(7, fixed.size)
        assertEquals(31, fixed[6][0].toInt() and 0xFF)
        val still = FinishReadIntegrity.check(fixed, 64)
        assertEquals(listOf(FinishReadIntegrity.Fault.Short), still.faults)
        assertTrue(still.message.contains("Не дошли до указателя"))
    }

    @Test
    fun successfulRetryClearsTheFault() {
        val blocks = course(pointer = 7, punches = mapOf(5 to 241, 7 to 240))
        val check = FinishReadIntegrity.check(blocks, 64)
        val fixed = FinishReadIntegrity.applyRetry(blocks, check.retryBlocks) { punch(32) }
        assertTrue(FinishReadIntegrity.check(fixed, 64).ok)
    }
}

private fun course(
    pointer: Int,
    punches: Map<Int, Int>,
    bad: Set<Int> = emptySet(),
    size: Int = 16,
): List<ByteArray> {
    val blocks = MutableList(size) { ByteArray(BLOCK_SIZE) }
    blocks[3] = byteArrayOf(12, 0, 0, 0)
    blocks[4] = byteArrayOf(pointer.toByte(), 0, 0, 0)
    for ((index, cp) in punches) {
        blocks[index] = punch(cp)
    }
    for (index in bad) {
        blocks[index] = byteArrayOf(31, 0x99.toByte(), 0x00, 0x00)
    }
    return blocks
}

private fun punch(cp: Int): ByteArray = byteArrayOf(cp.toByte(), 0x10, 0x00, 0x00)
