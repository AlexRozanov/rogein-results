package ru.rogein.chip.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuAnchorType
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.ScrollableTabRow
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberSwipeToDismissBoxState
import ru.rogein.chip.queue.UpcomingSiteStart
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import ru.rogein.chip.queue.EventStore
import ru.rogein.chip.queue.ISSUE_MODE_FROST
import ru.rogein.chip.queue.QueuedChipEntity
import ru.rogein.chip.queue.StartArchiveStore
import ru.rogein.chip.parse.CP_FINISH
import ru.rogein.chip.parse.CP_START
import ru.rogein.chip.parse.ChipCellLog
import ru.rogein.chip.parse.ChipMemoryLog
import ru.rogein.chip.parse.SPORT_ORIENT
import ru.rogein.chip.parse.StationActiveSpeed
import ru.rogein.chip.parse.TestCoursePlan
import ru.rogein.chip.parse.field.FieldSyncMode
import ru.rogein.chip.parse.field.FieldSyncRole
import ru.rogein.chip.parse.isRogaine
import ru.rogein.chip.parse.isSfrPunching
import ru.rogein.chip.parse.isSportiduinoPunching
import ru.rogein.chip.parse.resolvedChipNumber
import ru.rogein.chip.parse.punchingSystemLabel
import ru.rogein.chip.parse.nextAfterMaxLogicalId
import ru.rogein.chip.parse.nextFreeTeamId
import ru.rogein.chip.parse.parseDaySeconds
import ru.rogein.chip.parse.resolveMapMetersPerUnit
import ru.rogein.chip.startlist.StartCourse
import ru.rogein.chip.startlist.StartPerson
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.delay

