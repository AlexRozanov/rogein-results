package ru.rogein.chip.parse

/**
 * Сверка прочитанного куска с указателем чипа.
 * Указатель — номер последнего занятого блока. Отметки — блоки 5…указатель.
 * Свежевыданный чип: указатель 5 и пустой блок 5, это не дыра.
 */
object FinishReadIntegrity {
    enum class Fault {
        Short,
        Hole,
        BadTime,
    }

    data class Result(
        val faults: List<Fault>,
        val retryBlocks: List<Int>,
        val message: String,
    ) {
        val ok: Boolean get() = faults.isEmpty()
    }

    fun check(rawBlocks: List<ByteArray>, declaredBlockCount: Int? = null): Result {
        if (rawBlocks.size < MIN_BLOCK_COUNT || SfrChipParser.stationRole(rawBlocks) != null) {
            return clean()
        }
        val dump = SfrChipParser.parse("", rawBlocks, declaredBlockCount)
        val logical = when (dump.blockOrder) {
            BlockOrder.Hid -> rawBlocks
            BlockOrder.NfcTools -> rawBlocks.map { it.reversed4() }
        }
        val pointer = dump.pointerEnd
        val last = logical.lastIndex
        val chipLast = ((declaredBlockCount ?: dump.blockCount) - 1).coerceAtLeast(last)
        val faults = ArrayList<Fault>(3)
        val retry = ArrayList<Int>()
        val lines = ArrayList<String>(3)
        if (pointer != null && pointer > last) {
            faults += Fault.Short
            val target = minOf(pointer, chipLast)
            if (target > last) {
                for (index in (last + 1)..target) retry += index
            }
            lines += "Не дошли до указателя: указатель $pointer, последний прочитанный блок $last."
        }
        val end = pointer?.takeIf { it >= 5 }?.coerceAtMost(last) ?: return result(faults, retry, lines)
        val holes = ArrayList<Int>()
        val bad = ArrayList<Int>()
        var punches = 0
        var invalid = 0
        for (index in 5..end) {
            when (decodePunchCell(logical[index])) {
                PunchCell.Empty -> holes += index
                is PunchCell.Invalid -> {
                    invalid += 1
                    bad += index
                }
                is PunchCell.Valid -> punches += 1
            }
        }
        val issuedBlank = end == 5 && punches == 0 && invalid == 0
        if (!issuedBlank && holes.isNotEmpty()) {
            faults += Fault.Hole
            retry += holes
            lines += if (holes.size == 1) {
                "Дыра: блок ${holes[0]}."
            } else {
                "Дыра: блоки ${holes.joinToString(", ")}."
            }
        }
        if (bad.isNotEmpty()) {
            faults += Fault.BadTime
            retry += bad
            lines += if (bad.size == 1) {
                "Битое время: блок ${bad[0]}."
            } else {
                "Битое время: блоки ${bad.joinToString(", ")}."
            }
        }
        return result(faults, retry, lines)
    }

    /**
     * Один повтор. Хвост дописывается только подряд: неудачный блок хвоста
     * не заполняется нулями. Дыра внутри уже прочитанного куска при неудаче остаётся как была.
     */
    fun applyRetry(
        blocks: List<ByteArray>,
        retryBlocks: List<Int>,
        read: (Int) -> ByteArray?,
    ): List<ByteArray> {
        val merged = blocks.toMutableList()
        for (index in retryBlocks.distinct().sorted()) {
            if (index > merged.size) break
            val block = read(index)
            if (block == null || block.size != BLOCK_SIZE) {
                if (index == merged.size) break
                continue
            }
            if (index == merged.size) merged += block else merged[index] = block
        }
        return merged
    }

    private fun clean() = Result(emptyList(), emptyList(), "")

    private fun result(faults: List<Fault>, retry: List<Int>, lines: List<String>) = Result(
        faults = faults,
        retryBlocks = retry.distinct().sorted(),
        message = lines.joinToString("\n"),
    )
}
