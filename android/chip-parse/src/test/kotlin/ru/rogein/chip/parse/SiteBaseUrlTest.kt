package ru.rogein.chip.parse

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class SiteBaseUrlTest {
    @Test
    fun acceptsDomainAndIp() {
        val domain = checkSiteBaseUrl("https://malahit-sprint.ru")
        assertTrue(domain.ok)
        assertEquals("malahit-sprint.ru", domain.host)
        assertNull(domain.error)

        val ip = checkSiteBaseUrl("http://10.0.0.5:8787/")
        assertTrue(ip.ok)
        assertEquals("10.0.0.5", ip.host)

        val v6 = checkSiteBaseUrl("https://[2001:db8::1]:443")
        assertTrue(v6.ok)
        assertEquals("2001:db8::1", v6.host)
    }

    @Test
    fun emptyIsNeutral() {
        val check = checkSiteBaseUrl("  ")
        assertFalse(check.ok)
        assertNull(check.error)
    }

    @Test
    fun rejectsSchemeGluedAsPort() {
        val doubled = checkSiteBaseUrl("https://malahit-sprint.ru:https://malahit-sprint.ru")
        assertFalse(doubled.ok)
        assertTrue(doubled.error!!.contains("дважды"))

        val port = checkSiteBaseUrl("https://malahit-sprint.ru:https:")
        assertFalse(port.ok)
        assertTrue(port.error!!.contains("https:"))
    }

    @Test
    fun rejectsPathAndMissingScheme() {
        assertTrue(checkSiteBaseUrl("malahit-sprint.ru").error!!.contains("http"))
        assertTrue(checkSiteBaseUrl("https://malahit-sprint.ru/api").error!!.contains("без пути"))
    }
}
