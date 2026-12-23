package ru.rogein.chip.nfc

import android.nfc.Tag
import android.nfc.tech.MifareUltralight
import ru.rogein.chip.parse.SPORTIDUINO_PAGE_CC
import ru.rogein.chip.parse.SPORTIDUINO_PAGE_SIZE
import ru.rogein.chip.parse.SPORTIDUINO_PAGE_START
import ru.rogein.chip.parse.SportiduinoParser

data class NtagMemoryRead(
    val pages: List<ByteArray>,
)

class NtagUltralightReader {
    fun probe(tag: Tag): Boolean {
        val nfc = MifareUltralight.get(tag) ?: return false
        return try {
            nfc.connect()
            readPages(nfc, 0).size == 4
        } catch (_: Exception) {
            false
        } finally {
            closeQuietly(nfc)
        }
    }

    fun readFinish(tag: Tag): NtagMemoryRead {
        val first = try {
            readOnce(tag)
        } catch (e: Exception) {
            try {
                readOnce(tag)
            } catch (_: Exception) {
                throw e
            }
        }
        return first
    }

    private fun readOnce(tag: Tag): NtagMemoryRead {
        val nfc = MifareUltralight.get(tag) ?: error("Метка не NTAG (Mifare Ultralight)")
        nfc.connect()
        try {
            val pages = ArrayList<ByteArray>()
            var page = 0
            var lastUser = 225
            while (page <= lastUser) {
                val chunk = try {
                    readPages(nfc, page)
                } catch (e: Exception) {
                    if (pages.size > SPORTIDUINO_PAGE_START) break
                    throw e
                }
                for (item in chunk) {
                    if (pages.size > lastUser) break
                    pages += item
                }
                if (pages.size > SPORTIDUINO_PAGE_CC) {
                    lastUser = SportiduinoParser.lastUserPage(pages)
                }
                if (pages.size > SPORTIDUINO_PAGE_START &&
                    pages.drop(SPORTIDUINO_PAGE_START).any { raw -> raw.all { it == 0.toByte() } }
                ) {
                    break
                }
                page += 4
            }
            if (pages.size <= SPORTIDUINO_PAGE_START) {
                error("чип вернул слишком мало страниц: ${pages.size}")
            }
            return NtagMemoryRead(pages)
        } finally {
            closeQuietly(nfc)
        }
    }

    private fun readPages(nfc: MifareUltralight, page: Int): List<ByteArray> {
        val raw = nfc.transceive(byteArrayOf(0x30, page.toByte()))
        if (raw.size < 16) error("короткий ответ NTAG: ${raw.size}")
        return List(4) { index ->
            raw.copyOfRange(index * SPORTIDUINO_PAGE_SIZE, (index + 1) * SPORTIDUINO_PAGE_SIZE)
        }
    }

    private fun closeQuietly(nfc: MifareUltralight) {
        try {
            nfc.close()
        } catch (_: Exception) {
        }
    }
}