private val Green = Color(0xFF1B4D3E)
private val Cream = Color(0xFFF4F1EA)
private val Warn = Color(0xFF8A5A00)
private val Danger = Color(0xFF8B3A3A)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChipScreen(viewModel: ChipQueueViewModel, csvPicker: CsvPicker, csvShare: CsvShare) {
    val items by viewModel.items.collectAsStateWithLifecycle()
    val people by viewModel.people.collectAsStateWithLifecycle()
    val courses by viewModel.courses.collectAsStateWithLifecycle()
    val settings by viewModel.settings.collectAsStateWithLifecycle()
    val corrections by viewModel.corrections.collectAsStateWithLifecycle()
    val exclusions by viewModel.exclusions.collectAsStateWithLifecycle()
    val savedStarts by viewModel.savedStarts.collectAsStateWithLifecycle()
    val csvExport by viewModel.csvExport.collectAsStateWithLifecycle()
    val printPrompt by viewModel.printPrompt.collectAsStateWithLifecycle()
    val printerName by viewModel.printerName.collectAsStateWithLifecycle()
    val status by viewModel.status.collectAsStateWithLifecycle()
    val busy by viewModel.busy.collectAsStateWithLifecycle()
    val mode by viewModel.mode.collectAsStateWithLifecycle()
    val section by viewModel.section.collectAsStateWithLifecycle()
    val morePage by viewModel.morePage.collectAsStateWithLifecycle()
    val overwritePrompt by viewModel.overwritePrompt.collectAsStateWithLifecycle()
    val upcomingPicker by viewModel.upcomingPicker.collectAsStateWithLifecycle()
    val courseXmlMismatch by viewModel.courseXmlMismatch.collectAsStateWithLifecycle()
    val finishReplacePrompt by viewModel.finishReplacePrompt.collectAsStateWithLifecycle()
    val finishMissingPrompt by viewModel.finishMissingPrompt.collectAsStateWithLifecycle()
    val finishIncompletePrompt by viewModel.finishIncompletePrompt.collectAsStateWithLifecycle()
    val finishIdentityPrompt by viewModel.finishIdentityPrompt.collectAsStateWithLifecycle()
    val finishCsvPrompt by viewModel.finishCsvPrompt.collectAsStateWithLifecycle()
    val issueOverwritePrompt by viewModel.issueOverwritePrompt.collectAsStateWithLifecycle()
    val finishNumberConflictPrompt by viewModel.finishNumberConflictPrompt.collectAsStateWithLifecycle()
    val issueFillPrompt by viewModel.issueFillPrompt.collectAsStateWithLifecycle()
    val stationWritePrompt by viewModel.stationWritePrompt.collectAsStateWithLifecycle()
    val stationProgram by viewModel.stationProgram.collectAsStateWithLifecycle()
    val stationInspect by viewModel.stationInspect.collectAsStateWithLifecycle()
    val stationCountdown by viewModel.stationCountdown.collectAsStateWithLifecycle()
    val courseCheckOn by viewModel.courseCheckOn.collectAsStateWithLifecycle()
    val courseCheckName by viewModel.courseCheckName.collectAsStateWithLifecycle()
    val courseCheckReport by viewModel.courseCheckReport.collectAsStateWithLifecycle()
    val stationControlNumber by viewModel.stationControlNumber.collectAsStateWithLifecycle()
    val stationChipNumber by viewModel.stationChipNumber.collectAsStateWithLifecycle()
    val stationControlAutoIncrement by viewModel.stationControlAutoIncrement.collectAsStateWithLifecycle()
    val stationActiveSpeed by viewModel.stationActiveSpeed.collectAsStateWithLifecycle()
    val query by viewModel.query.collectAsStateWithLifecycle()
    val selectedId by viewModel.selectedId.collectAsStateWithLifecycle()
    val addingNew by viewModel.addingNew.collectAsStateWithLifecycle()
    val newNumber by viewModel.newNumber.collectAsStateWithLifecycle()
    val newChipNumber by viewModel.newChipNumber.collectAsStateWithLifecycle()
    val frostChipPad by viewModel.frostChipPad.collectAsStateWithLifecycle()
    val newName by viewModel.newName.collectAsStateWithLifecycle()
    val newCourse by viewModel.newCourse.collectAsStateWithLifecycle()
    val newGender by viewModel.newGender.collectAsStateWithLifecycle()
    val newBirth by viewModel.newBirth.collectAsStateWithLifecycle()
    val newTeamWith by viewModel.newTeamWith.collectAsStateWithLifecycle()
    val extraCourse by viewModel.extraCourse.collectAsStateWithLifecycle()
    val testCourse by viewModel.testCourse.collectAsStateWithLifecycle()
    val testPersonId by viewModel.testPersonId.collectAsStateWithLifecycle()
    val chipReady by viewModel.chipReady.collectAsStateWithLifecycle()
    val chipLogicalId by viewModel.chipLogicalId.collectAsStateWithLifecycle()
    val chipStationLabel by viewModel.chipStationLabel.collectAsStateWithLifecycle()
    val chipMemoryLog by viewModel.chipMemoryLog.collectAsStateWithLifecycle()
    val selected = people.find { it.id == selectedId }
    val results = remember(items, people, courses, settings, corrections, exclusions) {
        viewModel.scoredResults(items, people, courses, settings, corrections, exclusions)
    }
    var confirmNewStart by remember { mutableStateOf(false) }
    val visibleStarts = remember(savedStarts, settings, items, people) {
        savedStarts.map { start ->
            if (!start.current) start
            else start.copy(
                label = StartArchiveStore.label(
                    settings.title,
                    settings.slug,
                    settings.competitionDate,
                ),
                date = settings.competitionDate,
                slug = settings.slug,
                chipCount = items.size,
                personCount = people.size,
            )
        }
    }
    LaunchedEffect(csvExport) {
        val files = csvExport ?: return@LaunchedEffect
        csvShare.share(files)
        viewModel.consumeCsvExport()
    }
    val imeVisible = WindowInsets.ime.getBottom(LocalDensity.current) > 0
    var protocolPersonEditor by remember { mutableStateOf(false) }
    val issuePersonEditor = section == AppSection.Chip &&
        mode == ChipMode.Issue &&
        query.isBlank() &&
        selected != null
    var resultsPersonEditor by remember { mutableStateOf(false) }
    var openResultId by remember { mutableStateOf<String?>(null) }
    val fullscreenEditor = protocolPersonEditor || issuePersonEditor || resultsPersonEditor
    val hideKeyboardOnSelect = rememberHideKeyboardOnSelect(viewModel::selectPerson)
    // Во время NFC-записи статус нужен даже при открытой клавиатуре / редакторе участника,
    // иначе прогресс очистки («3/128») скрыт и непонятно, что происходит.
    val forceStatus = busy || isChipWriteProgress(status)
    val showStatus = (forceStatus || (!imeVisible && !fullscreenEditor)) &&
        shouldShowStatus(status, section) &&
        !(section == AppSection.Chip && mode == ChipMode.Issue && isChipOperationPrompt(status) && !forceStatus)

    Box {
    Scaffold(
        containerColor = Cream,
        topBar = {
            TopAppBar(
                title = {
                    Text(
                        topTitle(section, morePage, settings.sportKind),
                        style = MaterialTheme.typography.titleMedium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                },
                navigationIcon = {
                    if (section == AppSection.More && morePage != MorePage.Menu) {
                        IconButton(onClick = { viewModel.setMorePage(MorePage.Menu) }) {
                            Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Назад", tint = Color.White)
                        }
                    }
                },
                expandedHeight = 48.dp,
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = Green,
                    titleContentColor = Color.White,
                    navigationIconContentColor = Color.White,
                    actionIconContentColor = Color.White,
                ),
            )
        },
        bottomBar = {
            if (!imeVisible && !fullscreenEditor) {
                NavigationBar(containerColor = Color.White) {
                    NavigationBarItem(
                        selected = section == AppSection.Chip,
                        onClick = { viewModel.setSection(AppSection.Chip) },
                        icon = { Icon(Icons.Default.Person, contentDescription = null) },
                        label = { Text("Чип") },
                    )
                    NavigationBarItem(
                        selected = section == AppSection.Protocol,
                        onClick = { viewModel.setSection(AppSection.Protocol) },
                        icon = { Icon(Icons.AutoMirrored.Filled.List, contentDescription = null) },
                        label = { Text("Протокол") },
                    )
                    NavigationBarItem(
                        selected = section == AppSection.Results,
                        onClick = { viewModel.setSection(AppSection.Results) },
                        icon = { Icon(Icons.Default.Star, contentDescription = null) },
                        label = { Text("Итоги") },
                    )
                    NavigationBarItem(
                        selected = section == AppSection.More,
                        onClick = { viewModel.setSection(AppSection.More) },
                        icon = { Icon(Icons.Default.MoreVert, contentDescription = null) },
                        label = { Text("Ещё") },
                    )
                }
            }
        },
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .imePadding(),
        ) {
            if (showStatus) {
                StatusStrip(status, onDismiss = viewModel::dismissStatus)
            }
            if (busy) {
                LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
            }
            when (section) {
                AppSection.Chip -> ChipSection(
                    viewModel = viewModel,
                    items = items,
                    courses = courses,
                    query = query,
                    selected = selected,
                    selectedId = selectedId,
                    addingNew = addingNew,
                    newNumber = newNumber,
                    newChipNumber = newChipNumber,
                    frostChipPad = frostChipPad,
                    punchingSystem = settings.punchingSystem,
                    newName = newName,
                    newCourse = newCourse,
                    extraCourse = extraCourse,
                    fillOpen = issueFillPrompt != null,
                    testCourse = testCourse,
                    testPersonId = testPersonId,
                    chipReady = chipReady,
                    chipLogicalId = chipLogicalId,
                    people = people,
                    busy = busy,
                    mode = mode,
                    stationProgram = stationProgram,
                    stationInspect = stationInspect,
                    stationControlNumber = stationControlNumber,
                    stationChipNumber = stationChipNumber,
                    stationControlAutoIncrement = stationControlAutoIncrement,
                    onStationControlAutoIncrement = viewModel::setStationControlAutoIncrement,
                    stationActiveSpeed = stationActiveSpeed,
                    onStationProgram = viewModel::setStationProgram,
                    onStationControlNumber = viewModel::onStationControlNumber,
                    onStationChipNumber = viewModel::onStationChipNumber,
                    onStationActiveSpeed = viewModel::setStationActiveSpeed,
                    onDeleteQueued = viewModel::deleteQueued,
                    liveReady = EventStore.liveReady(settings),
                    sportKind = settings.sportKind,
                    startCp = settings.startCp,
                    finishCp = settings.finishCp,
                    frost = settings.issueMode == ISSUE_MODE_FROST,
                    chipLog = chipMemoryLog,
                    chipStationLabel = chipStationLabel,
                    onShareChipLog = viewModel::shareChipLog,
                    onReadChipDump = viewModel::readChipDump,
                    onOpenFinish = { id ->
                        openResultId = id
                        viewModel.setSection(AppSection.Results)
                    },
                    modifier = Modifier.weight(1f),
                )
                AppSection.Protocol -> ProtocolScreen(
                    people = people,
                    courses = courses,
                    query = query,
                    selected = selected,
                    addingNew = addingNew,
                    newNumber = newNumber,
                    newChipNumber = newChipNumber,
                    newName = newName,
                    newCourse = newCourse,
                    newGender = newGender,
                    newBirth = newBirth,
                    newTeamWith = newTeamWith,
                    onQuery = viewModel::onQuery,
                    onSelect = hideKeyboardOnSelect,
                    onNew = viewModel::startNewPerson,
                    onClearSelection = viewModel::clearSelection,
                    punchingSystem = settings.punchingSystem,
                    onNewNumber = viewModel::onNewNumber,
                    onNewChipNumber = viewModel::onNewChipNumber,
                    onNewName = viewModel::onNewName,
                    onNewCourse = viewModel::onNewCourse,
                    onNewGender = viewModel::onNewGender,
                    onNewBirth = viewModel::onNewBirth,
                    onNewTeamWith = viewModel::onNewTeamWith,
                    onSavePerson = viewModel::saveManualPerson,
                    onDeletePerson = viewModel::deletePerson,
                    onLeaveTeam = viewModel::leavePersonTeam,
                    onUsbProtocol = viewModel::loadUsbProtocol,
                    onUsbCourses = viewModel::loadUsbCourses,
                    onPickProtocol = { replace ->
                        viewModel.prepareCsvImport(replace)
                        csvPicker.pick(CsvImportKind.Protocol)
                    },
                    onPickCourses = { replace ->
                        viewModel.prepareCsvImport(replace)
                        csvPicker.pick(CsvImportKind.Courses)
                    },
                    sportKind = settings.sportKind,
                    onLoadSitePack = viewModel::downloadEventPack,
                    onPickEventPack = { replace ->
                        viewModel.prepareCsvImport(replace)
                        csvPicker.pick(CsvImportKind.EventPack)
                    },
                    onPickFormats = { replace ->
                        viewModel.prepareCsvImport(replace)
                        csvPicker.pick(CsvImportKind.Formats)
                    },
                    onPickGroups = { replace ->
                        viewModel.prepareCsvImport(replace)
                        csvPicker.pick(CsvImportKind.AwardGroups)
                    },
                    onPickLegends = { replace ->
                        viewModel.prepareCsvImport(replace)
                        csvPicker.pick(CsvImportKind.Legends)
                    },
                    onSaveCourse = viewModel::saveCourse,
                    onCopyCourse = viewModel::copyCourse,
                    onDeleteCourse = viewModel::deleteCourse,
                    legendCps = EventStore.legendCps(settings),
                    legends = EventStore.legends(settings),
                    formatTypeRules = EventStore.formatTypeRules(settings),
                    awardGroups = EventStore.awardGroups(settings),
                    competitionDate = settings.competitionDate,
                    items = items,
                    courseCheckOn = courseCheckOn,
                    courseCheckName = courseCheckName,
                    courseCheckReport = courseCheckReport,
                    chipReady = chipReady,
                    busy = busy,
                    onCourseCheck = viewModel::setCourseCheck,
                    onCourseCheckCourse = viewModel::setCourseCheckCourse,
                    onClearChip = viewModel::clearMarks,
                    corrections = corrections,
                    exclusions = exclusions,
                    eventSettings = settings,
                    onToggleExclusion = viewModel::toggleExclusion,
                    onMarkDidNotFinish = viewModel::markDidNotFinish,
                    onEditorOpen = { protocolPersonEditor = it },
                    modifier = Modifier.weight(1f),
                )
                AppSection.Results -> ResultsScreen(
                    results = results,
                    courses = courses,
                    corrections = corrections,
                    startCp = settings.startCp,
                    finishCp = settings.finishCp,
                    liveNote = settings.liveNote,
                    livePending = settings.livePending,
                    liveUrl = EventStore.liveViewerUrl(settings),
                    liveShareText = EventStore.liveShareText(settings),
                    onSendLive = viewModel::sendLiveNow,
                    onAddCp = viewModel::addMissingCp,
                    onSetCpPenalty = viewModel::setCpPenalty,
                    onRemoveCp = viewModel::addRogaineRemoveCp,
                    onAssignCourse = viewModel::assignCourse,
                    onDeleteCorrection = viewModel::deleteCorrection,
                    canPrint = printerName.isNotBlank(),
                    onPrint = viewModel::printScored,
                    onPickFinishCsv = { csvPicker.pick(CsvImportKind.Finish) },
                    onDeleteFinish = viewModel::deleteQueued,
                    onReassignFinish = viewModel::reassignFinishNumber,
                    onCopyTeamPunches = viewModel::copyTeamPunches,
                    sportKind = settings.sportKind,
                    penaltyChoices = settings.cpPenaltyMinutes,
                    startClockSeconds = parseDaySeconds(settings.competitionStartTime)
                        .takeIf { isRogaine(settings.sportKind) && settings.startMode == "time" },
                    legendCps = EventStore.legendCps(settings),
                    people = people,
                    awardGroups = EventStore.awardGroups(settings),
                    competitionDate = settings.competitionDate,
                    onEditorOpen = { resultsPersonEditor = it },
                    pendingQueueId = openResultId,
                    onPendingQueueConsumed = { openResultId = null },
                    cpPositions = EventStore.cpPositionsForPace(settings),
                    metersPerUnit = resolveMapMetersPerUnit(
                        settings.metersPerPixel,
                        settings.mapScaleDenominator,
                    ),
                )
                AppSection.More -> when (morePage) {
                    MorePage.Menu -> MoreMenu(onOpen = viewModel::setMorePage, sportKind = settings.sportKind)
                    MorePage.Printer -> PrinterScreen(
                        selectedName = printerName,
                        onSelect = viewModel::selectPrinter,
                        onClear = viewModel::clearPrinter,
                        onTest = viewModel::testPrinter,
                        loadBonded = viewModel::bondedPrinters,
                    )
                    MorePage.Starts -> {
                        val syncState by viewModel.fieldSyncState.collectAsStateWithLifecycle()
                        StartsScreen(
                            starts = visibleStarts,
                            onOpen = viewModel::openStart,
                            onDelete = viewModel::deleteStart,
                            onExport = { viewModel.exportCsv(it) },
                            onNewStart = { confirmNewStart = true },
                            archiveLocked = syncState.mode == FieldSyncMode.LAN,
                        )
                    }
                    MorePage.Removed -> RemovedCpsScreen(
                        courses = courses,
                        corrections = corrections,
                        onAdd = viewModel::addRemovedCp,
                        onUndo = viewModel::deleteCorrection,
                        sportKind = settings.sportKind,
                        onAddRogaine = { cp, mode -> viewModel.addRogaineRemoveCp(null, cp, mode) },
                        startCp = settings.startCp,
                        finishCp = settings.finishCp,
                        legendCps = EventStore.legendCps(settings),
                    )
                    MorePage.Exclusions -> ExclusionsScreen(
                        courses = courses,
                        settings = settings,
                        corrections = corrections,
                        exclusions = exclusions,
                        onAdd = viewModel::addExclusion,
                        onDelete = viewModel::deleteExclusion,
                    )
                    MorePage.Corrections -> CorrectionsScreen(
                        results = results,
                        people = people,
                        courses = courses,
                        corrections = corrections,
                        startCp = settings.startCp,
                        finishCp = settings.finishCp,
                        onAddCp = viewModel::addMissingCp,
                        onDeleteCorrection = viewModel::deleteCorrection,
                        sportKind = settings.sportKind,
                        onRemoveCp = viewModel::addRogaineRemoveCp,
                        legendCps = EventStore.legendCps(settings),
                    )
                    MorePage.Publish -> {
                        val syncState by viewModel.fieldSyncState.collectAsStateWithLifecycle()
                        val lanOn = syncState.mode == FieldSyncMode.LAN
                        val cloudOn = syncState.mode == FieldSyncMode.CLOUD
                        val isHost = syncState.role == FieldSyncRole.HOST
                        val canPublishLive = when {
                            lanOn -> isHost
                            cloudOn -> syncState.cloudPublisher
                            else -> true
                        }
                        PublishScreen(
                            settings = settings,
                            busy = busy,
                            showLivePublishToggle = canPublishLive,
                            livePublishHint = when {
                                lanOn && !isHost ->
                                    "При полевом обмене результаты на сайт шлёт только хост."
                                cloudOn && !syncState.cloudPublisher ->
                                    "При облачном обмене live шлёт только издатель (включите в «Обмен»)."
                                else -> null
                            },
                            onSave = viewModel::saveSettings,
                            onTest = viewModel::testSite,
                            onGenerateSlug = viewModel::saveAndGenerateSlug,
                            onPublish = viewModel::requestPublish,
                            onPickFromSite = viewModel::openUpcomingPicker,
                        )
                    }
                    MorePage.Settings -> EventSettingsScreen(
                        settings = settings,
                        busy = busy,
                        onSave = viewModel::saveSettings,
                        onIssueMode = viewModel::setIssueMode,
                    )
                    MorePage.FieldSync -> {
                        val syncState by viewModel.fieldSyncState.collectAsStateWithLifecycle()
                        val hostProbe by viewModel.fieldHostProbe.collectAsStateWithLifecycle()
                        FieldSyncScreen(
                            state = syncState,
                            eventSlug = settings.slug,
                            hostProbe = hostProbe,
                            onRefresh = viewModel::refreshFieldSync,
                            onSaveAndApply = viewModel::saveFieldSync,
                            onStop = viewModel::stopFieldSync,
                            onBecomeHost = viewModel::becomeFieldHost,
                            onPullSnapshot = viewModel::pullFieldSnapshot,
                            onProbeHost = viewModel::probeFieldHost,
                            onProbeCloud = viewModel::probeFieldCloud,
                            onClaimPublisher = viewModel::claimFieldPublisher,
                            onDraftMode = viewModel::draftFieldMode,
                            onSiteUplink = viewModel::setFieldSiteUplink,
                        )
                    }
                    MorePage.FieldJournal -> {
                        val journalSnapshot by viewModel.fieldJournalSnapshot.collectAsStateWithLifecycle()
                        FieldJournalScreen(
                            snapshot = journalSnapshot,
                            onRefresh = viewModel::refreshFieldJournal,
                            onClear = viewModel::clearFieldJournal,
                            onExport = viewModel::exportFieldJournal,
                        )
                    }
                }
            }
        }
    }
    if (confirmNewStart) {
        AlertDialog(
            onDismissRequest = { confirmNewStart = false },
            title = { Text("Новый старт") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Текущий сохранится в списке стартов. Журнал обмена очистится. Выберите тип.")
                    Button(
                        onClick = {
                            confirmNewStart = false
                            viewModel.resetForNewStart("orient")
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("Ориентирование") }
                    Button(
                        onClick = {
                            confirmNewStart = false
                            viewModel.resetForNewStart("marking")
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("Маркировка") }
                    Button(
                        onClick = {
                            confirmNewStart = false
                            viewModel.resetForNewStart("rogaine")
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("Рогейн") }
                }
            },
            confirmButton = {},
            dismissButton = {
                TextButton(onClick = { confirmNewStart = false }) { Text("Отмена") }
            },
        )
    }
    upcomingPicker?.let { picker ->
        UpcomingPickerDialog(
            state = picker,
            onPick = viewModel::applyUpcomingStart,
            onDismiss = viewModel::dismissUpcomingPicker,
        )
    }
    if (section == AppSection.Chip) stationWritePrompt?.let { prompt ->
        AlertDialog(
            onDismissRequest = viewModel::cancelStationWrite,
            title = {
                Text(
                    if (prompt.program == StationProgram.ChipNumber) {
                        "Записать номер чипа?"
                    } else {
                        "Записать станцию?"
                    },
                )
            },
            text = {
                Text(
                    stationWriteConfirmText(
                        prompt.program,
                        prompt.controlNumber,
                        prompt.activeSpeed,
                        chipNumber = prompt.chipNumber,
                        fromMaster = prompt.fromMaster,
                    ),
                )
            },
            confirmButton = {
                TextButton(onClick = viewModel::confirmStationWrite) {
                    Text("Записать", color = Color(0xFF8B3A3A))
                }
            },
            dismissButton = {
                TextButton(onClick = viewModel::cancelStationWrite) { Text("Отмена") }
            },
        )
    }
    issueOverwritePrompt?.let { prompt ->
        val title = when (prompt.kind) {
            IssueOverwriteKind.CourseAlreadyIssued -> "Перезаписать чип?"
            IssueOverwriteKind.NumberBoundOtherChip -> "Номер уже на другом чипе"
            IssueOverwriteKind.ChipBoundOtherNumber -> "Этот чип уже выдан"
            IssueOverwriteKind.NumberIssuedUnknownChip -> "Номер уже выдан"
        }
        val body = when (prompt.kind) {
            IssueOverwriteKind.CourseAlreadyIssued -> {
                val what = if (isRogaine(settings.sportKind)) "формата" else "дистанции"
                "Чип уже готов для $what ${prompt.issuedCourse}.\nПерезаписать чип?"
            }
            IssueOverwriteKind.NumberBoundOtherChip ->
                "№ ${prompt.id} уже привязан к другому чипу (${prompt.boundUid}).\n" +
                    "Записать этот номер на текущий чип?"
            IssueOverwriteKind.ChipBoundOtherNumber ->
                "Этот чип уже выдан как № ${prompt.otherId}.\nЗаписать на него № ${prompt.id}?"
            IssueOverwriteKind.NumberIssuedUnknownChip ->
                "№ ${prompt.id} уже отмечен как выданный, UID неизвестен (возможно, другой телефон).\n" +
                    "Записать на этот чип?"
        }
        AlertDialog(
            onDismissRequest = viewModel::cancelIssueOverwrite,
            title = { Text(title) },
            text = { Text(body) },
            confirmButton = {
                TextButton(onClick = viewModel::confirmIssueOverwrite) { Text("Да") }
            },
            dismissButton = {
                TextButton(onClick = viewModel::cancelIssueOverwrite) { Text("Нет") }
            },
        )
    }
    finishNumberConflictPrompt?.let { prompt ->
        AlertDialog(
            onDismissRequest = viewModel::dismissFinishNumberConflict,
            title = { Text("Дубль финиша № ${prompt.logicalId}") },
            text = {
                val chips = when {
                    prompt.otherUid.isNotBlank() &&
                        prompt.newUid.isNotBlank() &&
                        !prompt.otherUid.equals(prompt.newUid, ignoreCase = true) ->
                        "Чипы: ${prompt.otherUid} и ${prompt.newUid}.\n\n"
                    else -> ""
                }
                Text(
                    "У № ${prompt.logicalId} уже есть финиш на этой дистанции. " +
                        "Оба результата сохранены и помечены как конфликт.\n\n" +
                        chips +
                        "В протоколе смените дистанцию (или номер) у одной записи либо удалите лишнюю.",
                )
            },
            confirmButton = {
                TextButton(onClick = viewModel::dismissFinishNumberConflict) { Text("Понятно") }
            },
        )
    }
    issueFillPrompt?.let { prompt ->
        var fillName by remember(prompt.id, prompt.name) { mutableStateOf(prompt.name) }
        var fillCourse by remember(prompt.id, prompt.course) { mutableStateOf(prompt.course) }
        AlertDialog(
            onDismissRequest = viewModel::skipIssueFill,
            title = { Text("№ ${prompt.id}") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    val courseTitle = if (isRogaine(settings.sportKind)) "Формат" else "Дистанция"
                    val courseHint = if (isRogaine(settings.sportKind)) {
                        "Чип выдан. ФИО и формат можно указать сейчас или позже."
                    } else {
                        "Чип выдан. ФИО и дистанцию можно указать сейчас или позже."
                    }
                    Text(courseHint)
                    OutlinedTextField(
                        value = fillName,
                        onValueChange = { fillName = it },
                        singleLine = true,
                        label = { Text("ФИО") },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (courses.isNotEmpty()) {
                        CourseChips(courseTitle, courses.map { it.name }, fillCourse) { fillCourse = it }
                    } else {
                        OutlinedTextField(
                            value = fillCourse,
                            onValueChange = { fillCourse = it },
                            singleLine = true,
                            label = { Text(courseTitle) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { viewModel.confirmIssueFill(fillName, fillCourse) }) {
                    Text("Сохранить")
                }
            },
            dismissButton = {
                TextButton(onClick = viewModel::skipIssueFill) { Text("Позже") }
            },
        )
    }
    finishIncompletePrompt?.let { prompt ->
        val who = prompt.dump.logicalId?.let { "№ $it" } ?: "Чип"
        AlertDialog(
            onDismissRequest = viewModel::rereadIncompleteFinish,
            title = { Text("Чтение неполное") },
            text = {
                Text(
                    "$who.\n${prompt.message}\n\n" +
                        "Считать заново или записать то, что прочиталось.",
                )
            },
            confirmButton = {
                TextButton(onClick = viewModel::rereadIncompleteFinish) { Text("Считать заново") }
            },
            dismissButton = {
                TextButton(onClick = viewModel::confirmIncompleteFinish) { Text("Записать как есть") }
            },
        )
    }
    finishIdentityPrompt?.let { prompt ->
        var identityNumber by remember(prompt.dump.uid, prompt.suggestedId, prompt.chipNumber) {
            mutableStateOf(prompt.suggestedId?.toString().orEmpty())
        }
        val typed = identityNumber.toIntOrNull()
        val known = typed != null && people.any { it.id == typed || it.chipNumber == typed }
        val punchNote = "${prompt.dump.punches.size} отметок прочитано."
        val sportiduinoChip = isSportiduinoPunching(prompt.dump.punchingSystem)
        val reason = if (prompt.chipNumber == null) {
            if (sportiduinoChip) "На чипе нет номера чипа." else "На чипе нет логического номера."
        } else if (sportiduinoChip) {
            "Чип ${prompt.chipNumber} нет в стартовом протоколе."
        } else {
            "№ ${prompt.chipNumber} нет в стартовом протоколе."
        }
        val hint = if (prompt.suggestedId != null) {
            val who = prompt.suggestedName.trim()
            if (who.isEmpty()) "По выдаче это № ${prompt.suggestedId}."
            else "По выдаче это № ${prompt.suggestedId} $who."
        } else {
            ""
        }
        AlertDialog(
            onDismissRequest = viewModel::cancelFinishIdentity,
            title = { Text("Номер чипа") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        buildString {
                            append(reason)
                            append(" ")
                            append(punchNote)
                            if (hint.isNotEmpty()) {
                                append("\n")
                                append(hint)
                            }
                            append("\nУкажите номер из стартового протокола или сохраните с пометкой «ошибка».")
                        },
                    )
                    OutlinedTextField(
                        value = identityNumber,
                        onValueChange = { identityNumber = it.filter { ch -> ch.isDigit() }.take(5) },
                        singleLine = true,
                        label = { Text("Номер") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    TextButton(onClick = viewModel::confirmFinishIdentityError) {
                        Text("Сохранить с ошибкой")
                    }
                }
            },
            confirmButton = {
                TextButton(
                    onClick = { viewModel.confirmFinishIdentity(identityNumber) },
                    enabled = known,
                ) { Text("Сохранить") }
            },
            dismissButton = {
                TextButton(onClick = viewModel::cancelFinishIdentity) { Text("Отмена") }
            },
        )
    }
    finishMissingPrompt?.let { prompt ->
        val who = prompt.dump.logicalId?.let { "№ $it" } ?: "без номера"
        AlertDialog(
            onDismissRequest = viewModel::skipMissingFinish,
            title = { Text("Нет отметки финиша") },
            text = {
                Text(
                    "На чипе $who нет КП ${prompt.finishCp} (финиш).\n" +
                        "Поставить время считывания ${prompt.finish.time} как финишную отметку?",
                )
            },
            confirmButton = {
                TextButton(onClick = viewModel::confirmMissingFinish) { Text("Да") }
            },
            dismissButton = {
                TextButton(onClick = viewModel::skipMissingFinish) { Text("Нет") }
            },
        )
    }
    finishReplacePrompt?.let { prompt ->
        val chipLabel = prompt.logicalId?.toString() ?: "—"
        val courseLabel = prompt.courseName.ifBlank { "без дистанции" }
        AlertDialog(
            onDismissRequest = viewModel::cancelFinishReplace,
            title = { Text("Финиш уже есть") },
            text = {
                Text(
                    "Данные с чипа $chipLabel уже загружены для дистанции $courseLabel.\n\n" +
                        "Перезаписать старый результат, сохранить оба как конфликт " +
                        "(потом сменить дистанцию или удалить лишний) или отменить считку?",
                )
            },
            confirmButton = {
                TextButton(onClick = viewModel::confirmFinishReplace) { Text("Перезаписать") }
            },
            dismissButton = {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TextButton(onClick = viewModel::confirmFinishKeepBoth) { Text("Оба") }
                    TextButton(onClick = viewModel::cancelFinishReplace) { Text("Отмена") }
                }
            },
        )
    }
    finishCsvPrompt?.let { prompt ->
        val names = prompt.conflictLabels.joinToString(", ")
        val extra = (prompt.conflictCount - prompt.conflictLabels.size).coerceAtLeast(0)
        val who = if (extra > 0) "$names и ещё $extra" else names
        val addPart = if (prompt.addedCount > 0) {
            "Новых будет добавлено ${prompt.addedCount}. "
        } else {
            ""
        }
        AlertDialog(
            onDismissRequest = viewModel::cancelFinishCsvImport,
            title = { Text("Эти результаты уже есть") },
            text = {
                Text(
                    "В CSV уже считаны на этом телефоне: $who.\n" +
                        addPart +
                        "Перезаписать их или добавить только новых? Результаты, которых нет в файле, не изменятся.",
                )
            },
            confirmButton = {
                TextButton(onClick = viewModel::confirmFinishCsvOverwrite) { Text("Перезаписать") }
            },
            dismissButton = {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TextButton(onClick = viewModel::confirmFinishCsvNewOnly) { Text("Только новые") }
                    TextButton(onClick = viewModel::cancelFinishCsvImport) { Text("Отмена") }
                }
            },
        )
    }
    printPrompt?.let { prompt ->
        AlertDialog(
            onDismissRequest = viewModel::skipPrint,
            title = { Text("Распечатать результат?") },
            text = { Text(prompt.summary) },
            confirmButton = {
                TextButton(onClick = viewModel::confirmPrint) { Text("Да") }
            },
            dismissButton = {
                TextButton(onClick = viewModel::skipPrint) { Text("Нет") }
            },
        )
    }
    if (overwritePrompt) {
        AlertDialog(
            onDismissRequest = viewModel::cancelOverwrite,
            title = { Text("Заменить публикацию?") },
            text = { Text("На сайте уже есть старт с этим slug. Повторная отправка заменит результаты.") },
            confirmButton = {
                TextButton(onClick = viewModel::confirmOverwrite) { Text("Заменить") }
            },
            dismissButton = {
                TextButton(onClick = viewModel::cancelOverwrite) { Text("Отмена") }
            },
        )
    }
    if (courseXmlMismatch) {
        AlertDialog(
            onDismissRequest = viewModel::cancelCourseXmlReplace,
            title = { Text("Заменить дистанции?") },
            text = {
                Text("Порядок КП в XML не совпадает с загруженными дистанциями. Заменить дистанции из XML?")
            },
            confirmButton = {
                TextButton(onClick = viewModel::confirmCourseXmlReplace) { Text("Заменить") }
            },
            dismissButton = {
                TextButton(onClick = viewModel::cancelCourseXmlReplace) { Text("Отмена") }
            },
        )
    }
    stationCountdown?.let { StationCountdownOverlay(it) }
    }
}

@Composable
private fun ChipSection(
    viewModel: ChipQueueViewModel,
    items: List<QueuedChipEntity>,
    courses: List<StartCourse>,
    query: String,
    selected: StartPerson?,
    selectedId: Int?,
    addingNew: Boolean,
    newNumber: String,
    newChipNumber: String,
    frostChipPad: Boolean,
    punchingSystem: String,
    newName: String,
    newCourse: String,
    extraCourse: String,
    fillOpen: Boolean,
    testCourse: String,
    testPersonId: Int?,
    chipReady: Boolean,
    chipLogicalId: Int?,
    people: List<StartPerson>,
    busy: Boolean,
    mode: ChipMode,
    stationProgram: StationProgram,
    stationInspect: String?,
    stationControlNumber: String,
    stationChipNumber: String,
    stationControlAutoIncrement: Boolean,
    onStationControlAutoIncrement: (Boolean) -> Unit,
    stationActiveSpeed: StationActiveSpeed,
    onStationProgram: (StationProgram) -> Unit,
    onStationControlNumber: (String) -> Unit,
    onStationChipNumber: (String) -> Unit,
    onStationActiveSpeed: (StationActiveSpeed) -> Unit,
    onDeleteQueued: (String) -> Unit,
    liveReady: Boolean,
    sportKind: String,
    startCp: Int,
    finishCp: Int,
    frost: Boolean,
    chipLog: ChipMemoryLog?,
    onShareChipLog: () -> Unit,
    onReadChipDump: () -> Unit,
    onOpenFinish: (String) -> Unit,
    chipStationLabel: String? = null,
    modifier: Modifier = Modifier,
) {
    val hideKeyboardOnSelect = rememberHideKeyboardOnSelect(viewModel::selectPerson)
    val newTeamWith by viewModel.newTeamWith.collectAsStateWithLifecycle()
    var confirmDelete by remember { mutableStateOf<QueuedChipEntity?>(null) }
    val issueFullscreen = mode == ChipMode.Issue &&
        query.isBlank() &&
        selected != null
    Column(modifier = modifier.fillMaxSize()) {
        if (!issueFullscreen) {
        ScrollableTabRow(
            selectedTabIndex = when (mode) {
                ChipMode.Issue -> 0
                ChipMode.Finish -> 1
                ChipMode.Station -> 2
                ChipMode.Tests -> 3
            },
            edgePadding = 8.dp,
        ) {
            Tab(
                selected = mode == ChipMode.Issue,
                onClick = { viewModel.setMode(ChipMode.Issue) },
                text = { Text("Выдача") },
            )
            Tab(
                selected = mode == ChipMode.Finish,
                onClick = { viewModel.setMode(ChipMode.Finish) },
                text = { Text("Финиш") },
            )
            Tab(
                selected = mode == ChipMode.Station,
                onClick = { viewModel.setMode(ChipMode.Station) },
                text = { Text("Станция") },
            )
            Tab(
                selected = mode == ChipMode.Tests,
                onClick = { viewModel.setMode(ChipMode.Tests) },
                text = { Text("Тесты") },
            )
        }
        }
        if (mode == ChipMode.Issue) {
            IssuePanel(
                query = query,
                people = viewModel.suggestions(),
                roster = people,
                items = items,
                selected = selected,
                selectedId = selectedId,
                courses = courses.map { it.name },
                addingNew = addingNew,
                newNumber = newNumber,
                newChipNumber = newChipNumber,
                frostChipPad = frostChipPad,
                punchingSystem = punchingSystem,
                newName = newName,
                newCourse = newCourse,
                extraCourse = extraCourse,
                newTeamWith = newTeamWith,
                fillOpen = fillOpen,
                sportKind = sportKind,
                frost = frost,
                onQuery = viewModel::onQuery,
                onSelect = hideKeyboardOnSelect,
                onClearSelection = viewModel::clearSelection,
                onNewNumber = viewModel::onNewNumber,
                onNewChipNumber = viewModel::onNewChipNumber,
                onFrostPad = viewModel::onFrostPad,
                onFrostBackspace = viewModel::onFrostBackspace,
                onFrostChipPad = viewModel::setFrostChipPad,
                onSaveSportiduinoIssue = viewModel::saveSportiduinoIssue,
                onNewName = viewModel::onNewName,
                onNewCourse = viewModel::onNewCourse,
                onNewTeamWith = viewModel::onNewTeamWith,
                onCurrentCourse = viewModel::setCurrentCourse,
                onExtraCourse = viewModel::onExtraCourse,
                onAddCourse = viewModel::addSelectedCourse,
                modifier = Modifier.weight(1f),
            )
        } else if (mode == ChipMode.Station) {
            StationPanel(
                program = stationProgram,
                inspect = stationInspect,
                controlNumber = stationControlNumber,
                chipNumber = stationChipNumber,
                autoIncrement = stationControlAutoIncrement,
                onAutoIncrement = onStationControlAutoIncrement,
                activeSpeed = stationActiveSpeed,
                punchingSystem = punchingSystem,
                onProgram = onStationProgram,
                onControlNumber = onStationControlNumber,
                onChipNumber = onStationChipNumber,
                onActiveSpeed = onStationActiveSpeed,
                modifier = Modifier.weight(1f),
            )
        } else if (mode == ChipMode.Tests) {
            TestsPanel(
                people = people,
                chipLogicalId = chipLogicalId,
                testPersonId = testPersonId,
                courses = courses,
                testCourse = testCourse,
                chipReady = chipReady,
                busy = busy,
                sportKind = sportKind,
                startCp = startCp,
                finishCp = finishCp,
                punchingSystem = punchingSystem,
                chipLog = chipLog,
                chipStationLabel = chipStationLabel,
                onTestCourse = viewModel::onTestCourse,
                onTestPerson = viewModel::onTestPerson,
                onCorrect = viewModel::writeCorrectCourse,
                onWrong = viewModel::writeWrongCourse,
                onRandomRogaine = viewModel::writeRandomRogaineCourse,
                onReadChipDump = onReadChipDump,
                onShareChipLog = onShareChipLog,
                modifier = Modifier.weight(1f),
            )
        } else {
            if (items.isEmpty() && !busy) {
                Text(
                    text = "Очередь пуста. Приложите чип на финише.",
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                    color = Color(0xFF5C5C5C),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            LazyColumn(
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier
                    .fillMaxSize()
                    .weight(1f),
            ) {
                items(items, key = { it.id }) { item ->
                    SwipeFinishItem(
                        item,
                        onAskDelete = { confirmDelete = item },
                        onOpen = { onOpenFinish(item.id) },
                    )
                }
            }
        }
    }
    confirmDelete?.let { item ->
        val who = finishQueueWho(item)
        AlertDialog(
            onDismissRequest = { confirmDelete = null },
            title = { Text("Удалить из финиша?") },
            text = {
                Text(
                    buildString {
                        append("$who будет убран из финишного протокола.")
                        if (liveReady) {
                            append(" Запись также пропадёт из online на сайте.")
                        }
                    },
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmDelete = null
                        onDeleteQueued(item.id)
                    },
                ) { Text("Удалить", color = Danger) }
            },
            dismissButton = {
                TextButton(onClick = { confirmDelete = null }) { Text("Отмена") }
            },
        )
    }
}

private fun topTitle(section: AppSection, morePage: MorePage, sportKind: String): String = when (section) {
    AppSection.Chip -> "Чип"
    AppSection.Protocol -> "Стартовый протокол"
    AppSection.Results -> "Результаты"
    AppSection.More -> when (morePage) {
        MorePage.Menu -> "Ещё"
        MorePage.Starts -> "Старты"
        MorePage.Printer -> "Принтер"
        MorePage.Removed -> if (isRogaine(sportKind)) "Общие корректировки" else "Снятые КП"
        MorePage.Exclusions -> "Исключение перегонов"
        MorePage.Corrections -> "Персональные корректировки"
        MorePage.Publish -> "Публикация на сайт"
        MorePage.Settings -> "Настройки старта"
        MorePage.FieldSync -> "Настройки обмена"
        MorePage.FieldJournal -> "Журнал обмена"
    }
}

@Composable
private fun IssuePanel(
    query: String,
    people: List<StartPerson>,
    roster: List<StartPerson>,
    items: List<QueuedChipEntity>,
    selected: StartPerson?,
    selectedId: Int?,
    courses: List<String>,
    addingNew: Boolean,
    newNumber: String,
    newChipNumber: String = "",
    frostChipPad: Boolean = false,
    punchingSystem: String = "sfr",
    newName: String,
    newCourse: String,
    extraCourse: String,
    newTeamWith: String,
    fillOpen: Boolean,
    sportKind: String = SPORT_ORIENT,
    frost: Boolean = false,
    onQuery: (String) -> Unit,
    onSelect: (Int) -> Unit,
    onClearSelection: () -> Unit,
    onNewNumber: (String) -> Unit,
    onNewChipNumber: (String) -> Unit = {},
    onFrostPad: (String) -> Unit = onNewNumber,
    onFrostBackspace: () -> Unit = {},
    onFrostChipPad: (Boolean) -> Unit = {},
    onSaveSportiduinoIssue: () -> Unit = {},
    onNewName: (String) -> Unit,
    onNewCourse: (String) -> Unit,
    onNewTeamWith: (String) -> Unit,
    onCurrentCourse: (String) -> Unit,
    onExtraCourse: (String) -> Unit,
    onAddCourse: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val searching = query.isNotBlank()
    val numberFocus = remember { FocusRequester() }
    val nameFocus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    val focus = LocalFocusManager.current
    var searchOpen by remember { mutableStateOf(false) }
    LaunchedEffect(fillOpen, frost) {
        if (frost) {
            keyboard?.hide()
            return@LaunchedEffect
        }
        if (!fillOpen) {
            delay(40)
            runCatching { numberFocus.requestFocus() }
            keyboard?.show()
        }
    }
    LaunchedEffect(searchOpen) {
        if (!frost || !searchOpen) return@LaunchedEffect
        delay(40)
        runCatching { nameFocus.requestFocus() }
        keyboard?.show()
    }
    val usedIds = remember(roster) { roster.map { it.id }.toSet() }
    val usedTeamIds = remember(roster) { roster.map { it.teamId } }
    val nextAfterMaxId = nextAfterMaxLogicalId(usedIds)
    val nextTeamId = nextFreeTeamId(usedTeamIds)
    val rogaine = isRogaine(sportKind)
    val sportiduino = isSportiduinoPunching(punchingSystem)
    val courseTitle = if (rogaine) "Формат" else "Дистанция"
    val laterHint = if (rogaine) {
        "Формат можно указать сейчас или после выдачи."
    } else {
        "Дистанцию можно указать сейчас или после выдачи."
    }
    val issueEditorOpen = !searching && selected != null
    if (issueEditorOpen) {
        IssuePersonEditor(
            selected = selected,
            newNumber = newNumber,
            newChipNumber = newChipNumber,
            sportiduino = sportiduino,
            newName = newName,
            newCourse = newCourse,
            extraCourse = extraCourse,
            newTeamWith = newTeamWith,
            courses = courses,
            roster = roster,
            nextTeamId = nextTeamId,
            rogaine = rogaine,
            courseTitle = courseTitle,
            laterHint = laterHint,
            onNewChipNumber = onNewChipNumber,
            onSaveSportiduinoIssue = onSaveSportiduinoIssue,
            onNewName = onNewName,
            onNewCourse = onNewCourse,
            onNewTeamWith = onNewTeamWith,
            onCurrentCourse = onCurrentCourse,
            onExtraCourse = onExtraCourse,
            onAddCourse = onAddCourse,
            onClose = onClearSelection,
            modifier = modifier,
        )
        return
    }
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        val shown = people
        if (!frost) {
            if (sportiduino) {
                Text(
                    "Приложите чип. Очистим отметки. Номер на чипе не меняем.",
                    color = Color(0xFF5C5C5C),
                    style = MaterialTheme.typography.bodySmall,
                )
                OutlinedTextField(
                    value = query,
                    onValueChange = onQuery,
                    singleLine = true,
                    label = { Text("Фамилия") },
                    modifier = Modifier.fillMaxWidth(),
                )
            } else {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = newNumber,
                    onValueChange = onNewNumber,
                    singleLine = true,
                    label = { Text("Номер") },
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Number,
                        imeAction = ImeAction.Done,
                    ),
                    keyboardActions = KeyboardActions(onDone = { keyboard?.hide() }),
                    modifier = Modifier
                        .weight(0.28f)
                        .focusRequester(numberFocus),
                )
                IconButton(
                    onClick = { nextAfterMaxId?.let { onNewNumber(it.toString()) } },
                    enabled = nextAfterMaxId != null,
                    modifier = Modifier.size(40.dp),
                ) {
                    Icon(Icons.Default.Add, contentDescription = "Номер после самого большого")
                }
                OutlinedTextField(
                    value = query,
                    onValueChange = onQuery,
                    singleLine = true,
                    label = { Text("Фамилия") },
                    modifier = Modifier.weight(0.52f),
                )
            }
            }
        }
        PersonHits(
            people = shown,
            items = items,
            emptyCourseLabel = if (rogaine) "без формата" else "без дистанции",
            selectedId = selectedId,
            emptyText = if (!frost) {
                if (searching) "Никого не найдено" else "Протокол пуст"
            } else {
                frostEmptyText(searching = searching, number = newNumber, sportiduino = sportiduino)
            },
            gloveTarget = frost,
            showChip = sportiduino,
            onSelect = onSelect,
            header = if (!frost) {
                null
            } else {
                {
                    FrostIssueEntry(
                        newNumber = newNumber,
                        newChipNumber = newChipNumber,
                        frostChipPad = frostChipPad,
                        sportiduino = sportiduino,
                        onNewNumber = onNewNumber,
                        onFrostPad = onFrostPad,
                        onFrostBackspace = onFrostBackspace,
                        onFrostChipPad = onFrostChipPad,
                        onSaveSportiduinoIssue = onSaveSportiduinoIssue,
                        nextNumber = nextAfterMaxId?.toString(),
                        searchOpen = searchOpen || searching,
                        query = query,
                        nameFocus = nameFocus,
                        onQuery = onQuery,
                        onSearch = { searchOpen = true },
                        onCloseSearch = {
                            searchOpen = false
                            onQuery("")
                            focus.clearFocus()
                            keyboard?.hide()
                        },
                    )
                }
            },
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun IssuePersonEditor(
    selected: StartPerson?,
    newNumber: String,
    newChipNumber: String,
    sportiduino: Boolean,
    newName: String,
    newCourse: String,
    extraCourse: String,
    newTeamWith: String,
    courses: List<String>,
    roster: List<StartPerson>,
    nextTeamId: Int,
    rogaine: Boolean,
    courseTitle: String,
    laterHint: String,
    onNewChipNumber: (String) -> Unit,
    onSaveSportiduinoIssue: () -> Unit,
    onNewName: (String) -> Unit,
    onNewCourse: (String) -> Unit,
    onNewTeamWith: (String) -> Unit,
    onCurrentCourse: (String) -> Unit,
    onExtraCourse: (String) -> Unit,
    onAddCourse: () -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val title = if (selected != null) {
        "№ ${selected.id} · ${selected.displayName}"
    } else {
        "№ $newNumber · нового нет в протоколе"
    }
    FullscreenEditor(
        title = title,
        onClose = onClose,
        modifier = modifier,
    ) {
        if (sportiduino) {
            OutlinedTextField(
                value = newChipNumber,
                onValueChange = onNewChipNumber,
                singleLine = true,
                label = { Text("Номер чипа") },
                placeholder = { Text("Если пусто — как стартовый номер") },
                keyboardOptions = KeyboardOptions(
                    keyboardType = KeyboardType.Number,
                    imeAction = ImeAction.Done,
                ),
                modifier = Modifier.fillMaxWidth(),
            )
            Button(
                onClick = onSaveSportiduinoIssue,
                modifier = Modifier.fillMaxWidth(),
            ) { Text("Сохранить в протоколе") }
            Text(
                "Это номер в протоколе, не запись на чип. Чип очищается, когда его приложат.",
                color = Color(0xFF5C5C5C),
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (selected == null) {
            Text(
                if (sportiduino) {
                    if (rogaine) {
                        "Приложите чип — очистим отметки, если номер чипа уже есть в протоколе. ФИО и формат можно указать сейчас или позже."
                    } else {
                        "Приложите чип — очистим отметки, если номер чипа уже есть в протоколе. ФИО и дистанцию можно указать сейчас или позже."
                    }
                } else if (rogaine) {
                    "Приложите чип — номер запишется, участник появится в протоколе. ФИО и формат можно указать сейчас или позже."
                } else {
                    "Приложите чип — номер запишется, участник появится в протоколе. ФИО и дистанцию можно указать сейчас или позже."
                },
                color = Color(0xFF5C5C5C),
                style = MaterialTheme.typography.bodySmall,
            )
            OutlinedTextField(
                value = newName,
                onValueChange = onNewName,
                singleLine = true,
                label = { Text("ФИО") },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                modifier = Modifier.fillMaxWidth(),
            )
            if (courses.isNotEmpty()) {
                CourseChips(courseTitle, courses, newCourse, onNewCourse)
            }
            if (rogaine) {
                IssueTeamField(newTeamWith, onNewTeamWith, nextTeamId)
            }
        } else {
            val own = selected.courses.ifEmpty {
                listOfNotNull(selected.currentCourse.takeIf { it.isNotBlank() })
            }
            val extras = courses.filter { name -> own.none { it.equals(name, true) } }
            val formatOptions = buildList {
                addAll(own)
                if (rogaine) {
                    extras.forEach { name ->
                        if (none { it.equals(name, true) }) add(name)
                    }
                }
            }
            if (formatOptions.isNotEmpty()) {
                CourseChips(courseTitle, formatOptions, selected.currentCourse, onCurrentCourse)
            } else if (courses.isNotEmpty()) {
                if (selected.currentCourse.isBlank()) {
                    Text(
                        laterHint,
                        color = Color(0xFF5C5C5C),
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
                CourseChips(courseTitle, courses, selected.currentCourse, onCurrentCourse)
            } else {
                Text(
                    laterHint,
                    color = Color(0xFF5C5C5C),
                    style = MaterialTheme.typography.bodySmall,
                )
                OutlinedTextField(
                    value = extraCourse,
                    onValueChange = onExtraCourse,
                    singleLine = true,
                    label = { Text(courseTitle) },
                    modifier = Modifier.fillMaxWidth(),
                )
                CompactTextButton("Указать", onAddCourse, enabled = extraCourse.isNotBlank())
            }
            if (rogaine) {
                val teamId = selected.teamId
                if (teamId > 0) {
                    val mates = roster
                        .filter { it.teamId == teamId && it.id != selected.id }
                        .sortedBy { it.id }
                        .joinToString(" · ") { "${it.id} ${it.displayName}" }
                    Text(
                        if (mates.isEmpty()) "Команда Т$teamId" else "Команда Т$teamId · $mates",
                        color = Color(0xFF5C5C5C),
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
                IssueTeamField(newTeamWith, onNewTeamWith, nextTeamId)
            }
            if (!rogaine && extras.isNotEmpty()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        CourseChips("Ещё дистанция", extras, extraCourse, onExtraCourse)
                    }
                    CompactTextButton(
                        "Добавить",
                        onAddCourse,
                        enabled = extraCourse.isNotBlank(),
                    )
                }
            }
        }
    }
}

@Composable
private fun IssueTeamField(value: String, onValue: (String) -> Unit, nextId: Int) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OutlinedTextField(
            value = value,
            onValueChange = onValue,
            singleLine = true,
            label = { Text("№ команды") },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.weight(1f),
        )
        Box(
            modifier = Modifier
                .size(40.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(Green)
                .clickable { onValue(nextId.toString()) },
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = nextId.toString(),
                color = Color.White,
                fontWeight = FontWeight.Bold,
                style = MaterialTheme.typography.labelLarge,
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun StationPanel(
    program: StationProgram,
    inspect: String?,
    controlNumber: String,
    chipNumber: String = "",
    autoIncrement: Boolean,
    onAutoIncrement: (Boolean) -> Unit,
    activeSpeed: StationActiveSpeed,
    punchingSystem: String = "sfr",
    onProgram: (StationProgram) -> Unit,
    onControlNumber: (String) -> Unit,
    onChipNumber: (String) -> Unit = {},
    onActiveSpeed: (StationActiveSpeed) -> Unit,
    modifier: Modifier = Modifier,
) {
    val sportiduino = isSportiduinoPunching(punchingSystem)
    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            when {
                program == StationProgram.Inspect ->
                    "Чтение без записи. Приложите чип — появится режим, который уже записан."
                program == StationProgram.ChipNumber ->
                    "Запишем номер на пустой чип или вместо мастер-чипа. Если номер уже есть — не меняем."
                sportiduino ->
                    "Мастер-чип для станции Sportiduino. Номер участника на чипе будет затёрт — берите запасной."
                else ->
                    "Программа для полевой станции. Чип после записи нельзя использовать как чип участника."
            },
            color = if (program == StationProgram.Inspect) Color(0xFF5C5C5C) else Color(0xFF8B3A3A),
            style = MaterialTheme.typography.bodyMedium,
        )
        StationChoiceGroup(
            title = "Роль станции",
            items = if (sportiduino) {
                listOf(
                    StationProgram.Control,
                    StationProgram.Start,
                    StationProgram.Finish,
                    StationProgram.Clear,
                    StationProgram.Check,
                )
            } else {
                listOf(
                    StationProgram.Control,
                    StationProgram.Start,
                    StationProgram.Finish,
                    StationProgram.Clear,
                )
            },
            program = program,
            sportiduino = sportiduino,
            onProgram = onProgram,
        )
        if (program == StationProgram.Control) {
            OutlinedTextField(
                value = controlNumber,
                onValueChange = onControlNumber,
                singleLine = true,
                label = { Text(if (sportiduino) "Номер КП (1…239)" else "Номер КП") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.fillMaxWidth(),
            )
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onAutoIncrement(!autoIncrement) }
                    .padding(vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Checkbox(
                    checked = autoIncrement,
                    onCheckedChange = onAutoIncrement,
                )
                Text(
                    "Следующий номер",
                    style = MaterialTheme.typography.bodyLarge,
                    modifier = Modifier.padding(start = 4.dp),
                )
            }
        }
        StationChoiceGroup(
            title = if (sportiduino) "Часы и чип" else "Режим",
            items = if (sportiduino) {
                listOf(StationProgram.Time, StationProgram.ChipNumber, StationProgram.Inspect)
            } else {
                listOf(
                    StationProgram.Active,
                    StationProgram.Passive,
                    StationProgram.Battery,
                    StationProgram.Inspect,
                )
            },
            program = program,
            sportiduino = sportiduino,
            onProgram = onProgram,
        )
        if (program == StationProgram.ChipNumber) {
            OutlinedTextField(
                value = chipNumber,
                onValueChange = onChipNumber,
                singleLine = true,
                label = { Text("Номер чипа (1…65535)") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (program == StationProgram.Active) {
            StationActiveSpeedBox(
                speed = activeSpeed,
                onSpeed = onActiveSpeed,
            )
        }
        if (program == StationProgram.Inspect && inspect != null) {
            Text(
                inspect,
                color = Color(0xFF1F4B2E),
                style = MaterialTheme.typography.titleMedium,
            )
        }
        Text(
            stationProgramHint(program, sportiduino),
            color = Color(0xFF5C5C5C),
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun StationActiveSpeedBox(
    speed: StationActiveSpeed,
    onSpeed: (StationActiveSpeed) -> Unit,
) {
    var expanded by remember { mutableStateOf(false) }
    ExposedDropdownMenuBox(
        expanded = expanded,
        onExpandedChange = { expanded = it },
        modifier = Modifier.fillMaxWidth(),
    ) {
        OutlinedTextField(
            value = speed.label,
            onValueChange = {},
            readOnly = true,
            singleLine = true,
            label = { Text("Скорость опроса") },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded) },
            modifier = Modifier
                .menuAnchor(MenuAnchorType.PrimaryNotEditable)
                .fillMaxWidth(),
        )
        ExposedDropdownMenu(
            expanded = expanded,
            onDismissRequest = { expanded = false },
        ) {
            StationActiveSpeed.entries.forEach { item ->
                DropdownMenuItem(
                    text = { Text(item.label) },
                    onClick = {
                        onSpeed(item)
                        expanded = false
                    },
                )
            }
        }
    }
}

@Composable
private fun StationChoiceGroup(
    title: String,
    items: List<StationProgram>,
    program: StationProgram,
    sportiduino: Boolean = false,
    onProgram: (StationProgram) -> Unit,
) {
    Text(title, style = MaterialTheme.typography.titleSmall)
    items.forEach { item ->
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { onProgram(item) }
                .padding(vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RadioButton(
                selected = program == item,
                onClick = { onProgram(item) },
            )
            Text(
                stationProgramTitle(item, sportiduino),
                style = MaterialTheme.typography.bodyLarge,
                modifier = Modifier.padding(start = 4.dp),
            )
        }
    }
}

private fun stationProgramTitle(item: StationProgram, sportiduino: Boolean = false): String = when (item) {
    StationProgram.Control -> "КП"
    StationProgram.Start -> "Старт"
    StationProgram.Finish -> "Финиш"
    StationProgram.Clear -> "Очистка"
    StationProgram.Check -> "Проверка"
    StationProgram.Time -> "Время"
    StationProgram.ChipNumber -> "Номер чипа"
    StationProgram.Active -> "Активный режим"
    StationProgram.Passive -> "Пассивный режим"
    StationProgram.Battery -> "Проверка батареи"
    StationProgram.Inspect -> if (sportiduino) "Что на чипе" else "Проверка"
}

private fun stationProgramHint(program: StationProgram, sportiduino: Boolean = false): String = when (program) {
    StationProgram.Control ->
        if (sportiduino) {
            "Введите номер КП 1…239 и приложите запасной чип. Номер участника затрётся. Пароль станции по умолчанию 0-0-0."
        } else {
            "Введите номер КП и приложите чип. Сразу запишется время +3 с и пойдёт отсчёт — по нулю приложите чип к станции. Если включён «Следующий номер», поле увеличится на 1."
        }
    StationProgram.Start, StationProgram.Finish, StationProgram.Clear, StationProgram.Check ->
        if (sportiduino) {
            "Приложите запасной чип. Станция после применения сотрёт мастер, чтобы команда не сработала второй раз. Пароль по умолчанию 0-0-0."
        } else {
            "Выберите тип и приложите чип. Сразу запишется время +3 с и пойдёт отсчёт — по нулю приложите чип к станции."
        }
    StationProgram.Time ->
        "Приложите запасной чип. Запишется время +3 с и пойдёт отсчёт — по нулю приложите этот чип к станции."
    StationProgram.ChipNumber ->
        "Укажите номер 1…65535 и приложите чип. Запишем, только если номер пустой или это мастер-чип. Нужно подтверждение. Отметки очистятся."
    StationProgram.Active ->
        "Станция будет постоянно искать чип, без нажатия кнопки. Выше скорость — быстрее отметка, меньше время работы батареи. Карта многоразовая."
    StationProgram.Passive ->
        "Станция снова ждёт нажатия кнопки. Карта многоразовая — удобно на снятие дистанции."
    StationProgram.Battery ->
        "После отметки на станции около 30 с горит светодиод, затем 1–15 миганий. Меньше 7 — заменить батарею. Часы станции сбросятся. Карта одноразовая."
    StationProgram.Inspect ->
        "Приложите чип. Запись не выполняется: на экране появится режим, который уже записан."
}

@Composable
private fun StationCountdownOverlay(countdown: StationClockCountdown) {
    var nowMs by remember(countdown.deadlineEpochMs) { mutableStateOf(System.currentTimeMillis()) }
    LaunchedEffect(countdown.deadlineEpochMs) {
        while (true) {
            nowMs = System.currentTimeMillis()
            delay(40)
        }
    }
    val remainingMs = countdown.deadlineEpochMs - nowMs
    val seconds = if (remainingMs <= 0) 0 else ((remainingMs + 999) / 1000).toInt()
    val atZero = remainingMs <= 0
    val ready = atZero && countdown.writeFinished
    Dialog(
        onDismissRequest = {},
        properties = DialogProperties(
            dismissOnBackPress = false,
            dismissOnClickOutside = false,
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color(0xF01A1A1A)),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
                modifier = Modifier.padding(horizontal = 24.dp),
            ) {
                Text(
                    countdown.label,
                    color = Color.White,
                    style = MaterialTheme.typography.titleLarge,
                    textAlign = TextAlign.Center,
                )
                Text(
                    seconds.toString(),
                    color = if (ready) Color(0xFF7CFF6B) else Color(0xFFFFE14A),
                    fontSize = 168.sp,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                )
                Text(
                    when {
                        ready -> "Сейчас приложите чип к станции"
                        atZero -> "Запись ещё идёт. Не убирайте чип с телефона."
                        !countdown.writeFinished -> "Идёт запись… Не убирайте чип с телефона."
                        else -> "На нуле приложите чип к станции"
                    },
                    color = Color.White,
                    style = MaterialTheme.typography.titleMedium,
                    textAlign = TextAlign.Center,
                )
            }
        }
    }
}

private fun stationWriteConfirmText(
    program: StationProgram,
    controlNumber: Int?,
    activeSpeed: StationActiveSpeed = StationActiveSpeed.DEFAULT,
    chipNumber: Int? = null,
    fromMaster: Boolean = false,
): String {
    if (program == StationProgram.Inspect) return "Чип не изменится."
    if (program == StationProgram.ChipNumber) {
        val n = chipNumber ?: "—"
        return if (fromMaster) {
            "Это мастер-чип. Записать номер $n?\nМастер будет стёрт, чип станет чипом участника, отметки очистятся."
        } else {
            "На чипе нет номера. Записать номер $n?\nОтметки очистятся."
        }
    }
    val body = when (program) {
        StationProgram.Control ->
            "На чип сразу запишется программа КП ${controlNumber ?: "—"} и время +3 с.\nПойдёт отсчёт — по нулю приложите чип к станции."
        StationProgram.Start, StationProgram.Finish, StationProgram.Clear ->
            "На чип сразу запишется программа «${program.title}» (КП ${program.command?.controlCp}) и время +3 с.\nПойдёт отсчёт — по нулю приложите чип к станции."
        StationProgram.Check ->
            "На чип запишется мастер станции проверки 248."
        StationProgram.Time ->
            "На чип запишется мастер времени +3 с.\nПойдёт отсчёт — по нулю приложите чип к станции."
        StationProgram.ChipNumber ->
            "На чип запишется номер участника."
        StationProgram.Inspect ->
            "Чип не изменится."
        StationProgram.Active ->
            "На чип будет записана карта активного режима (${activeSpeed.label}).\nСтанция будет постоянно искать чип, без нажатия кнопки. Выше скорость — быстрее отметка, меньше время работы батареи. Карта многоразовая."
        StationProgram.Passive ->
            "На чип будет записана карта пассивного режима.\nСтанция снова будет ждать нажатия кнопки. Карта многоразовая."
        StationProgram.Battery ->
            "На чип будет записана карта сброса и проверки батареи.\nПосле отметки на станции около 30 секунд горит светодиод, затем 1–15 миганий. Меньше 7 — заменить батарею. Часы станции сбросятся. Карта одноразовая."
    }
    val wipe = when (program) {
        StationProgram.Control, StationProgram.Start, StationProgram.Finish, StationProgram.Clear ->
            "Номер участника на чипе будет обнулён. Операция только из раздела «Станция»."
        else ->
            "Номер участника на чипе будет обнулён. Операция только из раздела «Станция»."
    }
    return "$body\n\n$wipe"
}

@Composable
private fun TestsPanel(
    people: List<StartPerson>,
    chipLogicalId: Int?,
    testPersonId: Int?,
    courses: List<StartCourse>,
    testCourse: String,
    chipReady: Boolean,
    busy: Boolean,
    sportKind: String,
    startCp: Int = CP_START,
    finishCp: Int = CP_FINISH,
    punchingSystem: String,
    chipLog: ChipMemoryLog?,
    chipStationLabel: String? = null,
    onTestCourse: (String) -> Unit,
    onTestPerson: (Int) -> Unit,
    onCorrect: () -> Unit,
    onWrong: () -> Unit,
    onRandomRogaine: () -> Unit,
    onReadChipDump: () -> Unit,
    onShareChipLog: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val rogaine = isRogaine(sportKind)
    val sportiduino = isSportiduinoPunching(punchingSystem)
    val person = people.find { it.id == chipLogicalId }
        ?: people.find { chipLogicalId != null && resolvedChipNumber(it.id, it.chipNumber) == chipLogicalId }
        ?: people.find { it.id == testPersonId }
    val courseNames = courses.map { it.name }
    val currentCourse = courses.find { it.name.equals(testCourse, ignoreCase = true) }
    val currentControls = currentCourse?.controls.orEmpty()
        .filter { it != startCp && it != finishCp }
    val controlsLabel = if (currentCourse != null && currentControls.isNotEmpty()) {
        TestCoursePlan.formatControlsLabel(
            currentCourse.controls,
            currentCourse.randomOrder,
            startCp = startCp,
            finishCp = finishCp,
        )
    } else {
        ""
    }
    val canWriteOrient = chipReady && person != null && testCourse.isNotBlank() && currentControls.isNotEmpty() && !busy
    val canWriteRogaine = chipReady && person != null && !busy
    val canDump = chipReady && !busy
    val needPersonPick = sportiduino && chipReady && chipLogicalId == null && chipStationLabel == null && people.isNotEmpty()
    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (needPersonPick) {
            Text("Участник", color = Color(0xFF5C5C5C), style = MaterialTheme.typography.labelSmall)
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
            ) {
                people.forEach { item ->
                    val chip = resolvedChipNumber(item.id, item.chipNumber)
                    FilterChip(
                        selected = item.id == testPersonId,
                        onClick = { onTestPerson(item.id) },
                        label = {
                            Text(
                                if (chip != item.id) "${item.id} · чип $chip" else item.id.toString(),
                                style = MaterialTheme.typography.labelLarge,
                            )
                        },
                    )
                }
            }
        }
        when {
            !chipReady -> Text(
                if (sportiduino) {
                    "Приложите чип Sportiduino. Участник определится по номеру чипа. Если номера нет — выберите человека, номер запишется вместе с прохождением."
                } else {
                    "Приложите чип. Участник определится по логическому номеру из стартового протокола. Служебный чип тоже можно дампить."
                },
                color = Color(0xFF5C5C5C),
                style = MaterialTheme.typography.bodyMedium,
            )
            chipStationLabel != null -> Text(
                "Служебный чип: $chipStationLabel.",
                color = Color(0xFF5C5C5C),
                style = MaterialTheme.typography.bodyMedium,
            )
            needPersonPick && person == null -> Text(
                "На чипе нет номера. Выберите участника — номер чипа из протокола запишется вместе с прохождением.",
                color = Color(0xFF8B3A3A),
                style = MaterialTheme.typography.bodyMedium,
            )
            chipLogicalId == null && !sportiduino -> Text(
                "На чипе нет номера. Сначала выдайте чип на вкладке «Выдача».",
                color = Color(0xFF8B3A3A),
                style = MaterialTheme.typography.bodyMedium,
            )
            person == null -> Text(
                if (chipLogicalId != null) "Чип $chipLogicalId нет в стартовом протоколе."
                else "Выберите участника в списке ниже.",
                color = Color(0xFF8B3A3A),
                style = MaterialTheme.typography.bodyMedium,
            )
            rogaine -> {
                Text("${person.id} · ${person.displayName}", style = MaterialTheme.typography.titleMedium)
                if (person.currentCourse.isNotBlank()) {
                    Text("Формат: ${person.currentCourse}", color = Color(0xFF5C5C5C), style = MaterialTheme.typography.bodySmall)
                }
                Text(
                    "На чип запишутся старт, случайный набор КП и финиш. Повторная запись даст другой набор.",
                    color = Color(0xFF5C5C5C),
                    style = MaterialTheme.typography.bodySmall,
                )
                Button(
                    onClick = onRandomRogaine,
                    enabled = canWriteRogaine,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("Случайные КП")
                }
            }
            else -> {
                val chip = resolvedChipNumber(person.id, person.chipNumber)
                val title = if (chip != person.id) {
                    "${person.id} · чип $chip · ${person.displayName}"
                } else {
                    "${person.id} · ${person.displayName}"
                }
                Text(title, style = MaterialTheme.typography.titleMedium)
                val names = person.courses.ifEmpty { courseNames }
                    .ifEmpty { listOfNotNull(testCourse.takeIf { it.isNotBlank() }) }
                val extra = courseNames.filter { name -> names.none { it.equals(name, true) } }
                CourseChips("Дистанция", names + extra, testCourse, onTestCourse)
                if (currentControls.isEmpty()) {
                    Text(
                        "Нет порядка КП. Загрузите дистанции на вкладке «Протокол».",
                        color = Color(0xFF8B3A3A),
                        style = MaterialTheme.typography.bodySmall,
                    )
                } else {
                    Text(
                        "КП: $controlsLabel",
                        color = Color(0xFF5C5C5C),
                        style = MaterialTheme.typography.bodySmall,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    Button(
                        onClick = onCorrect,
                        enabled = canWriteOrient,
                        modifier = Modifier.weight(1f),
                    ) {
                        Text("Правильное")
                    }
                    Button(
                        onClick = onWrong,
                        enabled = canWriteOrient,
                        modifier = Modifier.weight(1f),
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF8B3A3A)),
                    ) {
                        Text("Ошибочное")
                    }
                }
            }
        }
        Button(
            onClick = onReadChipDump,
            enabled = canDump,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("Считать дамп")
        }
        ChipDumpSection(chipLog = chipLog, chipReady = chipReady, onShare = onShareChipLog)
    }
}

@Composable
private fun ChipDumpSection(
    chipLog: ChipMemoryLog?,
    chipReady: Boolean,
    onShare: () -> Unit,
) {
    Text("Полный лог чипа", style = MaterialTheme.typography.titleSmall)
    Text(
        "Полный дамп читается только по кнопке «Считать дамп».",
        color = Color(0xFF5C5C5C),
        style = MaterialTheme.typography.bodySmall,
    )
    if (chipLog == null) {
        Text(
            if (chipReady) "Чип на месте. Нажмите «Считать дамп», не убирая его."
            else "Приложите чип, затем нажмите «Считать дамп».",
            color = Color(0xFF5C5C5C),
            style = MaterialTheme.typography.bodySmall,
        )
        return
    }
    val kind = chipLog.kindLine
    if (kind != null) {
        Text(
            kind,
            color = Color(0xFF1B4D3E),
            style = MaterialTheme.typography.bodyMedium,
            fontWeight = FontWeight.SemiBold,
        )
    }
    val hint = chipLog.hint
    if (hint != null) {
        Text(
            "Внимание: $hint",
            color = Warn,
            style = MaterialTheme.typography.bodyMedium,
        )
    } else if (kind == null) {
        Text(
            "Подозрительных ячеек нет. Лог сохранён.",
            color = Color(0xFF5C5C5C),
            style = MaterialTheme.typography.bodySmall,
        )
    } else {
        Text(
            "Лог сохранён.",
            color = Color(0xFF5C5C5C),
            style = MaterialTheme.typography.bodySmall,
        )
    }
    Button(
        onClick = onShare,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text("Поделиться логом")
    }
    Text(
        chipLog.format(),
        fontFamily = FontFamily.Monospace,
        fontSize = 11.sp,
        color = Color(0xFF333333),
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun CourseChips(
    label: String,
    courses: List<String>,
    current: String,
    onSelect: (String) -> Unit,
) {
    Text(label, color = Color(0xFF5C5C5C), style = MaterialTheme.typography.labelSmall)
    Row(
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
    ) {
        courses.forEach { name ->
            FilterChip(
                selected = name.equals(current, ignoreCase = true),
                onClick = { onSelect(name) },
                label = { Text(name, style = MaterialTheme.typography.labelLarge) },
            )
        }
    }
}

@Composable
private fun StatusStrip(text: String, onDismiss: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = compactStatus(text),
            style = MaterialTheme.typography.bodySmall,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        IconButton(onClick = onDismiss) {
            Icon(Icons.Default.Close, contentDescription = "Скрыть")
        }
    }
}

@Composable
private fun FrostIssueEntry(
    newNumber: String,
    newChipNumber: String = "",
    frostChipPad: Boolean = false,
    sportiduino: Boolean = false,
    onNewNumber: (String) -> Unit,
    onFrostPad: (String) -> Unit = onNewNumber,
    onFrostBackspace: () -> Unit = {},
    onFrostChipPad: (Boolean) -> Unit = {},
    onSaveSportiduinoIssue: () -> Unit = {},
    nextNumber: String?,
    searchOpen: Boolean,
    query: String,
    nameFocus: FocusRequester,
    onQuery: (String) -> Unit,
    onSearch: () -> Unit,
    onCloseSearch: () -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
    if (sportiduino) {
        Text(
            "Приложите чип. Очистим отметки. Номер на чипе не меняем.",
            color = Color(0xFF5C5C5C),
            style = MaterialTheme.typography.bodySmall,
        )
    } else {
    Text(
        text = newNumber.ifBlank { "Номер" },
        color = if (newNumber.isBlank()) Color(0xFF5C5C5C) else Color.Black,
        style = MaterialTheme.typography.headlineMedium,
        fontFamily = FontFamily.Monospace,
    )
    }
    if (!sportiduino) {
    val activeValue = newNumber
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val current = ((maxWidth - 16.dp) / 3 + 56.dp) / 2
        val fitted = (maxWidth - 24.dp) / 4
        val side = if (fitted < current) fitted else current
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (row in listOf(
                listOf("1", "2", "3", "4"),
                listOf("5", "6", "7", "8"),
                listOf("9", "0", "⌫", "next"),
            )) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                ) {
                    for (key in row) {
                        when (key) {
                            "next" -> FrostPadKey(
                                side = side,
                                label = "Следующий",
                                compact = true,
                                enabled = nextNumber != null,
                                onClick = {
                                    nextNumber?.let(onNewNumber)
                                    onFrostChipPad(false)
                                },
                            )
                            "⌫" -> FrostPadKey(
                                side = side,
                                label = "⌫",
                                enabled = activeValue.isNotEmpty(),
                                onClick = {
                                    if (sportiduino) onFrostBackspace()
                                    else onNewNumber(newNumber.dropLast(1))
                                },
                            )
                            else -> FrostPadKey(
                                side = side,
                                label = key,
                                onClick = {
                                    if (sportiduino) onFrostPad(key)
                                    else onNewNumber(newNumber + key)
                                },
                            )
                        }
                    }
                }
            }
        }
    }
    }
    if (searchOpen) {
        OutlinedTextField(
            value = query,
            onValueChange = onQuery,
            singleLine = true,
            label = { Text("Фамилия") },
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            modifier = Modifier
                .fillMaxWidth()
                .focusRequester(nameFocus),
        )
        TextButton(onClick = onCloseSearch, modifier = Modifier.defaultMinSize(minHeight = 48.dp)) {
            Text("Закрыть поиск")
        }
    } else {
        TextButton(onClick = onSearch, modifier = Modifier.defaultMinSize(minHeight = 48.dp)) {
            Text("Найти")
        }
    }
    }
}

@Composable
private fun FrostFieldPad(
    label: String,
    value: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(4.dp))
            .background(if (selected) Cream else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 6.dp),
    ) {
        Text(
            label,
            color = Color(0xFF5C5C5C),
            style = MaterialTheme.typography.labelMedium,
        )
        Text(
            text = value.ifBlank { "—" },
            color = if (value.isBlank()) Color(0xFF5C5C5C) else Color.Black,
            style = MaterialTheme.typography.headlineMedium,
            fontFamily = FontFamily.Monospace,
        )
    }
}

