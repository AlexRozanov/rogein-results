package ru.rogein.chip.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import ru.rogein.chip.event.buildEventSlug
import ru.rogein.chip.field.FieldDeviceStore
import ru.rogein.chip.parse.field.FieldSyncMode
import ru.rogein.chip.parse.BLOCK_COUNT
import ru.rogein.chip.parse.BlockOrder
import ru.rogein.chip.parse.CP_CLEAR
import ru.rogein.chip.parse.CP_FINISH
import ru.rogein.chip.parse.CP_START
import ru.rogein.chip.parse.ChipCellLog
import ru.rogein.chip.parse.FinishReadIntegrity
import ru.rogein.chip.parse.ChipDump
import ru.rogein.chip.parse.ChipMemoryLog
import ru.rogein.chip.parse.CourseOrderMismatchException
import ru.rogein.chip.parse.CsvExport
import ru.rogein.chip.parse.RogaineResultCsvRow
import ru.rogein.chip.parse.IssueUidConflict
import ru.rogein.chip.parse.IssuedChipRef
import ru.rogein.chip.parse.MAX_CHIP_NUMBER
import ru.rogein.chip.parse.MAX_LOGICAL_ID
import ru.rogein.chip.parse.isSportiduinoPunching
import ru.rogein.chip.parse.SPORTIDUINO_CP_CHECK
import ru.rogein.chip.parse.SPORTIDUINO_CP_CLEAR
import ru.rogein.chip.parse.SPORTIDUINO_CP_FINISH
import ru.rogein.chip.parse.SPORTIDUINO_CP_START
import ru.rogein.chip.parse.SPORTIDUINO_PAGE_INIT
import ru.rogein.chip.parse.SportiduinoDump
import ru.rogein.chip.parse.SportiduinoMemory
import ru.rogein.chip.parse.SportiduinoParser
import ru.rogein.chip.parse.nextAfterMaxLogicalId
import ru.rogein.chip.parse.resolvedChipNumber
import ru.rogein.chip.parse.classifyIssueUid
import ru.rogein.chip.parse.finishNeedsIdentityPrompt
import ru.rogein.chip.parse.issuedCourseUpdate
import ru.rogein.chip.parse.normalizeChipUid
import ru.rogein.chip.parse.ROGAINE_REMOVE_POINTS
import ru.rogein.chip.parse.isRogaine
import ru.rogein.chip.parse.Punch
import ru.rogein.chip.parse.StationActiveSpeed
import ru.rogein.chip.parse.StationCommand
import ru.rogein.chip.parse.SfrChipParser
import ru.rogein.chip.parse.StationCheckReport
import ru.rogein.chip.parse.StationCourseCheck
import ru.rogein.chip.parse.TestCoursePlan
import ru.rogein.chip.parse.ReceiptMark
import ru.rogein.chip.parse.ReceiptText
import ru.rogein.chip.parse.SplitReceipt
import ru.rogein.chip.parse.applyAddedCps
import ru.rogein.chip.parse.marksWithAddedStart
import ru.rogein.chip.parse.courseKey
import ru.rogein.chip.parse.displayBirthDate
import ru.rogein.chip.parse.filterCourseCps
import ru.rogein.chip.parse.filterCourseWithOrder
import ru.rogein.chip.parse.resolveMapMetersPerUnit
import ru.rogein.chip.parse.personGenderChoice
import ru.rogein.chip.parse.storedBirthDate
import ru.rogein.chip.parse.storedPersonGender
import ru.rogein.chip.parse.formatElapsed
import ru.rogein.chip.parse.parseDaySeconds
import ru.rogein.chip.parse.resultStatusLine
import ru.rogein.chip.parse.orientPunchWindow
import ru.rogein.chip.printer.BondedPrinter
import ru.rogein.chip.queue.ChipQueueRepository
import ru.rogein.chip.queue.CorrectionEntity
import ru.rogein.chip.queue.EnqueueResult
import ru.rogein.chip.queue.FinishCsvImportPreview
import ru.rogein.chip.queue.EventSettings
import ru.rogein.chip.queue.ISSUE_MODE_FROST
import ru.rogein.chip.queue.ISSUE_MODE_NORMAL
import ru.rogein.chip.queue.EventStore
import ru.rogein.chip.queue.ExclusionEntity
import ru.rogein.chip.queue.QueuedChipEntity
import ru.rogein.chip.queue.ScoredResult
import ru.rogein.chip.queue.UpcomingSiteStart
import ru.rogein.chip.startlist.StartCourse
import ru.rogein.chip.startlist.StartPerson
import java.time.Instant
import java.time.LocalTime
import java.time.ZoneId

enum class ChipMode { Issue, Finish, Station, Tests }

enum class StationProgram(val command: StationCommand?, val title: String) {
    Control(StationCommand.Control, "КП"),
    Start(StationCommand.Start, "старт"),
    Finish(StationCommand.Finish, "финиш"),
    Clear(StationCommand.Clear, "очистка"),
    Check(null, "проверка"),
    Time(null, "время"),
    ChipNumber(null, "номер чипа"),
    Active(StationCommand.Active, "активный режим"),
    Passive(StationCommand.Passive, "пассивный режим"),
    Battery(StationCommand.Battery, "проверка батареи"),
    Inspect(null, "проверка"),
}

enum class AppSection { Chip, Protocol, Results, More }

enum class MorePage {
    Menu, Starts, Printer, Removed, Exclusions, Corrections, Publish, Settings, FieldSync, FieldJournal,
}

data class FieldJournalSnapshot(
    val deviceId: String,
    val deviceName: String,
    val opCount: Long,
    val ops: List<ru.rogein.chip.field.FieldOpEntity>,
)

data class FieldHostProbeUi(
    val checking: Boolean = false,
    val reachable: Boolean = false,
    val error: String? = null,
)

data class PrintPrompt(
    val summary: String,
    val text: String,
)

data class UpcomingPickerState(
    val loading: Boolean = false,
    val items: List<UpcomingSiteStart> = emptyList(),
    val error: String? = null,
)

enum class CsvImportKind { Protocol, Courses, Finish, EventPack, Formats, AwardGroups, Legends }

data class FinishCsvPrompt(
    val addedCount: Int,
    val conflictCount: Int,
    val conflictLabels: List<String>,
)

data class FinishReplacePrompt(
    val logicalId: Int?,
    val courseName: String,
    val dump: ChipDump,
    val rawHex: String,
    val personName: String,
)

data class FinishIncompletePrompt(
    val dump: ChipDump,
    val rawHex: String,
    val personName: String,
    val courseName: String,
    val message: String,
)

data class FinishIdentityPrompt(
    val dump: ChipDump,
    val rawHex: String,
    val chipNumber: Int?,
    val suggestedId: Int?,
    val suggestedName: String,
)

data class FinishMissingPrompt(
    val dump: ChipDump,
    val rawHex: String,
    val personName: String,
    val courseName: String,
    val finishCp: Int,
    val finish: Punch,
)

enum class IssueOverwriteKind {
    CourseAlreadyIssued,
    NumberBoundOtherChip,
    ChipBoundOtherNumber,
    NumberIssuedUnknownChip,
}

data class IssueOverwritePrompt(
    val id: Int,
    val name: String,
    val issuedCourse: String,
    val newCourse: String,
    val kind: IssueOverwriteKind = IssueOverwriteKind.CourseAlreadyIssued,
    val otherId: Int? = null,
    val boundUid: String = "",
    val chipUid: String = "",
)

data class FinishNumberConflictPrompt(
    val logicalId: Int,
    val newUid: String,
    val otherUid: String,
)

data class IssueFillPrompt(
    val id: Int,
    val name: String,
    val course: String,
)

data class StationWritePrompt(
    val program: StationProgram,
    val controlNumber: Int?,
    val order: BlockOrder? = null,
    val oldPointerEnd: Int? = null,
    val blockCount: Int = 0,
    val activeSpeed: StationActiveSpeed = StationActiveSpeed.DEFAULT,
    val chipNumber: Int? = null,
    val fromMaster: Boolean = false,
)

interface CsvPicker {
    fun pick(kind: CsvImportKind)
}

interface CsvShare {
    fun share(files: List<Pair<String, String>>)
}

interface ChipIo {
    fun clearMarks(order: BlockOrder, pointerEnd: Int?, blockCount: Int)
    fun writeLogicalId(order: BlockOrder, id: Int)
    fun issue(order: BlockOrder, id: Int, pointerEnd: Int?, blockCount: Int)
    fun writeTestCourse(order: BlockOrder, id: Int, punches: List<Punch>, pointerEnd: Int?, blockCount: Int)
    fun writeSportiduinoTestCourse(pages: List<Pair<Int, ByteArray>>)
    fun readAllBlocks(): Pair<String, List<ByteArray>>
    fun readAllSportiduinoPages(): Pair<String, List<ByteArray>>
    fun writeStationProgram(
        order: BlockOrder,
        command: StationCommand,
        controlNumber: Int?,
        oldPointerEnd: Int?,
        blockCount: Int,
        clock: LocalTime,
        activeSpeed: StationActiveSpeed = StationActiveSpeed.DEFAULT,
    )
}

/** Отсчёт до момента, записанного на чип как часы станции. */
data class StationClockCountdown(
    val deadlineEpochMs: Long,
    val label: String,
    val writeFinished: Boolean = false,
)

interface ChipFeedback {
    fun signalSuccess()
    fun signalError()
}

