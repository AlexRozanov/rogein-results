package ru.rogein.chip.parse

import java.time.Instant
import java.time.ZoneId

const val SPORTIDUINO_PAGE_SIZE = 4
const val SPORTIDUINO_PAGE_CC = 3
const val SPORTIDUINO_PAGE_INIT = 4
const val SPORTIDUINO_PAGE_INIT_TIME = 5
const val SPORTIDUINO_PAGE_START = 8
const val SPORTIDUINO_MASTER_MARK = 0xFF
const val SPORTIDUINO_FW_PROTO_VERSION = 8
const val SPORTIDUINO_MASTER_AUTH = 0xF8
const val SPORTIDUINO_MASTER_STATE = 0xF9
const val SPORTIDUINO_MASTER_SET_TIME = 0xFA
const val SPORTIDUINO_MASTER_SET_NUMBER = 0xFB
const val SPORTIDUINO_MASTER_SLEEP = 0xFC
const val SPORTIDUINO_MASTER_BACKUP = 0xFD
const val SPORTIDUINO_MASTER_CONFIG = 0xFE
const val SPORTIDUINO_MASTER_PASSWORD = 0xFF
const val SPORTIDUINO_CP_START = 240
const val SPORTIDUINO_CP_FINISH = 245
const val SPORTIDUINO_CP_CHECK = 248
const val SPORTIDUINO_CP_CLEAR = 249
const val SPORTIDUINO_MAX_CHIP_NUMBER = 65_535
const val SPORTIDUINO_NTAG213_LAST_PAGE = 39
const val SPORTIDUINO_NTAG215_LAST_PAGE = 129
const val SPORTIDUINO_NTAG216_LAST_PAGE = 225

/** Клубные старты считаем по Москве: на чипе Unix UTC, судье нужны местные часы. */
val SPORTIDUINO_ZONE: ZoneId = ZoneId.of("Europe/Moscow")

data class SportiduinoPunch(
    val cp: Int,
    val epochSecond: Long,
) {
    fun toPunch(zone: ZoneId = SPORTIDUINO_ZONE): Punch {
        val local = Instant.ofEpochSecond(epochSecond).atZone(zone)
        return Punch(
            cp = cp,
            hour = local.hour,
            minute = local.minute,
            second = local.second,
        )
    }
}

data class SportiduinoDump(
    val uid: String,
    val chipNumber: Int?,
    val master: Boolean,
    val firmwareVersion: Int?,
    val clearedAtEpochSecond: Long?,
    val punches: List<SportiduinoPunch>,
    val complete: Boolean,
    val lastUserPage: Int,
    val pagesRead: Int,
) {
    fun scoringPunches(zone: ZoneId = SPORTIDUINO_ZONE): List<Punch> =
        punches.map { it.toPunch(zone) }

    fun toChipDump(zone: ZoneId = SPORTIDUINO_ZONE): ChipDump {
        val cleared = clearedAtEpochSecond?.let { epoch ->
            Instant.ofEpochSecond(epoch).atZone(zone).toLocalDateTime().toString()
        }
        return ChipDump(
            uid = uid,
            logicalId = chipNumber,
            clearedAt = cleared,
            punches = scoringPunches(zone),
            blockOrder = BlockOrder.Hid,
            pointerEnd = null,
            blockCount = pagesRead,
            punchingSystem = PUNCH_SPORTIDUINO,
            chipNumber = chipNumber,
        )
    }
}
