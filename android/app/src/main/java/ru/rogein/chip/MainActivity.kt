package ru.rogein.chip

import android.Manifest
import android.content.ClipData
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioManager
import android.media.ToneGenerator
import android.nfc.NfcAdapter
import android.nfc.Tag
import android.nfc.tech.MifareUltralight
import android.nfc.tech.NfcV
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.Color
import androidx.core.content.getSystemService
import androidx.core.os.bundleOf
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import ru.rogein.chip.nfc.Iso15693MemoryReader
import ru.rogein.chip.nfc.NtagUltralightReader
import ru.rogein.chip.nfc.formatUid
import ru.rogein.chip.parse.BlockOrder
import ru.rogein.chip.parse.Punch
import ru.rogein.chip.parse.SfrChipMemory
import ru.rogein.chip.parse.StationActiveSpeed
import ru.rogein.chip.parse.StationCommand
import ru.rogein.chip.parse.field.FieldSyncMode
import ru.rogein.chip.parse.field.FieldSyncRole
import ru.rogein.chip.queue.ChipQueueRepository
import ru.rogein.chip.ui.ChipFeedback
import ru.rogein.chip.ui.ChipIo
import ru.rogein.chip.ui.ChipQueueViewModel
import ru.rogein.chip.ui.ChipMode
import ru.rogein.chip.ui.ChipScreen
import ru.rogein.chip.ui.CsvImportKind
import ru.rogein.chip.ui.CsvPicker
import ru.rogein.chip.ui.CsvShare
import java.io.File
import java.time.LocalTime
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

class MainActivity : ComponentActivity() {
    private val repository by lazy { ChipQueueRepository.create(this) }
    private val viewModel: ChipQueueViewModel by viewModels {
        ChipQueueViewModel.factory(repository)
    }
    private var nfcAdapter: NfcAdapter? = null
    private val reader = Iso15693MemoryReader()
    private val ntagReader = NtagUltralightReader()
    private val nfcLock = Any()
    private val io = Executors.newSingleThreadExecutor()
    private val handler = Handler(Looper.getMainLooper())
    private val reading = AtomicBoolean(false)
    @Volatile
    private var sessionTag: Tag? = null
    private var misses = 0
    private var pendingCsvKind: CsvImportKind? = null
    private val requestNotifications = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { /* FGS works even if denied; notification may be hidden */ }

