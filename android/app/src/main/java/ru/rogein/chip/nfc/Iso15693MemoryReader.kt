package ru.rogein.chip.nfc

import android.nfc.Tag
import android.nfc.tech.NfcV
import ru.rogein.chip.parse.BLOCK_COUNT
import ru.rogein.chip.parse.BLOCK_SIZE
import ru.rogein.chip.parse.BlockOrder
import ru.rogein.chip.parse.FinishReadIntegrity
import ru.rogein.chip.parse.MIN_BLOCK_COUNT
import ru.rogein.chip.parse.SfrChipMemory
import ru.rogein.chip.parse.SfrChipParser

data class ChipMemoryRead(
    val blocks: List<ByteArray>,
    val blockCount: Int,
)

class Iso15693MemoryReader {
    fun probe(tag: Tag): Boolean {
        val nfc = NfcV.get(tag) ?: return false
        return try {
            nfc.connect()
            readBlock(nfc, tag.id, 0).size == BLOCK_SIZE
        } catch (_: Exception) {
            false
        } finally {
            closeQuietly(nfc)
        }
    }

    fun writeBlocks(
        tag: Tag,
        order: BlockOrder,
        blocks: List<Pair<Int, ByteArray>>,
        onProgress: (done: Int, total: Int) -> Unit = { _, _ -> },
    ) {
        val nfc = NfcV.get(tag) ?: error("Метка не ISO 15693 (NfcV)")
        nfc.connect()
        try {
            blocks.forEachIndexed { index, (block, logical) ->
                val wire = SfrChipMemory.toWire(logical, order)
                writeBlockVerified(nfc, tag.id, block, wire)
                onProgress(index + 1, blocks.size)
            }
        } finally {
            closeQuietly(nfc)
        }
    }

    fun readAllBlocks(tag: Tag): List<ByteArray> = readConnected(tag) { nfc, uid, _ ->
        val limit = queryLimit(nfc, uid)
        val blocks = ArrayList<ByteArray>(limit)
        for (block in 0 until limit) {
            try {
                blocks += readBlock(nfc, uid, block)
            } catch (e: Exception) {
                if (blocks.size >= MIN_BLOCK_COUNT) break
                throw e
            }
        }
        if (blocks.size < MIN_BLOCK_COUNT) {
            error("чип вернул слишком мало блоков: ${blocks.size}")
        }
        ChipMemoryRead(blocks, limit)
    }.blocks

    /** Блоки 3 и 4, затем 5…max(end HID, end NFC Tools). Размер чипа — из Get System Information. */
    fun readFinish(tag: Tag): ChipMemoryRead = readConnected(tag) { nfc, uid, declared ->
        val first = try {
            readFinishOnce(nfc, uid, declared)
        } catch (e: Exception) {
            try {
                readFinishOnce(nfc, uid, declared)
            } catch (_: Exception) {
                throw e
            }
        }
        val check = FinishReadIntegrity.check(first.blocks, first.blockCount)
        if (check.retryBlocks.isEmpty()) return@readConnected first
        val merged = FinishReadIntegrity.applyRetry(first.blocks, check.retryBlocks) { index ->
            try {
                readBlock(nfc, uid, index)
            } catch (_: Exception) {
                null
            }
        }
        ChipMemoryRead(merged, declared)
    }

    private fun readFinishOnce(nfc: NfcV, uid: ByteArray, declared: Int): ChipMemoryRead {
        var b3 = readBlock(nfc, uid, 3)
        if (SfrChipParser.missingLogicalId(b3)) {
            try {
                b3 = readBlock(nfc, uid, 3)
            } catch (_: Exception) {
            }
        }
        val b4 = readBlock(nfc, uid, 4)
        val end = maxOf(SfrChipParser.maxPointerCandidate(b4, declared), 6)
            .coerceAtMost((declared - 1).coerceAtLeast(4))
        val size = maxOf(end + 1, MIN_BLOCK_COUNT)
        val blocks = MutableList(size) { ByteArray(BLOCK_SIZE) }
        blocks[3] = b3
        blocks[4] = b4
        var lastOk = 4
        for (i in 5..end) {
            try {
                blocks[i] = readBlock(nfc, uid, i)
                lastOk = i
            } catch (e: Exception) {
                if (lastOk < MIN_BLOCK_COUNT - 1) throw e
                break
            }
        }
        val ready = if (lastOk + 1 < blocks.size) blocks.take(lastOk + 1) else blocks
        return ChipMemoryRead(ready, declared)
    }

