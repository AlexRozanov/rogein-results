package ru.rogein.chip.parse

import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneOffset
import java.time.ZonedDateTime

class SportiduinoMemoryTest {
    @Test
    fun testCourseRoundTripsThroughParser() {
        val punches = listOf(
            SportiduinoPunch(SPORTIDUINO_CP_START, 1_791_641_920L),
            SportiduinoPunch(31, 1_791_641_965L),
            SportiduinoPunch(SPORTIDUINO_CP_FINISH, 1_791_642_010L),
        )
        val plan = SportiduinoMemory.testCoursePlan(
            punches = punches,
            clearedAt = 1_791_641_889L,
            lastUserPage = SPORTIDUINO_NTAG213_LAST_PAGE,
            oldPunchCount = 17,
            chipNumber = 18428,
        )
        val pages = MutableList(SPORTIDUINO_PAGE_START + 20) { ByteArray(4) }
        pages[SPORTIDUINO_PAGE_CC] = byteArrayOf(0xE1.toByte(), 0x10, 0x12, 0x00)
        for ((index, data) in plan) {
            pages[index] = data
        }
        val dump = SportiduinoParser.parse("uid", pages)
        assertEquals(18428, dump.chipNumber)
        assertEquals(1_791_641_889L, dump.clearedAtEpochSecond)
        assertEquals(listOf(240, 31, 245), dump.punches.map { it.cp })
        assertEquals(punches.map { it.epochSecond }, dump.punches.map { it.epochSecond })
        assertTrue(dump.complete)
        assertTrue(pages[SPORTIDUINO_PAGE_START + 3].all { it == 0.toByte() })
        assertTrue(pages[SPORTIDUINO_PAGE_START + 16].all { it == 0.toByte() })
    }

    @Test
    fun clearOnlyKeepsChipNumberAndDropsPunches() {
        val pages = MutableList(SPORTIDUINO_NTAG213_LAST_PAGE + 1) { ByteArray(4) }
        pages[SPORTIDUINO_PAGE_CC] = byteArrayOf(0xE1.toByte(), 0x10, 0x12, 0x00)
        pages[SPORTIDUINO_PAGE_INIT] = SportiduinoMemory.initPage(18428, 8)
        pages[SPORTIDUINO_PAGE_INIT_TIME] = SportiduinoMemory.unixBytes(1_791_641_889L)
        pages[SPORTIDUINO_PAGE_START] = SportiduinoMemory.punchBytes(31, 1_791_641_920L)
        pages[SPORTIDUINO_PAGE_START + 1] = SportiduinoMemory.punchBytes(SPORTIDUINO_CP_FINISH, 1_791_642_010L)
        val before = pages[SPORTIDUINO_PAGE_INIT].copyOf()
        val plan = SportiduinoMemory.clearOnlyPlan(1_791_650_000L, SPORTIDUINO_NTAG213_LAST_PAGE)
        assertTrue(plan.none { it.first == SPORTIDUINO_PAGE_INIT })
        for ((index, data) in plan) pages[index] = data
        assertArrayEquals(before, pages[SPORTIDUINO_PAGE_INIT])
        val dump = SportiduinoParser.parse("uid", pages)
        assertEquals(18428, dump.chipNumber)
        assertEquals(1_791_650_000L, dump.clearedAtEpochSecond)
        assertTrue(dump.punches.isEmpty())
        assertTrue(dump.complete)
    }

    @Test
    fun masterTimePlanUsesUtcAndMarksPage4() {
        val at = Instant.parse("2026-12-25T18:40:03Z")
        val plan = SportiduinoMemory.masterTimePlan(at)
        val pages = MutableList(9) { ByteArray(4) }
        for ((index, data) in plan) pages[index] = data
        assertArrayEquals(byteArrayOf(0, 0xFA.toByte(), 0xFF.toByte(), 8), pages[4])
        assertArrayEquals(byteArrayOf(0, 0, 0, 0), pages[5])
        assertArrayEquals(byteArrayOf(12, 26, 25, 0), pages[6])
        assertArrayEquals(byteArrayOf(18, 40, 3, 0), pages[7])
        assertTrue(SportiduinoParser.isMaster(pages))
        assertEquals("Мастер-чип времени", SportiduinoMemory.describeMasterChip(pages))
    }

