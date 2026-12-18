package ru.rogein.chip.parse

const val SPORT_ORIENT = "orient"
const val SPORT_ROGAINE = "rogaine"
const val SPORT_MARKING = "marking"

fun normalizeSportKind(raw: String?): String {
    val value = raw.orEmpty().trim().lowercase()
    return when (value) {
        SPORT_ROGAINE -> SPORT_ROGAINE
        SPORT_MARKING, "маркировка", "markirovka" -> SPORT_MARKING
        else -> SPORT_ORIENT
    }
}

fun isRogaine(raw: String?): Boolean = normalizeSportKind(raw) == SPORT_ROGAINE

fun isMarking(raw: String?): Boolean = normalizeSportKind(raw) == SPORT_MARKING

/** Заданное направление и маркировка: один пакет дистанций и один подсчёт отметок. */
fun isCourseOrder(raw: String?): Boolean = !isRogaine(raw)

fun sportKindLabel(raw: String?): String = when (normalizeSportKind(raw)) {
    SPORT_ROGAINE -> "Рогейн"
    SPORT_MARKING -> "Маркировка"
    else -> "Ориентирование"
}

/** Пакет дистанций совместим, если оба рогейн или оба не рогейн. */
fun sameCoursePack(a: String?, b: String?): Boolean = isRogaine(a) == isRogaine(b)