    fun readHeader(tag: Tag): ChipMemoryRead = readConnected(tag) { nfc, uid, declared ->
        val blocks = MutableList(MIN_BLOCK_COUNT) { ByteArray(BLOCK_SIZE) }
        blocks[3] = readBlock(nfc, uid, 3)
        blocks[4] = readBlock(nfc, uid, 4)
        for (index in 5..6) {
            try {
                blocks += readBlock(nfc, uid, index)
            } catch (_: Exception) {
                break
            }
        }
        ChipMemoryRead(blocks, declared)
    }

    private fun queryLimit(nfc: NfcV, uid: ByteArray): Int =
        queryBlockCount(nfc, uid)?.coerceIn(MIN_BLOCK_COUNT, BLOCK_COUNT) ?: BLOCK_COUNT

    private fun readConnected(
        tag: Tag,
        body: (NfcV, ByteArray, Int) -> ChipMemoryRead,
    ): ChipMemoryRead {
        val nfc = NfcV.get(tag) ?: error("Метка не ISO 15693 (NfcV)")
        nfc.connect()
        try {
            val uid = tag.id
            return body(nfc, uid, queryLimit(nfc, uid))
        } finally {
            closeQuietly(nfc)
        }
    }

    private fun writeBlockVerified(nfc: NfcV, uid: ByteArray, block: Int, wire: ByteArray) {
        writeBlock(nfc, uid, block, wire)
        if (readBlock(nfc, uid, block).contentEquals(wire)) return
        writeBlock(nfc, uid, block, wire)
        if (!readBlock(nfc, uid, block).contentEquals(wire)) {
            error("Блок $block записался неверно")
        }
    }

    private fun writeBlock(nfc: NfcV, uid: ByteArray, block: Int, data: ByteArray) {
        val commands = listOf(
            addressedWrite(0x22, uid, block, data),
            addressedWrite(0x20, uid, block, data),
            addressedWrite(0x62, uid, block, data),
            addressedWrite(0x60, uid, block, data),
            unaddressedWrite(0x02, block, data),
            unaddressedWrite(0x00, block, data),
            unaddressedWrite(0x42, block, data),
            unaddressedWrite(0x40, block, data),
        )
        var lastError: Exception? = null
        for (cmd in commands) {
            try {
                val resp = nfc.transceive(cmd)
                if (resp.isNotEmpty() && (resp[0].toInt() and 0x01) == 0) return
            } catch (e: Exception) {
                lastError = e
            }
        }
        throw lastError ?: IllegalStateException("блок $block не записан")
    }

    private fun readBlock(nfc: NfcV, uid: ByteArray, block: Int): ByteArray {
        val commands = listOf(
            addressed(0x22, uid, block),
            addressed(0x20, uid, block),
            unaddressed(0x02, block),
            unaddressed(0x00, block),
        )
        var lastError: Exception? = null
        for (cmd in commands) {
            try {
                val resp = nfc.transceive(cmd)
                extractBlock(resp)?.let { return it }
            } catch (e: Exception) {
                lastError = e
            }
        }
        throw lastError ?: IllegalStateException("блок $block не прочитан")
    }

    private fun addressed(flags: Int, uid: ByteArray, block: Int): ByteArray {
        val cmd = ByteArray(3 + uid.size)
        cmd[0] = flags.toByte()
        cmd[1] = 0x20
        System.arraycopy(uid, 0, cmd, 2, uid.size)
        cmd[cmd.lastIndex] = block.toByte()
        return cmd
    }

