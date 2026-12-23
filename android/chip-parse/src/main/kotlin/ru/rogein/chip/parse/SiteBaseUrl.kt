package ru.rogein.chip.parse

/**
 * Адрес сайта для публикации: только корень `http(s)://` с доменом или IP.
 * Порт, если указан, обязан быть числом — иначе Android сообщает `invalid port`.
 */
data class SiteBaseCheck(
    val host: String? = null,
    val error: String? = null,
) {
    val ok: Boolean get() = host != null
}

fun checkSiteBaseUrl(raw: String): SiteBaseCheck {
    val value = raw.trim()
    if (value.isEmpty()) return SiteBaseCheck()
    if (value.any { it.isWhitespace() || it == '\\' }) {
        return fail("В адресе не должно быть пробелов")
    }
    val schemeSep = value.indexOf("://")
    if (schemeSep <= 0) {
        return fail("Адрес должен начинаться с http:// или https://")
    }
    val scheme = value.substring(0, schemeSep).lowercase()
    if (scheme != "http" && scheme != "https") {
        return fail("Допустимы только http и https")
    }
    var rest = value.substring(schemeSep + 3)
    if (rest.contains("://")) {
        return fail("Схема указана дважды. Оставьте один адрес, например https://malahit-sprint.ru")
    }
    if (rest.isEmpty()) return fail("Не указан домен или IP")
    if ('@' in rest) return fail("Логин и пароль в адресе не поддерживаются")
    rest = rest.trimEnd('/')
    if (rest.any { it == '/' || it == '?' || it == '#' }) {
        return fail("Нужен только адрес сайта, без пути и параметров")
    }

    val host: String
    val port: String?
    if (rest.startsWith("[")) {
        val end = rest.indexOf(']')
        if (end <= 1) return fail("IPv6 укажите в квадратных скобках: [2001:db8::1]")
        host = rest.substring(1, end)
        val after = rest.substring(end + 1)
        if (after.isEmpty()) {
            port = null
        } else if (!after.startsWith(":") || after == ":") {
            return fail("После IPv6 порт пишется так: [2001:db8::1]:443")
        } else {
            port = after.substring(1)
        }
        if (!isIpv6Host(host)) return fail("Некорректный IPv6")
    } else {
        val colon = rest.lastIndexOf(':')
        if (colon >= 0) {
            host = rest.substring(0, colon)
            port = rest.substring(colon + 1)
        } else {
            host = rest
            port = null
        }
    }
    if (port != null) {
        val number = port.toIntOrNull()
        if (number == null || number !in 1..65535) {
            return fail("Порт должен быть числом от 1 до 65535, сейчас «$port»")
        }
    }
    if (host.isEmpty()) return fail("Не указан домен или IP")
    if (!isIpv4Host(host) && !isIpv6Host(host) && !isDomainHost(host)) {
        return fail("Нужен домен (example.com) или IP-адрес")
    }
    return SiteBaseCheck(host = host)
}

private fun fail(message: String) = SiteBaseCheck(error = message)

private fun isIpv4Host(host: String): Boolean {
    val parts = host.split('.')
    if (parts.size != 4) return false
    return parts.all { part ->
        part.isNotEmpty() && part.all { it.isDigit() } && part.toInt() in 0..255
    }
}

private fun isIpv6Host(host: String): Boolean {
    if (host.isEmpty() || host.length > 39 + 15) return false
    if (host.count { it == ':' } !in 2..7) return false
    val halves = host.split("::", limit = 2)
    if (halves.size > 2) return false
    val groups = halves.flatMap { half ->
        if (half.isEmpty()) emptyList() else half.split(':')
    }
    if (groups.any { it.length !in 1..4 || it.any { ch -> ch !in "0123456789abcdefABCDEF" } }) {
        return false
    }
    val compressed = halves.size == 2
    return if (compressed) groups.size < 8 else groups.size == 8
}

private fun isDomainHost(host: String): Boolean {
    if (host.equals("localhost", ignoreCase = true)) return true
    if (host.length > 253 || host.startsWith(".") || host.endsWith(".")) return false
    val labels = host.split('.')
    if (labels.size < 2) return false
    if (labels.any { !isDomainLabel(it) }) return false
    val tld = labels.last()
    return tld.length >= 2 && tld.any { it.isLetter() }
}

private fun isDomainLabel(label: String): Boolean {
    if (label.length !in 1..63) return false
    if (label.first() == '-' || label.last() == '-') return false
    return label.all { it.isLetterOrDigit() || it == '-' }
}