@Composable
private fun FrostPadKey(
    side: Dp,
    label: String,
    enabled: Boolean = true,
    compact: Boolean = false,
    onClick: () -> Unit,
) {
    OutlinedButton(
        onClick = onClick,
        enabled = enabled,
        shape = RoundedCornerShape(4.dp),
        contentPadding = PaddingValues(2.dp),
        modifier = Modifier
            .size(side)
            .defaultMinSize(minWidth = 0.dp, minHeight = 0.dp),
    ) {
        Text(
            label,
            style = if (compact) MaterialTheme.typography.labelMedium else MaterialTheme.typography.titleLarge,
            textAlign = TextAlign.Center,
            maxLines = 2,
        )
    }
}

private fun frostEmptyText(searching: Boolean, number: String, sportiduino: Boolean = false): String {
    if (searching) return "Никого не найдено"
    if (number.isNotEmpty()) {
        return if (sportiduino) {
            "Приложите чип. Если номера чипа нет в протоколе — ошибка."
        } else {
            "Такого номера нет. Приложите чип — участник появится в протоколе."
        }
    }
    return "Протокол пуст"
}

@Composable
private fun PersonHits(
    people: List<StartPerson>,
    items: List<QueuedChipEntity>,
    selectedId: Int?,
    emptyText: String,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
    emptyCourseLabel: String = "без дистанции",
    gloveTarget: Boolean = false,
    showChip: Boolean = false,
    header: (@Composable () -> Unit)? = null,
) {
    val finishedById = remember(items) {
        items.mapNotNull { item -> item.logicalId?.let { id -> id to item.courseName } }
            .groupBy({ it.first }, { it.second })
    }
    LazyColumn(
        modifier = modifier.fillMaxWidth(),
        contentPadding = PaddingValues(bottom = 8.dp),
        verticalArrangement = Arrangement.spacedBy(if (header == null) 0.dp else 8.dp),
    ) {
        if (header != null) {
            item { header() }
        }
        if (people.isEmpty()) {
            item {
                Text(
                    emptyText,
                    color = Color(0xFF5C5C5C),
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                )
            }
        }
        items(people, key = { it.id }) { person ->
            PersonProtocolLine(
                person = person,
                status = personProtocolStatus(person, finishedById[person.id].orEmpty()),
                selected = person.id == selectedId,
                onClick = { onSelect(person.id) },
                emptyCourseLabel = emptyCourseLabel,
                gloveTarget = gloveTarget,
                showChip = showChip,
            )
        }
    }
}

