package ru.rogein.chip.parse

import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZoneOffset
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
     * Мастер-чип времени и номера станции.
     * Страница 4: тип + метка FF. Страница 5: пароль станции, по умолчанию 0-0-0.
     * Номер участника на странице 4 при этом затирается.
     */
    fun masterHeader(
        type: Int,
        password: IntArray = intArrayOf(0, 0, 0),
        firmware: Int = SPORTIDUINO_FW_PROTO_VERSION,
    ): List<Pair<Int, ByteArray>> {
        require(type in SPORTIDUINO_MASTER_AUTH..0xFF) { "тип мастер-чипа 248…255" }
        require(password.size == 3) { "пароль станции — три числа" }
        require(password.all { it in 0..255 }) { "байт пароля 0…255" }
        require(firmware in 0..255) { "версия прошивки 0…255" }
        return listOf(
            SPORTIDUINO_PAGE_INIT to byteArrayOf(
                0,
                type.toByte(),
                SPORTIDUINO_MASTER_MARK.toByte(),
                firmware.toByte(),
            ),
            SPORTIDUINO_PAGE_INIT_TIME to byteArrayOf(
                password[0].toByte(),
                password[1].toByte(),
                password[2].toByte(),
                0,
            ),
        )
    }

    fun masterTimePlan(at: Instant): List<Pair<Int, ByteArray>> {
        val utc = at.atZone(ZoneOffset.UTC)
        require(utc.year >= 2001) { "дата на телефоне раньше 2001" }
        val year = utc.year - 2000
        require(year in 0..255) { "год не помещается в байт мастер-чипа" }
        return masterHeader(SPORTIDUINO_MASTER_SET_TIME) + listOf(
            6 to byteArrayOf(
                utc.monthValue.toByte(),
                year.toByte(),
                utc.dayOfMonth.toByte(),
                0,
            ),
            7 to byteArrayOf(
                utc.hour.toByte(),
                utc.minute.toByte(),
                utc.second.toByte(),
                0,
            ),
        )
    }

    fun masterNumberPlan(stationNumber: Int): List<Pair<Int, ByteArray>> {
        require(stationNumber in 1..255) { "номер станции 1…255" }
        return masterHeader(SPORTIDUINO_MASTER_SET_NUMBER) + listOf(
            6 to byteArrayOf(stationNumber.toByte(), 0, 0, 0),
        )
    }

    fun describeMasterChip(pages: List<ByteArray>): String {
        if (!SportiduinoParser.isMaster(pages)) {
            val number = pages.getOrNull(SPORTIDUINO_PAGE_INIT)?.let { SportiduinoParser.readChipNumber(it) }
            return number?.let { "Чип участника $it" } ?: "Чип без номера"
        }
        val type = pages[SPORTIDUINO_PAGE_INIT][1].toInt() and 0xFF
        return when (type) {
            SPORTIDUINO_MASTER_SET_TIME -> "Мастер-чип времени"
            SPORTIDUINO_MASTER_SET_NUMBER -> {
                val n = pages.getOrNull(6)?.getOrNull(0)?.toInt()?.and(0xFF) ?: 0
                val role = when (n) {
                    SPORTIDUINO_CP_START -> "старт"
                    SPORTIDUINO_CP_FINISH -> "финиш"
                    SPORTIDUINO_CP_CHECK -> "проверка"
                    SPORTIDUINO_CP_CLEAR -> "очистка"
                    else -> null
                }
                if (role != null) "Мастер-чип номера станции $n ($role)"
                else "Мастер-чип номера станции $n"
            }
            SPORTIDUINO_MASTER_SLEEP -> "Мастер-чип сна"
            SPORTIDUINO_MASTER_BACKUP -> "Мастер-чип лога"
            SPORTIDUINO_MASTER_CONFIG -> "Мастер-чип настроек"
            SPORTIDUINO_MASTER_PASSWORD -> "Мастер-чип пароля"
            SPORTIDUINO_MASTER_STATE -> "Мастер-чип состояния"
            SPORTIDUINO_MASTER_AUTH -> "Мастер-чип пароля NTAG"
            else -> "Мастер-чип Sportiduino"
        }
    }

    /**
     * Чип участника из пустого или мастер-чипа: номер на странице 4, Unix на 5,
     * отметки с 6-й обнуляются.
     */
    fun participantNumberPlan(
        chipNumber: Int,
        clearedAt: Long,
        lastUserPage: Int,
        firmware: Int = SPORTIDUINO_FW_PROTO_VERSION,
    ): List<Pair<Int, ByteArray>> =
        listOf(SPORTIDUINO_PAGE_INIT to initPage(chipNumber, firmware)) +
            clearOnlyPlan(clearedAt, lastUserPage)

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