    private val openCsv = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val kind = pendingCsvKind ?: return@registerForActivityResult
        pendingCsvKind = null
        if (uri == null) return@registerForActivityResult
        io.execute {
            val text = try {
                val bytes = contentResolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: error("empty")
                if (kind == CsvImportKind.Protocol && ru.rogein.chip.parse.StartProtocolXlsx.looksLike(bytes)) {
                    ru.rogein.chip.parse.StartProtocolXlsx.toProtocolCsv(bytes)
                } else {
                    bytes.toString(Charsets.UTF_8)
                }
            } catch (e: Exception) {
                runOnUiThread {
                    viewModel.importCsvText(kind, null, e.message)
                }
                return@execute
            }
            runOnUiThread { viewModel.importCsvText(kind, text) }
        }
    }
    private val csvPicker = object : CsvPicker {
        override fun pick(kind: CsvImportKind) {
            pendingCsvKind = kind
            openCsv.launch(arrayOf("text/*", "text/csv", "text/comma-separated-values", "*/*"))
        }
    }
    private val csvShare = object : CsvShare {
        override fun share(files: List<Pair<String, String>>) {
            if (files.isEmpty()) return
            val dir = File(cacheDir, "export").apply {
                mkdirs()
                listFiles()?.forEach { it.delete() }
            }
            val uris = ArrayList<android.net.Uri>(files.size)
            for ((name, content) in files) {
                val file = File(dir, name)
                file.writeText(content, Charsets.UTF_8)
                uris += FileProvider.getUriForFile(
                    this@MainActivity,
                    "${packageName}.files",
                    file,
                )
            }
            val intent = if (uris.size == 1) {
                Intent(Intent.ACTION_SEND).apply {
                    type = "text/csv"
                    putExtra(Intent.EXTRA_STREAM, uris[0])
                    clipData = ClipData.newRawUri(files[0].first, uris[0])
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
            } else {
                Intent(Intent.ACTION_SEND_MULTIPLE).apply {
                    type = "text/csv"
                    putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
                    val clip = ClipData.newRawUri(files[0].first, uris[0])
                    for (i in 1 until uris.size) {
                        clip.addItem(ClipData.Item(uris[i]))
                    }
                    clipData = clip
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
            }
            startActivity(Intent.createChooser(intent, "Экспорт CSV"))
        }
    }

    private val presenceTick = object : Runnable {
        override fun run() {
            val tag = sessionTag ?: return
            if (viewModel.busy.value) {
                handler.postDelayed(this, PRESENCE_MS)
                return
            }
            io.execute {
                val present = synchronized(nfcLock) {
                    if (sessionTag !== tag) return@execute
                    probeChip(tag)
                }
                handler.post {
                    if (sessionTag !== tag) return@post
                    if (present) {
                        misses = 0
                    } else {
                        misses += 1
                    }
                    if (misses >= 2) {
                        dropChip()
                        viewModel.onChipGone()
                    } else {
                        handler.postDelayed(this, PRESENCE_MS)
                    }
                }
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        nfcAdapter = NfcAdapter.getDefaultAdapter(this)
        viewModel.attach(object : ChipIo {
            override fun clearMarks(order: BlockOrder, pointerEnd: Int?, blockCount: Int) {
                val tag = sessionTag ?: error("Чип убран")
                val now = LocalTime.now()
                val plan = SfrChipMemory.clearPlan(pointerEnd, now.hour, now.minute, now.second, blockCount)
                runOnUiThread { viewModel.reportProgress("Очистка отметок 0/${plan.size}") }
                write(tag, order, plan) { done, total ->
                    runOnUiThread { viewModel.reportProgress("Очистка отметок $done/$total") }
                }
            }

            override fun writeLogicalId(order: BlockOrder, id: Int) {
                val tag = sessionTag ?: error("Чип убран")
                runOnUiThread { viewModel.reportProgress("Запись номера $id…") }
                write(tag, order, listOf(3 to SfrChipMemory.logicalIdBlock(id))) { _, _ ->
                    runOnUiThread { viewModel.reportProgress("Запись номера $id…") }
                }
            }

            override fun issue(order: BlockOrder, id: Int, pointerEnd: Int?, blockCount: Int) {
                val tag = sessionTag ?: error("Чип убран")
                val now = LocalTime.now()
                val plan = SfrChipMemory.issuePlan(
                    id,
                    pointerEnd,
                    now.hour,
                    now.minute,
                    now.second,
                    blockCount,
                )
                val wipeTotal = (plan.size - 2).coerceAtLeast(0)
                runOnUiThread {
                    viewModel.reportProgress("Выдача № $id: указатель")
                }
                write(tag, order, plan) { done, _ ->
                    val text = when (done) {
                        1 -> "Выдача № $id: указатель"
                        2 -> "Выдача № $id: запись номера"
                        else -> "Выдача № $id: очистка отметок ${done - 2}/$wipeTotal"
                    }
                    runOnUiThread { viewModel.reportProgress(text) }
                }
            }

            override fun writeTestCourse(
                order: BlockOrder,
                id: Int,
                punches: List<Punch>,
                pointerEnd: Int?,
                blockCount: Int,
            ) {
                val tag = sessionTag ?: error("Чип убран")
                val now = LocalTime.now()
                val plan = SfrChipMemory.writeCoursePlan(
                    id,
                    punches,
                    pointerEnd,
                    now.hour,
                    now.minute,
                    now.second,
                    blockCount,
                )
                write(tag, order, plan) { done, total ->
                    runOnUiThread { viewModel.reportProgress("Запись прохождения $done/$total") }
                }
            }

            override fun writeSportiduinoTestCourse(pages: List<Pair<Int, ByteArray>>) {
                val tag = sessionTag ?: error("Чип убран")
                try {
                    synchronized(nfcLock) {
                        ntagReader.writePages(tag, pages) { done, total ->
                            runOnUiThread { viewModel.reportProgress("Запись $done/$total") }
                        }
                    }
                } catch (e: Exception) {
                    dropChip()
                    throw e
                }
            }

            override fun readAllBlocks(): Pair<String, List<ByteArray>> {
                val tag = sessionTag ?: error("Чип убран")
                return try {
                    synchronized(nfcLock) {
                        if (MifareUltralight.get(tag) != null && NfcV.get(tag) == null) {
                            error("Это чип Sportiduino. Нажмите «Считать дамп» ещё раз, не убирая чип.")
                        }
                        formatUid(tag.id) to reader.readAllBlocks(tag)
                    }
                } catch (e: Exception) {
                    dropChip()
                    throw e
                }
            }

            override fun readAllSportiduinoPages(): Pair<String, List<ByteArray>> {
                val tag = sessionTag ?: error("Чип убран")
                return try {
                    synchronized(nfcLock) {
                        formatUid(tag.id) to ntagReader.readAll(tag).pages
                    }
                } catch (e: Exception) {
                    dropChip()
                    throw e
                }
            }

            override fun writeStationProgram(
                order: BlockOrder,
                command: StationCommand,
                controlNumber: Int?,
                oldPointerEnd: Int?,
                blockCount: Int,
                clock: LocalTime,
                activeSpeed: StationActiveSpeed,
            ) {
                val tag = sessionTag ?: error("Чип убран")
                val plan = SfrChipMemory.stationProgramPlan(
                    command,
                    clock.hour,
                    clock.minute,
                    clock.second,
                    oldPointerEnd,
                    blockCount,
                    controlNumber,
                    activeSpeed = activeSpeed,
                )
                write(tag, order, plan) { done, total ->
                    runOnUiThread { viewModel.reportProgress("Запись станции $done/$total") }
                }
            }
        })
        viewModel.attachFeedback(object : ChipFeedback {
            override fun signalSuccess() {
                runOnUiThread { announceDone(ok = true) }
            }

            override fun signalError() {
                runOnUiThread { announceDone(ok = false) }
            }
        })
        if (nfcAdapter == null) {
            viewModel.setNfcUnavailable()
        }
        setContent {
            MaterialTheme(
                colorScheme = lightColorScheme(
                    primary = Color(0xFF1B4D3E),
                    background = Color(0xFFF4F1EA),
                ),
            ) {
                val syncState by viewModel.fieldSyncState.collectAsStateWithLifecycle()
                val hostAlive = syncState.running &&
                    syncState.mode == FieldSyncMode.LAN &&
                    syncState.role == FieldSyncRole.HOST
                LaunchedEffect(hostAlive) {
                    if (hostAlive) {
                        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                        ensureNotificationPermission()
                    } else {
                        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                    }
                }
                ChipScreen(viewModel, csvPicker, csvShare)
            }
        }
    }

    private fun ensureNotificationPermission() {
        if (Build.VERSION.SDK_INT < 33) return
        val granted = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.POST_NOTIFICATIONS,
        ) == PackageManager.PERMISSION_GRANTED
        if (!granted) {
            requestNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleNfcIntent(intent)
    }

    private val packTick = object : Runnable {
        override fun run() {
            viewModel.pollStartList()
            handler.postDelayed(this, PACK_MS)
        }
    }

    override fun onResume() {
        super.onResume()
        viewModel.reloadStartList(force = false)
        handler.postDelayed(packTick, PACK_MS)
        nfcAdapter?.enableReaderMode(
            this,
            ::onTag,
            NfcAdapter.FLAG_READER_NFC_A or NfcAdapter.FLAG_READER_NFC_V or
                NfcAdapter.FLAG_READER_SKIP_NDEF_CHECK or NfcAdapter.FLAG_READER_NO_PLATFORM_SOUNDS,
            bundleOf(NfcAdapter.EXTRA_READER_PRESENCE_CHECK_DELAY to 250),
        )
    }

    override fun onPause() {
        handler.removeCallbacks(presenceTick)
        handler.removeCallbacks(packTick)
        dropChip()
        viewModel.onChipGone()
        nfcAdapter?.disableReaderMode(this)
        super.onPause()
    }

    override fun onDestroy() {
        io.shutdownNow()
        super.onDestroy()
    }

    private fun handleNfcIntent(intent: Intent?) {
        val tag = nfcTagFrom(intent) ?: return
        onTag(tag)
    }

    private fun nfcTagFrom(intent: Intent?): Tag? {
        if (intent == null) return null
        val action = intent.action
        if (
            action != NfcAdapter.ACTION_TECH_DISCOVERED &&
            action != NfcAdapter.ACTION_TAG_DISCOVERED &&
            action != NfcAdapter.ACTION_NDEF_DISCOVERED
        ) {
            return null
        }
        return if (Build.VERSION.SDK_INT >= 33) {
            intent.getParcelableExtra(NfcAdapter.EXTRA_TAG, Tag::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra(NfcAdapter.EXTRA_TAG)
        }
    }

    private fun onTag(tag: Tag) {
        if (sessionTag?.id?.contentEquals(tag.id) == true) return
        if (!reading.compareAndSet(false, true)) return
        handler.removeCallbacks(presenceTick)
        sessionTag = null
        runOnUiThread { viewModel.markReading() }
        io.execute {
            try {
                val uid = formatUid(tag.id)
                val mode = viewModel.mode.value
                val checkingCourse = viewModel.courseCheckOn.value
                val ntag = MifareUltralight.get(tag) != null && NfcV.get(tag) == null
                if (ntag) {
                    val pages = synchronized(nfcLock) { ntagReader.readFinish(tag).pages }
                    sessionTag = tag
                    misses = 0
                    runOnUiThread {
                        viewModel.onSportiduinoPages(uid, pages)
                        handler.postDelayed(presenceTick, PRESENCE_MS)
                    }
                } else {
                    val (blocks, declared) = synchronized(nfcLock) {
                        when {
                            checkingCourse || mode == ChipMode.Finish -> {
                                val read = reader.readFinish(tag)
                                read.blocks to read.blockCount
                            }
                            mode == ChipMode.Station || mode == ChipMode.Tests -> {
                                val read = reader.readHeader(tag)
                                read.blocks to read.blockCount
                            }
                            else -> reader.readAllBlocks(tag) to null
                        }
                    }
                    sessionTag = tag
                    misses = 0
                    runOnUiThread {
                        viewModel.onChipBlocks(uid, blocks, declared)
                        handler.postDelayed(presenceTick, PRESENCE_MS)
                    }
                }
            } catch (e: Exception) {
                sessionTag = null
                runOnUiThread {
                    viewModel.onReadFailed(e.message ?: "Ошибка NFC")
                }
            } finally {
                reading.set(false)
            }
        }
    }

    private fun write(
        tag: Tag,
        order: BlockOrder,
        blocks: List<Pair<Int, ByteArray>>,
        onProgress: (Int, Int) -> Unit,
    ) {
        try {
            synchronized(nfcLock) {
                reader.writeBlocks(tag, order, blocks, onProgress)
            }
        } catch (e: Exception) {
            dropChip()
            throw e
        }
    }

    private fun probeChip(tag: Tag): Boolean {
        if (NfcV.get(tag) != null) return reader.probe(tag)
        if (MifareUltralight.get(tag) != null) return ntagReader.probe(tag)
        return false
    }

    private fun dropChip() {
        sessionTag = null
        misses = 0
        handler.removeCallbacks(presenceTick)
    }

    private fun announceDone(ok: Boolean) {
        try {
            val gen = ToneGenerator(AudioManager.STREAM_MUSIC, 90)
            val tone = if (ok) ToneGenerator.TONE_PROP_ACK else ToneGenerator.TONE_PROP_NACK
            gen.startTone(tone, if (ok) 180 else 280)
            handler.postDelayed({ gen.release() }, 400)
        } catch (_: Exception) {
        }
        vibrate(if (ok) 80 else 140)
    }

    private fun vibrate(durationMs: Long) {
        val vibrator = if (android.os.Build.VERSION.SDK_INT >= 31) {
            getSystemService<VibratorManager>()?.defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            getSystemService<Vibrator>()
        }
        vibrator?.vibrate(VibrationEffect.createOneShot(durationMs, VibrationEffect.DEFAULT_AMPLITUDE))
    }

    companion object {
        private const val PRESENCE_MS = 400L
        private const val PACK_MS = 3000L
    }
}