@Composable
private fun rememberHideKeyboardOnSelect(onSelect: (Int) -> Unit): (Int) -> Unit {
    val keyboard = LocalSoftwareKeyboardController.current
    val focus = LocalFocusManager.current
    return { id ->
        focus.clearFocus()
        keyboard?.hide()
        onSelect(id)
    }
}

private fun shouldShowStatus(status: String, section: AppSection): Boolean {
    val text = status.trim()
    if (text.isEmpty()) return false
    if (section != AppSection.Chip && isChipOperationPrompt(text)) return false
    return true
}

private fun isChipOperationPrompt(text: String): Boolean {
    val t = text.trim()
    val lower = t.lowercase()
    return lower.startsWith("приложите") ||
        lower.startsWith("введите номер и приложите") ||
        lower.startsWith("выберите участника") ||
        lower.startsWith("укажите дистанцию") ||
        lower.startsWith("чип на месте") ||
        lower.contains("приложите чип") ||
        lower.contains("отметьтесь")
}

/** Прогресс записи/чтения чипа — всегда показываем в статус-полоске. */
private fun isChipWriteProgress(text: String): Boolean {
    val lower = text.trim().lowercase()
    if (lower.isEmpty()) return false
    return lower.startsWith("читаю чип") ||
        lower.startsWith("выдача") ||
        lower.startsWith("очистка") ||
        lower.startsWith("запись номера") ||
        lower.startsWith("запись прохождения") ||
        lower.startsWith("запись станции") ||
        Regex("""\d+\s*/\s*\d+""").containsMatchIn(lower)
}

