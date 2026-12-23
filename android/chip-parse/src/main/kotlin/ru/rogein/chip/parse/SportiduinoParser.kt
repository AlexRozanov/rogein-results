package ru.rogein.chip.parse

/**
 * Разбор страниц NTAG чипа Sportiduino / CTS.
 * Страницы нумеруются с 0, как на чипе. Номер чипа — два байта страницы 4, старший первым.
 */
object SportiduinoParser {
    fun parse(uid: String, pages: List<ByteArray>): SportiduinoDump {
        require(pages.size > SPORTIDUINO_PAGE_START) {
            "нужны страницы 0…$SPORTIDUINO_PAGE_START, сейчас ${pages.size}"
        }
        pages.forEachIndexed { i, page ->
            require(page.size == SPORTIDUINO_PAGE_SIZE) { "страница $i: ${page.size} байт" }
        }
        val init = pages[SPORTIDUINO_PAGE_INIT]
        val master = (init[2].toInt() and 0xFF) == SPORTIDUINO_MASTER_MARK
        val lastUser = lastUserPage(pages)
        if (master) {
            return SportiduinoDump(
                uid = uid,
                chipNumber = null,
                master = true,
                firmwareVersion = null,
                clearedAtEpochSecond = null,
                punches = emptyList(),
                complete = true,
                lastUserPage = lastUser,
                pagesRead = pages.size,
            )
        }
        val chipNumber = readChipNumber(init)
        val firmware = init[3].toInt() and 0xFF
        val cleared = readUnix(pages[SPORTIDUINO_PAGE_INIT_TIME])
        val punches = ArrayList<SportiduinoPunch>()
        var complete = false
        val lastReadable = minOf(pages.lastIndex, lastUser)
        if (cleared != null) {
            for (page in SPORTIDUINO_PAGE_START..lastReadable) {
                val raw = pages[page]
                if (raw.all { it == 0.toByte() }) {
                    complete = true
                    break
                }
                val punch = readPunch(raw, cleared) ?: continue
                punches += punch
            }
            if (!complete && lastReadable >= lastUser) {
                complete = true
            }
        }
        return SportiduinoDump(
            uid = uid,
            chipNumber = chipNumber,
            master = false,
            firmwareVersion = firmware.takeIf { it > 0 },
            clearedAtEpochSecond = cleared,
            punches = punches,
            complete = complete,
            lastUserPage = lastUser,
            pagesRead = pages.size,
        )
    }

    fun lastUserPage(pages: List<ByteArray>): Int {
        val size = pages.getOrNull(SPORTIDUINO_PAGE_CC)?.getOrNull(2)?.toInt()?.and(0xFF)
        return when (size) {
            0x12 -> SPORTIDUINO_NTAG213_LAST_PAGE
            0x3E -> SPORTIDUINO_NTAG215_LAST_PAGE
            0x6D -> SPORTIDUINO_NTAG216_LAST_PAGE
            else -> SPORTIDUINO_NTAG216_LAST_PAGE
        }
    }

    fun isMaster(pages: List<ByteArray>): Boolean {
        val mark = pages.getOrNull(SPORTIDUINO_PAGE_INIT)?.getOrNull(2)?.toInt()?.and(0xFF)
        return mark == SPORTIDUINO_MASTER_MARK
    }

    internal fun readChipNumber(page4: ByteArray): Int? {
        require(page4.size == SPORTIDUINO_PAGE_SIZE)
        val number = ((page4[0].toInt() and 0xFF) shl 8) or (page4[1].toInt() and 0xFF)
        if (number <= 0 || number > SPORTIDUINO_MAX_CHIP_NUMBER) return null
        return number
    }

    internal fun readUnix(page: ByteArray): Long? {
        require(page.size == SPORTIDUINO_PAGE_SIZE)
        var value = 0L
        for (b in page) {
            value = (value shl 8) or (b.toInt() and 0xFF).toLong()
        }
        return value.takeIf { it > 0L }
    }

    internal fun readPunch(page: ByteArray, initUnix: Long): SportiduinoPunch? {
        val cp = page[0].toInt() and 0xFF
        if (cp == 0) return null
        val time24 = ((page[1].toInt() and 0xFF) shl 16) or
            ((page[2].toInt() and 0xFF) shl 8) or
            (page[3].toInt() and 0xFF)
        val initLow = (initUnix and 0x00FFFFFFL).toInt()
        var high = (initUnix ushr 24) and 0xFF
        if (time24 < initLow) high += 1
        val unix = (high shl 24) or time24.toLong()
        return SportiduinoPunch(cp = cp, epochSecond = unix)
    }
}