class ChipQueueViewModel(
    private val repository: ChipQueueRepository,
) : ViewModel() {
    val items = repository.observeAll().stateIn(
        viewModelScope,
        SharingStarted.WhileSubscribed(5_000),
        emptyList(),
    )
    val people = repository.startList.people.stateIn(
        viewModelScope,
        SharingStarted.WhileSubscribed(5_000),
        emptyList(),
    )
    val courses = repository.startList.courses.stateIn(
        viewModelScope,
        SharingStarted.WhileSubscribed(5_000),
        emptyList(),
    )
    val settings = repository.event.settings.stateIn(
        viewModelScope,
        SharingStarted.WhileSubscribed(5_000),
        EventSettings(),
    )
    val corrections = repository.event.corrections.stateIn(
        viewModelScope,
        SharingStarted.WhileSubscribed(5_000),
        emptyList(),
    )
    val exclusions = repository.event.exclusions.stateIn(
        viewModelScope,
        SharingStarted.WhileSubscribed(5_000),
        emptyList(),
    )
    val savedStarts = repository.observeStarts().stateIn(
        viewModelScope,
        SharingStarted.WhileSubscribed(5_000),
        emptyList(),
    )

    private val courseMutex = Mutex()
    private val _section = MutableStateFlow(AppSection.Chip)
    val section = _section.asStateFlow()

    private val _morePage = MutableStateFlow(MorePage.Menu)
    val morePage = _morePage.asStateFlow()

    private val _overwritePrompt = MutableStateFlow(false)
    val overwritePrompt = _overwritePrompt.asStateFlow()

    private val _upcomingPicker = MutableStateFlow<UpcomingPickerState?>(null)
    val upcomingPicker = _upcomingPicker.asStateFlow()

    private val _courseXmlMismatch = MutableStateFlow(false)
    val courseXmlMismatch = _courseXmlMismatch.asStateFlow()
    private var pendingXmlCourses: String? = null

    private val _finishReplacePrompt = MutableStateFlow<FinishReplacePrompt?>(null)
    val finishReplacePrompt = _finishReplacePrompt.asStateFlow()

    private val _finishMissingPrompt = MutableStateFlow<FinishMissingPrompt?>(null)
    val finishMissingPrompt = _finishMissingPrompt.asStateFlow()
    private val _finishIncompletePrompt = MutableStateFlow<FinishIncompletePrompt?>(null)
    val finishIncompletePrompt = _finishIncompletePrompt.asStateFlow()
    private val _finishIdentityPrompt = MutableStateFlow<FinishIdentityPrompt?>(null)
    val finishIdentityPrompt = _finishIdentityPrompt.asStateFlow()

    private val _finishCsvPrompt = MutableStateFlow<FinishCsvPrompt?>(null)
    val finishCsvPrompt = _finishCsvPrompt.asStateFlow()
    private var pendingFinishCsv: FinishCsvImportPreview? = null

    private val _issueOverwritePrompt = MutableStateFlow<IssueOverwritePrompt?>(null)
    val issueOverwritePrompt = _issueOverwritePrompt.asStateFlow()

    private val _finishNumberConflictPrompt = MutableStateFlow<FinishNumberConflictPrompt?>(null)
    val finishNumberConflictPrompt = _finishNumberConflictPrompt.asStateFlow()

    private val _issueFillPrompt = MutableStateFlow<IssueFillPrompt?>(null)
    val issueFillPrompt = _issueFillPrompt.asStateFlow()

    private val _stationWritePrompt = MutableStateFlow<StationWritePrompt?>(null)
    val stationWritePrompt = _stationWritePrompt.asStateFlow()

    private val _stationProgram = MutableStateFlow(StationProgram.Control)
    val stationProgram = _stationProgram.asStateFlow()
    private val _stationActiveSpeed = MutableStateFlow(StationActiveSpeed.DEFAULT)
    val stationActiveSpeed = _stationActiveSpeed.asStateFlow()

    private val _stationInspect = MutableStateFlow<String?>(null)
    val stationInspect = _stationInspect.asStateFlow()

    private val _stationCountdown = MutableStateFlow<StationClockCountdown?>(null)
    val stationCountdown = _stationCountdown.asStateFlow()

    private val _courseCheckOn = MutableStateFlow(false)
    val courseCheckOn = _courseCheckOn.asStateFlow()

    private val _courseCheckName = MutableStateFlow("")
    val courseCheckName = _courseCheckName.asStateFlow()

    private val _courseCheckReport = MutableStateFlow<StationCheckReport?>(null)
    val courseCheckReport = _courseCheckReport.asStateFlow()

    private val _stationControlNumber = MutableStateFlow("")
    val stationControlNumber = _stationControlNumber.asStateFlow()
    private val _stationChipNumber = MutableStateFlow("")
    val stationChipNumber = _stationChipNumber.asStateFlow()
    private val _stationControlAutoIncrement = MutableStateFlow(true)
    val stationControlAutoIncrement = _stationControlAutoIncrement.asStateFlow()

    private val _status = MutableStateFlow("Приложите чип к телефону")
    val status = _status.asStateFlow()

    private val _busy = MutableStateFlow(false)
    val busy = _busy.asStateFlow()

    private val _chipReady = MutableStateFlow(false)
    val chipReady = _chipReady.asStateFlow()

    private val _chipLogicalId = MutableStateFlow<Int?>(null)
    val chipLogicalId = _chipLogicalId.asStateFlow()

    private val _chipStationLabel = MutableStateFlow<String?>(null)
    val chipStationLabel = _chipStationLabel.asStateFlow()

    private val _chipMemoryLog = MutableStateFlow<ChipMemoryLog?>(null)
    val chipMemoryLog = _chipMemoryLog.asStateFlow()

    private val _mode = MutableStateFlow(ChipMode.Issue)
    val mode = _mode.asStateFlow()

    private val _query = MutableStateFlow("")
    val query = _query.asStateFlow()

    private val _selectedId = MutableStateFlow<Int?>(null)
    val selectedId = _selectedId.asStateFlow()

    private val _addingNew = MutableStateFlow(false)
    val addingNew = _addingNew.asStateFlow()

    private val _newNumber = MutableStateFlow("")
    val newNumber = _newNumber.asStateFlow()

    private val _newChipNumber = MutableStateFlow("")
    val newChipNumber = _newChipNumber.asStateFlow()

    private val _frostChipPad = MutableStateFlow(false)
    val frostChipPad = _frostChipPad.asStateFlow()
    private var chipNumberEdited = false

    private val _newName = MutableStateFlow("")
    val newName = _newName.asStateFlow()

    private val _newCourse = MutableStateFlow("")
    val newCourse = _newCourse.asStateFlow()

    private val _newGender = MutableStateFlow("")
    val newGender = _newGender.asStateFlow()

    private val _newBirth = MutableStateFlow("")
    val newBirth = _newBirth.asStateFlow()

    private val _newTeamWith = MutableStateFlow("")
    val newTeamWith = _newTeamWith.asStateFlow()

    private val _extraCourse = MutableStateFlow("")
    val extraCourse = _extraCourse.asStateFlow()

    private val _testCourse = MutableStateFlow("")
    val testCourse = _testCourse.asStateFlow()

    private val _testPersonId = MutableStateFlow<Int?>(null)
    val testPersonId = _testPersonId.asStateFlow()

    private val _sessionSummary = MutableStateFlow<String?>(null)
    val sessionSummary = _sessionSummary.asStateFlow()

    private val _csvExport = MutableStateFlow<List<Pair<String, String>>?>(null)
    val csvExport = _csvExport.asStateFlow()

    private val _printPrompt = MutableStateFlow<PrintPrompt?>(null)
    val printPrompt = _printPrompt.asStateFlow()

    private val _printerName = MutableStateFlow("")
    val printerName = _printerName.asStateFlow()

    @Volatile
    private var chipIo: ChipIo? = null

    @Volatile
    private var feedback: ChipFeedback? = null

    @Volatile
    private var blockOrder: BlockOrder? = null

    @Volatile
    private var pointerEnd: Int? = null

    @Volatile
    private var punchCount: Int = 0

    @Volatile
    private var chipBlockCount: Int = BLOCK_COUNT

    @Volatile
    private var sportiduinoChip: Boolean = false

    @Volatile
    private var sportiduinoPages: List<ByteArray>? = null

    private var lastUid: String? = null
    private var lastAt: Long = 0
    private var pendingCsvReset: Boolean = true

    init {
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { repository.ensureCurrentStart() }
            _printerName.value = repository.printer.selectedName()
            runCatching { repository.fieldSync.start(viewModelScope) }
            while (isActive) {
                delay(4_000)
                runCatching { repository.republishSnapshot() }
                runCatching { repository.flushLiveIfPending() }
            }
        }
    }

    fun attach(io: ChipIo) {
        chipIo = io
    }

    fun attachFeedback(next: ChipFeedback) {
        feedback = next
    }

    fun setSection(next: AppSection) {
        val prev = _section.value
        _section.value = next
        if (next == AppSection.Protocol || prev == AppSection.Protocol) {
            _selectedId.value = null
            _addingNew.value = false
        }
        if (next != AppSection.Protocol) {
            _courseCheckOn.value = false
        }
        if (next != AppSection.Chip) {
            _stationWritePrompt.value = null
        }
        if (next != AppSection.More) {
            _morePage.value = MorePage.Menu
        }
    }

    fun setCourseCheck(on: Boolean) {
        _courseCheckOn.value = on
        if (on) _stationWritePrompt.value = null
        if (!on) _courseCheckReport.value = null
    }

    fun setCourseCheckCourse(name: String) {
        if (name == _courseCheckName.value) return
        _courseCheckName.value = name
        _courseCheckReport.value = null
    }

    fun setMorePage(page: MorePage) {
        _section.value = AppSection.More
        _morePage.value = page
        if (page == MorePage.FieldJournal) {
            refreshFieldJournal()
        }
        if (page == MorePage.FieldSync) {
            repository.fieldSync.refreshUi()
        }
    }

    private val _fieldJournalSnapshot = MutableStateFlow<FieldJournalSnapshot?>(null)
    val fieldJournalSnapshot = _fieldJournalSnapshot.asStateFlow()
    val fieldSyncState = repository.fieldSync.state

    fun refreshFieldJournal() {
        viewModelScope.launch(Dispatchers.IO) {
            val journal = repository.fieldJournal
            _fieldJournalSnapshot.value = FieldJournalSnapshot(
                deviceId = journal.deviceId(),
                deviceName = journal.deviceName(),
                opCount = journal.opCount(),
                ops = journal.listNewest(200),
            )
        }
    }

    fun refreshFieldSync() {
        repository.fieldSync.refreshUi()
    }

    fun saveFieldSync(
        mode: String,
        role: String,
        deviceName: String,
        startCode: String,
        hostBaseUrl: String,
        transport: String = ru.rogein.chip.parse.field.FieldTransport.AUTO,
        cloudPublisher: Boolean = false,
        siteUplink: String = ru.rogein.chip.parse.field.FieldSiteUplink.AUTO,
    ) {
        repository.fieldSync.updateSettings(
            mode, role, deviceName, startCode, hostBaseUrl, transport, cloudPublisher, siteUplink,
        )
        repository.fieldSync.start(viewModelScope)
        refreshFieldJournal()
    }

    fun draftFieldMode(mode: String, cloudPublisher: Boolean) {
        val s = repository.fieldSync.state.value
        repository.fieldSync.updateSettings(
            mode = mode,
            role = s.role,
            deviceName = s.deviceName,
            startCode = s.startCode,
            hostBaseUrl = s.hostBaseUrl,
            transport = s.transport,
            cloudPublisher = cloudPublisher,
            siteUplink = s.siteUplink,
        )
    }

    /** Смена «Куда слать online» без Стоп/Запустить. */
    fun setFieldSiteUplink(siteUplink: String) {
        val s = repository.fieldSync.state.value
        repository.fieldSync.updateSettings(
            mode = s.mode,
            role = s.role,
            deviceName = s.deviceName,
            startCode = s.startCode,
            hostBaseUrl = s.hostBaseUrl,
            transport = s.transport,
            cloudPublisher = s.cloudPublisher,
            siteUplink = siteUplink,
        )
    }

    fun claimFieldPublisher(force: Boolean) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val s = repository.fieldSync.state.value
                repository.fieldSync.updateSettings(
                    mode = FieldSyncMode.CLOUD,
                    role = s.role,
                    deviceName = s.deviceName,
                    startCode = s.startCode,
                    hostBaseUrl = s.hostBaseUrl,
                    transport = s.transport,
                    cloudPublisher = true,
                    siteUplink = s.siteUplink,
                )
                val conflict = repository.fieldSync.claimCloudPublisher(force)
                if (conflict != null) {
                    _status.value = conflict
                } else {
                    _status.value = "Этот телефон — издатель online"
                }
                repository.fieldSync.refreshUi()
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось стать издателем"
                repository.fieldSync.refreshUi()
            }
        }
    }

    fun stopFieldSync() {
        repository.fieldSync.stop()
        _fieldHostProbe.value = FieldHostProbeUi()
    }

    private val _fieldHostProbe = MutableStateFlow(FieldHostProbeUi())
    val fieldHostProbe = _fieldHostProbe.asStateFlow()

    /** Проверка hello до «Запустить» на клиенте. */
    fun probeFieldHost(hostIp: String, hostPort: Int, startCode: String) {
        viewModelScope.launch(Dispatchers.IO) {
            val endpoint = FieldDeviceStore.buildHostEndpoint(hostIp, hostPort)
            if (endpoint.isEmpty() || startCode.isBlank()) {
                _fieldHostProbe.value = FieldHostProbeUi(checking = false, reachable = false)
                return@launch
            }
            _fieldHostProbe.value = FieldHostProbeUi(checking = true, reachable = false)
            val err = repository.fieldSync.probeHost(endpoint, startCode)
            _fieldHostProbe.value = FieldHostProbeUi(
                checking = false,
                reachable = err == null,
                error = err,
            )
        }
    }

    /** Проверка cloud hello (сайт + токен + код) до «Запустить». */
    fun probeFieldCloud(startCode: String) {
        viewModelScope.launch(Dispatchers.IO) {
            if (startCode.isBlank()) {
                _fieldHostProbe.value = FieldHostProbeUi(checking = false, reachable = false)
                return@launch
            }
            _fieldHostProbe.value = FieldHostProbeUi(checking = true, reachable = false)
            val err = repository.fieldSync.probeCloud(startCode)
            _fieldHostProbe.value = FieldHostProbeUi(
                checking = false,
                reachable = err == null,
                error = err,
            )
        }
    }

    fun becomeFieldHost() {
        repository.fieldSync.becomeHost(viewModelScope)
        refreshFieldJournal()
        _status.value = "Этот телефон стал хостом. Старый хост должен быть выключен."
    }

    fun pullFieldSnapshot() {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val n = repository.fieldSync.pullFullSnapshot()
                refreshFieldJournal()
                _status.value = "Снимок с хоста: применено $n операций."
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось забрать снимок"
            }
        }
    }

    fun clearFieldJournal() {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                _status.value = repository.clearFieldJournal("кнопка в журнале")
                refreshFieldJournal()
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось очистить журнал"
            }
        }
    }

    fun exportFieldJournal() {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val file = repository.exportFieldJournal()
                _csvExport.value = listOf(file)
                _status.value = "Журнал экспортирован: ${file.first}"
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось экспортировать журнал"
            }
        }
    }

    fun prepareCsvImport(reset: Boolean) {
        pendingCsvReset = reset
    }

    fun confirmCourseXmlReplace() {
        val text = pendingXmlCourses ?: return
        pendingXmlCourses = null
        _courseXmlMismatch.value = false
        pendingCsvReset = true
        importCsvText(CsvImportKind.Courses, text)
    }

    fun cancelCourseXmlReplace() {
        pendingXmlCourses = null
        _courseXmlMismatch.value = false
    }

    fun loadUsbProtocol(replace: Boolean) {
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                _status.value = if (isRogaine(settings.value.sportKind)) {
                    importUsbEventPack(replace) ?: "Файл пакета не найден"
                } else {
                    repository.startList.loadProtocolFromUsb(replace, settings.value.sportKind)
                }
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось загрузить протокол"
            } finally {
                _busy.value = false
            }
        }
    }

    fun downloadEventPack() {
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                val sport = settings.value.sportKind
                val downloaded = repository.event.fetchEventPack(settings.value)
                repository.startList.sportMismatch(downloaded.pack.sport, sport)?.let {
                    _status.value = it
                    return@launch
                }
                val note = repository.applyRogaineEventPack(downloaded.pack, replace = true)
                val mapBytes = downloaded.mapBytes
                if (mapBytes != null && mapBytes.isNotEmpty()) {
                    repository.event.saveCourseMap(mapBytes, downloaded.mapFileName)
                }
                val mapNote = if (mapBytes != null && mapBytes.isNotEmpty()) ", карта загружена" else ""
                _status.value = note.replace("Пакет старта:", "Пакет с сайта:") + mapNote
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось скачать пакет"
            } finally {
                _busy.value = false
            }
        }
    }

    fun loadUsbCourses(replace: Boolean) {
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                _status.value = repository.startList.loadCoursesFromUsb(replace)
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось загрузить дистанции"
            } finally {
                _busy.value = false
            }
        }
    }

    fun importCsvText(kind: CsvImportKind, text: String?, error: String? = null) {
        if (text.isNullOrBlank()) {
            _status.value = error?.takeIf { it.isNotBlank() && it != "empty" } ?: "Не удалось прочитать файл"
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                _status.value = when (kind) {
                    CsvImportKind.Protocol -> repository.startList.importProtocolCsv(
                        text,
                        pendingCsvReset,
                        settings.value.sportKind,
                    )
                    CsvImportKind.Courses -> {
                        val imported = repository.startList.importCoursesCsv(text, pendingCsvReset)
                        repository.event.applyIofMapGeometry(
                            imported.mapScaleDenominator,
                            imported.controlPositionsMm,
                        )
                        imported.message
                    }
                    CsvImportKind.Finish -> importFinishCsv(text)
                    CsvImportKind.EventPack -> importEventPackJson(text)
                    CsvImportKind.Formats -> {
                        val (note, rows) = repository.startList.importFormatsCsv(text, pendingCsvReset)
                        repository.event.mergeFormatSettings(rows)
                        note
                    }
                    CsvImportKind.AwardGroups -> {
                        val rows = repository.startList.parseAwardGroupsCsv(text)
                        repository.event.mergeAwardGroups(rows)
                        "Группы: ${rows.size}."
                    }
                    CsvImportKind.Legends -> {
                        val rows = repository.startList.parseLegendsCsv(text)
                        repository.event.mergeLegends(rows)
                        repository.startList.fillEmptyFormatControls(rows.map { it.cp })
                        "Легенды: ${rows.size} КП."
                    }
                }
            } catch (e: CourseOrderMismatchException) {
                pendingXmlCourses = text
                _courseXmlMismatch.value = true
                _status.value = e.message ?: "Порядок КП в XML не совпадает с загруженными дистанциями."
            } catch (e: Exception) {
                _status.value = e.message ?: "Ошибка CSV"
            } finally {
                _busy.value = false
            }
        }
    }

    fun saveManualPerson() {
        val id = _newNumber.value.toIntOrNull()
        val name = _newName.value.trim()
        val course = _newCourse.value.trim()
        if (id == null || id !in 1..MAX_LOGICAL_ID) {
            _status.value = "Укажите стартовый номер (1…$MAX_LOGICAL_ID)"
            return
        }
        val chip = requestedChipNumber(id)
        if (chip == null) {
            _status.value = "Укажите номер чипа (1…$MAX_CHIP_NUMBER)"
            return
        }
        chipConflictMessage(id, chip)?.let {
            _status.value = it
            return
        }
        if (_addingNew.value && people.value.any { it.id == id }) {
            _status.value = "№ $id уже в протоколе. Выберите его, чтобы добавить ФИО."
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val existing = repository.startList.person(id)
                val savedName = name.ifBlank { existing?.name.orEmpty() }
                val savedCourse = course.ifBlank { existing?.currentCourse.orEmpty() }
                repository.startList.upsertLocal(
                    id,
                    savedName,
                    savedCourse,
                    gender = storedPersonGender(_newGender.value),
                    birthDate = storedBirthDate(_newBirth.value),
                    chipNumber = chip,
                )
                val teamNote = assignSavedPersonTeam(id)
                repository.event.markLivePending()
                runCatching { repository.republishSnapshot() }
                _addingNew.value = false
                _selectedId.value = null
                _newTeamWith.value = ""
                _newChipNumber.value = ""
                chipNumberEdited = false
                _status.value = when {
                    teamNote != null -> teamNote
                    name.isNotEmpty() && existing?.name.isNullOrBlank() ->
                        "№ $id: ФИО сохранено"
                    savedCourse.isEmpty() ->
                        "Участник № $id сохранён. Внимание: дистанция не указана."
                    else ->
                        "Участник № $id сохранён в протоколе"
                }
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось сохранить участника"
            }
        }
    }

    fun saveSportiduinoIssue() {
        if (!sportiduino()) return
        val id = _newNumber.value.toIntOrNull()
        if (id == null || id !in 1..MAX_LOGICAL_ID) {
            _status.value = "Укажите стартовый номер (1…$MAX_LOGICAL_ID)"
            return
        }
        val chip = requestedChipNumber(id)
        if (chip == null) {
            _status.value = "Укажите номер чипа (1…$MAX_CHIP_NUMBER)"
            return
        }
        chipConflictMessage(id, chip)?.let {
            _status.value = it
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                saveSportiduinoBinding(id, chip)
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось записать номер чипа"
                signalError()
            }
        }
    }

    private suspend fun assignSavedPersonTeam(id: Int): String? {
        if (!isRogaine(settings.value.sportKind)) return null
        val teamId = _newTeamWith.value.toIntOrNull() ?: return null
        if (teamId <= 0) return null
        repository.startList.assignTeam(id, teamId)
        val mates = repository.startList.peopleNow()
            .filter { it.teamId == teamId && it.id != id }
            .sortedBy { it.id }
            .joinToString(" · ") { "№ ${it.id}" }
        return if (mates.isEmpty()) {
            "№ $id в команде Т$teamId"
        } else {
            "№ $id в команде Т$teamId с $mates"
        }
    }

    fun leavePersonTeam() {
        if (!isRogaine(settings.value.sportKind)) return
        val id = _selectedId.value ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val person = repository.startList.person(id) ?: return@launch
            if (person.teamId <= 0) return@launch
            val teamId = repository.startList.leaveTeam(id)
            runCatching { repository.publishProtocolSnapshot() }
            _newTeamWith.value = ""
            _status.value = "№ $id вышел из команды Т$teamId"
        }
    }

    private suspend fun nextUnissuedTeammate(issuedId: Int): Int? {
        if (!isRogaine(settings.value.sportKind)) return null
        val person = repository.startList.person(issuedId) ?: return null
        if (person.teamId <= 0) return null
        return repository.startList.peopleNow()
            .filter { it.teamId == person.teamId && it.id != issuedId && !it.issued }
            .minByOrNull { it.id }
            ?.id
    }

    fun deletePerson(id: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            repository.startList.deletePerson(id)
            runCatching { repository.publishProtocolSnapshot() }
            if (_selectedId.value == id) {
                _selectedId.value = null
            }
            _status.value = "Участник № $id удалён из протокола"
        }
    }

    fun saveCourse(
        name: String,
        controls: List<Int>,
        previousName: String? = null,
        randomOrder: List<Int> = emptyList(),
    ) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                courseMutex.withLock {
                    repository.startList.saveCourse(name, controls, previousName, randomOrder)
                }
                _status.value = "Дистанция «${name.trim()}» сохранена."
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось сохранить дистанцию"
            }
        }
    }

    fun copyCourse(sourceName: String, newName: String) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val copied = courseMutex.withLock {
                    repository.startList.copyCourse(sourceName, newName)
                }
                _status.value = "Создана копия «$copied». Переименуйте при необходимости."
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось скопировать дистанцию"
            }
        }
    }

    fun deleteCourse(name: String) {
        viewModelScope.launch(Dispatchers.IO) {
            courseMutex.withLock {
                repository.startList.deleteCourse(name)
            }
            _status.value = "Дистанция «$name» удалена."
        }
    }

    fun addRemovedCp(cp: Int) {
        if (cp <= 0) {
            _status.value = "Выберите КП, который есть на дистанции"
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            repository.event.addRemovedCp(cp)
            repository.requestLiveSend()
            _status.value = "КП $cp снят с дистанций для всех участников"
        }
    }

    fun addMissingCp(logicalId: Int, courseName: String, cp: Int, time: String? = null) {
        if (cp <= 0) {
            _status.value = if (isRogaine(settings.value.sportKind)) "Укажите номер КП" else "Выберите КП дистанции"
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                if (isRogaine(settings.value.sportKind)) {
                    repository.event.addRogainePersonalCp(logicalId, cp)
                } else {
                    repository.event.addMissingCp(logicalId, courseName, cp, time)
                }
                repository.requestLiveSend()
                val startNote =
                    if (!isRogaine(settings.value.sportKind) && cp == settings.value.startCp && !time.isNullOrBlank()) {
                        " (старт $time)"
                    } else {
                        ""
                    }
                _status.value = "№ $logicalId: добавлен КП $cp$startNote, результат пересчитан"
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось добавить КП"
            }
        }
    }

    fun addRogaineRemoveCp(logicalId: Int?, cp: Int, removeMode: String) {
        if (cp <= 0) {
            _status.value = "Укажите номер КП"
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                repository.event.addRogaineRemoveCp(logicalId, cp, removeMode)
                repository.requestLiveSend()
                val action = if (removeMode == ROGAINE_REMOVE_POINTS) "только очки" else "очки и перегоны"
                _status.value = if (logicalId == null) {
                    "Общая корректировка: КП $cp ($action), результат пересчитан"
                } else {
                    "№ $logicalId: удалён КП $cp ($action), результат пересчитан"
                }
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось удалить КП"
            }
        }
    }

    fun assignCourse(queueId: String, fromCourse: String, toCourse: String) {
        val next = toCourse.trim()
        if (next.isEmpty()) {
            _status.value = "Выберите дистанцию"
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                repository.assignFinishCourse(queueId, next)
                repository.requestLiveSend()
                _status.value = "Дистанция «$next», результат пересчитан"
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось сменить дистанцию"
                signalError()
            }
        }
    }

    fun deleteCorrection(id: Long) {
        viewModelScope.launch(Dispatchers.IO) {
            repository.deleteFinishCorrection(id)
            repository.requestLiveSend()
            _status.value = "Корректировка отменена, результат пересчитан"
        }
    }

    fun setCpPenalty(logicalId: Int, cp: Int, minutes: Int?) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                repository.event.setCpPenalty(logicalId, cp, minutes)
                repository.requestLiveSend()
                _status.value = if (minutes == null) {
                    "№ $logicalId: штраф КП $cp снят"
                } else {
                    "№ $logicalId: КП $cp +$minutes мин"
                }
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось записать штраф"
            }
        }
    }

    fun addExclusion(courseName: String, fromCp: Int, toCp: Int, maxMinutes: Int?) {
        if (courseName.isBlank() || fromCp <= 0 || toCp <= 0) {
            _status.value = "Выберите дистанцию и перегон"
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                repository.event.addExclusion(
                    courseName,
                    fromCp,
                    toCp,
                    maxMinutes?.takeIf { it > 0 }?.times(60),
                )
                repository.requestLiveSend()
                _status.value = "Перегон $fromCp → $toCp исключён, результат пересчитан"
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось исключить перегон"
            }
        }
    }

    fun deleteExclusion(id: Long) {
        viewModelScope.launch(Dispatchers.IO) {
            repository.event.deleteExclusion(id)
            repository.requestLiveSend()
            _status.value = "Исключение перегона удалено, результат пересчитан"
        }
    }

    /** Toggle без лимита минут — для экрана дистанций. */
    fun toggleExclusion(courseName: String, fromCp: Int, toCp: Int) {
        if (courseName.isBlank() || fromCp <= 0 || toCp <= 0) return
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val existing = repository.event.exclusionsNow().find { row ->
                    row.courseName.equals(courseName, ignoreCase = true) &&
                        row.fromCp == fromCp &&
                        row.toCp == toCp
                }
                if (existing != null) {
                    repository.event.deleteExclusion(existing.id)
                    repository.requestLiveSend()
                    _status.value = "Исключение $fromCp → $toCp снято, результат пересчитан"
                } else {
                    repository.event.addExclusion(courseName, fromCp, toCp, maxLegSeconds = null)
                    repository.requestLiveSend()
                    _status.value = "Перегон $fromCp → $toCp исключён, результат пересчитан"
                }
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось изменить исключение"
            }
        }
    }

    fun saveSettings(next: EventSettings) {
        viewModelScope.launch(Dispatchers.IO) {
            repository.event.saveSettings(next)
            repository.startList.rewriteChipsIfSfr()
            _status.value = "Настройки сохранены"
        }
    }

    fun setIssueMode(mode: String) {
        val normalized = if (mode == ISSUE_MODE_FROST) ISSUE_MODE_FROST else ISSUE_MODE_NORMAL
        viewModelScope.launch(Dispatchers.IO) {
            val current = repository.event.settingsNow()
            if (current.issueMode == normalized) return@launch
            repository.event.saveSettings(current.copy(issueMode = normalized))
        }
    }

    fun saveAndGenerateSlug(next: EventSettings) {
        viewModelScope.launch(Dispatchers.IO) {
            val slug = buildEventSlug(next.competitionDate, next.title)
            if (slug == null) {
                repository.event.saveSettings(next)
                _status.value = "Для slug нужны название старта и дата соревнования"
                return@launch
            }
            repository.event.saveSettings(next.copy(slug = slug))
            _status.value = "Slug: $slug"
        }
    }

    fun testSite(baseUrl: String) {
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                val base = repository.event.testSite(baseUrl)
                _status.value = "Сайт отвечает: $base"
            } catch (e: Exception) {
                _status.value = "Нет связи с сайтом: ${e.message ?: "ошибка"}"
            } finally {
                _busy.value = false
            }
        }
    }

    fun requestPublish(next: EventSettings) {
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                repository.event.saveSettings(next)
                if (next.slug.isBlank() || next.title.isBlank()) {
                    _status.value = "Укажите slug и название старта"
                    return@launch
                }
                if (repository.event.eventExists(next.apiBaseUrl, next.slug)) {
                    _overwritePrompt.value = true
                    return@launch
                }
                publishNow(next)
            } catch (e: Exception) {
                _status.value = "Ошибка публикации: ${e.message ?: "ошибка"}"
            } finally {
                _busy.value = false
            }
        }
    }

    fun confirmOverwrite() {
        _overwritePrompt.value = false
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                publishNow(repository.event.settingsNow())
            } catch (e: Exception) {
                _status.value = "Ошибка публикации: ${e.message ?: "ошибка"}"
            } finally {
                _busy.value = false
            }
        }
    }

    fun cancelOverwrite() {
        _overwritePrompt.value = false
    }

    fun sendLiveNow() {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                repository.flushLiveNow()
                val note = repository.event.settingsNow().liveNote
                if (note.isNotBlank()) _status.value = note
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось отправить online"
            }
        }
    }

    private suspend fun publishNow(current: EventSettings) {
        _status.value = repository.event.publish(
            current,
            people.value,
            courses.value,
            items.value,
            corrections.value,
            exclusions.value,
        )
    }

    fun scoredResults(
        items: List<QueuedChipEntity>,
        people: List<StartPerson>,
        courses: List<StartCourse>,
        settings: EventSettings,
        corrections: List<CorrectionEntity>,
        exclusions: List<ExclusionEntity>,
    ): List<ScoredResult> = EventStore.score(items, people, courses, settings, corrections, exclusions)

    fun setMode(mode: ChipMode) {
        _mode.value = mode
        _addingNew.value = false
        if (mode != ChipMode.Station) {
            _stationWritePrompt.value = null
        }
        if (mode == ChipMode.Tests) {
            applyTestCourseFromChip()
        }
        promptStatus()
    }

    fun setStationProgram(program: StationProgram) {
        _stationProgram.value = program
        _stationWritePrompt.value = null
        _stationInspect.value = null
        promptStatus()
    }

    fun setStationActiveSpeed(speed: StationActiveSpeed) {
        _stationActiveSpeed.value = speed
        _stationWritePrompt.value = null
        promptStatus()
    }

    fun onStationControlNumber(value: String) {
        _stationControlNumber.value = value.filter { it.isDigit() }.take(3)
        _stationWritePrompt.value = null
        promptStatus()
    }

    fun onStationChipNumber(value: String) {
        _stationChipNumber.value = value.filter { it.isDigit() }.take(5)
        _stationWritePrompt.value = null
        promptStatus()
    }

    fun setStationControlAutoIncrement(on: Boolean) {
        _stationControlAutoIncrement.value = on
    }

    fun onQuery(value: String) {
        _query.value = value
        if (_section.value != AppSection.Chip) {
            _addingNew.value = false
        }
    }

    fun selectPerson(id: Int) {
        if (_selectedId.value == id) {
            clearSelection()
            return
        }
        _selectedId.value = id
        _query.value = ""
        _addingNew.value = false
        val person = people.value.find { it.id == id }
        _newNumber.value = person?.id?.toString().orEmpty()
        _newChipNumber.value = person?.let { resolvedChipNumber(it.id, it.chipNumber).toString() }.orEmpty()
        chipNumberEdited = false
        _frostChipPad.value = false
        _newName.value = person?.name.orEmpty()
        _newCourse.value = person?.currentCourse.orEmpty()
        _newGender.value = personGenderChoice(person?.gender.orEmpty())
        _newBirth.value = displayBirthDate(person?.birthDate.orEmpty())
        _newTeamWith.value = person?.teamId?.takeIf { it > 0 }?.toString().orEmpty()
        _testCourse.value = person?.currentCourse
            ?.takeIf { it.isNotBlank() }
            ?: person?.courses?.firstOrNull().orEmpty()
        promptStatus()
    }

    fun clearSelection() {
        _selectedId.value = null
        _addingNew.value = false
        _query.value = ""
        _extraCourse.value = ""
        _testCourse.value = ""
        _newTeamWith.value = ""
        _newChipNumber.value = ""
        chipNumberEdited = false
        _frostChipPad.value = false
        promptStatus()
    }

    fun startNewPerson() {
        val q = _query.value
        _addingNew.value = true
        _selectedId.value = null
        val typed = q.filter { it.isDigit() }.take(5)
        _newNumber.value = typed.ifEmpty {
            nextAfterMaxLogicalId(people.value.map { it.id })?.toString().orEmpty()
        }
        _newName.value = if (q.any { it.isLetter() }) q else ""
        _newCourse.value = courses.value.firstOrNull()?.name.orEmpty()
        _newGender.value = ""
        _newBirth.value = ""
        _newTeamWith.value = ""
        _newChipNumber.value = ""
        chipNumberEdited = false
        _frostChipPad.value = false
        if (_section.value != AppSection.Chip) {
            _query.value = ""
        }
        promptStatus()
    }

    fun onNewNumber(value: String) {
        val digits = value.filter { it.isDigit() }.take(5)
        _newNumber.value = digits
        if (_section.value == AppSection.Chip && _mode.value == ChipMode.Issue) {
            syncIssueNumber(digits)
        }
    }

    fun onNewChipNumber(value: String) {
        chipNumberEdited = true
        _newChipNumber.value = value.filter { it.isDigit() }.take(5)
    }

    fun setFrostChipPad(chip: Boolean) {
        _frostChipPad.value = chip && sportiduino()
    }

    fun onFrostPad(digit: String) {
        if (_frostChipPad.value && sportiduino()) {
            onNewChipNumber(_newChipNumber.value + digit)
        } else {
            onNewNumber(_newNumber.value + digit)
        }
    }

    fun onFrostBackspace() {
        if (_frostChipPad.value && sportiduino()) {
            onNewChipNumber(_newChipNumber.value.dropLast(1))
        } else {
            onNewNumber(_newNumber.value.dropLast(1))
        }
    }

    private fun syncIssueNumber(digits: String) {
        val id = digits.toIntOrNull()
        if (id == null || id !in 1..MAX_LOGICAL_ID) {
            _selectedId.value = null
            _addingNew.value = digits.isNotEmpty()
            if (digits.isEmpty()) {
                _newName.value = ""
                _newCourse.value = ""
                _newGender.value = ""
                _newBirth.value = ""
            }
            promptStatus()
            return
        }
        val person = people.value.find { it.id == id }
        if (person != null) {
            _addingNew.value = false
            _newName.value = person.name
            _newCourse.value = person.currentCourse
            _newGender.value = personGenderChoice(person.gender)
            _newBirth.value = displayBirthDate(person.birthDate)
            _newChipNumber.value = resolvedChipNumber(person.id, person.chipNumber).toString()
            chipNumberEdited = false
            if (person.teamId > 0) {
                _newTeamWith.value = person.teamId.toString()
            }
        } else {
            _selectedId.value = null
            _addingNew.value = true
            _newName.value = ""
            _newCourse.value = courses.value.firstOrNull()?.name.orEmpty()
            _newGender.value = ""
            _newBirth.value = ""
            if (!chipNumberEdited) _newChipNumber.value = ""
        }
        promptStatus()
    }

    fun onNewName(value: String) {
        _newName.value = value
    }

    fun onNewGender(value: String) {
        _newGender.value = value
    }

    fun onNewBirth(value: String) {
        _newBirth.value = value
    }

    fun onNewTeamWith(value: String) {
        _newTeamWith.value = value.filter { it.isDigit() }.take(5)
    }

    fun onNewCourse(value: String) {
        _newCourse.value = value
        if (
            _section.value == AppSection.Chip &&
            _mode.value == ChipMode.Issue &&
            _addingNew.value &&
            _chipReady.value &&
            value.isNotBlank()
        ) {
            val id = _newNumber.value.toIntOrNull()
            if (id != null && id in 1..MAX_LOGICAL_ID && protocolPerson(id) == null) {
                viewModelScope.launch(Dispatchers.IO) {
                    if (sportiduino()) {
                        val chip = requestedChipNumber(id)
                        if (chip != null && chipConflictMessage(id, chip) == null) {
                            saveSportiduinoBinding(id, chip)
                        }
                    } else {
                        issueToChip(id, _newName.value.trim(), value)
                    }
                }
            }
        }
    }

    fun onExtraCourse(value: String) {
        _extraCourse.value = value
    }

    fun onTestCourse(value: String) {
        _testCourse.value = value
        if (_mode.value == ChipMode.Tests) {
            promptStatus()
        }
    }

    fun onTestPerson(id: Int) {
        _testPersonId.value = id
        if (_mode.value == ChipMode.Tests) {
            applyTestCourseFromChip()
            promptStatus()
        }
    }

    fun writeCorrectCourse() {
        writeTestCourse(correct = true)
    }

    fun writeWrongCourse() {
        writeTestCourse(correct = false)
    }

    fun writeRandomRogaineCourse() {
        val person = personReadyForTestWrite() ?: return
        val io = chipIo
        if (!_chipReady.value || io == null) {
            _status.value = "Приложите чип и не убирайте его."
            return
        }
        if (!sportiduinoChip && blockOrder == null) {
            _status.value = "Приложите чип и не убирайте его."
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                val current = settings.value
                val pool = EventStore.legendCps(current).ifEmpty { TestCoursePlan.defaultRogainePool }
                val cps = TestCoursePlan.randomRogaineSequence(current.startCp, current.finishCp, pool)
                val now = LocalTime.now()
                val punches = TestCoursePlan.punches(cps, now.hour, now.minute, now.second)
                writePreparedTestPunches(io, person, punches)
                val inner = cps.filter { it != current.startCp && it != current.finishCp }
                _status.value = "${person.name} · случайные КП: ${inner.joinToString()} (${punches.size} отметок)."
                signalSuccess()
            } catch (e: Exception) {
                forgetChip()
                _status.value = e.message ?: "Не удалось записать прохождение"
                signalError()
            } finally {
                _busy.value = false
            }
        }
    }

    private fun writeTestCourse(correct: Boolean) {
        val person = personReadyForTestWrite() ?: return
        val courseName = _testCourse.value.trim().ifBlank { person.currentCourse }
        if (courseName.isEmpty()) {
            _status.value = "Выберите дистанцию."
            return
        }
        val course = courses.value.find { it.name.equals(courseName, ignoreCase = true) }
        val current = settings.value
        val controls = course?.controls.orEmpty()
        val inner = controls.filter { it != current.startCp && it != current.finishCp }
        if (inner.isEmpty()) {
            _status.value = "У дистанции $courseName нет порядка КП. Загрузите CSV дистанций на вкладке «Протокол»."
            return
        }
        val io = chipIo
        if (!_chipReady.value || io == null) {
            _status.value = "Приложите чип и не убирайте его."
            return
        }
        if (!sportiduinoChip && blockOrder == null) {
            _status.value = "Приложите чип и не убирайте его."
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                val randomOrder = course?.randomOrder.orEmpty()
                val cps = if (correct) {
                    TestCoursePlan.fullSequence(
                        controls,
                        randomOrder,
                        startCp = current.startCp,
                        finishCp = current.finishCp,
                    )
                } else {
                    TestCoursePlan.wrongSequence(
                        controls,
                        randomOrder,
                        startCp = current.startCp,
                        finishCp = current.finishCp,
                    )
                }
                val now = LocalTime.now()
                val punches = TestCoursePlan.punches(cps, now.hour, now.minute, now.second)
                writePreparedTestPunches(io, person, punches)
                val kind = if (correct) "правильное" else "ошибочное"
                _status.value = "${person.name} · $courseName · записано $kind прохождение (${punches.size} КП)."
                signalSuccess()
            } catch (e: Exception) {
                forgetChip()
                _status.value = e.message ?: "Не удалось записать прохождение"
                signalError()
            } finally {
                _busy.value = false
            }
        }
    }

    private fun personReadyForTestWrite(): StartPerson? {
        if (!_chipReady.value) {
            _status.value = "Приложите чип — участник определится по номеру из протокола."
            return null
        }
        val person = personFromChip()
        if (person == null) {
            val id = _chipLogicalId.value
            _status.value = if (sportiduinoChip && id == null) {
                "На чипе нет номера. Выберите участника в списке ниже — номер чипа запишется с прохождения."
            } else if (id == null) {
                "На чипе нет номера. Сначала выдайте чип на вкладке «Выдача»."
            } else {
                "№ $id нет в стартовом протоколе."
            }
            return null
        }
        return person
    }

    private fun writePreparedTestPunches(io: ChipIo, person: StartPerson, punches: List<Punch>) {
        if (sportiduinoChip) {
            if (!sportiduino()) {
                error("В настройках старта выберите Sportiduino")
            }
            val pages = sportiduinoPages ?: error("Приложите чип и не убирайте его.")
            val lastUser = SportiduinoParser.lastUserPage(pages)
            val parsed = SportiduinoParser.parse(lastUid.orEmpty(), pages)
            val oldCount = parsed.punches.size
            val onChip = parsed.chipNumber
            val firmware = pages.getOrNull(SPORTIDUINO_PAGE_INIT)?.getOrNull(3)?.toInt()?.and(0xFF) ?: 8
            val chipToWrite = onChip ?: resolvedChipNumber(person.id, person.chipNumber)
            val (cleared, unix) = SportiduinoMemory.clockPunchesToUnix(punches)
            val plan = SportiduinoMemory.testCoursePlan(
                punches = unix,
                clearedAt = cleared,
                lastUserPage = lastUser,
                oldPunchCount = oldCount,
                chipNumber = if (onChip == null) chipToWrite else null,
                firmware = firmware,
            )
            io.writeSportiduinoTestCourse(plan)
            val next = pages.map { it.copyOf() }.toMutableList()
            val need = (plan.maxOfOrNull { it.first } ?: 0) + 1
            while (next.size < need) next += ByteArray(4)
            for ((index, data) in plan) {
                if (index >= next.size) continue
                next[index] = data
            }
            sportiduinoPages = next
            _chipLogicalId.value = chipToWrite
            punchCount = punches.size
            pointerEnd = null
            _chipMemoryLog.value = null
            _sessionSummary.value = "№ ${person.id} · чип $chipToWrite · ${punches.size} отметок"
            return
        }
        val order = blockOrder ?: error("Приложите чип и не убирайте его.")
        val logicalId = _chipLogicalId.value ?: person.id
        io.writeTestCourse(order, logicalId, punches, pointerEnd, chipBlockCount)
        pointerEnd = 4 + punches.size
        punchCount = punches.size
        _chipMemoryLog.value = null
        _sessionSummary.value = "№ ${person.id} · ${punches.size} отметок"
    }

    private fun promptStatus() {
        if (_section.value != AppSection.Chip) return
        ensureStationProgramForSystem()
        val id = _newNumber.value.toIntOrNull()
        val person = protocolPerson(id)
        _status.value = when (_mode.value) {
            ChipMode.Issue -> when {
                sportiduino() ->
                    "Приложите чип Sportiduino. Очистим отметки, номер на чипе не меняем. Если номера нет — ошибка."
                id == null || id !in 1..MAX_LOGICAL_ID ->
                    "Введите номер и приложите чип. Фамилия — если нужно найти в списке."
                person != null -> {
                    val who = person.name.ifBlank { "без ФИО" }
                    val dist = person.currentCourse.ifBlank {
                        if (isRogaine(settings.value.sportKind)) "без формата" else "без дистанции"
                    }
                    if (_chipReady.value) {
                        "Чип на месте. Запишу № $id · $who · $dist."
                    } else {
                        "№ $id · $who · $dist. Приложите чип."
                    }
                }
                _chipReady.value ->
                    "Чип на месте. Запишу № $id и добавлю в протокол."
                else ->
                    "№ $id нет в протоколе — выдадим и добавим. Приложите чип."
            }
            ChipMode.Finish -> "Приложите чип — отметки сохранятся"
            ChipMode.Station -> stationPrompt()
            ChipMode.Tests -> testsPrompt()
        }
    }

    private fun stationPrompt(): String {
        val program = _stationProgram.value
        if (program == StationProgram.Inspect) {
            return if (sportiduino()) {
                "Что на чипе. Приложите чип — будет показан тип, запись не выполняется."
            } else {
                "Проверка. Приложите чип — будет показан его режим, запись не выполняется."
            }
        }
        if (program == StationProgram.Control && parsedStationControlNumber() == null) {
            return if (sportiduino()) {
                "Укажите номер КП (1…239), затем приложите запасной чип."
            } else {
                "Укажите номер КП (1…255, кроме 240, 241 и 243), затем приложите чип."
            }
        }
        if (program == StationProgram.ChipNumber && parsedStationChipNumber() == null) {
            return "Укажите номер чипа (1…$MAX_CHIP_NUMBER), затем приложите чип."
        }
        val label = stationProgramLabel(program, parsedStationControlNumber())
        val how = if (stationWritesWithoutConfirm(program)) {
            "Приложите чип — запись начнётся сразу."
        } else {
            "Приложите чип — запись только после подтверждения."
        }
        return "Станция «$label». $how"
    }

    private fun parsedStationControlNumber(): Int? {
        val n = _stationControlNumber.value.toIntOrNull() ?: return null
        return if (sportiduino()) {
            n.takeIf {
                it in 1..239 &&
                    it != SPORTIDUINO_CP_START &&
                    it != SPORTIDUINO_CP_FINISH &&
                    it != SPORTIDUINO_CP_CHECK &&
                    it != SPORTIDUINO_CP_CLEAR
            }
        } else {
            n.takeIf { it in 1..255 && it != CP_START && it != CP_FINISH && it != CP_CLEAR }
        }
    }

    private fun parsedStationChipNumber(): Int? {
        val n = _stationChipNumber.value.toIntOrNull() ?: return null
        return n.takeIf { it in 1..MAX_CHIP_NUMBER }
    }

    private fun stationProgramLabel(
        program: StationProgram,
        controlNumber: Int?,
        activeSpeed: StationActiveSpeed = _stationActiveSpeed.value,
    ): String =
        when (program) {
            StationProgram.Control -> controlNumber?.let { "КП $it" } ?: "КП"
            StationProgram.ChipNumber ->
                parsedStationChipNumber()?.let { "номер чипа $it" } ?: "номер чипа"
            StationProgram.Active -> "${program.title} ${activeSpeed.label}"
            else -> program.title
        }

    private fun ensureStationProgramForSystem() {
        val program = _stationProgram.value
        val next = when {
            sportiduino() && program in setOf(
                StationProgram.Active,
                StationProgram.Passive,
                StationProgram.Battery,
            ) -> StationProgram.Time
            !sportiduino() && program in setOf(
                StationProgram.Time,
                StationProgram.Check,
                StationProgram.ChipNumber,
            ) -> StationProgram.Control
            else -> program
        }
        if (next == program) return
        _stationProgram.value = next
        _stationWritePrompt.value = null
        _stationInspect.value = null
    }

    fun markReading() {
        _busy.value = true
        _chipReady.value = false
        _sessionSummary.value = null
        _status.value = "Читаю чип…"
    }

    fun onReadFailed(message: String) {
        _busy.value = false
        _chipReady.value = false
        _chipLogicalId.value = null
        _chipStationLabel.value = null
        _status.value = message
        signalError()
    }

    fun onChipGone() {
        _chipReady.value = false
        _chipLogicalId.value = null
        _chipStationLabel.value = null
        blockOrder = null
        pointerEnd = null
        sportiduinoChip = false
        sportiduinoPages = null
        _sessionSummary.value = null
        if (!_busy.value) {
            promptStatus()
        }
    }

    fun reportProgress(text: String) {
        _status.value = text
    }

    fun onChipBlocks(uid: String, blocks: List<ByteArray>, declaredBlockCount: Int? = null) {
        val now = System.currentTimeMillis()
        if (uid == lastUid && now - lastAt < 2_000 && _mode.value != ChipMode.Station && !_courseCheckOn.value) {
            _busy.value = false
            return
        }
        lastUid = uid
        lastAt = now
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                val stationWrite = _mode.value == ChipMode.Station &&
                    _section.value == AppSection.Chip &&
                    !_courseCheckOn.value
                if (stationWrite) {
                    if (sportiduino()) {
                        _status.value = "Это чип SFR. На старте выбрана Sportiduino."
                        signalError()
                        return@launch
                    }
                    handleStationRead(blocks, declaredBlockCount)
                    return@launch
                }
                if (_courseCheckOn.value) {
                    _stationWritePrompt.value = null
                }
                if (sportiduino() && _mode.value == ChipMode.Finish && !_courseCheckOn.value) {
                    _status.value = "Этот чип SFR. На старте выбрана Sportiduino."
                    signalError()
                    return@launch
                }
                if (sportiduino() && _mode.value == ChipMode.Issue) {
                    _status.value = "Это чип SFR. На старте выбрана Sportiduino."
                    signalError()
                    return@launch
                }
                sportiduinoChip = false
                sportiduinoPages = null
                val dump = SfrChipParser.parse(uid, blocks, declaredBlockCount)
                blockOrder = dump.blockOrder
                pointerEnd = dump.pointerEnd
                punchCount = dump.punches.size
                chipBlockCount = dump.blockCount
                _chipReady.value = true
                _chipLogicalId.value = dump.logicalId
                _chipStationLabel.value = SfrChipParser.stationRole(blocks)?.let {
                    SfrChipParser.stationCommandLabel(it)
                }
                val station = _chipStationLabel.value
                val label = when {
                    station != null -> "служебный · $station"
                    dump.logicalId != null -> "№ ${dump.logicalId}"
                    else -> "без номера"
                }
                _sessionSummary.value = if (station != null) label else "$label · $punchCount отметок"
                if (_courseCheckOn.value) {
                    handleCourseStationCheck(blocks, dump)
                    return@launch
                }
                when (_mode.value) {
                    ChipMode.Issue -> handleIssueRead(dump.logicalId)
                    ChipMode.Finish -> handleFinishRead(dump, blocks)
                    ChipMode.Station -> Unit
                    ChipMode.Tests -> handleTestsRead()
                }
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось прочитать чип"
                signalError()
            } finally {
                _busy.value = false
            }
        }
    }

    fun onSportiduinoPages(uid: String, pages: List<ByteArray>) {
        val now = System.currentTimeMillis()
        if (uid == lastUid && now - lastAt < 2_000 && _mode.value != ChipMode.Station && !_courseCheckOn.value) {
            _busy.value = false
            return
        }
        lastUid = uid
        lastAt = now
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                val parsed = SportiduinoParser.parse(uid, pages)
                sportiduinoChip = true
                sportiduinoPages = pages
                _chipReady.value = true
                _chipLogicalId.value = parsed.chipNumber
                _chipStationLabel.value = if (parsed.master) "мастер-чип Sportiduino" else null
                punchCount = parsed.punches.size
                chipBlockCount = parsed.pagesRead
                blockOrder = null
                pointerEnd = null
                val label = when {
                    parsed.master -> "мастер-чип Sportiduino"
                    parsed.chipNumber != null -> "чип ${parsed.chipNumber}"
                    else -> "без номера"
                }
                _sessionSummary.value = if (parsed.master) label else "$label · $punchCount отметок"
                if (_mode.value == ChipMode.Station) {
                    if (!sportiduino()) {
                        _status.value = "Этот чип Sportiduino. В настройках старта выберите Sportiduino."
                        signalError()
                        return@launch
                    }
                    handleSportiduinoStation(parsed, pages)
                    return@launch
                }
                if (parsed.master) {
                    _status.value = when (_mode.value) {
                        ChipMode.Tests ->
                            "Это мастер-чип Sportiduino. Учебные отметки на него не пишем. «Считать дамп» покажет полный лог."
                        ChipMode.Issue ->
                            "Это мастер-чип Sportiduino. На выдаче его очищать нельзя."
                        else ->
                            "Это мастер-чип Sportiduino. На финише его принять нельзя."
                    }
                    signalError()
                    return@launch
                }
                if (_courseCheckOn.value) {
                    _status.value = "Эта вкладка пока работает только с чипом SFR."
                    signalError()
                    return@launch
                }
                if (_mode.value == ChipMode.Issue) {
                    if (!sportiduino()) {
                        _status.value = "Этот чип Sportiduino. В настройках старта выберите Sportiduino."
                        signalError()
                        return@launch
                    }
                    handleSportiduinoIssue(parsed)
                    return@launch
                }
                if (_mode.value == ChipMode.Tests) {
                    if (!sportiduino()) {
                        _status.value = "Этот чип Sportiduino. В настройках старта выберите Sportiduino."
                        signalError()
                        return@launch
                    }
                    handleTestsRead()
                    return@launch
                }
                if (_mode.value != ChipMode.Finish) {
                    _status.value = "Эта вкладка пока работает только с чипом SFR."
                    signalError()
                    return@launch
                }
                if (!sportiduino()) {
                    _status.value = "Этот чип Sportiduino. На старте выбрана SFR."
                    signalError()
                    return@launch
                }
                handleSportiduinoFinish(parsed, pages)
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось прочитать чип"
                signalError()
            } finally {
                _busy.value = false
            }
        }
    }

    private suspend fun handleSportiduinoFinish(
        parsed: SportiduinoDump,
        pages: List<ByteArray>,
    ) {
        val dump = parsed.toChipDump()
        val person = dump.logicalId?.let { repository.startList.personByChipNumber(it) }
        val course = person?.currentCourse.orEmpty()
        val rawHex = rawBlocksToHex(pages)
        val personName = person?.name.orEmpty()
        if (!parsed.complete) {
            _finishIncompletePrompt.value = FinishIncompletePrompt(
                dump = dump,
                rawHex = rawHex,
                personName = personName,
                courseName = course,
                message = "Чтение оборвалось до пустой страницы.",
            )
            _status.value = dump.logicalId?.let { "Чип $it: чтение неполное." } ?: "Чтение неполное."
            lastAt = 0
            signalError()
            return
        }
        continueFinishAfterDump(dump, rawHex)
    }

    private suspend fun handleSportiduinoIssue(parsed: SportiduinoDump) {
        val chip = parsed.chipNumber
        if (chip == null) {
            _status.value = "Пустой номер чипа. Выдача номер не записывает — только очистка."
            signalError()
            return
        }
        val person = repository.startList.personByChipNumber(chip)
            ?: people.value.find { resolvedChipNumber(it.id, it.chipNumber) == chip }
        if (person == null) {
            _status.value = "Чипа $chip нет в стартовом протоколе."
            signalError()
            return
        }
        issueSportiduinoClear(person, lastUid.orEmpty())
    }

    private suspend fun handleIssueRead(logicalId: Int?) {
        if (sportiduino()) {
            _status.value = "Это чип SFR. На старте выбрана Sportiduino."
            signalError()
            return
        }
        val draft = issueTarget(logicalId)
        if (draft != null) {
            _status.value = "Выдача № ${draft.first}: проверка…"
            issueToChip(draft.first, draft.second, draft.third)
            return
        }
        if (logicalId != null) {
            val known = people.value.find { it.id == logicalId }
            if (known != null && personNeedsFill(known.name, known.currentCourse)) {
                _selectedId.value = known.id
                _newNumber.value = known.id.toString()
                _newName.value = known.name
                _newCourse.value = known.currentCourse
                openIssueFill(known.id, known.name, known.currentCourse)
                _status.value = if (isRogaine(settings.value.sportKind)) {
                    "№ ${known.id}: заполните ФИО и формат."
                } else {
                    "№ ${known.id}: заполните ФИО и дистанцию."
                }
                return
            }
        }
        _status.value = issueTargetError(logicalId)
        if (_addingNew.value) signalError()
    }

    fun confirmIssueOverwrite() {
        val pending = _issueOverwritePrompt.value ?: return
        _issueOverwritePrompt.value = null
        viewModelScope.launch(Dispatchers.IO) {
            if (sportiduino()) {
                val person = repository.startList.person(pending.id)
                    ?: people.value.find { it.id == pending.id }
                if (person == null) {
                    _status.value = "Участника № ${pending.id} нет в протоколе."
                    signalError()
                    return@launch
                }
                issueSportiduinoClear(person, pending.chipUid, replace = true)
            } else {
                issueToChip(pending.id, pending.name, pending.newCourse, replace = true, uid = pending.chipUid)
            }
        }
    }

    fun dismissFinishNumberConflict() {
        _finishNumberConflictPrompt.value = null
    }

    fun cancelIssueOverwrite() {
        val pending = _issueOverwritePrompt.value
        _issueOverwritePrompt.value = null
        val course = pending?.issuedCourse.orEmpty()
        _status.value = if (course.isNotBlank()) {
            val readyFor = if (isRogaine(settings.value.sportKind)) "формата" else "дистанции"
            "Чип не перезаписан. Готов для $readyFor $course."
        } else {
            "Чип не перезаписан."
        }
    }

    fun confirmIssueFill(name: String, course: String) {
        val prompt = _issueFillPrompt.value ?: return
        _issueFillPrompt.value = null
        viewModelScope.launch(Dispatchers.IO) {
            val existing = repository.startList.person(prompt.id)
            val savedName = name.trim().ifBlank { existing?.name.orEmpty() }
            val savedCourse = course.trim().ifBlank { existing?.currentCourse.orEmpty() }
            repository.startList.upsertLocal(
                prompt.id,
                savedName,
                savedCourse,
                chipNumber = requestedChipNumber(prompt.id) ?: 0,
            )
            val issuedUpdate = issuedCourseUpdate(
                alreadyIssued = existing?.issued == true,
                issuedCourse = existing?.issuedCourse.orEmpty(),
                chosenCourse = savedCourse,
            )
            if (issuedUpdate != null) {
                repository.startList.markIssued(prompt.id, issuedUpdate, existing?.issuedUid.orEmpty())
                runCatching {
                    repository.recordChipIssue(
                        logicalId = prompt.id,
                        uid = existing?.issuedUid.orEmpty(),
                        course = issuedUpdate,
                        overwrite = true,
                    )
                }
                runCatching { repository.publishProtocolSnapshot() }
            }
            val rogaine = isRogaine(settings.value.sportKind)
            _status.value = when {
                savedName.isBlank() && savedCourse.isBlank() ->
                    if (rogaine) {
                        "№ ${prompt.id} в протоколе. ФИО и формат можно указать позже."
                    } else {
                        "№ ${prompt.id} в протоколе. ФИО и дистанцию можно указать позже."
                    }
                savedCourse.isBlank() ->
                    if (rogaine) {
                        "№ ${prompt.id}: ФИО сохранено. Формат можно указать позже."
                    } else {
                        "№ ${prompt.id}: ФИО сохранено. Дистанцию можно указать позже."
                    }
                savedName.isBlank() ->
                    if (rogaine) {
                        "№ ${prompt.id}: формат $savedCourse. ФИО можно указать позже."
                    } else {
                        "№ ${prompt.id}: дистанция $savedCourse. ФИО можно указать позже."
                    }
                else ->
                    "№ ${prompt.id}: $savedName · $savedCourse."
            }
        }
    }

    fun skipIssueFill() {
        val id = _issueFillPrompt.value?.id
        _issueFillPrompt.value = null
        val later = if (isRogaine(settings.value.sportKind)) {
            "ФИО и формат можно указать позже"
        } else {
            "ФИО и дистанцию можно указать позже"
        }
        _status.value = if (id != null) {
            "№ $id в протоколе. $later."
        } else {
            "$later в протоколе."
        }
    }

    private suspend fun handleFinishRead(
        dump: ChipDump,
        blocks: List<ByteArray>,
    ) {
        if (SfrChipParser.stationRole(blocks) != null) {
            _status.value = finishChipError(blocks)
            signalError()
            return
        }
        val person = dump.logicalId?.let { repository.startList.personByChipNumber(it) }
        val course = person?.currentCourse.orEmpty()
        val rawHex = rawBlocksToHex(blocks)
        val personName = person?.name.orEmpty()
        val integrity = FinishReadIntegrity.check(blocks, dump.blockCount)
        if (!integrity.ok) {
            _finishIncompletePrompt.value = FinishIncompletePrompt(
                dump = dump,
                rawHex = rawHex,
                personName = personName,
                courseName = course,
                message = integrity.message,
            )
            _status.value = dump.logicalId?.let { "№ $it: чтение неполное." } ?: "Чтение неполное."
            lastAt = 0
            signalError()
            return
        }
        continueFinishAfterDump(dump, rawHex)
    }

    fun rereadIncompleteFinish() {
        val pending = _finishIncompletePrompt.value ?: return
        _finishIncompletePrompt.value = null
        lastAt = 0
        val id = pending.dump.logicalId
        _status.value = if (id != null) {
            "№ $id не записан. Уберите чип и приложите ещё раз."
        } else {
            "Чтение не записано. Уберите чип и приложите ещё раз."
        }
    }

    fun confirmIncompleteFinish() {
        val pending = _finishIncompletePrompt.value ?: return
        _finishIncompletePrompt.value = null
        viewModelScope.launch(Dispatchers.IO) {
            continueFinishAfterDump(pending.dump, pending.rawHex)
        }
    }

    private suspend fun continueFinishAfterDump(dump: ChipDump, rawHex: String) {
        val chipNumbers = repository.startList.peopleNow().map { it.chipNumber }
        if (finishNeedsIdentityPrompt(dump.logicalId, chipNumbers)) {
            val hint = suggestedPersonByUid(dump.uid)
            _finishIdentityPrompt.value = FinishIdentityPrompt(
                dump = dump,
                rawHex = rawHex,
                chipNumber = dump.logicalId,
                suggestedId = hint?.id,
                suggestedName = hint?.name.orEmpty(),
            )
            lastAt = 0
            _status.value = if (dump.logicalId == null) {
                if (isSportiduinoPunching(dump.punchingSystem)) {
                    "На чипе нет номера чипа. ${dump.punches.size} отметок."
                } else {
                    "На чипе нет номера. ${dump.punches.size} отметок."
                }
            } else if (isSportiduinoPunching(dump.punchingSystem)) {
                "Чип ${dump.logicalId} нет в стартовом протоколе. ${dump.punches.size} отметок."
            } else {
                "№ ${dump.logicalId} нет в стартовом протоколе. ${dump.punches.size} отметок."
            }
            signalError()
            return
        }
        val person = dump.logicalId?.let { repository.startList.personByChipNumber(it) }
        commitFinishRead(
            dump.copy(
                logicalId = person?.id,
                chipNumber = dump.chipNumber ?: dump.logicalId,
            ),
            rawHex,
            person?.name.orEmpty(),
            person?.currentCourse.orEmpty(),
        )
    }

    fun confirmFinishIdentity(typed: String) {
        val pending = _finishIdentityPrompt.value ?: return
        val id = typed.toIntOrNull()
        if (id == null || id <= 0) {
            _status.value = "Укажите номер из стартового протокола."
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            val person = repository.startList.personByChipNumber(id) ?: repository.startList.person(id)
            if (person == null) {
                _status.value = "№ $id нет в стартовом протоколе."
                return@launch
            }
            _finishIdentityPrompt.value = null
            commitFinishRead(
                pending.dump.copy(
                    logicalId = person.id,
                    chipNumber = pending.dump.chipNumber ?: pending.dump.logicalId,
                ),
                pending.rawHex,
                person.name,
                person.currentCourse,
            )
        }
    }

    fun confirmFinishIdentityError() {
        val pending = _finishIdentityPrompt.value ?: return
        _finishIdentityPrompt.value = null
        viewModelScope.launch(Dispatchers.IO) {
            commitFinishRead(
                pending.dump.copy(logicalId = null),
                pending.rawHex,
                "",
                "",
            )
        }
    }

    fun cancelFinishIdentity() {
        _finishIdentityPrompt.value = null
        lastAt = 0
        _status.value = "Финиш не записан."
    }

    private fun suggestedPersonByUid(uid: String): StartPerson? {
        val nuid = normalizeChipUid(uid)
        if (nuid.isEmpty()) return null
        return people.value.find { normalizeChipUid(it.issuedUid) == nuid }
    }

    private suspend fun commitFinishRead(
        dump: ChipDump,
        rawHex: String,
        personName: String,
        course: String,
    ) {
        val finishCp = settings.value.finishCp.takeIf { it > 0 } ?: CP_FINISH
        if (!dump.hasPunch(finishCp)) {
            val now = LocalTime.now()
            _finishMissingPrompt.value = FinishMissingPrompt(
                dump = dump,
                rawHex = rawHex,
                personName = personName,
                courseName = course,
                finishCp = finishCp,
                finish = Punch(finishCp, now.hour, now.minute, now.second),
            )
            val who = dump.logicalId?.let { "№ $it" } ?: "без номера"
            _status.value = "$who: нет отметки финиша (КП $finishCp)."
            signalError()
            return
        }
        saveFinishDump(dump, rawHex, personName, course, replace = false)
    }

    fun confirmMissingFinish() {
        val pending = _finishMissingPrompt.value ?: return
        _finishMissingPrompt.value = null
        viewModelScope.launch(Dispatchers.IO) {
            saveFinishDump(
                pending.dump.withPunch(pending.finish),
                pending.rawHex,
                pending.personName,
                pending.courseName,
                replace = false,
            )
        }
    }

    fun skipMissingFinish() {
        val pending = _finishMissingPrompt.value ?: return
        _finishMissingPrompt.value = null
        viewModelScope.launch(Dispatchers.IO) {
            saveFinishDump(
                pending.dump,
                pending.rawHex,
                pending.personName,
                pending.courseName,
                replace = false,
            )
        }
    }

    fun confirmFinishReplace() {
        val pending = _finishReplacePrompt.value ?: return
        _finishReplacePrompt.value = null
        viewModelScope.launch(Dispatchers.IO) {
            saveFinishDump(
                pending.dump,
                pending.rawHex,
                pending.personName,
                pending.courseName,
                replace = true,
            )
        }
    }

    fun confirmFinishKeepBoth() {
        val pending = _finishReplacePrompt.value ?: return
        _finishReplacePrompt.value = null
        viewModelScope.launch(Dispatchers.IO) {
            saveFinishDump(
                pending.dump,
                pending.rawHex,
                pending.personName,
                pending.courseName,
                replace = false,
                keepBoth = true,
            )
        }
    }

    fun cancelFinishReplace() {
        val pending = _finishReplacePrompt.value
        _finishReplacePrompt.value = null
        val id = pending?.logicalId?.toString() ?: "без номера"
        _status.value = "№ $id не перезаписан."
    }

    fun confirmFinishCsvOverwrite() {
        applyPendingFinishCsv(overwrite = true)
    }

    fun confirmFinishCsvNewOnly() {
        applyPendingFinishCsv(overwrite = false)
    }

    fun cancelFinishCsvImport() {
        pendingFinishCsv = null
        _finishCsvPrompt.value = null
        _status.value = "CSV не загружен."
    }

    private suspend fun importFinishCsv(text: String): String {
        val preview = repository.previewFinishCsv(text)
        if (preview.fresh.isEmpty() && preview.conflicts.isEmpty()) {
            error("В файле нет финишных отметок")
        }
        if (preview.conflicts.isEmpty()) {
            return applyFinishCsv(preview, overwrite = false)
        }
        pendingFinishCsv = preview
        _finishCsvPrompt.value = FinishCsvPrompt(
            addedCount = preview.fresh.size,
            conflictCount = preview.conflicts.size,
            conflictLabels = preview.conflicts.take(8).map { row ->
                val id = row.dump.logicalId?.toString() ?: "—"
                val course = row.courseName.ifBlank { "без дистанции" }
                "№ $id $course"
            },
        )
        return "В CSV ${preview.conflicts.size} уже есть в результатах."
    }

    private fun applyPendingFinishCsv(overwrite: Boolean) {
        val preview = pendingFinishCsv ?: return
        pendingFinishCsv = null
        _finishCsvPrompt.value = null
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                _status.value = applyFinishCsv(preview, overwrite)
            } catch (e: Exception) {
                _status.value = e.message ?: "Ошибка CSV"
            } finally {
                _busy.value = false
            }
        }
    }

    private suspend fun applyFinishCsv(preview: FinishCsvImportPreview, overwrite: Boolean): String {
        val stats = repository.importFinishCsv(preview, overwrite)
        repository.requestLiveSend()
        val parts = ArrayList<String>()
        parts += "добавлено ${stats.added}"
        if (overwrite) {
            parts += "перезаписано ${stats.overwritten}"
        } else if (preview.conflicts.isNotEmpty()) {
            parts += "${preview.conflicts.size} уже были, не менялись"
        }
        return "CSV: ${parts.joinToString(", ")}."
    }

    private suspend fun saveFinishDump(
        dump: ChipDump,
        rawHex: String,
        personName: String,
        course: String,
        replace: Boolean,
        keepBoth: Boolean = false,
    ) {
        val who = personName.ifBlank { dump.logicalId?.let { "№ $it" } ?: "без номера" }
        val dist = course.ifBlank { "без дистанции" }
        when (
            val result = repository.enqueue(
                dump,
                rawHex,
                personName,
                course,
                replace = replace,
                keepBoth = keepBoth,
            )
        ) {
            is EnqueueResult.Duplicate -> {
                _finishReplacePrompt.value = FinishReplacePrompt(
                    logicalId = result.logicalId,
                    courseName = result.courseName,
                    dump = dump,
                    rawHex = rawHex,
                    personName = personName,
                )
                _status.value = "Данные с чипа ${result.logicalId ?: "—"} уже есть ($dist)."
            }
            is EnqueueResult.Saved -> {
                repository.requestLiveSend()
                if (result.numberConflict) {
                    val id = dump.logicalId ?: 0
                    _finishNumberConflictPrompt.value = FinishNumberConflictPrompt(
                        logicalId = id,
                        newUid = dump.uid,
                        otherUid = result.otherUid,
                    )
                    _status.value =
                        "№ $id: дубль финиша на этой дистанции. Оба результата сохранены как конфликт."
                    signalError()
                } else {
                    val saved = if (result.snapshotError == null) {
                        "$who · ${dump.punches.size} отметок сохранено, chip-queue.json записан."
                    } else {
                        "$who · в очереди, chip-queue.json не записан: ${result.snapshotError}"
                    }
                    val hint = ChipCellLog.hintFromRawHex(rawHex)
                        ?.takeIf { !isSportiduinoPunching(dump.punchingSystem) }
                    _status.value = if (hint == null) {
                        saved
                    } else {
                        "$saved Возможна ошибка считки: $hint. Полный лог — вкладка «Тесты»."
                    }
                    signalSuccess()
                    maybeAskPrint(dump.logicalId, course)
                }
            }
        }
    }

    private fun issueTarget(@Suppress("UNUSED_PARAMETER") logicalId: Int?): Triple<Int, String, String>? {
        val typed = _newNumber.value.toIntOrNull()
        val selected = _selectedId.value?.let { id -> people.value.find { it.id == id } }
        val id = typed ?: selected?.id
        if (id == null || id !in 1..MAX_LOGICAL_ID) return null
        val person = protocolPerson(id)
        val name = person?.name?.ifBlank { _newName.value.trim() } ?: _newName.value.trim()
        val course = person?.currentCourse?.ifBlank { _newCourse.value.trim() } ?: _newCourse.value.trim()
        return Triple(id, name, course)
    }

    private fun unfinishedIssuedCourse(id: Int): String? {
        val person = people.value.find { it.id == id } ?: return null
        if (!person.issued) return null
        val issued = person.issuedCourse.ifBlank { person.currentCourse }.trim()
        if (issued.isBlank()) return null
        return if (issuedCourseHasFinish(person)) null else issued
    }

    private fun issuedCourseHasFinish(person: StartPerson): Boolean {
        if (!person.issued) return false
        val issued = person.issuedCourse.ifBlank { person.currentCourse }.trim()
        if (issued.isBlank()) return false
        val key = courseKey(issued)
        return items.value.any { item ->
            item.logicalId == person.id &&
                courseKey(item.courseName.ifBlank { issued }) == key
        }
    }

    private suspend fun issueSportiduinoClear(person: StartPerson, uid: String, replace: Boolean = false) {
        val io = chipIo
        val pages = sportiduinoPages
        if (!_chipReady.value || io == null || pages == null) {
            _status.value = "Приложите чип и не убирайте его."
            return
        }
        val id = person.id
        val name = person.name
        val course = person.currentCourse
        if (!replace) {
            val uidConflict = classifyIssueUid(
                id,
                uid,
                people.value.map {
                    IssuedChipRef(it.id, it.issued, it.issuedUid, hasFinish = issuedCourseHasFinish(it))
                },
            )
            if (uidConflict.kind != IssueUidConflict.None) {
                val kind = when (uidConflict.kind) {
                    IssueUidConflict.NumberBoundOtherChip -> IssueOverwriteKind.NumberBoundOtherChip
                    IssueUidConflict.ChipBoundOtherNumber -> IssueOverwriteKind.ChipBoundOtherNumber
                    IssueUidConflict.NumberIssuedUnknownChip -> IssueOverwriteKind.NumberIssuedUnknownChip
                    IssueUidConflict.None -> IssueOverwriteKind.CourseAlreadyIssued
                }
                val other = uidConflict.otherId?.let { otherId -> people.value.find { it.id == otherId } }
                _issueOverwritePrompt.value = IssueOverwritePrompt(
                    id = id,
                    name = name,
                    issuedCourse = other?.issuedCourse?.ifBlank { other.currentCourse }
                        .orEmpty()
                        .ifBlank { unfinishedIssuedCourse(id).orEmpty() },
                    newCourse = course,
                    kind = kind,
                    otherId = uidConflict.otherId,
                    boundUid = uidConflict.boundUid,
                    chipUid = uid,
                )
                _status.value = when (kind) {
                    IssueOverwriteKind.NumberBoundOtherChip -> "№ $id уже привязан к другому чипу."
                    IssueOverwriteKind.ChipBoundOtherNumber ->
                        "Этот чип уже выдан как № ${uidConflict.otherId}."
                    IssueOverwriteKind.NumberIssuedUnknownChip ->
                        "№ $id уже отмечен как выданный."
                    IssueOverwriteKind.CourseAlreadyIssued -> "Перезаписать чип?"
                }
                return
            }
            val issued = unfinishedIssuedCourse(id)
            if (issued != null) {
                _issueOverwritePrompt.value = IssueOverwritePrompt(
                    id = id,
                    name = name,
                    issuedCourse = issued,
                    newCourse = course,
                    kind = IssueOverwriteKind.CourseAlreadyIssued,
                    chipUid = uid,
                )
                _status.value = if (isRogaine(settings.value.sportKind)) {
                    "Чип уже готов для формата $issued."
                } else {
                    "Чип уже готов для дистанции $issued."
                }
                return
            }
        }
        try {
            val chip = resolvedChipNumber(person.id, person.chipNumber)
            _status.value = "Выдача № $id: очистка…"
            val lastUser = SportiduinoParser.lastUserPage(pages)
            val clearedAt = System.currentTimeMillis() / 1000
            val plan = SportiduinoMemory.clearOnlyPlan(clearedAt, lastUser)
            io.writeSportiduinoTestCourse(plan)
            val next = pages.map { it.copyOf() }.toMutableList()
            val need = (plan.maxOfOrNull { it.first } ?: 0) + 1
            while (next.size < need) next += ByteArray(4)
            for ((index, data) in plan) {
                if (index >= next.size) continue
                next[index] = data
            }
            sportiduinoPages = next
            punchCount = 0
            _chipLogicalId.value = chip
            _status.value = "Выдача № $id: сохранение в протокол…"
            repository.startList.upsertLocal(
                id,
                name,
                course,
                chipNumber = person.chipNumber.takeIf { it > 0 } ?: chip,
            )
            val teamNote = assignSavedPersonTeam(id)
            repository.startList.markIssued(id, course, uid)
            runCatching {
                repository.recordChipIssue(
                    logicalId = id,
                    uid = uid,
                    course = course,
                    overwrite = replace,
                )
            }
            runCatching { repository.publishProtocolSnapshot() }
            val nextMate = nextUnissuedTeammate(id)
            _query.value = ""
            _sessionSummary.value = "№ $id · чип $chip · 0 отметок"
            val issued = if (name.isBlank()) {
                "№ $id · чип $chip. Чип очищен, выдан."
            } else {
                "$name № $id · чип $chip. Чип очищен, выдан."
            }
            val teamPart = teamNote?.let { " $it." } ?: ""
            if (nextMate != null) {
                _newNumber.value = nextMate.toString()
                syncIssueNumber(nextMate.toString())
                _status.value = "$issued$teamPart Далее № $nextMate."
            } else {
                _status.value = "$issued$teamPart"
            }
            signalSuccess()
        } catch (e: Exception) {
            forgetChip()
            _status.value = e.message ?: "Не удалось очистить чип"
            signalError()
        }
    }

    private suspend fun issueToChip(
        id: Int,
        name: String,
        course: String,
        replace: Boolean = false,
        uid: String = lastUid.orEmpty(),
    ) {
        val order = blockOrder
        val io = chipIo
        if (!_chipReady.value || order == null || io == null) {
            _status.value = "Приложите чип и не убирайте его."
            return
        }
        if (!replace) {
            val uidConflict = classifyIssueUid(
                id,
                uid,
                people.value.map {
                    IssuedChipRef(it.id, it.issued, it.issuedUid, hasFinish = issuedCourseHasFinish(it))
                },
            )
            if (uidConflict.kind != IssueUidConflict.None) {
                val kind = when (uidConflict.kind) {
                    IssueUidConflict.NumberBoundOtherChip -> IssueOverwriteKind.NumberBoundOtherChip
                    IssueUidConflict.ChipBoundOtherNumber -> IssueOverwriteKind.ChipBoundOtherNumber
                    IssueUidConflict.NumberIssuedUnknownChip -> IssueOverwriteKind.NumberIssuedUnknownChip
                    IssueUidConflict.None -> IssueOverwriteKind.CourseAlreadyIssued
                }
                val other = uidConflict.otherId?.let { otherId -> people.value.find { it.id == otherId } }
                _issueOverwritePrompt.value = IssueOverwritePrompt(
                    id = id,
                    name = name,
                    issuedCourse = other?.issuedCourse?.ifBlank { other.currentCourse }
                        .orEmpty()
                        .ifBlank { unfinishedIssuedCourse(id).orEmpty() },
                    newCourse = course,
                    kind = kind,
                    otherId = uidConflict.otherId,
                    boundUid = uidConflict.boundUid,
                    chipUid = uid,
                )
                _status.value = when (kind) {
                    IssueOverwriteKind.NumberBoundOtherChip -> "№ $id уже привязан к другому чипу."
                    IssueOverwriteKind.ChipBoundOtherNumber ->
                        "Этот чип уже выдан как № ${uidConflict.otherId}."
                    IssueOverwriteKind.NumberIssuedUnknownChip ->
                        "№ $id уже отмечен как выданный."
                    IssueOverwriteKind.CourseAlreadyIssued -> "Перезаписать чип?"
                }
                return
            }
            val issued = unfinishedIssuedCourse(id)
            if (issued != null) {
                _issueOverwritePrompt.value = IssueOverwritePrompt(
                    id = id,
                    name = name,
                    issuedCourse = issued,
                    newCourse = course,
                    kind = IssueOverwriteKind.CourseAlreadyIssued,
                    chipUid = uid,
                )
                _status.value = if (isRogaine(settings.value.sportKind)) {
                    "Чип уже готов для формата $issued."
                } else {
                    "Чип уже готов для дистанции $issued."
                }
                return
            }
        }
        try {
            _status.value = "Выдача № $id: подготовка…"
            io.issue(order, id, pointerEnd, chipBlockCount)
            _status.value = "Выдача № $id: сохранение в протокол…"
            repository.startList.upsertLocal(id, name, course, chipNumber = id)
            val teamNote = assignSavedPersonTeam(id)
            repository.startList.markIssued(id, course, uid)
            runCatching {
                repository.recordChipIssue(
                    logicalId = id,
                    uid = uid,
                    course = course,
                    overwrite = replace,
                )
            }
            runCatching { repository.publishProtocolSnapshot() }
            val nextMate = nextUnissuedTeammate(id)
            _query.value = ""
            _newName.value = ""
            _newGender.value = ""
            _newBirth.value = ""
            _extraCourse.value = ""
            pointerEnd = 5
            punchCount = 0
            _sessionSummary.value = "№ $id · 0 отметок"
            val issued = if (name.isBlank()) {
                "№ $id. Чип выдан."
            } else {
                "$name № $id. Чип выдан."
            }
            val teamPart = teamNote?.let { " $it." } ?: ""
            if (nextMate != null) {
                _newNumber.value = nextMate.toString()
                syncIssueNumber(nextMate.toString())
                _status.value = "$issued$teamPart Далее № $nextMate."
            } else {
                _selectedId.value = null
                _addingNew.value = false
                _newNumber.value = ""
                _newCourse.value = ""
                _status.value = "$issued$teamPart"
            }
            signalSuccess()
            if (shouldAskIssueFill(name, course) && nextMate == null) {
                openIssueFill(id, name, course)
            }
        } catch (e: Exception) {
            forgetChip()
            _status.value = e.message ?: "Не удалось выдать чип"
            signalError()
        }
    }

    fun setCurrentCourse(course: String) {
        val id = _selectedId.value ?: return
        if (course.isBlank()) return
        viewModelScope.launch(Dispatchers.IO) {
            repository.startList.setCurrentCourse(id, course)
            val person = repository.startList.person(id)
            if (_mode.value == ChipMode.Issue && person != null && sportiduino()) {
                val chip = requestedChipNumber(person.id) ?: resolvedChipNumber(person.id, person.chipNumber)
                saveSportiduinoBinding(person.id, chip)
            } else if (_mode.value == ChipMode.Issue && _chipReady.value && person != null) {
                issueToChip(person.id, person.name, course)
            } else {
                _status.value = if (isRogaine(settings.value.sportKind)) {
                    "Текущий формат: $course. Приложите чип."
                } else {
                    "Текущая дистанция: $course. Приложите чип."
                }
            }
        }
    }

    fun addSelectedCourse() {
        val id = _selectedId.value ?: return
        val course = _extraCourse.value.trim()
        if (course.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            val person = repository.startList.person(id) ?: return@launch
            repository.startList.upsertLocal(
                id,
                person.name,
                course,
                person.courses,
                chipNumber = person.chipNumber,
            )
            _extraCourse.value = ""
            _status.value = "Добавлена $course. Приложите чип."
        }
    }

    fun dismissStatus() {
        promptStatus()
    }

    fun reloadStartList(force: Boolean = true) {
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { repository.republishSnapshot() }
            val note = importUsbPack(quiet = !force) 
            if (force) {
                _status.value = note ?: "Файл протокола не найден"
            } else if (note != null && !_busy.value) {
                _status.value = note
            }
        }
    }

    fun pollStartList() {
        if (_busy.value) return
        viewModelScope.launch(Dispatchers.IO) {
            val note = importUsbPack(quiet = true) ?: return@launch
            if (!_busy.value) {
                _status.value = note
            }
        }
    }

    private suspend fun importUsbPack(quiet: Boolean): String? {
        val sport = settings.value.sportKind
        if (isRogaine(sport)) {
            val hasPeople = repository.startList.peopleNow().isNotEmpty()
            val hasCourses = repository.startList.coursesNow().isNotEmpty()
            if (quiet && (hasPeople || hasCourses)) return null
            return importUsbEventPack(replace = true, required = !quiet)
        }
        return repository.startList.reloadFromUsb(quiet = quiet, sport = sport)
    }

    private suspend fun importUsbEventPack(replace: Boolean, required: Boolean = true): String? {
        val (pack, error) = repository.startList.readUsbEventPack()
        val loaded = pack ?: return if (required) error ?: "Файл пакета не найден" else null
        repository.startList.sportMismatch(loaded.sport, settings.value.sportKind)?.let {
            return if (required) it else null
        }
        return repository.applyRogaineEventPack(loaded, replace)
    }

    private suspend fun importEventPackJson(text: String): String {
        if (!isRogaine(settings.value.sportKind)) {
            error("Пакет JSON — для старта «Рогейн».")
        }
        val pack = repository.startList.readEventPackJson(text)
        repository.startList.sportMismatch(pack.sport, settings.value.sportKind)?.let { error(it) }
        return repository.applyRogaineEventPack(pack, pendingCsvReset)
            .replace("Пакет старта:", "Пакет JSON:")
    }

    private fun handleCourseStationCheck(blocks: List<ByteArray>, dump: ChipDump) {
        val name = _courseCheckName.value.trim()
        val course = courses.value.find { it.name.equals(name, true) }
        if (course == null) {
            _courseCheckReport.value = null
            _status.value = "Выберите дистанцию для проверки станций."
            signalError()
            return
        }
        if (SfrChipParser.stationRole(blocks) != null && dump.punches.isEmpty()) {
            _courseCheckReport.value = null
            _status.value = "Это карта станции, а не чип с отметками. Очистите чип и отметьтесь на станциях."
            signalError()
            return
        }
        val now = java.util.Calendar.getInstance()
        val nowSeconds = now.get(java.util.Calendar.HOUR_OF_DAY) * 3600 +
            now.get(java.util.Calendar.MINUTE) * 60 +
            now.get(java.util.Calendar.SECOND)
        val report = StationCourseCheck.check(
            course.controls,
            dump.punches,
            nowSeconds = nowSeconds,
            clearedAt = dump.clearedAt,
        )
        _courseCheckReport.value = report
        _status.value = when {
            !report.ok -> "«${course.name}»: проверка станций не сошлась."
            report.attention -> "«${course.name}»: есть повтор номера, посмотрите замечание."
            else -> "«${course.name}»: старт, финиш и все КП есть."
        }
        if (report.ok) signalSuccess() else signalError()
    }

    fun clearMarks() {
        val order = blockOrder
        val end = pointerEnd
        val count = chipBlockCount
        val io = chipIo
        if (!_chipReady.value || order == null || io == null) return
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            _status.value = "Очистка отметок…"
            try {
                io.clearMarks(order, end, count)
                pointerEnd = 5
                punchCount = 0
                _sessionSummary.value = "${sessionLabel()} · 0 отметок"
                if (_courseCheckOn.value) {
                    _courseCheckReport.value = null
                    _status.value = "Отметки очищены. Отметьтесь на всех станциях и приложите чип."
                } else {
                    _status.value = "Отметки очищены."
                }
                signalSuccess()
            } catch (e: Exception) {
                forgetChip()
                _status.value = e.message ?: "Не удалось очистить отметки"
                signalError()
            } finally {
                _busy.value = false
            }
        }
    }

    fun writeLogicalId() {
        val id = selectedIssueId() ?: return
        val order = blockOrder
        val io = chipIo
        if (!_chipReady.value || order == null || io == null) return
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                io.writeLogicalId(order, id)
                _sessionSummary.value = "№ $id · $punchCount отметок"
                _status.value = "Номер $id записан."
                signalSuccess()
            } catch (e: Exception) {
                forgetChip()
                _status.value = e.message ?: "Не удалось записать номер"
                signalError()
            } finally {
                _busy.value = false
            }
        }
    }

    private fun selectedIssueId(): Int? {
        if (_addingNew.value) return _newNumber.value.toIntOrNull()
        return _selectedId.value
    }

    private fun sportiduino(): Boolean = isSportiduinoPunching(settings.value.punchingSystem)

    private fun requestedChipNumber(startId: Int): Int? {
        if (!sportiduino()) return startId
        val raw = _newChipNumber.value.trim()
        if (raw.isEmpty()) return startId
        val chip = raw.toIntOrNull() ?: return null
        return chip.takeIf { it in 1..MAX_CHIP_NUMBER }
    }

    private fun chipConflictMessage(startId: Int, chip: Int): String? {
        val other = people.value.find {
            it.id != startId && resolvedChipNumber(it.id, it.chipNumber) == chip
        }
        return other?.let { "Номер чипа $chip уже стоит у № ${it.id}" }
    }

    private suspend fun saveSportiduinoBinding(id: Int, chip: Int) {
        val existing = repository.startList.person(id)
        val name = existing?.name?.ifBlank { _newName.value.trim() } ?: _newName.value.trim()
        val course = existing?.currentCourse?.ifBlank { _newCourse.value.trim() } ?: _newCourse.value.trim()
        repository.startList.upsertLocal(
            id,
            name,
            course,
            gender = storedPersonGender(_newGender.value).ifBlank { existing?.gender.orEmpty() },
            birthDate = storedBirthDate(_newBirth.value).ifBlank { existing?.birthDate.orEmpty() },
            chipNumber = chip,
        )
        assignSavedPersonTeam(id)
        repository.event.markLivePending()
        runCatching { repository.republishSnapshot() }
        _newChipNumber.value = chip.toString()
        chipNumberEdited = false
        _status.value = "№ $id · чип $chip записан в протокол. Запись на чип Sportiduino будет позже."
        signalSuccess()
    }

    private fun protocolPerson(id: Int?): StartPerson? =
        id?.let { n -> people.value.find { it.id == n } }

    private fun issueTargetError(logicalId: Int?): String {
        val id = _newNumber.value.toIntOrNull()
        return when {
            id == null || id !in 1..MAX_LOGICAL_ID ->
                "Введите номер и приложите чип."
            logicalId != null ->
                "№ $logicalId на чипе. Введите номер, чтобы выдать, или заполните карточку участника."
            else ->
                "Введите номер и приложите чип."
        }
    }

    private fun personNeedsFill(name: String, course: String): Boolean =
        name.isBlank() || course.isBlank()

    private fun shouldAskIssueFill(name: String, course: String): Boolean {
        if (isRogaine(settings.value.sportKind)) return course.isBlank()
        return personNeedsFill(name, course)
    }

    private fun openIssueFill(id: Int, name: String, course: String) {
        _issueFillPrompt.value = IssueFillPrompt(id = id, name = name, course = course)
    }

    private fun sessionLabel(): String {
        val id = selectedIssueId() ?: return "без номера"
        return "№ $id"
    }

    private fun personFromChip(): StartPerson? {
        val chip = _chipLogicalId.value
        if (chip != null) {
            people.value.find { it.id == chip }?.let { return it }
            people.value.find { resolvedChipNumber(it.id, it.chipNumber) == chip }?.let { return it }
        }
        val picked = _testPersonId.value ?: _selectedId.value
        return picked?.let { id -> people.value.find { it.id == id } }
    }

    private fun applyTestCourseFromChip() {
        val person = personFromChip()
        _testCourse.value = person?.currentCourse
            ?.takeIf { it.isNotBlank() }
            ?: person?.courses?.firstOrNull().orEmpty()
    }

    private fun testsPrompt(): String {
        if (!_chipReady.value) {
            return if (sportiduino()) {
                "Приложите чип Sportiduino. Участник определится по номеру чипа."
            } else {
                "Приложите чип — участник определится по номеру из протокола"
            }
        }
        val id = _chipLogicalId.value
        if (id == null) {
            val station = _chipStationLabel.value
            return when {
                station != null ->
                    "Служебный чип: $station. «Считать дамп» покажет полный лог."
                sportiduinoChip -> {
                    val person = personFromChip()
                    if (person != null) {
                        "№ ${person.id} · ${person.name}. На чипе нет номера — запишем ${resolvedChipNumber(person.id, person.chipNumber)} вместе с прохождением."
                    } else {
                        "На чипе нет номера. Выберите участника в списке — номер чипа запишется с прохождения."
                    }
                }
                else -> "На чипе нет номера. Сначала выдайте чип на вкладке «Выдача»."
            }
        }
        val person = personFromChip()
            ?: return "Чип $id нет в стартовом протоколе."
        val chipNote = resolvedChipNumber(person.id, person.chipNumber).let { chip ->
            if (chip != person.id) "чип $chip · " else ""
        }
        if (isRogaine(settings.value.sportKind)) {
            return "№ ${person.id} · $chipNote${person.name}. «Случайные КП» запишет прохождение, «Считать дамп» — полный лог."
        }
        val course = _testCourse.value.trim().ifBlank { person.currentCourse }
        return if (course.isBlank()) {
            "№ ${person.id} · $chipNote${person.name}. Выберите дистанцию."
        } else {
            "№ ${person.id} · $chipNote${person.name}. «Правильное» / «Ошибочное» запишет прохождение, «Считать дамп» — полный лог."
        }
    }

    private fun finishChipError(blocks: List<ByteArray>): String {
        val what = SfrChipParser.stationRole(blocks)?.let {
            "Это ${SfrChipParser.stationCommandLabel(it.command, it.cp)}."
        } ?: "На чипе нет логического номера участника. Сначала выдайте его на вкладке «Выдача»."
        return "Этот чип нельзя принять на финише. $what"
    }

    private fun handleTestsRead() {
        applyTestCourseFromChip()
        _status.value = testsPrompt()
    }

    fun readChipDump() {
        val io = chipIo
        if (!_chipReady.value || io == null) {
            _status.value = "Приложите чип и не убирайте его. Затем нажмите «Считать дамп»."
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                _status.value = "Читаю полный дамп…"
                val log = if (sportiduinoChip) {
                    val (uid, pages) = io.readAllSportiduinoPages()
                    sportiduinoPages = pages
                    ChipCellLog.fromSportiduino(uid, pages)
                } else {
                    val (uid, blocks) = io.readAllBlocks()
                    ChipCellLog.fromRaw(uid, blocks, blocks.size)
                }
                _chipMemoryLog.value = log
                pointerEnd = log.pointerEnd
                chipBlockCount = log.blockCount
                val file = repository.event.saveChipLog(log.format(), log.logicalId, log.uid)
                val kind = log.kindLine?.let { "$it. " }.orEmpty()
                _status.value = if (log.hint != null) {
                    "${kind}Внимание: ${log.hint}. Полный лог: ${file.name}."
                } else {
                    "${kind}Полный лог сохранён: ${file.name}."
                }
                signalSuccess()
            } catch (e: Exception) {
                forgetChip()
                _status.value = e.message ?: "Не удалось считать дамп"
                signalError()
            } finally {
                _busy.value = false
            }
        }
    }

    fun shareChipLog() {
        val log = _chipMemoryLog.value
        if (log == null) {
            _status.value = "Сначала нажмите «Считать дамп», не убирая чип."
            return
        }
        _csvExport.value = listOf(log.fileName() to log.format())
    }

    private suspend fun handleSportiduinoStation(parsed: SportiduinoDump, pages: List<ByteArray>) {
        if (_mode.value != ChipMode.Station) return
        val program = _stationProgram.value
        val controlNumber = parsedStationControlNumber()
        if (program == StationProgram.Inspect) {
            _stationWritePrompt.value = null
            val text = SportiduinoMemory.describeMasterChip(pages)
            _stationInspect.value = text
            _status.value = text
            return
        }
        if (program in setOf(StationProgram.Active, StationProgram.Passive, StationProgram.Battery)) {
            _status.value = "Эта программа станции только для SFR."
            signalError()
            return
        }
        if (program == StationProgram.ChipNumber) {
            val chipNumber = parsedStationChipNumber()
            if (chipNumber == null) {
                _status.value = "Укажите номер чипа (1…$MAX_CHIP_NUMBER)."
                signalError()
                return
            }
            if (!parsed.master && parsed.chipNumber != null) {
                _status.value = "На чипе уже номер ${parsed.chipNumber}. Здесь его не меняем."
                signalError()
                return
            }
            _stationWritePrompt.value = StationWritePrompt(
                program = program,
                controlNumber = null,
                chipNumber = chipNumber,
                fromMaster = parsed.master,
            )
            _status.value = if (parsed.master) {
                "Это мастер-чип. Подтвердите запись номера $chipNumber."
            } else {
                "На чипе нет номера. Подтвердите запись номера $chipNumber."
            }
            return
        }
        if (program == StationProgram.Control && controlNumber == null) {
            _status.value = "Укажите номер КП (1…239)."
            signalError()
            return
        }
        writeSportiduinoMaster(program, controlNumber)
    }

    private suspend fun writeSportiduinoParticipantNumber(pending: StationWritePrompt) {
        val io = chipIo
        val pages = sportiduinoPages
        val chipNumber = pending.chipNumber
        if (!_chipReady.value || io == null || pages == null || chipNumber == null) {
            _status.value = "Чип убран. Приложите его снова."
            signalError()
            return
        }
        try {
            val lastUser = SportiduinoParser.lastUserPage(pages)
            val firmware = pages.getOrNull(SPORTIDUINO_PAGE_INIT)?.getOrNull(3)?.toInt()?.and(0xFF)
                ?.takeIf { it > 0 } ?: 8
            val clearedAt = System.currentTimeMillis() / 1000
            val plan = SportiduinoMemory.participantNumberPlan(
                chipNumber = chipNumber,
                clearedAt = clearedAt,
                lastUserPage = lastUser,
                firmware = firmware,
            )
            io.writeSportiduinoTestCourse(plan)
            val next = pages.map { it.copyOf() }.toMutableList()
            val need = (plan.maxOfOrNull { it.first } ?: 0) + 1
            while (next.size < need) next += ByteArray(4)
            for ((index, data) in plan) {
                if (index >= next.size) continue
                next[index] = data
            }
            sportiduinoPages = next
            punchCount = 0
            _chipLogicalId.value = chipNumber
            _chipStationLabel.value = null
            _sessionSummary.value = "чип $chipNumber · 0 отметок"
            _status.value = "На чип записан номер $chipNumber. Отметки очищены."
            signalSuccess()
        } catch (e: Exception) {
            forgetChip()
            _status.value = e.message ?: "Не удалось записать номер чипа"
            signalError()
        }
    }

    private suspend fun writeSportiduinoMaster(program: StationProgram, controlNumber: Int?) {
        val io = chipIo
        if (!_chipReady.value || io == null) {
            _status.value = "Чип убран. Приложите его снова."
            signalError()
            return
        }
        val stationNumber = when (program) {
            StationProgram.Control -> controlNumber
            StationProgram.Start -> SPORTIDUINO_CP_START
            StationProgram.Finish -> SPORTIDUINO_CP_FINISH
            StationProgram.Clear -> SPORTIDUINO_CP_CLEAR
            StationProgram.Check -> SPORTIDUINO_CP_CHECK
            StationProgram.Time, StationProgram.ChipNumber, StationProgram.Inspect,
            StationProgram.Active, StationProgram.Passive, StationProgram.Battery -> null
        }
        val label = stationProgramLabel(program, controlNumber)
        val setsClock = program == StationProgram.Time
        val deadline = if (setsClock) System.currentTimeMillis() + STATION_CLOCK_LEAD_MS else 0L
        val plan = if (setsClock) {
            SportiduinoMemory.masterTimePlan(Instant.ofEpochMilli(deadline))
        } else {
            val number = stationNumber ?: return
            SportiduinoMemory.masterNumberPlan(number)
        }
        if (setsClock) beginStationCountdown(deadline, label)
        try {
            io.writeSportiduinoTestCourse(plan)
            sportiduinoPages = null
            punchCount = 0
            _chipLogicalId.value = null
            _chipStationLabel.value = label
            _sessionSummary.value = "мастер · $label"
            if (setsClock) {
                val current = _stationCountdown.value
                if (current != null && current.deadlineEpochMs == deadline) {
                    _stationCountdown.value = current.copy(writeFinished = true)
                }
                _status.value = "На чип записан мастер «$label». На нуле приложите этот чип к станции."
            } else {
                _status.value = "На чип записан мастер «$label». Приложите этот чип к станции."
                bumpSportiduinoControlNumber(program, controlNumber)
                signalSuccess()
            }
        } catch (e: Exception) {
            if (setsClock) _stationCountdown.value = null
            forgetChip()
            _status.value = e.message ?: "Не удалось записать мастер-чип"
            signalError()
        }
    }

    private fun bumpSportiduinoControlNumber(program: StationProgram, controlNumber: Int?) {
        if (program != StationProgram.Control || !_stationControlAutoIncrement.value) return
        val current = controlNumber ?: return
        val reserved = setOf(
            SPORTIDUINO_CP_START,
            SPORTIDUINO_CP_FINISH,
            SPORTIDUINO_CP_CHECK,
            SPORTIDUINO_CP_CLEAR,
        )
        var next = current + 1
        while (next <= 239 && next in reserved) next++
        if (next in 1..239 && next !in reserved) {
            _stationControlNumber.value = next.toString()
        }
    }

    private suspend fun handleStationRead(blocks: List<ByteArray>, declaredBlockCount: Int?) {
        if (_mode.value != ChipMode.Station) return
        val count = declaredBlockCount ?: chipBlockCount
        val b3 = blocks.getOrNull(3) ?: ByteArray(4)
        val b4 = blocks.getOrNull(4) ?: ByteArray(4)
        val order = SfrChipParser.wireOrder(b3, b4, count)
        val oldEnd = SfrChipParser.maxPointerCandidate(b4, count)
        blockOrder = order
        pointerEnd = oldEnd
        chipBlockCount = count
        _chipReady.value = true
        _chipLogicalId.value = null
        val program = _stationProgram.value
        val controlNumber = parsedStationControlNumber()
        if (program == StationProgram.Inspect) {
            _stationWritePrompt.value = null
            val text = SfrChipParser.describeChipMode(blocks)
            _stationInspect.value = text
            _status.value = text
            return
        }
        if (program == StationProgram.Control && controlNumber == null) {
            _status.value = "Укажите номер КП (1…255, кроме 240, 241 и 243)."
            signalError()
            return
        }
        val prompt = StationWritePrompt(
            program = program,
            controlNumber = controlNumber,
            order = order,
            oldPointerEnd = oldEnd.takeIf { it >= 5 },
            blockCount = count,
            activeSpeed = _stationActiveSpeed.value,
        )
        if (stationWritesWithoutConfirm(program)) {
            writeStationPrompt(prompt)
            return
        }
        _stationWritePrompt.value = prompt
        _status.value = "Чип на месте. Подтвердите запись станции «${stationProgramLabel(program, controlNumber)}»."
    }

    fun confirmStationWrite() {
        if (_mode.value != ChipMode.Station || _section.value != AppSection.Chip || _courseCheckOn.value) {
            _stationWritePrompt.value = null
            return
        }
        val pending = _stationWritePrompt.value ?: return
        _stationWritePrompt.value = null
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            try {
                if (pending.program == StationProgram.ChipNumber) {
                    writeSportiduinoParticipantNumber(pending)
                } else {
                    writeStationPrompt(pending)
                }
            } finally {
                _busy.value = false
            }
        }
    }

    private suspend fun writeStationPrompt(pending: StationWritePrompt) {
        val io = chipIo
        val order = pending.order
        if (!_chipReady.value || io == null || order == null) {
            _status.value = "Чип убран. Приложите его снова."
            signalError()
            return
        }
        val command = pending.program.command ?: return
        val label = stationProgramLabel(pending.program, pending.controlNumber, pending.activeSpeed)
        val setsClock = stationSetsClock(command)
        // Сразу пишем на чип now+3 с и параллельно крутим отсчёт до этого момента.
        // По нулю — приложить чип к станции (с телефона можно убрать после записи).
        val deadline = if (setsClock) System.currentTimeMillis() + STATION_CLOCK_LEAD_MS else 0L
        val clock = if (setsClock) {
            Instant.ofEpochMilli(deadline).atZone(ZoneId.systemDefault()).toLocalTime()
        } else {
            LocalTime.now()
        }
        if (setsClock) beginStationCountdown(deadline, label)
        try {
            io.writeStationProgram(
                order,
                command,
                pending.controlNumber.takeIf { pending.program == StationProgram.Control },
                pending.oldPointerEnd,
                pending.blockCount,
                clock,
                pending.activeSpeed,
            )
            if (setsClock) {
                val current = _stationCountdown.value
                if (current != null && current.deadlineEpochMs == deadline) {
                    _stationCountdown.value = current.copy(writeFinished = true)
                }
                _status.value = "На чип записана станция «$label». На нуле приложите этот чип к станции."
                bumpStationControlNumber(pending)
            } else {
                _status.value = "На чип записана станция «$label». Приложите этот чип к станции."
                signalSuccess()
            }
        } catch (e: Exception) {
            if (setsClock) _stationCountdown.value = null
            forgetChip()
            _status.value = e.message ?: "Не удалось записать программу станции"
            signalError()
        }
    }

    private fun bumpStationControlNumber(pending: StationWritePrompt) {
        if (pending.program != StationProgram.Control || !_stationControlAutoIncrement.value) return
        val current = pending.controlNumber ?: return
        val reserved = setOf(CP_FINISH, CP_START, CP_CLEAR)
        var next = current + 1
        while (next <= 255 && next in reserved) next++
        if (next in 1..255 && next !in reserved) {
            _stationControlNumber.value = next.toString()
        }
    }

    private fun stationWritesWithoutConfirm(program: StationProgram): Boolean = when (program) {
        StationProgram.Control, StationProgram.Start, StationProgram.Finish,
        StationProgram.Clear, StationProgram.Check, StationProgram.Time -> true
        StationProgram.Active, StationProgram.Passive, StationProgram.Battery,
        StationProgram.Inspect, StationProgram.ChipNumber -> false
    }

    private fun stationSetsClock(command: StationCommand): Boolean = when (command) {
        StationCommand.Control, StationCommand.Start, StationCommand.Finish, StationCommand.Clear -> true
        StationCommand.Active, StationCommand.Passive, StationCommand.Battery -> false
    }

    /** Цифры с начала записи. Ноль — момент, который уже лежит на чипе как время станции. */
    private fun beginStationCountdown(deadline: Long, label: String) {
        _stationCountdown.value = StationClockCountdown(deadline, label)
        viewModelScope.launch {
            var signaledAt = 0L
            while (isActive) {
                val state = _stationCountdown.value
                if (state == null || state.deadlineEpochMs != deadline) return@launch
                val now = System.currentTimeMillis()
                if (signaledAt == 0L && state.writeFinished && now >= deadline) {
                    signaledAt = now
                    signalSuccess()
                }
                if (signaledAt != 0L && now >= signaledAt + STATION_CLOCK_ZERO_HOLD_MS) {
                    if (_stationCountdown.value?.deadlineEpochMs == deadline) {
                        _stationCountdown.value = null
                    }
                    return@launch
                }
                delay(40)
            }
        }
    }

    fun cancelStationWrite() {
        val program = _stationWritePrompt.value?.program
        _stationWritePrompt.value = null
        _status.value = if (program == StationProgram.ChipNumber) {
            "Номер не записан. Чип не изменён."
        } else {
            "Запись станции отменена. Чип не изменён."
        }
    }

    private fun forgetChip() {
        _chipReady.value = false
        _chipLogicalId.value = null
        blockOrder = null
        pointerEnd = null
        sportiduinoChip = false
        sportiduinoPages = null
        _sessionSummary.value = null
    }

    fun markDidNotFinish(logicalId: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                _status.value = repository.markDidNotFinish(logicalId)
                repository.requestLiveSend()
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось отметить «не финишировал»"
            }
        }
    }

    fun copyTeamPunches(sourceQueueId: String, targetLogicalId: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                _status.value = repository.copyTeamPunches(sourceQueueId, targetLogicalId)
                repository.requestLiveSend()
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось скопировать отметки"
            }
        }
    }

    fun reassignFinishNumber(queueId: String, newLogicalId: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val snapshotError = repository.reassignFinishNumber(queueId, newLogicalId)
                repository.requestLiveSend()
                _status.value = if (snapshotError == null) {
                    "В финише номер сменён на № $newLogicalId."
                } else {
                    "Номер сменён, снимок в Загрузках не обновлён: $snapshotError"
                }
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось сменить номер"
            }
        }
    }

    fun deleteQueued(id: String) {
        viewModelScope.launch(Dispatchers.IO) {
            val snapshotError = repository.deleteQueued(id)
            repository.requestLiveSend()
            _status.value = if (snapshotError == null) {
                "Участник убран из финишного протокола."
            } else {
                "Убран из протокола, снимок в Загрузках не обновлён: $snapshotError"
            }
        }
    }

    fun resetForNewStart(sport: String) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val message = repository.resetForNewStart(sport)
                resetSessionUi()
                _status.value = message
                openUpcomingPickerLocked(afterNewStart = true)
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось начать новый старт"
            }
        }
    }

    fun openUpcomingPicker(baseUrl: String? = null) {
        viewModelScope.launch(Dispatchers.IO) {
            val override = baseUrl?.trim().orEmpty()
            if (override.isNotBlank()) {
                val current = repository.event.settingsNow()
                if (current.apiBaseUrl.trim() != override) {
                    repository.event.saveSettings(current.copy(apiBaseUrl = override))
                }
            }
            openUpcomingPickerLocked(afterNewStart = false)
        }
    }

    fun dismissUpcomingPicker() {
        _upcomingPicker.value = null
    }

    fun applyUpcomingStart(item: UpcomingSiteStart) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val current = repository.event.settingsNow()
                val date = item.competitionDate?.trim().orEmpty().ifBlank { current.competitionDate }
                val next = current.copy(
                    title = item.title.trim().ifBlank { current.title },
                    slug = item.slug.trim(),
                    competitionDate = date,
                )
                repository.event.saveSettings(next)
                _upcomingPicker.value = null
                val label = item.title.ifBlank { item.slug }
                if (!EventStore.liveReady(next)) {
                    _status.value = "С сайта: $label. Для online нужен токен в «Публикация»."
                    return@launch
                }
                try {
                    val note = repository.event.openLiveShell(next)
                    repository.event.setLiveNote(note)
                    _status.value = "С сайта: $label. $note."
                } catch (e: Exception) {
                    repository.event.setLiveNote(e.message ?: "нет связи")
                    _status.value = "С сайта: $label. Online: ${e.message ?: "ошибка"}"
                }
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось взять старт с сайта"
            }
        }
    }

    private suspend fun openUpcomingPickerLocked(afterNewStart: Boolean) {
        val settings = repository.event.settingsNow()
        val base = settings.apiBaseUrl.trim()
        if (base.isBlank()) {
            if (!afterNewStart) {
                _status.value = "Сначала укажите адрес сайта в «Публикация»"
            }
            return
        }
        _upcomingPicker.value = UpcomingPickerState(loading = true)
        try {
            val items = repository.event.fetchUpcoming(base, settings.sportKind)
            _upcomingPicker.value = UpcomingPickerState(loading = false, items = items)
            if (items.isEmpty() && afterNewStart) {
                _status.value = "${_status.value} В календаре сайта нет анонсов для этого вида."
            }
        } catch (e: Exception) {
            if (afterNewStart) {
                _upcomingPicker.value = null
                _status.value = "${_status.value} Календарь сайта: ${e.message ?: "ошибка"}"
            } else {
                _upcomingPicker.value = UpcomingPickerState(
                    loading = false,
                    error = e.message ?: "Не удалось загрузить календарь",
                )
            }
        }
    }

    fun openStart(id: Long) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val message = repository.openStart(id)
                resetSessionUi()
                _status.value = message
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось открыть старт"
            }
        }
    }

    fun deleteStart(id: Long) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val message = repository.deleteStart(id)
                resetSessionUi()
                _status.value = message
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось удалить старт"
            }
        }
    }

    fun exportCsv(startId: Long? = null) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val files = repository.exportCsv(startId).toMutableList()
                if (isRogaine(settings.value.sportKind)) {
                    val scored = EventStore.score(
                        items.value,
                        people.value,
                        courses.value,
                        settings.value,
                        corrections.value,
                        exclusions.value,
                    )
                    if (scored.isNotEmpty()) {
                        files += "rogaine-results.csv" to CsvExport.rogaineResults(
                            scored.map { row ->
                                RogaineResultCsvRow(
                                    place = row.place,
                                    id = row.logicalId?.toString().orEmpty(),
                                    name = row.name,
                                    format = row.course,
                                    pointsRaw = row.calc.pointsRaw,
                                    penaltyPoints = row.calc.penaltyPoints,
                                    pointsFinal = row.calc.pointsFinal,
                                    elapsedSeconds = row.calc.elapsedSeconds,
                                    status = row.calc.status,
                                )
                            },
                        )
                    }
                }
                _csvExport.value = files
            } catch (e: Exception) {
                _status.value = e.message ?: "Не удалось экспортировать CSV"
            }
        }
    }

    fun consumeCsvExport() {
        _csvExport.value = null
    }

    private fun resetSessionUi() {
        lastUid = null
        lastAt = 0
        _selectedId.value = null
        _addingNew.value = false
        _query.value = ""
        _extraCourse.value = ""
        _testCourse.value = ""
        _chipLogicalId.value = null
        _chipStationLabel.value = null
        _chipMemoryLog.value = null
        _sessionSummary.value = null
        _finishReplacePrompt.value = null
        _finishMissingPrompt.value = null
        _finishIncompletePrompt.value = null
        _finishIdentityPrompt.value = null
        _issueOverwritePrompt.value = null
        _finishNumberConflictPrompt.value = null
        _issueFillPrompt.value = null
        _overwritePrompt.value = false
    }

    private fun signalSuccess() {
        feedback?.signalSuccess()
    }

    private fun signalError() {
        feedback?.signalError()
    }

    fun setNfcUnavailable() {
        _status.value = "NFC недоступен на этом устройстве"
    }

    fun suggestions(): List<StartPerson> {
        val q = _query.value.trim().lowercase().replace('ё', 'е')
        val num = _newNumber.value
        return people.value.filter { person ->
            val chip = resolvedChipNumber(person.id, person.chipNumber).toString()
            val nameHit = q.isEmpty() ||
                person.name.lowercase().replace('ё', 'е').contains(q) ||
                person.id.toString().contains(q) ||
                chip.contains(q)
            val numberHit = num.isEmpty() ||
                person.id.toString().startsWith(num) ||
                (sportiduino() && chip.startsWith(num))
            if (q.isNotEmpty()) nameHit else numberHit
        }
    }

    fun bondedPrinters(): List<BondedPrinter> = repository.printer.bonded()

    fun hasPrinterPermission(): Boolean = repository.printer.hasConnectPermission()

    fun selectPrinter(device: BondedPrinter) {
        repository.printer.save(device.address, device.name)
        _printerName.value = device.name
        _status.value = "Принтер: ${device.name}"
    }

    fun clearPrinter() {
        repository.printer.clear()
        _printerName.value = ""
        _status.value = "Принтер отключён"
    }

    fun testPrinter() {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                repository.printer.printSelfTest()
                _status.value = "Тест отправлен на принтер"
            } catch (e: Exception) {
                _status.value = "Тест не удался: ${e.message ?: "ошибка принтера"}"
            }
        }
    }

    fun confirmPrint() {
        val prompt = _printPrompt.value ?: return
        _printPrompt.value = null
        printText(prompt.text, saved = true)
    }

    fun skipPrint() {
        _printPrompt.value = null
    }

    fun printScored(row: ScoredResult) {
        printText(receiptText(row), saved = false)
    }

    private fun printText(text: String, saved: Boolean) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                repository.printer.print(text)
                _status.value = "Чек напечатан"
            } catch (e: Exception) {
                val fail = e.message ?: "ошибка принтера"
                _status.value = if (saved) {
                    "Результат сохранён, печать не удалась: $fail"
                } else {
                    "Печать не удалась: $fail"
                }
            }
        }
    }

    private suspend fun maybeAskPrint(logicalId: Int?, course: String) {
        if (logicalId == null) return
        if (!repository.printer.isReady()) return
        val scored = EventStore.score(
            repository.itemsNow(),
            people.value,
            courses.value,
            settings.value,
            corrections.value,
            exclusions.value,
        )
        val row = scored.find { item ->
            item.logicalId == logicalId && courseKey(item.course) == courseKey(course)
        } ?: return
        val who = row.logicalId?.let { "№ $it" } ?: row.name
        val courseLabel = if (isRogaine(settings.value.sportKind)) {
            row.course.ifBlank { "без формата" }
        } else {
            row.course.ifBlank { "без дистанции" }
        }
        val head = listOf(who, courseLabel, formatElapsed(row.calc.elapsedSeconds))
            .filter { it.isNotBlank() }
            .joinToString(" · ")
        val lines = mutableListOf(head, resultStatusLine(row.calc.status, row.calc.diagnostics))
        if (isRogaine(settings.value.sportKind)) {
            lines += "Все очки ${row.calc.pointsRaw}"
            if (row.calc.penaltyPoints > 0) {
                lines += "Штрафные очки ${row.calc.penaltyPoints}"
            }
            lines += "Очки с учётом штрафных ${row.calc.pointsFinal}"
        }
        _printPrompt.value = PrintPrompt(summary = lines.joinToString("\n"), text = receiptText(row))
    }

    private fun receiptText(row: ScoredResult): String {
        val settings = settings.value
        val rogaine = isRogaine(settings.sportKind)
        val startClock = parseDaySeconds(settings.competitionStartTime)
            .takeIf { rogaine && settings.startMode == "time" }
        val course = courses.value.find { it.name.equals(row.course, true) }
        val (required, requiredRandom) = filterCourseWithOrder(
            course?.controls.orEmpty(),
            course?.randomOrder.orEmpty(),
            EventStore.removedCps(corrections.value),
        )
        return ReceiptText.format(
            SplitReceipt(
                date = settings.competitionDate,
                title = settings.title,
                course = row.course,
                bib = row.logicalId?.toString().orEmpty(),
                name = row.name,
                marks = receiptMarks(row, settings, required, requiredRandom),
                startCp = settings.startCp,
                elapsedSeconds = row.calc.elapsedSeconds,
                status = row.calc.status,
                finishCp = settings.finishCp,
                startClockSeconds = startClock,
                pointsRaw = row.calc.pointsRaw,
                penaltyPoints = row.calc.penaltyPoints,
                pointsFinal = row.calc.pointsFinal,
                rogaine = rogaine,
                diagnostics = row.calc.diagnostics,
                courseControls = course?.controls.orEmpty(),
                requiredControls = required,
                lengthMeters = course?.lengthMeters,
                legMeters = course?.legMeters.orEmpty(),
                randomOrder = requiredRandom,
                cpPositions = EventStore.cpPositionsForPace(settings),
                metersPerUnit = resolveMapMetersPerUnit(
                    settings.metersPerPixel,
                    settings.mapScaleDenominator,
                ),
            ),
        )
    }

    private fun receiptMarks(
        row: ScoredResult,
        settings: EventSettings,
        required: List<Int>,
        randomOrder: List<Int> = emptyList(),
    ): List<ReceiptMark> {
        val addCounts = EventStore.addCpCounts(row.logicalId, row.course, corrections.value)
        val addTimes = EventStore.addCpTimes(row.logicalId, row.course, corrections.value)
        val base = marksWithAddedStart(
            row.punches,
            settings.startCp,
            addCounts,
            addTimes,
        )
        val window = orientPunchWindow(base, settings.startCp, settings.finishCp)
        val expanded = applyAddedCps(
            window,
            required,
            addCounts,
            settings.startCp,
            settings.finishCp,
            addTimes,
            randomOrder,
        )
        return expanded.map { ReceiptMark(it.cp, it.seconds, it.added) }
    }

    companion object {
        private const val STATION_CLOCK_LEAD_MS = 3_000L
        private const val STATION_CLOCK_ZERO_HOLD_MS = 700L

        fun factory(repository: ChipQueueRepository): ViewModelProvider.Factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T {
                    return ChipQueueViewModel(repository) as T
                }
            }
    }
}

internal fun rawBlocksToHex(blocks: List<ByteArray>): String =
    blocks.joinToString(";") { block ->
        block.joinToString("") { byte -> "%02X".format(byte.toInt() and 0xFF) }
    }
