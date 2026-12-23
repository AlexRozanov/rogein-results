package ru.rogein.chip.parse

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class SportiduinoParserTest {
    @Test
    fun parsesCtsDumpFromDoc() {
        val dump = SportiduinoParser.parse(CTS_UID, loadSportiduinoPages("/sportiduino-cts-pages.txt"))
        assertFalse(dump.master)
        assertTrue(dump.complete)
        assertEquals(18428, dump.chipNumber)
        assertEquals(8, dump.firmwareVersion)
        assertEquals(SPORTIDUINO_NTAG216_LAST_PAGE, dump.lastUserPage)
        assertEquals(1_791_641_889L, dump.clearedAtEpochSecond)
        assertEquals(17, dump.punches.size)
        assertEquals(31, dump.punches.first().cp)
        assertEquals(245, dump.punches.last().cp)
        val punches = dump.scoringPunches()
        assertEquals("18:25:52", punches.first().time)
        assertEquals("18:47:25", punches.last().time)
        assertEquals(1293, daySeconds(punches.last()) - daySeconds(punches.first()))
        assertEquals(
            listOf(31, 34, 89, 112, 124, 110, 53, 111, 87, 109, 123, 57, 86, 55, 40, 100, 245),
            dump.punches.map { it.cp },
        )
        val chipDump = dump.toChipDump()
        assertEquals(18428, chipDump.logicalId)
        assertEquals(18428, chipDump.chipNumber)
        assertEquals(PUNCH_SPORTIDUINO, chipDump.punchingSystem)
        assertEquals(245, chipDump.punches.last().cp)
        assertEquals("18:47:25", chipDump.punches.last().time)
    }

    @Test
    fun chipNumberIsBigEndian() {
        val page4 = byteArrayOf(0x47, 0xFC.toByte(), 0x00, 0x08)
        assertEquals(18428, SportiduinoParser.readChipNumber(page4))
        assertEquals(9, SportiduinoParser.readChipNumber(byteArrayOf(0x00, 0x09, 0x00, 0x08)))
        assertNull(SportiduinoParser.readChipNumber(byteArrayOf(0x00, 0x00, 0x00, 0x08)))
    }

    @Test
    fun masterChipIsNotAParticipant() {
        val pages = loadSportiduinoPages("/sportiduino-cts-pages.txt").map { it.copyOf() }.toMutableList()
        pages[SPORTIDUINO_PAGE_INIT] = byteArrayOf(0xF9.toByte(), 0x01, 0xFF.toByte(), 0x08)
        val dump = SportiduinoParser.parse(CTS_UID, pages)
        assertTrue(dump.master)
        assertNull(dump.chipNumber)
        assertTrue(dump.punches.isEmpty())
        assertTrue(SportiduinoParser.isMaster(pages))
    }

    @Test
    fun truncatedDumpWithoutZeroPageIsIncomplete() {
        val pages = loadSportiduinoPages("/sportiduino-cts-pages.txt").take(25)
        val dump = SportiduinoParser.parse(CTS_UID, pages)
        assertFalse(dump.complete)
        assertEquals(17, dump.punches.size)
        assertEquals(245, dump.punches.last().cp)
    }

    @Test
    fun clearedChipWithoutPunchesIsComplete() {
        val pages = loadSportiduinoPages("/sportiduino-cts-pages.txt").map { it.copyOf() }.toMutableList()
        pages[SPORTIDUINO_PAGE_START] = ByteArray(4)
        val dump = SportiduinoParser.parse(CTS_UID, pages)
        assertTrue(dump.complete)
        assertTrue(dump.punches.isEmpty())
        assertEquals(18428, dump.chipNumber)
    }

    @Test
    fun midnightPunchKeepsNextDayClock() {
        val pages = MutableList(SPORTIDUINO_PAGE_START + 3) { ByteArray(4) }
        pages[SPORTIDUINO_PAGE_CC] = byteArrayOf(0xE1.toByte(), 0x10, 0x12, 0x00)
        pages[SPORTIDUINO_PAGE_INIT] = byteArrayOf(0x00, 0x0F, 0x00, 0x08)
        // 2026-10-10 23:50:00 MSK
        pages[SPORTIDUINO_PAGE_INIT_TIME] = unixBytes(1_791_665_400L)
        pages[SPORTIDUINO_PAGE_START] = punchBytes(31, 1_791_665_400L)
        // 2026-10-11 00:00:14 MSK
        pages[SPORTIDUINO_PAGE_START + 1] = punchBytes(SPORTIDUINO_CP_FINISH, 1_791_666_014L)
        pages[SPORTIDUINO_PAGE_START + 2] = ByteArray(4)
        val dump = SportiduinoParser.parse("uid", pages)
        val punches = dump.scoringPunches()
        assertEquals(15, dump.chipNumber)
        assertEquals("23:50:00", punches[0].time)
        assertEquals("00:00:14", punches[1].time)
        assertEquals(SPORTIDUINO_CP_FINISH, punches[1].cp)
        assertTrue(dump.complete)
    }

    @Test
    fun sfrParserStillReadsOwnDump() {
        val dump = SfrChipParser.parse("E0:02:24:01:CB:73:CD:9F", loadExport("/export.txt"))
        assertEquals(606, dump.logicalId)
        assertEquals(CP_FINISH, dump.punches.last().cp)
    }
}

private const val CTS_UID = "04:89:41:E2:EA:14:90"

internal fun loadSportiduinoPages(resource: String): List<ByteArray> {
    val text = SportiduinoParserTest::class.java.getResource(resource)?.readText()
        ?: error("missing $resource")
    val byIndex = sortedMapOf<Int, ByteArray>()
    val re = Regex("""^\s*([0-9A-Fa-f]+)\s+([0-9A-Fa-f]{2})\s+([0-9A-Fa-f]{2})\s+([0-9A-Fa-f]{2})\s+([0-9A-Fa-f]{2})\s*$""")
    for (line in text.lineSequence()) {
        val m = re.find(line) ?: continue
        val idx = m.groupValues[1].toInt()
        byIndex[idx] = byteArrayOf(
            m.groupValues[2].toInt(16).toByte(),
            m.groupValues[3].toInt(16).toByte(),
            m.groupValues[4].toInt(16).toByte(),
            m.groupValues[5].toInt(16).toByte(),
        )
    }
    val count = (byIndex.keys.maxOrNull() ?: -1) + 1
    require(count > SPORTIDUINO_PAGE_START) { "dump $resource has $count pages" }
    return List(count) { byIndex[it] ?: ByteArray(4) }
}

private fun daySeconds(punch: Punch): Int = punch.hour * 3600 + punch.minute * 60 + punch.second

private fun unixBytes(unix: Long): ByteArray = byteArrayOf(
    ((unix ushr 24) and 0xFF).toByte(),
    ((unix ushr 16) and 0xFF).toByte(),
    ((unix ushr 8) and 0xFF).toByte(),
    (unix and 0xFF).toByte(),
)

private fun punchBytes(cp: Int, unix: Long): ByteArray = byteArrayOf(
    cp.toByte(),
    ((unix ushr 16) and 0xFF).toByte(),
    ((unix ushr 8) and 0xFF).toByte(),
    (unix and 0xFF).toByte(),
)
