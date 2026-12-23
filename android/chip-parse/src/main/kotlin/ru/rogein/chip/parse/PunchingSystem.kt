package ru.rogein.chip.parse

const val PUNCH_SFR = "sfr"
const val PUNCH_SPORTIDUINO = "sportiduino"

fun normalizePunchingSystem(raw: String?): String {
    val value = raw.orEmpty().trim().lowercase()
    return if (value == PUNCH_SPORTIDUINO) PUNCH_SPORTIDUINO else PUNCH_SFR
}

fun isSfrPunching(raw: String?): Boolean = normalizePunchingSystem(raw) == PUNCH_SFR

fun isSportiduinoPunching(raw: String?): Boolean = normalizePunchingSystem(raw) == PUNCH_SPORTIDUINO

fun punchingSystemLabel(raw: String?): String =
    if (isSportiduinoPunching(raw)) "Sportiduino" else "SFR"

fun defaultStartCp(system: String?): Int =
    if (isSportiduinoPunching(system)) SPORTIDUINO_CP_START else CP_START

fun defaultFinishCp(system: String?): Int =
    if (isSportiduinoPunching(system)) SPORTIDUINO_CP_FINISH else CP_FINISH

/**
 * При смене системы подставить новые номера старта и финиша,
 * только если сейчас стоят заводские номера прежней системы.
 */
fun stationsAfterSystemChange(
    oldSystem: String?,
    newSystem: String?,
    startCp: Int,
    finishCp: Int,
): Pair<Int, Int> {
    val from = normalizePunchingSystem(oldSystem)
    val to = normalizePunchingSystem(newSystem)
    if (from == to) return startCp to finishCp
    val oldStart = defaultStartCp(from)
    val oldFinish = defaultFinishCp(from)
    return if (startCp == oldStart && finishCp == oldFinish) {
        defaultStartCp(to) to defaultFinishCp(to)
    } else {
        startCp to finishCp
    }
}
