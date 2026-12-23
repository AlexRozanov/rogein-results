package ru.rogein.chip.parse

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class PunchingSystemTest {
    @Test
    fun missingAndUnknownStaySfr() {
        assertEquals(PUNCH_SFR, normalizePunchingSystem(null))
        assertEquals(PUNCH_SFR, normalizePunchingSystem(""))
        assertEquals(PUNCH_SFR, normalizePunchingSystem("SFR"))
        assertEquals(PUNCH_SPORTIDUINO, normalizePunchingSystem("Sportiduino"))
        assertTrue(isSfrPunching(null))
        assertFalse(isSportiduinoPunching("sfr"))
    }

    @Test
    fun defaultsFollowTheSystem() {
        assertEquals(241, defaultStartCp(PUNCH_SFR))
        assertEquals(240, defaultFinishCp(PUNCH_SFR))
        assertEquals(240, defaultStartCp(PUNCH_SPORTIDUINO))
        assertEquals(245, defaultFinishCp(PUNCH_SPORTIDUINO))
    }

    @Test
    fun switchReplacesOnlyFactoryStations() {
        assertEquals(
            240 to 245,
            stationsAfterSystemChange(PUNCH_SFR, PUNCH_SPORTIDUINO, 241, 240),
        )
        assertEquals(
            241 to 240,
            stationsAfterSystemChange(PUNCH_SPORTIDUINO, PUNCH_SFR, 240, 245),
        )
        assertEquals(
            31 to 32,
            stationsAfterSystemChange(PUNCH_SFR, PUNCH_SPORTIDUINO, 31, 32),
        )
        assertEquals(
            241 to 240,
            stationsAfterSystemChange(PUNCH_SFR, PUNCH_SFR, 241, 240),
        )
    }
}
