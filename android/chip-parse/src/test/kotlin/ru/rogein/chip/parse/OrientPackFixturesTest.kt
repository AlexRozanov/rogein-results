package ru.rogein.chip.parse

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class OrientPackFixturesTest {
    @Test
    fun startPackFixtureParsesOrientPeopleAndCourses() {
        val pack = parseStartPackJson(fixture("orient/start-pack.json"))
        assertEquals(SPORT_ORIENT, pack.sport)
        assertEquals(2, pack.courses.size)
        assertEquals("D1", pack.courses[0].name)
        assertEquals(listOf(31, 32, 33), pack.courses[0].controls)
        assertEquals("D2", pack.courses[1].name)
        assertEquals(listOf(41, 42), pack.courses[1].controls)
        assertEquals(2, pack.people.size)
        assertEquals(8, pack.people[0].id)
        assertEquals("Иванов Иван", pack.people[0].name)
        assertEquals(listOf("D1"), pack.people[0].courses)
        assertEquals("D1", pack.people[0].currentCourse)
        assertEquals(8, pack.people[0].chipNumber)
        assertEquals(PUNCH_SFR, pack.punchingSystem)
        assertEquals(null, pack.startCp)
        assertEquals(null, pack.finishCp)
        assertEquals(12, pack.people[1].id)
        assertEquals(12, pack.people[1].chipNumber)
        assertEquals(listOf("D1", "D2"), pack.people[1].courses)
        assertEquals("D2", pack.people[1].currentCourse)
    }

    @Test
    fun startPackKeepsChipNumberWhenItDiffersFromBib() {
        val pack = parseStartPackJson(
            """
            {
              "revision": 1,
              "sport": "orient",
              "courses": [],
              "people": [{"id": 12, "name": "Иванов", "courses": ["D1"], "currentCourse": "D1", "chipNumber": 18428}]
            }
            """.trimIndent(),
        )
        assertEquals(12, pack.people[0].id)
        assertEquals(18428, pack.people[0].chipNumber)
        assertEquals(PUNCH_SFR, pack.punchingSystem)
    }

    @Test
    fun startPackReadsSportiduinoStations() {
        val pack = parseStartPackJson(
            """
            {
              "revision": 1,
              "sport": "orient",
              "punchingSystem": "sportiduino",
              "startCp": 240,
              "finishCp": 245,
              "courses": [],
              "people": []
            }
            """.trimIndent(),
        )
        assertEquals(PUNCH_SPORTIDUINO, pack.punchingSystem)
        assertEquals(240, pack.startCp)
        assertEquals(245, pack.finishCp)
    }

    @Test
    fun startPackParsesMapScaleAndControlPositions() {
        val json = """
            {
              "revision": 2,
              "sport": "orient",
              "mapScaleDenominator": 4000,
              "controlPositionsMm": {
                "46": [-571.9, -208.3],
                "35": [-555.1, -254.0]
              },
              "courses": [{"name": "D2", "controls": [46, 35]}],
              "people": []
            }
        """.trimIndent()
        val pack = parseStartPackJson(json)
        assertEquals(4000, pack.mapScaleDenominator)
        assertEquals(-571.9 to -208.3, pack.controlPositionsMm[46])
        assertEquals(-555.1 to -254.0, pack.controlPositionsMm[35])
        assertEquals(null, pack.exclusions)
    }

    @Test
    fun startPackParsesExclusionsWhenPresent() {
        val json = """
            {
              "revision": 3,
              "sport": "orient",
              "courses": [{"name": "D2", "controls": [46, 35]}],
              "people": [],
              "exclusions": [
                {"course": "D2", "fromCp": 65, "toCp": 46, "maxLegSeconds": 120}
              ]
            }
        """.trimIndent()
        val pack = parseStartPackJson(json)
        val rules = requireNotNull(pack.exclusions)
        assertEquals(1, rules.size)
        assertEquals("D2", rules[0].course)
        assertEquals(65, rules[0].fromCp)
        assertEquals(46, rules[0].toCp)
        assertEquals(120, rules[0].maxLegSeconds)
    }

    @Test
    fun startPackIgnoresUnknownRogaineKeys() {
        val json = """
            {
              "revision": 9,
              "sport": "orient",
              "awardGroups": [{"name": "МО"}],
              "formats": [{"name": "4ч"}],
              "courses": [{"name": "D1", "controls": [31]}],
              "people": [{
                "id": 1,
                "name": "Тест",
                "courses": ["D1"],
                "currentCourse": "D1",
                "gender": "мужской",
                "birth": "1990-01-01"
              }]
            }
        """.trimIndent()
        val pack = parseStartPackJson(json)
        assertEquals(SPORT_ORIENT, pack.sport)
        assertEquals(1, pack.people.size)
        assertEquals("D1", pack.people[0].currentCourse)
        assertEquals(listOf(31), pack.courses[0].controls)
    }

    @Test
    fun chipQueueFixtureKeepsPunchesAndBib() {
        val queue = parseChipQueueJson(fixture("orient/chip-queue.json"))
        assertEquals(1, queue.items.size)
        val item = queue.items[0]
        assertEquals("11111111-2222-3333-4444-555555555555", item.id)
        assertEquals(8, item.logicalId)
        assertEquals("D1", item.courseName)
        assertEquals("Иванов Иван", item.name)
        assertEquals(
            listOf(241, 31, 32, 33, 240),
            item.punches.map { it.cp },
        )
        assertEquals("10:00:00", item.punches.first().time)
        assertEquals("10:40:00", item.punches.last().time)
    }

    @Test
    fun fixtureCourseIsCompleteForOrientScoring() {
        val pack = parseStartPackJson(fixture("orient/start-pack.json"))
        val queue = parseChipQueueJson(fixture("orient/chip-queue.json"))
        val item = queue.items[0]
        val course = pack.courses.first { it.name == item.courseName }
        val calc = calculateOrientResult(
            item.punches.map { OrientMark(it.cp, parseDaySeconds(it.time) ?: 0) },
            OrientSettings(CP_START, CP_FINISH, 120),
            item.courseName,
            mapOf(courseKey(course.name) to course.controls),
            emptySet(),
            emptyList(),
            emptyMap(),
        )
        assertEquals(STATUS_OK, calc.status)
        assertEquals(3, calc.taken)
        assertTrue(calc.elapsedSeconds > 0)
    }

    private fun fixture(path: String): String =
        javaClass.classLoader.getResource(path)!!.readText()
}
