package ru.rogein.chip.parse

import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime

/**
 * Сборка страниц NTAG для тестовой записи Sportiduino.
 * Страницы 0–3 не трогаем: там UID и Capability Container.
 */
object SportiduinoMemory {
    fun unixBytes(unix: Long): ByteArray {
        require(unix > 0L) { "время очистки должно быть больше нуля" }
        return byteArrayOf(
            ((unix ushr 24) and 0xFF).toByte(),
            ((unix ushr 16) and 0xFF).toByte(),
            ((unix ushr 8) and 0xFF).toByte(),
            (unix and 0xFF).toByte(),
        )
    }

    fun punchBytes(cp: Int, unix: Long): ByteArray {
        require(cp in 1..255) { "номер КП от 1 до 255" }
        require(unix > 0L) { "время отметки должно быть больше нуля" }
        return byteArrayOf(
            cp.toByte(),
            ((unix ushr 16) and 0xFF).toByte(),
            ((unix ushr 8) and 0xFF).toByte(),
            (unix and 0xFF).toByte(),
        )
    }

    fun initPage(chipNumber: Int, firmware: Int = 8): ByteArray {
        require(chipNumber in 1..SPORTIDUINO_MAX_CHIP_NUMBER) {
            "номер чипа от 1 до $SPORTIDUINO_MAX_CHIP_NUMBER"
        }
        require(firmware in 0..255) { "версия прошивки 0…255" }
        return byteArrayOf(
            ((chipNumber shr 8) and 0xFF).toByte(),
            (chipNumber and 0xFF).toByte(),
            0,
            firmware.toByte(),
        )
    }

    /**
     * Часы отметок с вкладки «Тесты» превращаем в Unix.
     * Если часы ушли назад (23:59 → 00:10), это следующие сутки.
     * Время очистки — 30 секунд до первой отметки.
     */
    fun clockPunchesToUnix(
        punches: List<Punch>,
        zone: ZoneId = SPORTIDUINO_ZONE,
        now: ZonedDateTime = ZonedDateTime.now(zone),
    ): Pair<Long, List<SportiduinoPunch>> {
        require(punches.isNotEmpty()) { "нет отметок для записи" }
        var day: LocalDate = now.toLocalDate()
        var prevSecs: Int? = null
        val out = punches.map { punch ->
            val secs = punch.hour * 3600 + punch.minute * 60 + punch.second
            val previous = prevSecs
            if (previous != null && secs < previous) {
                day = day.plusDays(1)
            }
            prevSecs = secs
            val epoch = day.atTime(LocalTime.of(punch.hour, punch.minute, punch.second))
                .atZone(zone)
                .toEpochSecond()
            SportiduinoPunch(cp = punch.cp, epochSecond = epoch)
        }
        val cleared = (out.first().epochSecond - 30).coerceAtLeast(1L)
        return cleared to out
    }

    /**
     * Очистка как станция 249: время на странице 5, отметки с страницы 6 обнуляются.
     * Страницу 4 с номером чипа не трогаем никогда.
     */
    fun clearOnlyPlan(clearedAt: Long, lastUserPage: Int): List<Pair<Int, ByteArray>> {
        require(lastUserPage >= SPORTIDUINO_PAGE_START) { "слишком мало страниц на чипе" }
        val out = ArrayList<Pair<Int, ByteArray>>(lastUserPage - 4)
        out += SPORTIDUINO_PAGE_INIT_TIME to unixBytes(clearedAt)
        for (page in 6..lastUserPage) {
            out += page to ByteArray(SPORTIDUINO_PAGE_SIZE)
        }
        return out
    }

    /**
     * Страницы, которые надо записать: очистка, резерв, отметки, нули до конца старых отметок.
     * [chipNumber] пишется на страницу 4, только если номер на чипе ещё не стоит.
     */
    fun testCoursePlan(
        punches: List<SportiduinoPunch>,
        clearedAt: Long,
        lastUserPage: Int,
        oldPunchCount: Int = 0,
        chipNumber: Int? = null,
        firmware: Int = 8,
    ): List<Pair<Int, ByteArray>> {
        require(punches.isNotEmpty()) { "нет отметок для записи" }
        require(lastUserPage >= SPORTIDUINO_PAGE_START) { "слишком мало страниц на чипе" }
        val lastPunchPage = SPORTIDUINO_PAGE_START + punches.size - 1
        val terminator = lastPunchPage + 1
        require(terminator <= lastUserPage) {
            "на чипе не хватает страниц: нужно ${punches.size + 1} отметок, последняя страница $lastUserPage"
        }
        val oldLast = if (oldPunchCount <= 0) {
            terminator
        } else {
            (SPORTIDUINO_PAGE_START + oldPunchCount).coerceAtMost(lastUserPage)
        }
        val wipeUntil = maxOf(terminator, oldLast)
        val out = ArrayList<Pair<Int, ByteArray>>()
        if (chipNumber != null) {
            out += SPORTIDUINO_PAGE_INIT to initPage(chipNumber, firmware)
        }
        out += SPORTIDUINO_PAGE_INIT_TIME to unixBytes(clearedAt)
        for (page in 6 until SPORTIDUINO_PAGE_START) {
            out += page to ByteArray(SPORTIDUINO_PAGE_SIZE)
        }
        punches.forEachIndexed { index, punch ->
            out += (SPORTIDUINO_PAGE_START + index) to punchBytes(punch.cp, punch.epochSecond)
        }
        for (page in terminator..wipeUntil) {
            out += page to ByteArray(SPORTIDUINO_PAGE_SIZE)
        }
        return out
    }
}