    @Test
    fun masterNumberPlanWritesStationOnPage6() {
        val plan = SportiduinoMemory.masterNumberPlan(SPORTIDUINO_CP_START)
        val pages = MutableList(9) { ByteArray(4) }
        for ((index, data) in plan) pages[index] = data
        assertArrayEquals(byteArrayOf(0, 0xFB.toByte(), 0xFF.toByte(), 8), pages[4])
        assertArrayEquals(byteArrayOf(SPORTIDUINO_CP_START.toByte(), 0, 0, 0), pages[6])
        assertEquals(
            "Мастер-чип номера станции 240 (старт)",
            SportiduinoMemory.describeMasterChip(pages),
        )
    }

    @Test
    fun participantNumberPlanTurnsMasterIntoAthlete() {
        val pages = MutableList(SPORTIDUINO_NTAG213_LAST_PAGE + 1) { ByteArray(4) }
        pages[SPORTIDUINO_PAGE_CC] = byteArrayOf(0xE1.toByte(), 0x10, 0x12, 0x00)
        for ((index, data) in SportiduinoMemory.masterNumberPlan(SPORTIDUINO_CP_START)) {
            pages[index] = data
        }
        assertTrue(SportiduinoParser.isMaster(pages))
        val plan = SportiduinoMemory.participantNumberPlan(
            chipNumber = 18428,
            clearedAt = 1_791_650_000L,
            lastUserPage = SPORTIDUINO_NTAG213_LAST_PAGE,
        )
        for ((index, data) in plan) pages[index] = data
        val dump = SportiduinoParser.parse("uid", pages)
        assertEquals(false, dump.master)
        assertEquals(18428, dump.chipNumber)
        assertEquals(1_791_650_000L, dump.clearedAtEpochSecond)
        assertTrue(dump.punches.isEmpty())
        assertEquals("Чип участника 18428", SportiduinoMemory.describeMasterChip(pages))
    }

    @Test
    fun initPageIsBigEndianAndNotMaster() {
        assertArrayEquals(
            byteArrayOf(0x47, 0xFC.toByte(), 0x00, 0x08),
            SportiduinoMemory.initPage(18428, 8),
        )
        assertEquals(18428, SportiduinoParser.readChipNumber(SportiduinoMemory.initPage(18428)))
    }

    @Test
    fun clockPunchesWrapMidnightToNextDay() {
        val now = ZonedDateTime.of(
            LocalDate.of(2026, 10, 10),
            LocalTime.of(20, 0, 0),
            SPORTIDUINO_ZONE,
        )
        val (cleared, punches) = SportiduinoMemory.clockPunchesToUnix(
            listOf(
                Punch(SPORTIDUINO_CP_START, 23, 59, 0),
                Punch(SPORTIDUINO_CP_FINISH, 0, 0, 14),
            ),
            zone = SPORTIDUINO_ZONE,
            now = now,
        )
        assertEquals(2, punches.size)
        assertEquals(cleared + 30, punches[0].epochSecond)
        assertEquals(74, punches[1].epochSecond - punches[0].epochSecond)
    }

    @Test
    fun testCourseUsesSportiduinoStartAndFinish() {
        val seq = TestCoursePlan.fullSequence(
            listOf(31, 32),
            startCp = SPORTIDUINO_CP_START,
            finishCp = SPORTIDUINO_CP_FINISH,
        )
        assertEquals(listOf(240, 31, 32, 245), seq)
        val clock = TestCoursePlan.punches(seq, 10, 0, 0)
        val now = ZonedDateTime.of(LocalDate.of(2026, 10, 10), LocalTime.of(10, 0, 0), ZoneOffset.UTC)
        val (cleared, unix) = SportiduinoMemory.clockPunchesToUnix(clock, ZoneOffset.UTC, now)
        val plan = SportiduinoMemory.testCoursePlan(
            punches = unix,
            clearedAt = cleared,
            lastUserPage = SPORTIDUINO_NTAG213_LAST_PAGE,
            chipNumber = 12,
        )
        val pages = MutableList(SPORTIDUINO_NTAG213_LAST_PAGE + 1) { ByteArray(4) }
        pages[SPORTIDUINO_PAGE_CC] = byteArrayOf(0xE1.toByte(), 0x10, 0x12, 0x00)
        for ((index, data) in plan) pages[index] = data
        val dump = SportiduinoParser.parse("uid", pages)
        assertEquals(listOf(240, 31, 32, 245), dump.punches.map { it.cp })
        val log = ChipCellLog.fromSportiduino("uid", pages)
        assertEquals("Чип Sportiduino", log.kindLine)
        assertEquals(12, log.logicalId)
        assertTrue(log.format().contains("система=sportiduino"))
        assertTrue(log.cells.any { it.label.startsWith("КП 240") })
    }
}