    private fun unaddressed(flags: Int, block: Int): ByteArray =
        byteArrayOf(flags.toByte(), 0x20, block.toByte())

    private fun queryBlockCount(nfc: NfcV, uid: ByteArray): Int? {
        val commands = listOf(
            addressedGetSysInfo(0x22, uid),
            addressedGetSysInfo(0x20, uid),
            unaddressedGetSysInfo(0x02),
            unaddressedGetSysInfo(0x00),
        )
        for (cmd in commands) {
            try {
                parseBlockCount(nfc.transceive(cmd))?.let { return it }
            } catch (_: Exception) {
            }
        }
        return null
    }

    private fun addressedGetSysInfo(flags: Int, uid: ByteArray): ByteArray {
        val cmd = ByteArray(2 + uid.size)
        cmd[0] = flags.toByte()
        cmd[1] = 0x2B
        System.arraycopy(uid, 0, cmd, 2, uid.size)
        return cmd
    }

    private fun unaddressedGetSysInfo(flags: Int): ByteArray =
        byteArrayOf(flags.toByte(), 0x2B)

    /**
     * ISO 15693 Get System Information: info flags, then optional DSFID/AFI/memory size.
     * Memory size: число блоков − 1 и размер блока − 1.
     */
    internal fun parseBlockCount(resp: ByteArray): Int? {
        if (resp.isEmpty() || (resp[0].toInt() and 0x01) != 0) return null
        var i = 1
        if (i >= resp.size) return null
        val info = resp[i].toInt() and 0xFF
        i += 1
        // ISO 15693: после info flags всегда UID (8 байт), затем DSFID/AFI/memory size.
        if (i + 8 <= resp.size) {
            i += 8
        }
        if ((info and 0x01) != 0) i += 1
        if ((info and 0x02) != 0) i += 1
        if ((info and 0x04) != 0) {
            return memorySizeToBlockCount(resp, i)
        }
        return memorySizeToBlockCount(resp, i)
    }

    private fun memorySizeToBlockCount(resp: ByteArray, offset: Int): Int? {
        if (offset + 1 >= resp.size) return null
        val blocksMinus1 = resp[offset].toInt() and 0xFF
        val blockSizeMinus1 = resp[offset + 1].toInt() and 0x1F
        if (blockSizeMinus1 + 1 != BLOCK_SIZE) return null
        val count = blocksMinus1 + 1
        if (count < MIN_BLOCK_COUNT) return null
        return count.coerceAtMost(BLOCK_COUNT)
    }

    private fun addressedWrite(flags: Int, uid: ByteArray, block: Int, data: ByteArray): ByteArray {
        val cmd = ByteArray(3 + uid.size + data.size)
        cmd[0] = flags.toByte()
        cmd[1] = 0x21
        System.arraycopy(uid, 0, cmd, 2, uid.size)
        cmd[2 + uid.size] = block.toByte()
        System.arraycopy(data, 0, cmd, 3 + uid.size, data.size)
        return cmd
    }

    private fun unaddressedWrite(flags: Int, block: Int, data: ByteArray): ByteArray {
        val cmd = ByteArray(3 + data.size)
        cmd[0] = flags.toByte()
        cmd[1] = 0x21
        cmd[2] = block.toByte()
        System.arraycopy(data, 0, cmd, 3, data.size)
        return cmd
    }

    private fun closeQuietly(nfc: NfcV) {
        try {
            nfc.close()
        } catch (_: Exception) {
        }
    }

    private fun extractBlock(resp: ByteArray): ByteArray? {
        if (resp.isEmpty()) return null
        if ((resp[0].toInt() and 0x01) != 0) return null
        return when {
            resp.size >= 5 -> resp.copyOfRange(1, 1 + BLOCK_SIZE)
            resp.size == BLOCK_SIZE -> resp
            else -> null
        }
    }
}

fun formatUid(id: ByteArray): String =
    id.joinToString(":") { "%02X".format(it.toInt() and 0xFF) }