private fun compactStatus(text: String): String {
    val t = text.trim()
    return when {
        t.contains("EACCES", ignoreCase = true) ||
            t.contains("Permission denied", ignoreCase = true) ->
            "Нет доступа к файлу протокола по USB"
        t.contains("open failed", ignoreCase = true) ->
            "Не удалось открыть файл протокола"
        t.length > 120 -> t.take(117) + "…"
        else -> t
    }
}

private fun finishQueueWho(item: QueuedChipEntity): String {
    val name = item.personName.trim()
    val num = item.logicalId?.let { "№ $it" }
    return when {
        name.isNotEmpty() && num != null -> "$num $name"
        name.isNotEmpty() -> name
        num != null -> num
        else -> "участник без номера"
    }
}

@Composable
private fun SwipeFinishItem(
    item: QueuedChipEntity,
    onAskDelete: () -> Unit,
    onOpen: () -> Unit,
) {
    val dismissState = rememberSwipeToDismissBoxState(
        confirmValueChange = { value ->
            if (value == SwipeToDismissBoxValue.EndToStart) {
                onAskDelete()
            }
            false
        },
    )
    SwipeToDismissBox(
        state = dismissState,
        backgroundContent = {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color(0xFF8B3A3A))
                    .padding(horizontal = 16.dp),
                contentAlignment = Alignment.CenterEnd,
            ) {
                Text("Удалить", color = Color.White, style = MaterialTheme.typography.titleMedium)
            }
        },
        enableDismissFromStartToEnd = false,
        modifier = Modifier.fillMaxWidth(),
    ) {
        QueueCard(item, onClick = onOpen)
    }
}

