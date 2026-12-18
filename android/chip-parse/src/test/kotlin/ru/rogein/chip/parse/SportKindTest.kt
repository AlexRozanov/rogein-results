package ru.rogein.chip.parse

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class SportKindTest {
    @Test
    fun normalizeKeepsMarking() {
        assertEquals(SPORT_MARKING, normalizeSportKind("marking"))
        assertEquals(SPORT_MARKING, normalizeSportKind("Маркировка"))
        assertEquals(SPORT_ORIENT, normalizeSportKind("orient"))
        assertEquals(SPORT_ROGAINE, normalizeSportKind("rogaine"))
        assertEquals(SPORT_ORIENT, normalizeSportKind(""))
    }

    @Test
    fun markingSharesCoursePackWithOrient() {
        assertTrue(sameCoursePack(SPORT_MARKING, SPORT_ORIENT))
        assertTrue(sameCoursePack(SPORT_ORIENT, SPORT_MARKING))
        assertFalse(sameCoursePack(SPORT_MARKING, SPORT_ROGAINE))
        assertTrue(isCourseOrder(SPORT_MARKING))
        assertFalse(isRogaine(SPORT_MARKING))
        assertEquals("Маркировка", sportKindLabel(SPORT_MARKING))
    }
}
