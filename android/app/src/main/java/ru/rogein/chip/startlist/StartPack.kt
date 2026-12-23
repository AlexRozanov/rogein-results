package ru.rogein.chip.startlist

import ru.rogein.chip.parse.EventPackExclusionFile
import ru.rogein.chip.parse.parseStartPackJson

data class StartPack(
    val revision: Long,
    val sport: String,
    val slug: String = "",
    val courses: List<StartCourse>,
    val people: List<StartPerson>,
    val mapScaleDenominator: Int? = null,
    val controlPositionsMm: Map<Int, Pair<Double, Double>> = emptyMap(),
    /** null = старый пакет без поля — исключения не меняем. */
    val exclusions: List<EventPackExclusionFile>? = null,
    val cpPenaltyMinutes: List<Int>? = null,
    val punchingSystem: String = ru.rogein.chip.parse.PUNCH_SFR,
    val startCp: Int? = null,
    val finishCp: Int? = null,
)

data class StartCourse(
    val name: String,
    val controls: List<Int>,
    val lengthMeters: Int? = null,
    val climbMeters: Int? = null,
    val legMeters: List<Int?> = emptyList(),
    val randomOrder: List<Int> = emptyList(),
)

data class StartPerson(
    val id: Int,
    val name: String,
    val courses: List<String>,
    val currentCourse: String,
    val issued: Boolean = false,
    val issuedCourse: String = "",
    val gender: String = "",
    val birthDate: String = "",
    val teamId: Int = 0,
    val issuedUid: String = "",
    val chipNumber: Int = 0,
) {
    val displayName: String get() = name.ifBlank { "без ФИО" }
    val teamLabel: String get() = if (teamId > 0) "Т$teamId" else ""
}

fun parseStartPack(json: String): StartPack {
    val file = parseStartPackJson(json)
    return StartPack(
        revision = file.revision,
        sport = file.sport,
        slug = file.slug,
        courses = file.courses.map {
            StartCourse(
                it.name,
                it.controls,
                it.lengthMeters,
                it.climbMeters,
                it.legMeters,
                it.randomOrder,
            )
        },
        people = file.people.map { person ->
            StartPerson(
                id = person.id,
                name = person.name,
                courses = person.courses,
                currentCourse = person.currentCourse,
                chipNumber = person.chipNumber,
            )
        },
        mapScaleDenominator = file.mapScaleDenominator,
        controlPositionsMm = file.controlPositionsMm,
        exclusions = file.exclusions,
        cpPenaltyMinutes = file.cpPenaltyMinutes,
        punchingSystem = file.punchingSystem,
        startCp = file.startCp,
        finishCp = file.finishCp,
    )
}