@Composable
private fun QueueCard(item: QueuedChipEntity, onClick: () -> Unit) {
    val timeFmt = SimpleDateFormat("HH:mm:ss", Locale.getDefault())
    val title = when {
        item.personName.isNotBlank() -> "${item.logicalId ?: "—"} · ${item.personName}"
        item.logicalId != null -> "Логический номер ${item.logicalId}"
        else -> "Без логического номера"
    }
    Card(
        onClick = onClick,
        colors = CardDefaults.cardColors(containerColor = Color.White),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            if (item.courseName.isNotBlank()) {
                Text(item.courseName)
            }
            Text("${item.punchCount} отметок · ${item.firstTime ?: "—"} – ${item.lastTime ?: "—"}")
            Text(
                punchingSystemLabel(item.punchingSystem),
                style = MaterialTheme.typography.bodySmall,
                color = Color.Gray,
            )
            ChipCellLog.hintFromRawHex(item.rawHex)?.takeIf { isSfrPunching(item.punchingSystem) }?.let { hint ->
                Text(
                    "Проверьте чип: $hint. Полный лог — вкладка «Тесты».",
                    color = Warn,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            Text("UID ${item.uid}", style = MaterialTheme.typography.bodySmall, color = Color.Gray)
            Text(
                "в очереди с ${timeFmt.format(Date(item.createdAt))}",
                style = MaterialTheme.typography.bodySmall,
                color = Color.Gray,
            )
        }
    }
}

@Composable
private fun UpcomingPickerDialog(
    state: UpcomingPickerState,
    onPick: (UpcomingSiteStart) -> Unit,
    onDismiss: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Старт с сайта") },
        text = {
            when {
                state.loading -> {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(24.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator(modifier = Modifier.size(36.dp), color = Green)
                    }
                }
                state.error != null -> {
                    Text(state.error, color = Color(0xFF8B3A3A))
                }
                state.items.isEmpty() -> {
                    Text("В календаре нет анонсированных стартов для этого вида.")
                }
                else -> {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 360.dp)
                            .verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            "Подставит название, дату и slug. Можно пропустить и заполнить вручную.",
                            color = Color.Gray,
                            style = MaterialTheme.typography.bodySmall,
                        )
                        state.items.forEach { item ->
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(8.dp))
                                    .clickable { onPick(item) }
                                    .padding(horizontal = 8.dp, vertical = 10.dp),
                            ) {
                                Text(
                                    item.title.ifBlank { item.slug },
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                val date = item.competitionDate?.takeIf { it.isNotBlank() } ?: "без даты"
                                Text(
                                    "$date · ${item.slug}",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = Color.Gray,
                                )
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {},
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(if (state.loading) "Отмена" else "Пропустить")
            }
        },
    )
}
