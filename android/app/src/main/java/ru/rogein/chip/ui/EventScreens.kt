package ru.rogein.chip.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DateRange
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material.icons.filled.Share
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MenuAnchorType
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.ScrollableTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.compose.ui.zIndex
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import ru.rogein.chip.parse.checkSiteBaseUrl
import ru.rogein.chip.parse.StationCheckMark
import ru.rogein.chip.parse.StationCheckReport
import ru.rogein.chip.parse.CP_CLEAR
import ru.rogein.chip.parse.CP_FINISH
import ru.rogein.chip.parse.OrientMark
import ru.rogein.chip.parse.CP_START
import ru.rogein.chip.parse.PUNCH_SFR
import ru.rogein.chip.parse.PUNCH_SPORTIDUINO
import ru.rogein.chip.parse.isSportiduinoPunching
import ru.rogein.chip.parse.resolvedChipNumber
import ru.rogein.chip.parse.defaultFinishCp
import ru.rogein.chip.parse.defaultStartCp
import ru.rogein.chip.parse.normalizePunchingSystem
import ru.rogein.chip.parse.stationsAfterSystemChange
import ru.rogein.chip.parse.STATUS_DNS
import ru.rogein.chip.parse.STATUS_DNF
import ru.rogein.chip.parse.isDnfUid
import ru.rogein.chip.parse.STATUS_DQ
import ru.rogein.chip.parse.STATUS_ERR
import ru.rogein.chip.parse.STATUS_OK
import ru.rogein.chip.parse.addableCourseCps
import ru.rogein.chip.parse.applyAddedCps
import ru.rogein.chip.parse.buildOrientSplitPrint
import ru.rogein.chip.parse.formatOrientLegLabel
import ru.rogein.chip.parse.normalizeClusterGroups
import ru.rogein.chip.parse.parseClusterGroups
import ru.rogein.chip.parse.splitClusterAfter
import ru.rogein.chip.parse.mergeClusterWithNext
import ru.rogein.chip.parse.toggleClusterGroup
import ru.rogein.chip.parse.resultStatusLine
import ru.rogein.chip.parse.MAX_LOGICAL_ID
import ru.rogein.chip.parse.canChangeFinishNumber
import ru.rogein.chip.parse.PunchCopyCandidate
import ru.rogein.chip.parse.PunchCopyFinish
import ru.rogein.chip.parse.PunchCopyPerson
import ru.rogein.chip.parse.punchCopyCandidateByNumber
import ru.rogein.chip.parse.punchCopySources
import ru.rogein.chip.parse.punchCopyTargets
import ru.rogein.chip.parse.courseKey
import ru.rogein.chip.parse.uniqueCourseCopyName
import ru.rogein.chip.parse.courseProgress
import ru.rogein.chip.parse.filterCourseCps
import ru.rogein.chip.parse.filterCourseWithOrder
import ru.rogein.chip.parse.nextFreeTeamId
import ru.rogein.chip.parse.formatDayClock
import ru.rogein.chip.parse.formatElapsed
import ru.rogein.chip.parse.marksWithAddedStart
import ru.rogein.chip.parse.orientPunchWindow
import ru.rogein.chip.parse.parseDaySeconds
import ru.rogein.chip.parse.rogaineSplitRows
import ru.rogein.chip.parse.RogaineSplitKind
import ru.rogein.chip.parse.servicePunchRows
import ru.rogein.chip.parse.servicePunchFlagLabel
import ru.rogein.chip.parse.ServicePunchFlag
import ru.rogein.chip.parse.ServicePunchRow
import ru.rogein.chip.parse.protocolRunStatus
import ru.rogein.chip.parse.ProtocolRunStatus
import ru.rogein.chip.parse.COPY_PUNCHES
import ru.rogein.chip.parse.DID_NOT_FINISH
import ru.rogein.chip.parse.ROGAINE_REMOVE_LEGS
import ru.rogein.chip.parse.ROGAINE_REMOVE_POINTS
import ru.rogein.chip.parse.AwardCategory
import ru.rogein.chip.parse.AwardPerson
import ru.rogein.chip.parse.BirthDateParts
import ru.rogein.chip.parse.formatBirthDateDot
import ru.rogein.chip.parse.parseBirthDateParts
import ru.rogein.chip.parse.RogaineCpTypeRule
import ru.rogein.chip.parse.CP_PENALTY
import ru.rogein.chip.parse.CP_PENALTY_PRESETS
import ru.rogein.chip.parse.isValidCpPenaltyMinutes
import ru.rogein.chip.parse.SPORT_ORIENT
import ru.rogein.chip.parse.isMarking
import ru.rogein.chip.parse.isRogaine
import ru.rogein.chip.parse.resultSeconds
import ru.rogein.chip.parse.personAwardCategories
import ru.rogein.chip.parse.sortByChipKeepingTeams
import ru.rogein.chip.parse.teamGroupPosAt
import ru.rogein.chip.parse.TeamGroupPos
import ru.rogein.chip.queue.AwardGroupView
import ru.rogein.chip.queue.CorrectionEntity
import ru.rogein.chip.queue.QueuedChipEntity
import ru.rogein.chip.queue.ISSUE_MODE_FROST
import ru.rogein.chip.queue.ISSUE_MODE_NORMAL
import ru.rogein.chip.queue.EventSettings
import ru.rogein.chip.queue.EventStore
import ru.rogein.chip.queue.ExclusionEntity
import ru.rogein.chip.queue.LegendView
import ru.rogein.chip.queue.SavedStart
import ru.rogein.chip.queue.ScoredResult
import ru.rogein.chip.startlist.StartCourse
import ru.rogein.chip.startlist.StartPerson
import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.graphics.Bitmap
import android.view.WindowManager
import android.widget.Toast
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter

private val CardWhite = Color.White
private val Cream = Color(0xFFF4F1EA)
private val Muted = Color(0xFF5C5C5C)
private val Danger = Color(0xFF8B3A3A)
private val OkGreen = Color(0xFF1B4D3E)
private val Warn = Color(0xFF8A5A00)
private val TeamBraceColor = Color(0xFF94A3B8)

internal fun personProtocolStatus(
    person: StartPerson,
    finishedCourses: List<String>,
    didNotFinish: Boolean = false,
): ProtocolRunStatus {
    if (didNotFinish) return ProtocolRunStatus.DidNotFinish
    return protocolRunStatus(
        issued = person.issued,
        issuedCourse = person.issuedCourse,
        currentCourse = person.currentCourse,
        finishedCourses = finishedCourses,
    )
}

internal fun protocolStatusColor(status: ProtocolRunStatus): Color = when (status) {
    ProtocolRunStatus.OnCourse -> Danger
    ProtocolRunStatus.Finished -> OkGreen
    ProtocolRunStatus.DidNotFinish -> Warn
    ProtocolRunStatus.NotStarted -> Muted
}

@Composable
internal fun PersonProtocolLine(
    person: StartPerson,
    status: ProtocolRunStatus,
    selected: Boolean,
    onClick: () -> Unit,
    emptyCourseLabel: String = "без дистанции",
    gloveTarget: Boolean = false,
    showTeamBrace: Boolean = false,
    teamPos: TeamGroupPos = TeamGroupPos.None,
    showChip: Boolean = false,
) {
    val courseMark = person.currentCourse.ifBlank { emptyCourseLabel }
    val teamMark = person.teamLabel
    val chip = resolvedChipNumber(person.id, person.chipNumber)
    val chipDiffers = showChip && chip != person.id
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(IntrinsicSize.Min)
                .defaultMinSize(minHeight = if (gloveTarget) 64.dp else 0.dp)
                .background(if (selected) Cream else Color.Transparent)
                .clickable(onClick = onClick)
                .padding(
                    start = if (showTeamBrace) 4.dp else 12.dp,
                    end = 12.dp,
                    top = if (gloveTarget) 14.dp else 8.dp,
                    bottom = if (gloveTarget) 14.dp else 8.dp,
                ),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (showTeamBrace) {
                TeamBrace(teamPos, Modifier.fillMaxHeight())
            }
            Column(
                modifier = Modifier.width(if (gloveTarget || chipDiffers) 56.dp else 44.dp),
                horizontalAlignment = Alignment.End,
            ) {
            Text(
                person.id.toString(),
                textAlign = TextAlign.End,
                fontFamily = FontFamily.Monospace,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                style = if (gloveTarget) MaterialTheme.typography.titleMedium else MaterialTheme.typography.bodyMedium,
            )
            if (chipDiffers) {
                Text(
                    chip.toString(),
                    color = Muted,
                    textAlign = TextAlign.End,
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            }
            Text(
                buildString {
                    append(person.displayName.ifBlank { "—" })
                    if (teamMark.isNotEmpty()) append("  $teamMark")
                },
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 8.dp),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                style = if (gloveTarget) MaterialTheme.typography.titleMedium else MaterialTheme.typography.bodyMedium,
            )
            Text(
                courseMark,
                color = Muted,
                style = MaterialTheme.typography.bodyMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.widthIn(max = 96.dp),
            )
            Text(
                status.label,
                color = protocolStatusColor(status),
                style = MaterialTheme.typography.bodySmall,
                maxLines = 1,
                modifier = Modifier.padding(start = 6.dp),
                textAlign = TextAlign.End,
            )
        }
        HorizontalDivider()
    }
}

@Composable
private fun TeamBrace(
    pos: TeamGroupPos,
    modifier: Modifier = Modifier,
) {
    Canvas(
        modifier = modifier.width(12.dp),
    ) {
        if (pos == TeamGroupPos.None) return@Canvas
        val stroke = 2.dp.toPx()
        val x = 4.dp.toPx()
        val tickEnd = size.width - 1.dp.toPx()
        val midY = size.height / 2f
        fun vLine(y0: Float, y1: Float) {
            drawLine(TeamBraceColor, Offset(x, y0), Offset(x, y1), strokeWidth = stroke)
        }
        fun tick() {
            drawLine(TeamBraceColor, Offset(x, midY), Offset(tickEnd, midY), strokeWidth = stroke)
        }
        when (pos) {
            TeamGroupPos.Start -> {
                vLine(midY, size.height)
                tick()
            }
            TeamGroupPos.Mid -> vLine(0f, size.height)
            TeamGroupPos.End -> {
                vLine(0f, midY)
                tick()
            }
            TeamGroupPos.Only -> {
                val cap = 6.dp.toPx()
                vLine((midY - cap).coerceAtLeast(0f), (midY + cap).coerceAtMost(size.height))
                tick()
            }
            TeamGroupPos.None -> Unit
        }
    }
}

@Composable
internal fun CloseIconButton(onClick: () -> Unit) {
    IconButton(
        onClick = onClick,
        modifier = Modifier.size(52.dp),
    ) {
        Icon(
            imageVector = Icons.Default.Add,
            contentDescription = "Закрыть",
            tint = Muted,
            modifier = Modifier
                .size(29.dp)
                .graphicsLayer { rotationZ = 45f },
        )
    }
}

@Composable
internal fun GrayButton(label: String, onClick: () -> Unit, enabled: Boolean = true) {
    Button(
        onClick = onClick,
        enabled = enabled,
        colors = ButtonDefaults.buttonColors(
            containerColor = Color(0xFFD6D3CC),
            contentColor = Color(0xFF333333),
        ),
    ) {
        Text(label)
    }
}

@Composable
internal fun DangerButton(label: String, onClick: () -> Unit, enabled: Boolean = true) {
    Button(
        onClick = onClick,
        enabled = enabled,
        colors = ButtonDefaults.buttonColors(
            containerColor = Danger,
            contentColor = Color.White,
        ),
    ) {
        Text(label)
    }
}

@Composable
internal fun EditorActionsRow(
    primaryLabel: String? = null,
    onPrimary: (() -> Unit)? = null,
    primaryEnabled: Boolean = true,
    onClose: (() -> Unit)? = null,
    extra: @Composable RowScope.() -> Unit = {},
    onDelete: (() -> Unit)? = null,
    deleteLabel: String = "Удалить",
) {
    if (onPrimary == null && onClose == null && onDelete == null) return
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (onPrimary != null && primaryLabel != null) {
            Button(onClick = onPrimary, enabled = primaryEnabled) {
                Text(primaryLabel)
            }
        }
        if (onClose != null) {
            GrayButton("Закрыть", onClose)
        }
        extra()
        Spacer(Modifier.weight(1f))
        if (onDelete != null) {
            DangerButton(deleteLabel, onDelete)
        }
    }
}

@Composable
internal fun FullscreenEditor(
    title: String,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
    showTitle: Boolean = true,
    footer: @Composable () -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .background(CardWhite)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (showTitle) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    title,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                CloseIconButton(onClose)
            }
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(8.dp),
            content = content,
        )
        footer()
    }
}

@Composable
internal fun EditorCard(
    title: String? = null,
    primaryLabel: String? = null,
    onPrimary: (() -> Unit)? = null,
    primaryEnabled: Boolean = true,
    onClose: (() -> Unit)? = null,
    onDelete: (() -> Unit)? = null,
    deleteLabel: String = "Удалить",
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Card(
        colors = CardDefaults.cardColors(containerColor = CardWhite),
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            if (!title.isNullOrBlank() || onClose != null) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        title.orEmpty(),
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    if (onClose != null) {
                        CloseIconButton(onClose)
                    }
                }
            }
            content()
            EditorActionsRow(
                primaryLabel = primaryLabel,
                onPrimary = onPrimary,
                primaryEnabled = primaryEnabled,
                onDelete = onDelete,
                deleteLabel = deleteLabel,
            )
        }
    }
}

@Composable
internal fun LiveLinkRow(
    url: String,
    shareText: String,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val shown = url.removePrefix("https://").removePrefix("http://")
    val qr = remember(url) { liveQrBitmap(url) }
    var qrOpen by remember { mutableStateOf(false) }
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                shown,
                color = OkGreen,
                style = MaterialTheme.typography.bodySmall,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.clickable { copyLiveLink(context, url) },
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(
                    onClick = { copyLiveLink(context, url) },
                    modifier = Modifier.size(36.dp),
                ) {
                    Icon(
                        imageVector = ContentCopyIcon,
                        contentDescription = "Копировать ссылку",
                        tint = OkGreen,
                    )
                }
                IconButton(
                    onClick = { shareLiveLink(context, shareText) },
                    modifier = Modifier.size(36.dp),
                ) {
                    Icon(
                        imageVector = Icons.Default.Share,
                        contentDescription = "Поделиться",
                        tint = OkGreen,
                    )
                }
            }
        }
        if (qr != null) {
            Image(
                bitmap = qr,
                contentDescription = "QR-код результатов",
                modifier = Modifier
                    .size(120.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .background(Color.White)
                    .clickable { qrOpen = true }
                    .padding(4.dp),
            )
        }
    }
    if (qrOpen && qr != null) {
        LiveQrFullscreen(qr = qr, onDismiss = { qrOpen = false })
    }
}

@Composable
private fun LiveQrFullscreen(qr: ImageBitmap, onDismiss: () -> Unit) {
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(
            usePlatformDefaultWidth = false,
            dismissOnBackPress = true,
            dismissOnClickOutside = true,
            decorFitsSystemWindows = false,
        ),
    ) {
        val view = LocalView.current
        DisposableEffect(view) {
            val dialogWindow = (view.parent as? DialogWindowProvider)?.window
            val activityWindow = view.context.findActivity()?.window
            val previousDialog = dialogWindow?.attributes?.screenBrightness
            val previousActivity = activityWindow?.attributes?.screenBrightness
            fun setBrightness(window: android.view.Window?, value: Float) {
                window ?: return
                val lp = window.attributes
                lp.screenBrightness = value
                window.attributes = lp
            }
            setBrightness(dialogWindow, 1f)
            setBrightness(activityWindow, 1f)
            dialogWindow?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            activityWindow?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            onDispose {
                setBrightness(
                    dialogWindow,
                    previousDialog ?: WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE,
                )
                setBrightness(
                    activityWindow,
                    previousActivity ?: WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE,
                )
                dialogWindow?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                activityWindow?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
        }
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.White)
                .clickable { onDismiss() },
            contentAlignment = Alignment.Center,
        ) {
            Image(
                bitmap = qr,
                contentDescription = "QR-код результатов",
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(24.dp)
                    .aspectRatio(1f),
            )
            IconButton(
                onClick = onDismiss,
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .statusBarsPadding()
                    .padding(4.dp),
            ) {
                Icon(Icons.Default.Close, contentDescription = "Закрыть", tint = Color.Black)
            }
            Text(
                "Нажмите, чтобы закрыть",
                color = Muted,
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 24.dp),
            )
        }
    }
}

private fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}

private fun copyLiveLink(context: Context, url: String) {
    val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    clipboard.setPrimaryClip(ClipData.newPlainText("live", url))
    Toast.makeText(context, "Ссылка скопирована", Toast.LENGTH_SHORT).show()
}

private fun liveQrBitmap(url: String): ImageBitmap? {
    return try {
        val size = 1024
        val matrix = QRCodeWriter().encode(
            url,
            BarcodeFormat.QR_CODE,
            size,
            size,
            mapOf(EncodeHintType.MARGIN to 1, EncodeHintType.CHARACTER_SET to "UTF-8"),
        )
        val pixels = IntArray(size * size)
        for (y in 0 until size) {
            for (x in 0 until size) {
                pixels[y * size + x] = if (matrix[x, y]) 0xFF1B4D3E.toInt() else 0xFFFFFFFF.toInt()
            }
        }
        Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888).apply {
            setPixels(pixels, 0, size, 0, 0, size, size)
        }.asImageBitmap()
    } catch (_: Exception) {
        null
    }
}

private val ContentCopyIcon: ImageVector = ImageVector.Builder(
    name = "ContentCopy",
    defaultWidth = 24.dp,
    defaultHeight = 24.dp,
    viewportWidth = 24f,
    viewportHeight = 24f,
).apply {
    path(
        fill = SolidColor(Color.Black),
        pathFillType = PathFillType.NonZero,
    ) {
        moveTo(16f, 1f)
        horizontalLineTo(4f)
        curveTo(2.9f, 1f, 2f, 1.9f, 2f, 3f)
        verticalLineTo(17f)
        horizontalLineTo(4f)
        verticalLineTo(3f)
        horizontalLineTo(16f)
        verticalLineTo(1f)
        close()
        moveTo(19f, 5f)
        horizontalLineTo(8f)
        curveTo(6.9f, 5f, 6f, 5.9f, 6f, 7f)
        verticalLineTo(21f)
        curveTo(6f, 22.1f, 6.9f, 23f, 8f, 23f)
        horizontalLineTo(19f)
        curveTo(20.1f, 23f, 21f, 22.1f, 21f, 21f)
        verticalLineTo(7f)
        curveTo(21f, 5.9f, 20.1f, 5f, 19f, 5f)
        close()
        moveTo(19f, 21f)
        horizontalLineTo(8f)
        verticalLineTo(7f)
        horizontalLineTo(19f)
        verticalLineTo(21f)
        close()
    }
}.build()

private fun shareLiveLink(context: Context, text: String) {
    val intent = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_TEXT, text)
        putExtra(Intent.EXTRA_SUBJECT, "Результаты online")
    }
    context.startActivity(Intent.createChooser(intent, "Результаты online"))
}

@Composable
internal fun CompactTextButton(
    label: String,
    onClick: () -> Unit,
    color: Color = OkGreen,
    enabled: Boolean = true,
) {
    TextButton(
        onClick = onClick,
        enabled = enabled,
        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp),
        modifier = Modifier.defaultMinSize(minWidth = 1.dp, minHeight = 32.dp),
    ) {
        Text(label, color = color, style = MaterialTheme.typography.labelLarge, maxLines = 1)
    }
}

@Composable
fun ProtocolScreen(
    people: List<StartPerson>,
    courses: List<StartCourse>,
    items: List<QueuedChipEntity>,
    query: String,
    selected: StartPerson?,
    addingNew: Boolean,
    newNumber: String,
    newChipNumber: String = "",
    newName: String,
    newCourse: String,
    newGender: String = "",
    newBirth: String = "",
    newTeamWith: String = "",
    punchingSystem: String = PUNCH_SFR,
    onQuery: (String) -> Unit,
    onSelect: (Int) -> Unit,
    onNew: () -> Unit,
    onClearSelection: () -> Unit,
    onNewNumber: (String) -> Unit,
    onNewChipNumber: (String) -> Unit = {},
    onNewName: (String) -> Unit,
    onNewCourse: (String) -> Unit,
    onNewGender: (String) -> Unit = {},
    onNewBirth: (String) -> Unit = {},
    onNewTeamWith: (String) -> Unit = {},
    onSavePerson: () -> Unit,
    onDeletePerson: (Int) -> Unit,
    onLeaveTeam: () -> Unit = {},
    onUsbProtocol: (Boolean) -> Unit,
    onUsbCourses: (Boolean) -> Unit,
    onPickProtocol: (Boolean) -> Unit,
    onPickCourses: (Boolean) -> Unit,
    sportKind: String = SPORT_ORIENT,
    onLoadSitePack: () -> Unit = {},
    onPickEventPack: (Boolean) -> Unit = {},
    onPickFormats: (Boolean) -> Unit = {},
    onPickGroups: (Boolean) -> Unit = {},
    onPickLegends: (Boolean) -> Unit = {},
    onSaveCourse: (String, List<Int>, String?, List<Int>) -> Unit,
    onCopyCourse: (String, String) -> Unit = { _, _ -> },
    onDeleteCourse: (String) -> Unit,
    legendCps: List<Int> = emptyList(),
    legends: List<LegendView> = emptyList(),
    formatTypeRules: Map<String, List<RogaineCpTypeRule>> = emptyMap(),
    awardGroups: List<AwardGroupView> = emptyList(),
    competitionDate: String = "",
    courseCheckOn: Boolean,
    courseCheckName: String,
    courseCheckReport: StationCheckReport?,
    chipReady: Boolean,
    busy: Boolean,
    onCourseCheck: (Boolean) -> Unit,
    onCourseCheckCourse: (String) -> Unit,
    onClearChip: () -> Unit,
    corrections: List<CorrectionEntity> = emptyList(),
    exclusions: List<ExclusionEntity> = emptyList(),
    eventSettings: EventSettings = EventSettings(),
    onToggleExclusion: (courseName: String, fromCp: Int, toCp: Int) -> Unit = { _, _, _ -> },
    onMarkDidNotFinish: (Int) -> Unit = {},
    onEditorOpen: (Boolean) -> Unit = {},
    modifier: Modifier = Modifier,
) {
    var pane by remember { mutableStateOf(if (courseCheckOn) ProtocolPane.Check else ProtocolPane.People) }
    var confirmDelete by remember { mutableStateOf<StartPerson?>(null) }
    var confirmLeave by remember { mutableStateOf<StartPerson?>(null) }
    var confirmDnf by remember { mutableStateOf<StartPerson?>(null) }
    var pendingLoad by remember { mutableStateOf<ProtocolLoad?>(null) }
    val searching = query.isNotBlank() && pane == ProtocolPane.People
    val editorOpen = pane == ProtocolPane.People && !searching && (addingNew || selected != null)
    var courseEditing by remember { mutableStateOf(false) }
    val courseEditorOpen = courseEditing && pane == ProtocolPane.Courses && !isRogaine(sportKind)
    LaunchedEffect(editorOpen, courseEditorOpen) {
        onEditorOpen(editorOpen || courseEditorOpen)
    }
    DisposableEffect(Unit) {
        onDispose { onEditorOpen(false) }
    }
    val personNameFocus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    LaunchedEffect(addingNew, pane) {
        if (addingNew && pane == ProtocolPane.People) {
            delay(40)
            runCatching { personNameFocus.requestFocus() }
            keyboard?.show()
        }
    }
    LaunchedEffect(sportKind) {
        if (isRogaine(sportKind) && pane == ProtocolPane.Check) {
            pane = ProtocolPane.People
            onCourseCheck(false)
        }
        if (!isRogaine(sportKind) && (pane == ProtocolPane.Groups || pane == ProtocolPane.Cps)) {
            pane = ProtocolPane.People
        }
    }
    var loadMenu by remember { mutableStateOf(false) }
    var requestAddCourse by remember { mutableStateOf(false) }
    var statusFilter by remember { mutableStateOf(emptySet<ProtocolRunStatus>()) }
    val finishedById = remember(items) {
        items.mapNotNull { item -> item.logicalId?.let { id -> id to item.courseName } }
            .groupBy({ it.first }, { it.second })
    }
    val filtered = people.filter { person ->
        val q = query.trim().lowercase().replace('ё', 'е')
        val nameHit = q.isEmpty() ||
            person.name.lowercase().replace('ё', 'е').contains(q) ||
            person.id.toString().contains(q) ||
            resolvedChipNumber(person.id, person.chipNumber).toString().contains(q) ||
            (person.teamId > 0 && (person.teamLabel.lowercase().contains(q) || person.teamId.toString() == q))
        if (!nameHit) return@filter false
        val status = personProtocolStatus(
            person,
            finishedById[person.id].orEmpty(),
            EventStore.isDidNotFinish(person.id, corrections),
        )
        statusFilter.isEmpty() || status in statusFilter
    }.let { rows ->
        if (!isRogaine(sportKind)) rows
        else sortByChipKeepingTeams(rows, { it.id }, { it.teamId })
    }
    val rogaine = isRogaine(sportKind)
    val sportiduino = isSportiduinoPunching(punchingSystem)
    val unknownCourses = people.map { it.currentCourse }.filter { name ->
        name.isNotBlank() && courses.none { it.name.equals(name, true) }
    }.distinct()
    val withoutCourse = people.count { it.currentCourse.isBlank() }
    val summary = buildList {
        if (courses.isNotEmpty()) {
            add(
                if (rogaine) {
                    courses.joinToString { it.name }
                } else {
                    courses.joinToString { "${it.name} (${it.controls.size} КП)" }
                },
            )
        }
        if (rogaine && legends.isNotEmpty()) add("${legends.size} КП")
        if (rogaine && awardGroups.isNotEmpty()) add("${awardGroups.size} групп")
        if (withoutCourse > 0) add(if (rogaine) "$withoutCourse без формата" else "$withoutCourse без дистанции")
        if (!rogaine && unknownCourses.isNotEmpty()) add("нет КП: ${unknownCourses.joinToString()}")
    }.joinToString(" · ")
    Column(modifier = modifier.fillMaxSize()) {
        if (editorOpen) {
            ProtocolPersonEditor(
                addingNew = addingNew,
                selected = selected,
                people = people,
                courses = courses,
                newNumber = newNumber,
                newChipNumber = newChipNumber,
                newName = newName,
                newCourse = newCourse,
                newGender = newGender,
                newBirth = newBirth,
                newTeamWith = newTeamWith,
                competitionDate = competitionDate,
                awardGroups = awardGroups,
                rogaine = rogaine,
                sportiduino = sportiduino,
                onNewNumber = onNewNumber,
                onNewChipNumber = onNewChipNumber,
                onNewName = onNewName,
                onNewCourse = onNewCourse,
                onNewGender = onNewGender,
                onNewBirth = onNewBirth,
                onNewTeamWith = onNewTeamWith,
                onSavePerson = onSavePerson,
                onClose = onClearSelection,
                onLeaveTeam = if (selected != null && !addingNew && (selected.teamId > 0)) {
                    { confirmLeave = selected }
                } else {
                    null
                },
                onDelete = if (selected != null && !addingNew) {
                    { confirmDelete = selected }
                } else {
                    null
                },
                onMarkDidNotFinish = if (
                    selected != null &&
                    !addingNew &&
                    !EventStore.isDidNotFinish(selected.id, corrections) &&
                    items.none { it.logicalId == selected.id && it.punchCount > 0 && !isDnfUid(it.uid) }
                ) {
                    { confirmDnf = selected }
                } else {
                    null
                },
                nameFocus = personNameFocus,
            )
        } else {
        if (!courseEditorOpen) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(CardWhite),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ScrollableTabRow(
                selectedTabIndex = when (pane) {
                    ProtocolPane.People -> 0
                    ProtocolPane.Courses -> 1
                    ProtocolPane.Cps -> 2
                    ProtocolPane.Groups -> 3
                    ProtocolPane.Check -> if (rogaine) 0 else 2
                },
                containerColor = CardWhite,
                edgePadding = 8.dp,
                divider = {},
                modifier = Modifier.weight(1f),
            ) {
                Tab(
                    selected = pane == ProtocolPane.People,
                    onClick = {
                        pane = ProtocolPane.People
                        onCourseCheck(false)
                    },
                    text = { Text("Участники", maxLines = 1, softWrap = false) },
                )
                Tab(
                    selected = pane == ProtocolPane.Courses,
                    onClick = {
                        pane = ProtocolPane.Courses
                        onCourseCheck(false)
                    },
                    text = {
                        Text(
                            if (rogaine) "Форматы" else "Дистанции",
                            maxLines = 1,
                            softWrap = false,
                        )
                    },
                )
                if (rogaine) {
                    Tab(
                        selected = pane == ProtocolPane.Cps,
                        onClick = {
                            pane = ProtocolPane.Cps
                            onCourseCheck(false)
                        },
                        text = { Text("КП", maxLines = 1, softWrap = false) },
                    )
                    Tab(
                        selected = pane == ProtocolPane.Groups,
                        onClick = {
                            pane = ProtocolPane.Groups
                            onCourseCheck(false)
                        },
                        text = { Text("Группы", maxLines = 1, softWrap = false) },
                    )
                } else {
                    Tab(
                        selected = pane == ProtocolPane.Check,
                        onClick = {
                            pane = ProtocolPane.Check
                            onCourseCheck(true)
                            if (courseCheckName.isBlank()) {
                                courses.firstOrNull()?.name?.let(onCourseCheckCourse)
                            }
                        },
                        text = { Text("Проверка", maxLines = 1, softWrap = false) },
                    )
                }
            }
            Box {
                TextButton(
                    onClick = { loadMenu = true },
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                ) {
                    Text("Загрузить", maxLines = 1, softWrap = false)
                    Icon(
                        Icons.Filled.KeyboardArrowDown,
                        contentDescription = null,
                        modifier = Modifier.size(20.dp),
                    )
                }
                DropdownMenu(
                    expanded = loadMenu,
                    onDismissRequest = { loadMenu = false },
                    containerColor = CardWhite,
                    tonalElevation = 0.dp,
                ) {
                    DropdownMenuItem(
                        text = { Text("Пакет с сайта") },
                        onClick = {
                            loadMenu = false
                            onLoadSitePack()
                        },
                    )
                    if (rogaine) {
                        DropdownMenuItem(
                            text = { Text("Пакет с компьютера") },
                            onClick = {
                                loadMenu = false
                                askProtocolLoad(people.isNotEmpty(), people.size, pending = { pendingLoad = it }, load = onUsbProtocol)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Пакет JSON") },
                            onClick = {
                                loadMenu = false
                                askProtocolLoad(people.isNotEmpty(), people.size, pending = { pendingLoad = it }, load = onPickEventPack)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Протокол CSV/Excel") },
                            onClick = {
                                loadMenu = false
                                askProtocolLoad(people.isNotEmpty(), people.size, pending = { pendingLoad = it }, load = onPickProtocol)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Форматы CSV") },
                            onClick = {
                                loadMenu = false
                                askCourseLoad(courses.isNotEmpty(), courses.size, pending = { pendingLoad = it }, load = onPickFormats)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Группы CSV") },
                            onClick = {
                                loadMenu = false
                                onPickGroups(true)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Легенды CSV") },
                            onClick = {
                                loadMenu = false
                                onPickLegends(true)
                            },
                        )
                    } else {
                        DropdownMenuItem(
                            text = { Text("Протокол с компьютера") },
                            onClick = {
                                loadMenu = false
                                askProtocolLoad(people.isNotEmpty(), people.size, pending = { pendingLoad = it }, load = onUsbProtocol)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Дистанции с компьютера") },
                            onClick = {
                                loadMenu = false
                                askCourseLoad(courses.isNotEmpty(), courses.size, pending = { pendingLoad = it }, load = onUsbCourses)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Протокол CSV/Excel") },
                            onClick = {
                                loadMenu = false
                                askProtocolLoad(people.isNotEmpty(), people.size, pending = { pendingLoad = it }, load = onPickProtocol)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Дистанции CSV/XML") },
                            onClick = {
                                loadMenu = false
                                askCourseLoad(courses.isNotEmpty(), courses.size, pending = { pendingLoad = it }, load = onPickCourses)
                            },
                        )
                    }
                }
            }
        }
        HorizontalDivider()
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 12.dp, top = 8.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
        if (pane != ProtocolPane.Check) {
            OutlinedTextField(
                value = query,
                onValueChange = onQuery,
                singleLine = true,
                placeholder = {
                    Text(
                        if (pane == ProtocolPane.People) {
                            if (sportiduino) "Номер, чип или фамилия" else "Номер или фамилия"
                        } else if (pane == ProtocolPane.Cps) {
                            "номер, легенда или тип"
                        } else if (pane == ProtocolPane.Groups) {
                            "Название группы"
                        } else if (rogaine) {
                            "Название формата"
                        } else {
                            "Название дистанции"
                        },
                    )
                },
                textStyle = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (!searching && pane != ProtocolPane.Check && summary.isNotEmpty()) {
            Text(
                summary,
                color = if (withoutCourse > 0 || unknownCourses.isNotEmpty()) Danger else Muted,
                style = MaterialTheme.typography.bodySmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (pane == ProtocolPane.People) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .wrapContentHeight(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                StatusFilterMenu(
                    selected = statusFilter,
                    onSelected = { statusFilter = it },
                    modifier = Modifier.weight(1f),
                )
                Button(onClick = onNew) { Text("Добавить") }
            }
        }
        }
        }
        if (pane == ProtocolPane.People) {
            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
                contentPadding = PaddingValues(bottom = 16.dp),
            ) {
                if (filtered.isEmpty()) {
                    item {
                        Text(
                            if (searching || statusFilter.isNotEmpty()) {
                                "Никого не найдено"
                            } else {
                                "Протокол пуст. Загрузите CSV или добавьте участника."
                            },
                            color = Muted,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 12.dp),
                        )
                    }
                }
                val teamIds = if (rogaine) filtered.map { it.teamId } else emptyList()
                itemsIndexed(filtered, key = { _, person -> person.id }) { index, person ->
                    PersonProtocolLine(
                        person = person,
                        status = personProtocolStatus(
                            person,
                            finishedById[person.id].orEmpty(),
                            EventStore.isDidNotFinish(person.id, corrections),
                        ),
                        selected = person.id == selected?.id,
                        onClick = { onSelect(person.id) },
                        emptyCourseLabel = if (rogaine) "без формата" else "без дистанции",
                        showTeamBrace = rogaine,
                        teamPos = if (rogaine) teamGroupPosAt(teamIds, index) else TeamGroupPos.None,
                        showChip = sportiduino,
                    )
                }
            }
        } else if (pane == ProtocolPane.Courses) {
            if (rogaine) {
                RogaineFormatsPanel(
                    courses = courses,
                    query = query,
                    formatTypeRules = formatTypeRules,
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f)
                        .padding(horizontal = 12.dp),
                )
            } else {
                if (!courseEditorOpen) {
                    Button(
                        onClick = { requestAddCourse = true },
                        modifier = Modifier.padding(horizontal = 12.dp),
                    ) { Text("Новая") }
                }
                CoursesPanel(
                    courses = courses,
                    query = query,
                    requestAdd = requestAddCourse,
                    onRequestAddConsumed = { requestAddCourse = false },
                    onSave = onSaveCourse,
                    onCopy = onCopyCourse,
                    onDelete = onDeleteCourse,
                    onEditingChange = { courseEditing = it },
                    settings = eventSettings,
                    exclusions = exclusions,
                    corrections = corrections,
                    onToggleExclusion = onToggleExclusion,
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f),
                )
            }
        } else if (pane == ProtocolPane.Cps) {
            LegendsPanel(
                legends = legends,
                query = query,
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(horizontal = 12.dp),
            )
        } else if (pane == ProtocolPane.Groups) {
            AwardGroupsPanel(
                groups = awardGroups,
                query = query,
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(horizontal = 12.dp),
            )
        } else {
            CourseStationCheckPanel(
                courses = courses,
                courseName = courseCheckName,
                report = courseCheckReport,
                chipReady = chipReady,
                busy = busy,
                onCourse = onCourseCheckCourse,
                onClearChip = onClearChip,
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(horizontal = 12.dp),
            )
        }
        }
    }
    confirmDnf?.let { person ->
        AlertDialog(
            onDismissRequest = { confirmDnf = null },
            title = { Text("Не финишировал?") },
            text = {
                Text(
                    "№ ${person.id} ${person.displayName} будет добавлен в финишный протокол без отметок, статус «не финишировал». Выдача на этом телефоне не нужна.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val id = person.id
                        confirmDnf = null
                        onMarkDidNotFinish(id)
                    },
                ) { Text("Добавить") }
            },
            dismissButton = {
                TextButton(onClick = { confirmDnf = null }) { Text("Отмена") }
            },
        )
    }
    confirmLeave?.let { person ->
        AlertDialog(
            onDismissRequest = { confirmLeave = null },
            title = { Text("Выйти из команды Т${person.teamId}?") },
            text = {
                Text(
                    "${person.displayName.ifBlank { "№ ${person.id}" }} останется в протоколе, но без команды.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmLeave = null
                        onLeaveTeam()
                    },
                ) { Text("Выйти", color = Danger) }
            },
            dismissButton = {
                TextButton(onClick = { confirmLeave = null }) { Text("Отмена") }
            },
        )
    }
    confirmDelete?.let { person ->
        AlertDialog(
            onDismissRequest = { confirmDelete = null },
            title = { Text("Удалить № ${person.id}?") },
            text = { Text("${person.displayName} будет убран из протокола на телефоне.") },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmDelete = null
                        onDeletePerson(person.id)
                    },
                ) { Text("Удалить", color = Danger) }
            },
            dismissButton = {
                TextButton(onClick = { confirmDelete = null }) { Text("Отмена") }
            },
        )
    }
    pendingLoad?.let { load ->
        AlertDialog(
            onDismissRequest = { pendingLoad = null },
            title = { Text(load.title) },
            text = { Text(load.message) },
            confirmButton = {
                TextButton(
                    onClick = {
                        pendingLoad = null
                        load.run(true)
                    },
                ) { Text("Заменить") }
            },
            dismissButton = {
                Row {
                    TextButton(
                        onClick = {
                            pendingLoad = null
                            load.run(false)
                        },
                    ) { Text("Добавить") }
                    TextButton(onClick = { pendingLoad = null }) { Text("Отмена") }
                }
            },
        )
    }
}

private data class ProtocolLoad(
    val title: String,
    val message: String,
    val run: (Boolean) -> Unit,
)

private fun askProtocolLoad(
    hasPeople: Boolean,
    count: Int,
    pending: (ProtocolLoad) -> Unit,
    load: (Boolean) -> Unit,
) {
    if (!hasPeople) {
        load(false)
        return
    }
    pending(
        ProtocolLoad(
            title = "Протокол уже загружен",
            message = "Сейчас $count участников. Заменить список или добавить к нему?",
            run = load,
        ),
    )
}

private fun askCourseLoad(
    hasCourses: Boolean,
    count: Int,
    pending: (ProtocolLoad) -> Unit,
    load: (Boolean) -> Unit,
) {
    if (!hasCourses) {
        load(false)
        return
    }
    pending(
        ProtocolLoad(
            title = "Дистанции уже загружены",
            message = "Сейчас $count дистанций. Заменить или добавить новые?",
            run = load,
        ),
    )
}

private enum class ProtocolPane { People, Courses, Cps, Groups, Check }

@Composable
private fun ProtocolPersonEditor(
    addingNew: Boolean,
    selected: StartPerson?,
    people: List<StartPerson>,
    courses: List<StartCourse>,
    newNumber: String,
    newChipNumber: String,
    newName: String,
    newCourse: String,
    newGender: String,
    newBirth: String,
    newTeamWith: String,
    competitionDate: String,
    awardGroups: List<AwardGroupView>,
    rogaine: Boolean,
    sportiduino: Boolean,
    onNewNumber: (String) -> Unit,
    onNewChipNumber: (String) -> Unit,
    onNewName: (String) -> Unit,
    onNewCourse: (String) -> Unit,
    onNewGender: (String) -> Unit,
    onNewBirth: (String) -> Unit,
    onNewTeamWith: (String) -> Unit,
    onSavePerson: () -> Unit,
    onClose: () -> Unit,
    onLeaveTeam: (() -> Unit)? = null,
    onDelete: (() -> Unit)?,
    onMarkDidNotFinish: (() -> Unit)? = null,
    nameFocus: FocusRequester,
) {
    val editorScroll = rememberScrollState()
    val editorScope = rememberCoroutineScope()
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(CardWhite)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                if (addingNew) {
                    "Новый участник"
                } else {
                    "№ ${selected?.id} · ${selected?.displayName.orEmpty()}"
                },
                style = MaterialTheme.typography.titleMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            CloseIconButton(onClose)
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(editorScroll),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = newNumber,
                    onValueChange = onNewNumber,
                    enabled = addingNew,
                    singleLine = true,
                    label = { Text(if (sportiduino) "Старт" else "Номер") },
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Number,
                        imeAction = ImeAction.Next,
                    ),
                    modifier = Modifier.weight(0.35f),
                )
                OutlinedTextField(
                    value = newName,
                    onValueChange = onNewName,
                    singleLine = true,
                    label = { Text("ФИО") },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { onSavePerson() }),
                    modifier = Modifier
                        .weight(0.65f)
                        .focusRequester(nameFocus),
                )
            }
            if (sportiduino) {
                OutlinedTextField(
                    value = newChipNumber,
                    onValueChange = onNewChipNumber,
                    singleLine = true,
                    label = { Text("Номер чипа") },
                    placeholder = { Text("Если пусто — как стартовый номер") },
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Number,
                        imeAction = ImeAction.Next,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            CourseChoice(
                if (rogaine) "Формат" else "Дистанция",
                courses.map { it.name },
                newCourse,
                onNewCourse,
            )
            if (rogaine) {
                val teamId = selected?.teamId ?: 0
                val nextTeamId = nextFreeTeamId(people.map { it.teamId })
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedTextField(
                        value = newTeamWith,
                        onValueChange = onNewTeamWith,
                        singleLine = true,
                        label = { Text("№ команды") },
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Number,
                            imeAction = ImeAction.Done,
                        ),
                        keyboardActions = KeyboardActions(onDone = { onSavePerson() }),
                        modifier = Modifier.weight(1f),
                    )
                    Box(
                        modifier = Modifier
                            .size(40.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(OkGreen)
                            .clickable { onNewTeamWith(nextTeamId.toString()) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = nextTeamId.toString(),
                            color = Color.White,
                            fontWeight = FontWeight.Bold,
                            style = MaterialTheme.typography.labelLarge,
                        )
                    }
                }
                Text(
                    "Одинаковый номер команды связывает участников. Сохраните карточку.",
                    color = Muted,
                    style = MaterialTheme.typography.bodySmall,
                )
                if (!addingNew && teamId > 0) {
                    val mates = people
                        .filter { it.teamId == teamId && it.id != selected?.id }
                        .sortedBy { it.id }
                        .joinToString(" · ") { "${it.id} ${it.displayName}" }
                    Text(
                        if (mates.isEmpty()) "Команда Т$teamId" else "Команда Т$teamId · $mates",
                        color = Muted,
                        style = MaterialTheme.typography.bodySmall,
                    )
                    if (onLeaveTeam != null) {
                        CompactTextButton("Выйти из команды", onLeaveTeam, Danger)
                    }
                }
                RogainePersonFields(
                    gender = newGender,
                    birthDate = newBirth,
                    onGender = onNewGender,
                    onBirthDate = onNewBirth,
                    onBirthFocus = { focused ->
                        if (focused) {
                            editorScope.launch {
                                delay(80)
                                editorScroll.animateScrollTo(editorScroll.maxValue)
                            }
                        }
                    },
                )
                val teammates = if (!addingNew && teamId > 0) {
                    people.filter { it.teamId == teamId && it.id != selected?.id }
                        .map { AwardPerson(it.gender, it.birthDate) }
                } else {
                    emptyList()
                }
                val awardLine = personAwardCategories(
                    format = newCourse.ifBlank { selected?.currentCourse.orEmpty() },
                    gender = newGender,
                    birthDate = newBirth,
                    competitionDate = competitionDate,
                    groups = awardGroups.map { it.toAwardCategory() },
                    teammates = teammates,
                ).joinToString(", ")
                if (awardLine.isNotEmpty()) {
                    Text(
                        "Награждение: $awardLine",
                        color = Muted,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
        }
        EditorActionsRow(
            primaryLabel = if (addingNew) "Сохранить" else "Обновить",
            onPrimary = onSavePerson,
            onClose = onClose,
            extra = {
                if (onMarkDidNotFinish != null) {
                    CompactTextButton("Не финишировал", onMarkDidNotFinish, Warn)
                }
            },
            onDelete = onDelete,
        )
    }
}

@Composable
private fun CourseStationCheckPanel(
    courses: List<StartCourse>,
    courseName: String,
    report: StationCheckReport?,
    chipReady: Boolean,
    busy: Boolean,
    onCourse: (String) -> Unit,
    onClearChip: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            "Очистите чип, отметьтесь на старте, всех КП дистанции и финише, затем приложите чип. " +
                "Станции лежат рядом: между соседними отметками не больше минуты.",
            color = Muted,
            style = MaterialTheme.typography.bodySmall,
        )
        if (courses.isEmpty()) {
            Text("Сначала загрузите дистанции.", color = Danger, style = MaterialTheme.typography.bodyMedium)
        } else {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                courses.forEach { course ->
                    FilterChip(
                        selected = course.name.equals(courseName, true),
                        onClick = { onCourse(course.name) },
                        label = { Text(course.name) },
                    )
                }
            }
        }
        Button(
            onClick = onClearChip,
            enabled = chipReady && !busy,
        ) { Text("Очистить чип") }
        if (!chipReady) {
            Text(
                "Чтобы очистить чип, приложите его и не убирайте.",
                color = Muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (report != null) {
            val headline = when {
                !report.ok -> "Есть расхождения"
                report.attention -> "Есть замечания"
                else -> "Станции сходятся"
            }
            val headlineColor = when {
                !report.ok -> Danger
                report.attention -> Color(0xFF8A5A00)
                else -> OkGreen
            }
            Text(
                headline,
                color = headlineColor,
                style = MaterialTheme.typography.titleMedium,
            )
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                report.rows.forEach { row ->
                    Text(
                        row.text,
                        color = when (row.mark) {
                            StationCheckMark.Ok -> OkGreen
                            StationCheckMark.Missing, StationCheckMark.Extra -> Danger
                            StationCheckMark.Repeat, StationCheckMark.Clock -> Color(0xFF8A5A00)
                        },
                        style = MaterialTheme.typography.bodyLarge,
                    )
                }
                report.duplicateNote?.let { note ->
                    Text(note, color = Muted, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}

@Composable
private fun CoursesPanel(
    courses: List<StartCourse>,
    query: String,
    requestAdd: Boolean,
    onRequestAddConsumed: () -> Unit,
    onSave: (String, List<Int>, String?, List<Int>) -> Unit,
    onCopy: (String, String) -> Unit = { _, _ -> },
    onDelete: (String) -> Unit,
    onEditingChange: (Boolean) -> Unit = {},
    settings: EventSettings = EventSettings(),
    exclusions: List<ExclusionEntity> = emptyList(),
    corrections: List<CorrectionEntity> = emptyList(),
    onToggleExclusion: (courseName: String, fromCp: Int, toCp: Int) -> Unit = { _, _, _ -> },
    modifier: Modifier = Modifier,
) {
    var expanded by remember { mutableStateOf<String?>(null) }
    var adding by remember { mutableStateOf(false) }
    var newName by remember { mutableStateOf("") }
    var confirmDelete by remember { mutableStateOf<String?>(null) }
    var pendingCopy by remember { mutableStateOf<StartCourse?>(null) }
    var focusCopiedName by remember { mutableStateOf(false) }
    val newCourseFocus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    LaunchedEffect(requestAdd) {
        if (requestAdd) {
            adding = true
            newName = ""
            onRequestAddConsumed()
        }
    }
    LaunchedEffect(adding) {
        if (adding) {
            delay(40)
            runCatching { newCourseFocus.requestFocus() }
            keyboard?.show()
        }
    }
    val q = query.trim().lowercase().replace('ё', 'е')
    val visible = if (q.isEmpty()) courses else courses.filter { it.name.lowercase().replace('ё', 'е').contains(q) }
    val listState = rememberLazyListState()
    var listCoords by remember { mutableStateOf<LayoutCoordinates?>(null) }
    val openCourse = expanded?.let { name ->
        courses.find { it.name.equals(name, true) }
            ?: pendingCopy?.takeIf { it.name.equals(name, true) }
    }
    LaunchedEffect(courses, pendingCopy) {
        val pending = pendingCopy ?: return@LaunchedEffect
        if (courses.any { it.name.equals(pending.name, true) }) {
            pendingCopy = null
        }
    }
    val editing = adding || openCourse != null
    LaunchedEffect(editing) {
        onEditingChange(editing)
    }
    DisposableEffect(Unit) {
        onDispose { onEditingChange(false) }
    }
    Column(modifier = modifier.fillMaxSize()) {
        if (adding) {
            FullscreenEditor(
                title = "Новая дистанция",
                onClose = { adding = false },
                footer = {
                    EditorActionsRow(
                        primaryLabel = "Создать",
                        onPrimary = {
                            val name = newName.trim()
                            if (name.isNotEmpty()) {
                                onSave(name, emptyList(), null, emptyList())
                                expanded = name
                                adding = false
                                newName = ""
                            }
                        },
                        primaryEnabled = newName.isNotBlank(),
                    )
                },
            ) {
                OutlinedTextField(
                    value = newName,
                    onValueChange = { newName = it },
                    singleLine = true,
                    label = { Text("Название") },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(
                        onDone = {
                            val name = newName.trim()
                            if (name.isEmpty()) return@KeyboardActions
                            onSave(name, emptyList(), null, emptyList())
                            expanded = name
                            adding = false
                            newName = ""
                        },
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .focusRequester(newCourseFocus),
                )
            }
        } else if (openCourse != null) {
            CourseEditorCard(
                course = openCourse,
                expanded = true,
                fillScreen = true,
                listState = listState,
                listCoordinates = { listCoords },
                onToggle = {
                    expanded = null
                    focusCopiedName = false
                },
                onSave = onSave,
                onCopy = {
                    val taken = courses.map { it.name } + listOfNotNull(pendingCopy?.name)
                    val copyName = uniqueCourseCopyName(openCourse.name, taken)
                    pendingCopy = openCourse.copy(name = copyName)
                    onCopy(openCourse.name, copyName)
                    expanded = copyName
                    focusCopiedName = true
                },
                onDelete = { confirmDelete = openCourse.name },
                focusName = focusCopiedName,
                settings = settings,
                exclusions = exclusions,
                corrections = corrections,
                onToggleExclusion = onToggleExclusion,
            )
        } else {
        LazyColumn(
            state = listState,
            verticalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .onGloballyPositioned { listCoords = it },
            contentPadding = PaddingValues(start = 12.dp, end = 12.dp, bottom = 16.dp),
        ) {
            if (visible.isEmpty()) {
                item {
                    Text(
                        if (q.isNotEmpty()) "Дистанции не найдены" else "Дистанций нет. Загрузите CSV или создайте.",
                        color = Muted,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
            items(visible, key = { it.name }) { course ->
                CourseEditorCard(
                    course = course,
                    expanded = course.name.equals(expanded, true),
                    listState = listState,
                    listCoordinates = { listCoords },
                    onToggle = { expanded = if (course.name.equals(expanded, true)) null else course.name },
                    onSave = onSave,
                    onDelete = { confirmDelete = course.name },
                    settings = settings,
                    exclusions = exclusions,
                    corrections = corrections,
                    onToggleExclusion = onToggleExclusion,
                )
            }
        }
        }
    }
    confirmDelete?.let { name ->
        AlertDialog(
            onDismissRequest = { confirmDelete = null },
            title = { Text("Удалить дистанцию «$name»?") },
            text = { Text("Порядок КП будет удалён. Участники с этой дистанцией останутся без КП.") },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmDelete = null
                        if (name.equals(expanded, true)) expanded = null
                        onDelete(name)
                    },
                ) { Text("Удалить", color = Danger) }
            },
            dismissButton = {
                TextButton(onClick = { confirmDelete = null }) { Text("Отмена") }
            },
        )
    }
}

@Composable
private fun AwardGroupsPanel(
    groups: List<AwardGroupView>,
    query: String,
    modifier: Modifier = Modifier,
) {
    val q = query.trim().lowercase().replace('ё', 'е')
    val visible = if (q.isEmpty()) {
        groups
    } else {
        groups.filter { it.name.lowercase().replace('ё', 'е').contains(q) }
    }
    if (visible.isEmpty()) {
        Text(
            if (groups.isEmpty()) {
                "Нет групп награждения. Загрузите пакет с компьютера."
            } else {
                "Группы не найдены"
            },
            color = Muted,
            style = MaterialTheme.typography.bodySmall,
            modifier = modifier.padding(top = 8.dp),
        )
        return
    }
    LazyColumn(
        modifier = modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(8.dp),
        contentPadding = PaddingValues(bottom = 16.dp),
    ) {
        items(visible, key = { it.name }) { group ->
            Column(modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                Text(group.name, style = MaterialTheme.typography.titleMedium)
                Text(
                    listOfNotNull(
                        awardGenderLabel(group.genderMode),
                        awardAgeLabel(group.minAge, group.maxAge),
                        group.formatNames.takeIf { it.isNotEmpty() }?.joinToString(),
                    ).joinToString(" · "),
                    color = Muted,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
}

@Composable
private fun RogaineFormatsPanel(
    courses: List<StartCourse>,
    query: String,
    formatTypeRules: Map<String, List<RogaineCpTypeRule>>,
    modifier: Modifier = Modifier,
) {
    val q = query.trim().lowercase().replace('ё', 'е')
    val visible = if (q.isEmpty()) {
        courses
    } else {
        courses.filter { it.name.lowercase().replace('ё', 'е').contains(q) }
    }
    if (visible.isEmpty()) {
        Text(
            if (courses.isEmpty()) {
                "Форматов нет. Загрузите пакет с компьютера."
            } else {
                "Форматы не найдены"
            },
            color = Muted,
            style = MaterialTheme.typography.bodySmall,
            modifier = modifier.padding(top = 8.dp),
        )
        return
    }
    LazyColumn(
        modifier = modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        contentPadding = PaddingValues(bottom = 16.dp),
    ) {
        items(visible, key = { it.name }) { course ->
            val rules = formatTypeRules[courseKey(course.name)].orEmpty()
            Column(
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Text(course.name, style = MaterialTheme.typography.titleMedium)
                if (rules.isEmpty()) {
                    Text("Можно брать все типы", color = Muted, style = MaterialTheme.typography.bodySmall)
                } else {
                    Text("Можно брать:", color = Muted, style = MaterialTheme.typography.bodySmall)
                    rules.forEach { rule ->
                        Text(
                            formatTypeLine(rule),
                            style = MaterialTheme.typography.bodyLarge,
                        )
                    }
                }
            }
        }
    }
}

private fun formatTypeLine(rule: RogaineCpTypeRule): String {
    val type = rule.type.ifBlank { "тип" }
    val limit = rule.maxCount
    return if (limit == null) type else "$type, не больше $limit"
}

@Composable
private fun LegendsPanel(
    legends: List<LegendView>,
    query: String,
    modifier: Modifier = Modifier,
) {
    val q = query.trim().lowercase().replace('ё', 'е')
    val visible = if (q.isEmpty()) {
        legends
    } else {
        legends.filter { row ->
            row.cp.toString().contains(q) ||
                row.name.lowercase().replace('ё', 'е').contains(q) ||
                row.type.lowercase().replace('ё', 'е').contains(q)
        }
    }
    if (visible.isEmpty()) {
        Text(
            if (legends.isEmpty()) {
                "Нет КП. Загрузите пакет с компьютера."
            } else {
                "КП не найдены"
            },
            color = Muted,
            style = MaterialTheme.typography.bodySmall,
            modifier = modifier.padding(top = 8.dp),
        )
        return
    }
    LazyColumn(
        modifier = modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(4.dp),
        contentPadding = PaddingValues(bottom = 16.dp),
    ) {
        items(visible, key = { it.cp }) { row ->
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    row.cp.toString(),
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.widthIn(min = 40.dp),
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        row.name.ifBlank { "КП ${row.cp}" },
                        style = MaterialTheme.typography.bodyLarge,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        row.type.ifBlank { "без типа" },
                        color = Muted,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun RogainePersonFields(
    gender: String,
    birthDate: String,
    onGender: (String) -> Unit,
    onBirthDate: (String) -> Unit,
    onBirthFocus: (Boolean) -> Unit = {},
) {
    var pickerOpen by remember { mutableStateOf(false) }
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("Пол", color = Muted, style = MaterialTheme.typography.bodySmall)
        FilterChip(
            selected = gender == "male",
            onClick = { onGender(if (gender == "male") "" else "male") },
            label = { Text("М") },
        )
        FilterChip(
            selected = gender == "female",
            onClick = { onGender(if (gender == "female") "" else "female") },
            label = { Text("Ж") },
        )
    }
    OutlinedTextField(
        value = birthDate,
        onValueChange = onBirthDate,
        singleLine = true,
        label = { Text("Дата рождения") },
        placeholder = { Text("дд.мм.гггг") },
        trailingIcon = {
            IconButton(onClick = { pickerOpen = true }) {
                Icon(Icons.Filled.DateRange, contentDescription = "Календарь")
            }
        },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        modifier = Modifier
            .fillMaxWidth()
            .onFocusChanged { onBirthFocus(it.isFocused) },
    )
    if (pickerOpen) {
        val initial = parseBirthDateParts(birthDate)?.let { parts ->
            java.time.LocalDate.of(parts.year, parts.month, parts.day)
                .atStartOfDay(java.time.ZoneOffset.UTC)
                .toInstant()
                .toEpochMilli()
        }
        val year = java.time.LocalDate.now().year
        val state = rememberDatePickerState(
            initialSelectedDateMillis = initial,
            yearRange = IntRange(1920, year),
        )
        DatePickerDialog(
            onDismissRequest = { pickerOpen = false },
            confirmButton = {
                TextButton(
                    onClick = {
                        val millis = state.selectedDateMillis
                        if (millis != null) {
                            val date = java.time.Instant.ofEpochMilli(millis)
                                .atZone(java.time.ZoneOffset.UTC)
                                .toLocalDate()
                            onBirthDate(
                                formatBirthDateDot(
                                    BirthDateParts(
                                        date.year,
                                        date.monthValue,
                                        date.dayOfMonth,
                                    ),
                                ),
                            )
                        }
                        pickerOpen = false
                    },
                ) { Text("ОК") }
            },
            dismissButton = {
                TextButton(onClick = { pickerOpen = false }) { Text("Отмена") }
            },
        ) {
            DatePicker(state = state)
        }
    }
}

private fun AwardGroupView.toAwardCategory(): AwardCategory =
    AwardCategory(
        name = name,
        genderMode = genderMode,
        minAge = minAge,
        formatNames = formatNames,
        maxAge = maxAge,
    )

private fun awardAgeLabel(minAge: Int?, maxAge: Int?): String = when {
    maxAge == 18 && (minAge == null || minAge <= 0) -> "юниоры, младше 18"
    maxAge != null && maxAge > 0 && (minAge == null || minAge <= 0) -> "младше $maxAge"
    minAge != null && minAge > 0 -> "от $minAge лет"
    else -> "без возраста"
}

private fun awardGenderLabel(mode: String): String =
    when (mode.trim().lowercase()) {
        "male", "мужской", "мужчины", "мужские" -> "мужской"
        "female", "женский", "женщины", "женские" -> "женский"
        "mixed", "смешанный", "смешанные" -> "смешанный"
        else -> "все"
    }

@Composable
private fun CourseEditorCard(
    course: StartCourse,
    expanded: Boolean,
    fillScreen: Boolean = false,
    listState: LazyListState,
    listCoordinates: () -> LayoutCoordinates?,
    onToggle: () -> Unit,
    onSave: (String, List<Int>, String?, List<Int>) -> Unit,
    onCopy: (() -> Unit)? = null,
    onDelete: () -> Unit,
    focusName: Boolean = false,
    settings: EventSettings = EventSettings(),
    exclusions: List<ExclusionEntity> = emptyList(),
    corrections: List<CorrectionEntity> = emptyList(),
    onToggleExclusion: (courseName: String, fromCp: Int, toCp: Int) -> Unit = { _, _, _ -> },
) {
    val removed = remember(corrections) { EventStore.removedCps(corrections) }
    val courseExclusions = remember(exclusions, course.name) {
        exclusions.filter { it.courseName.equals(course.name, ignoreCase = true) }
    }
    val excludedLegs = remember(courseExclusions) {
        courseExclusions.map { it.fromCp to it.toCp }.toSet()
    }
    val legs = remember(course, settings.startCp, settings.finishCp, removed) {
        EventStore.legsFor(course, settings, removed)
    }
    val exclusionCount = courseExclusions.size
    val groups = remember(course.controls, course.randomOrder) {
        parseClusterGroups(course.randomOrder, course.controls.size)
    }

    var name by remember(course.name) { mutableStateOf(course.name) }
    var addCp by remember(course.name) { mutableStateOf("") }
    val addBottomFocus = remember { FocusRequester() }
    val nameFocus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    LaunchedEffect(focusName, course.name) {
        if (focusName) {
            delay(40)
            runCatching { nameFocus.requestFocus() }
            keyboard?.show()
        }
    }
    val editorBody: @Composable ColumnScope.() -> Unit = {
        OutlinedTextField(
            value = name,
            onValueChange = { name = it },
            singleLine = true,
            label = { Text("Название") },
            modifier = Modifier
                .fillMaxWidth()
                .focusRequester(nameFocus),
        )
        if (name.trim().isNotEmpty() && !name.trim().equals(course.name, true)) {
            TextButton(onClick = { onSave(name.trim(), course.controls, course.name, groups) }) {
                Text("Переименовать")
            }
        }
        if (course.controls.isEmpty()) {
            Text(
                "КП нет. Добавьте номера в порядке дистанции. Долгий тап по КП (или меню ☰) — гроздь: свободный порядок внутри.",
                color = Muted,
                style = MaterialTheme.typography.bodySmall,
            )
        } else {
            Text(
                "Долгий тап по КП или меню ☰ — включить/выключить гроздь (свободный порядок внутри). " +
                    "Смежные грозди вроде [74 75 76]→[77 78]: «Разделить гроздь» и «Объединить со следующей» в меню.",
                color = Muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        ReorderableCpList(
            cps = course.controls,
            randomOrder = groups,
            listState = listState,
            listCoordinates = listCoordinates,
            onMove = { from, to ->
                if (from == to) return@ReorderableCpList
                val next = course.controls.toMutableList()
                val nextGroups = groups.toMutableList()
                val item = next.removeAt(from)
                val group = nextGroups.removeAt(from)
                next.add(to, item)
                nextGroups.add(to, group)
                onSave(course.name, next, course.name, nextGroups)
            },
            onChange = { index, cp ->
                if (index !in course.controls.indices || course.controls[index] == cp) return@ReorderableCpList
                val next = course.controls.toMutableList()
                next[index] = cp
                onSave(course.name, next, course.name, groups)
            },
            onInsertAfter = { index, cp ->
                val next = course.controls.toMutableList()
                val nextGroups = groups.toMutableList()
                val at = (index + 1).coerceIn(0, next.size)
                next.add(at, cp)
                nextGroups.add(at, 0)
                onSave(course.name, next, course.name, nextGroups)
            },
            onDelete = { index ->
                onSave(
                    course.name,
                    course.controls.filterIndexed { i, _ -> i != index },
                    course.name,
                    groups.filterIndexed { i, _ -> i != index },
                )
            },
            onToggleRandom = { index ->
                if (index !in groups.indices) return@ReorderableCpList
                onSave(
                    course.name,
                    course.controls,
                    course.name,
                    toggleClusterGroup(groups, index, joinPrevious = true),
                )
            },
            onSplitClusterAfter = { index ->
                val next = splitClusterAfter(groups, index) ?: return@ReorderableCpList
                onSave(course.name, course.controls, course.name, next)
            },
            onMergeClusterWithNext = { index ->
                val next = mergeClusterWithNext(groups, index) ?: return@ReorderableCpList
                onSave(course.name, course.controls, course.name, next)
            },
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedTextField(
                value = addCp,
                onValueChange = { addCp = it.filter { ch -> ch.isDigit() }.take(3) },
                singleLine = true,
                label = { Text("Добавить КП") },
                keyboardOptions = KeyboardOptions(
                    keyboardType = KeyboardType.Number,
                    imeAction = ImeAction.Done,
                ),
                keyboardActions = KeyboardActions(
                    onDone = {
                        val cp = addCp.toIntOrNull() ?: return@KeyboardActions
                        onSave(course.name, course.controls + cp, course.name, groups + 0)
                        addCp = ""
                    },
                ),
                modifier = Modifier
                    .weight(1f)
                    .focusRequester(addBottomFocus),
            )
            TextButton(
                enabled = addCp.toIntOrNull()?.let { it > 0 } == true,
                onClick = {
                    val cp = addCp.toIntOrNull() ?: return@TextButton
                    onSave(course.name, course.controls + cp, course.name, groups + 0)
                    addCp = ""
                    runCatching { addBottomFocus.requestFocus() }
                },
            ) { Text("Добавить") }
        }
        if (legs.isNotEmpty()) {
            HorizontalDivider(modifier = Modifier.padding(top = 8.dp))
            Text(
                "Перегоны — нажмите, чтобы исключить время из результата",
                color = Muted,
                style = MaterialTheme.typography.bodySmall,
            )
            legs.forEach { (fromCp, toCp) ->
                val excluded = (fromCp to toCp) in excludedLegs
                val legLabel = formatOrientLegLabel(
                    fromCp,
                    toCp,
                    course.controls,
                    settings.startCp,
                    settings.finishCp,
                    course.randomOrder,
                    formatCp = { formatCp(it, settings) },
                )
                CourseLegExclusionRow(
                    label = legLabel,
                    excluded = excluded,
                    onClick = { onToggleExclusion(course.name, fromCp, toCp) },
                )
            }
        }
    }
    val titleSuffix = buildString {
        append("${course.controls.size} КП")
        if (exclusionCount > 0) append(" · $exclusionCount искл.")
    }
    if (fillScreen) {
        FullscreenEditor(
            title = "${course.name}  $titleSuffix",
            onClose = onToggle,
            footer = {
                EditorActionsRow(
                    extra = {
                        if (onCopy != null) {
                            CompactTextButton("Копировать", onCopy)
                        }
                    },
                    onDelete = onDelete,
                    deleteLabel = "Удалить",
                )
            },
            content = editorBody,
        )
        return
    }
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(onClick = onToggle)
                .padding(vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "${course.name}  $titleSuffix",
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.weight(1f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(if (expanded) "▾" else "▸", color = Muted)
        }
        HorizontalDivider()
    }
}

@Composable
private fun CourseLegExclusionRow(
    label: String,
    excluded: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(vertical = 8.dp, horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            label,
            color = if (excluded) Danger else OkGreen,
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.weight(1f),
        )
        Text(
            if (excluded) "искл." else "в результате",
            color = if (excluded) Danger else Muted,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

@Composable
private fun ReorderableCpList(
    cps: List<Int>,
    randomOrder: List<Int> = emptyList(),
    listState: LazyListState,
    listCoordinates: () -> LayoutCoordinates?,
    onMove: (Int, Int) -> Unit,
    onChange: (Int, Int) -> Unit,
    onInsertAfter: (Int, Int) -> Unit,
    onDelete: (Int) -> Unit,
    onToggleRandom: (Int) -> Unit = {},
    onSplitClusterAfter: (Int) -> Unit = {},
    onMergeClusterWithNext: (Int) -> Unit = {},
) {
    val groups = normalizeClusterGroups(cps.size, randomOrder)
    val density = LocalDensity.current
    val focusManager = LocalFocusManager.current
    val rowPx = with(density) { 56.dp.toPx() }
    var dragFrom by remember { mutableStateOf<Int?>(null) }
    var dragDy by remember { mutableStateOf(0f) }
    var pointerYInViewport by remember { mutableStateOf(0f) }
    var menuFor by remember { mutableStateOf<Int?>(null) }
    var editingIndex by remember { mutableStateOf<Int?>(null) }
    var editValue by remember { mutableStateOf(TextFieldValue("")) }
    var addAfter by remember { mutableStateOf<Int?>(null) }
    var addValue by remember { mutableStateOf("") }
    var confirmDelete by remember { mutableStateOf<Int?>(null) }
    val editFocus = remember { FocusRequester() }
    val addFocus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    var editHadFocus by remember { mutableStateOf(false) }
    fun commitEdit() {
        val index = editingIndex ?: return
        val cp = editValue.text.toIntOrNull()
        editingIndex = null
        editHadFocus = false
        focusManager.clearFocus()
        if (cp != null && cp > 0) onChange(index, cp)
    }
    fun selectAllEdit() {
        val text = editValue.text
        editValue = TextFieldValue(text, TextRange(0, text.length))
    }
    LaunchedEffect(editingIndex) {
        editHadFocus = false
        if (editingIndex != null) {
            delay(16)
            runCatching { editFocus.requestFocus() }
            keyboard?.show()
            delay(30)
            selectAllEdit()
        }
    }
    LaunchedEffect(addAfter) {
        if (addAfter != null) {
            delay(80)
            runCatching { addFocus.requestFocus() }
            keyboard?.show()
        }
    }
    val from = dragFrom
    val dragTo = if (from == null) {
        null
    } else {
        (from + (dragDy / rowPx).roundToInt()).coerceIn(0, cps.lastIndex)
    }
    fun pointerInViewport(row: LayoutCoordinates?, local: Offset): Float? {
        val list = listCoordinates() ?: return null
        if (row == null || !row.isAttached || !list.isAttached) return null
        return list.windowToLocal(row.localToWindow(local)).y
    }
    LaunchedEffect(from != null) {
        if (from == null) return@LaunchedEffect
        while (isActive && dragFrom != null) {
            val viewportH = listState.layoutInfo.viewportSize.height.toFloat()
            if (viewportH > 0f) {
                val edge = rowPx.coerceAtLeast(48f)
                val y = pointerYInViewport
                val factor = when {
                    y < edge -> -((edge - y) / edge).coerceIn(0f, 1f)
                    y > viewportH - edge -> ((y - (viewportH - edge)) / edge).coerceIn(0f, 1f)
                    else -> 0f
                }
                if (factor != 0f) {
                    val scrolled = listState.scrollBy(factor * rowPx * 0.45f)
                    if (scrolled != 0f) dragDy += scrolled
                }
            }
            delay(16)
        }
    }
    Box(modifier = Modifier.fillMaxWidth()) {
    Column(modifier = Modifier.fillMaxWidth()) {
        cps.forEachIndexed { index, cp ->
            val isDragging = from == index
            val isEditing = editingIndex == index
            val slotShift = when {
                from == null || dragTo == null || index == from -> 0f
                from < dragTo && index in (from + 1)..dragTo -> -rowPx
                dragTo < from && index in dragTo until from -> rowPx
                else -> 0f
            }
            val animatedShift by animateFloatAsState(
                targetValue = slotShift,
                label = "cp-shift-$index",
            )
            val translationY = if (isDragging) dragDy else animatedShift
            val spacerClicks = remember { MutableInteractionSource() }
            var rowCoords by remember { mutableStateOf<LayoutCoordinates?>(null) }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .zIndex(if (isDragging) 2f else 0f)
                    .heightIn(min = 56.dp)
                    .graphicsLayer {
                        this.translationY = translationY
                        shadowElevation = if (isDragging) 10f else 0f
                    }
                    .background(if (isDragging) Color(0xFFD7E6DF) else Color.Transparent)
                    .onGloballyPositioned { rowCoords = it }
                    .pointerInput(index) {
                        detectDragGesturesAfterLongPress(
                            onDragStart = { start ->
                                menuFor = null
                                if (editingIndex != null) commitEdit()
                                dragFrom = index
                                dragDy = 0f
                                pointerInViewport(rowCoords, start)?.let { pointerYInViewport = it }
                            },
                            onDragEnd = {
                                val start = dragFrom
                                val dy = dragDy
                                dragFrom = null
                                dragDy = 0f
                                if (start != null) {
                                    val end = (start + (dy / rowPx).roundToInt()).coerceIn(0, cps.lastIndex)
                                    if (end != start) onMove(start, end)
                                }
                            },
                            onDragCancel = {
                                dragFrom = null
                                dragDy = 0f
                            },
                            onDrag = { change, dragAmount ->
                                if (dragFrom == null) return@detectDragGesturesAfterLongPress
                                dragDy += dragAmount.y
                                pointerInViewport(rowCoords, change.position)?.let { pointerYInViewport = it }
                            },
                        )
                    }
                    .padding(start = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (isEditing) {
                    OutlinedTextField(
                        value = editValue,
                        onValueChange = { next ->
                            val digits = next.text.filter { ch -> ch.isDigit() }.take(3)
                            editValue = if (digits == next.text) next else TextFieldValue(digits, TextRange(digits.length))
                        },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Number,
                            imeAction = ImeAction.Done,
                        ),
                        keyboardActions = KeyboardActions(onDone = { commitEdit() }),
                        modifier = Modifier
                            .widthIn(min = 80.dp, max = 128.dp)
                            .padding(vertical = 4.dp)
                            .focusRequester(editFocus)
                            .onFocusChanged { state ->
                                if (state.isFocused) {
                                    editHadFocus = true
                                } else if (editHadFocus && editingIndex == index) {
                                    commitEdit()
                                }
                            },
                    )
                } else {
                    val inCluster = groups.getOrElse(index) { 0 } > 0
                    Text(
                        if (inCluster) "[$cp]" else cp.toString(),
                        style = MaterialTheme.typography.titleMedium,
                        fontFamily = FontFamily.Monospace,
                        color = if (inCluster) OkGreen else Color.Unspecified,
                        modifier = Modifier
                            .clickable {
                                menuFor = null
                                if (editingIndex != null && editingIndex != index) commitEdit()
                                editingIndex = index
                                val text = cp.toString()
                                editValue = TextFieldValue(text, TextRange(0, text.length))
                            }
                            .padding(10.dp),
                    )
                }
                if (index < cps.lastIndex) {
                    val gHere = groups.getOrElse(index) { 0 }
                    val freeLeg = gHere > 0 && gHere == groups.getOrElse(index + 1) { 0 }
                    Text(
                        if (freeLeg) " · " else " → ",
                        color = Muted,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                Spacer(
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 56.dp)
                        .then(
                            if (editingIndex != null) {
                                Modifier.clickable(
                                    indication = null,
                                    interactionSource = spacerClicks,
                                ) { commitEdit() }
                            } else {
                                Modifier
                            },
                        ),
                )
                Box {
                    IconButton(
                        onClick = {
                            if (editingIndex != null) commitEdit()
                            menuFor = if (menuFor == index) null else index
                        },
                    ) {
                        Icon(Icons.Default.Menu, contentDescription = "Действия с КП", tint = Muted)
                    }
                    DropdownMenu(
                        expanded = menuFor == index,
                        onDismissRequest = { menuFor = null },
                    ) {
                        DropdownMenuItem(
                            text = {
                                Text(
                                    if (groups.getOrElse(index) { 0 } > 0) {
                                        "Убрать из грозди"
                                    } else {
                                        "В гроздь (свободный порядок)"
                                    },
                                )
                            },
                            onClick = {
                                menuFor = null
                                onToggleRandom(index)
                            },
                        )
                        if (splitClusterAfter(groups, index) != null) {
                            DropdownMenuItem(
                                text = { Text("Разделить гроздь после этого КП") },
                                onClick = {
                                    menuFor = null
                                    onSplitClusterAfter(index)
                                },
                            )
                        }
                        if (mergeClusterWithNext(groups, index) != null) {
                            DropdownMenuItem(
                                text = { Text("Объединить со следующей гроздью") },
                                onClick = {
                                    menuFor = null
                                    onMergeClusterWithNext(index)
                                },
                            )
                        }
                        DropdownMenuItem(
                            text = { Text("Добавить КП") },
                            onClick = {
                                menuFor = null
                                addAfter = index
                                addValue = ""
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Вверх") },
                            enabled = index > 0,
                            onClick = {
                                menuFor = null
                                onMove(index, index - 1)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Вниз") },
                            enabled = index < cps.lastIndex,
                            onClick = {
                                menuFor = null
                                onMove(index, index + 1)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Удалить", color = Danger) },
                            onClick = {
                                menuFor = null
                                confirmDelete = index
                            },
                        )
                    }
                }
            }
        }
    }
    if (from != null && dragTo != null) {
        Box(
            modifier = Modifier
                .offset { IntOffset(0, (dragTo * rowPx).roundToInt()) }
                .fillMaxWidth()
                .height(3.dp)
                .background(OkGreen),
        )
    }
    }
    addAfter?.let { index ->
        AlertDialog(
            onDismissRequest = { addAfter = null },
            title = { Text("Добавить КП") },
            text = {
                OutlinedTextField(
                    value = addValue,
                    onValueChange = { addValue = it.filter { ch -> ch.isDigit() }.take(3) },
                    singleLine = true,
                    label = { Text("Номер КП") },
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Number,
                        imeAction = ImeAction.Done,
                    ),
                    keyboardActions = KeyboardActions(
                        onDone = {
                            val cp = addValue.toIntOrNull() ?: return@KeyboardActions
                            val after = addAfter ?: return@KeyboardActions
                            addAfter = null
                            addValue = ""
                            onInsertAfter(after, cp)
                        },
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .focusRequester(addFocus),
                )
            },
            confirmButton = {
                TextButton(
                    enabled = addValue.toIntOrNull()?.let { it > 0 } == true,
                    onClick = {
                        val cp = addValue.toIntOrNull() ?: return@TextButton
                        val after = addAfter ?: return@TextButton
                        addAfter = null
                        addValue = ""
                        onInsertAfter(after, cp)
                    },
                ) { Text("Добавить") }
            },
            dismissButton = {
                TextButton(onClick = { addAfter = null }) { Text("Отмена") }
            },
        )
    }
    confirmDelete?.let { index ->
        val cp = cps.getOrNull(index)
        AlertDialog(
            onDismissRequest = { confirmDelete = null },
            title = { Text("Удалить КП${if (cp != null) " $cp" else ""}?") },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmDelete = null
                        onDelete(index)
                    },
                ) { Text("Удалить", color = Danger) }
            },
            dismissButton = {
                TextButton(onClick = { confirmDelete = null }) { Text("Отмена") }
            },
        )
    }
}

@Composable
fun ResultsScreen(
    results: List<ScoredResult>,
    courses: List<StartCourse>,
    corrections: List<CorrectionEntity>,
    startCp: Int,
    finishCp: Int,
    liveNote: String,
    livePending: Boolean,
    liveUrl: String?,
    liveShareText: String?,
    onSendLive: () -> Unit,
    onAddCp: (Int, String, Int, String?) -> Unit,
    onSetCpPenalty: (Int, Int, Int?) -> Unit = { _, _, _ -> },
    onRemoveCp: (Int?, Int, String) -> Unit = { _, _, _ -> },
    onAssignCourse: (String, String, String) -> Unit,
    onDeleteCorrection: (Long) -> Unit,
    canPrint: Boolean = false,
    onPrint: (ScoredResult) -> Unit = {},
    onPickFinishCsv: () -> Unit = {},
    onDeleteFinish: (String) -> Unit = {},
    onReassignFinish: (String, Int) -> Unit = { _, _ -> },
    onCopyTeamPunches: (String, Int) -> Unit = { _, _ -> },
    sportKind: String = SPORT_ORIENT,
    penaltyChoices: List<Int> = emptyList(),
    startClockSeconds: Int? = null,
    legendCps: List<Int> = emptyList(),
    people: List<StartPerson> = emptyList(),
    awardGroups: List<AwardGroupView> = emptyList(),
    competitionDate: String = "",
    onEditorOpen: (Boolean) -> Unit = {},
    pendingQueueId: String? = null,
    onPendingQueueConsumed: () -> Unit = {},
    cpPositions: Map<Int, Pair<Double, Double>> = emptyMap(),
    metersPerUnit: Double? = null,
) {
    var query by remember { mutableStateOf("") }
    var collapsed by remember { mutableStateOf(emptySet<String>()) }
    var expandedId by remember { mutableStateOf<String?>(null) }
    var confirmDelete by remember { mutableStateOf<ScoredResult?>(null) }
    var reassignRow by remember { mutableStateOf<ScoredResult?>(null) }
    var reassignText by remember { mutableStateOf("") }
    val q = query.trim().lowercase().replace('ё', 'е')
    val filtered = remember(results, q) {
        if (q.isEmpty()) results
        else results.filter { row ->
            row.name.lowercase().replace('ё', 'е').contains(q) ||
                row.logicalId?.toString()?.contains(q) == true ||
                row.course.lowercase().replace('ё', 'е').contains(q) ||
                (row.teamId > 0 && ("т${row.teamId}".contains(q) || row.teamId.toString() == q))
        }
    }
    val rogaine = isRogaine(sportKind)
    val marking = isMarking(sportKind)
    val groups = remember(filtered, people, sportKind, awardGroups, competitionDate) {
        EventStore.displayResultGroups(
            results = filtered,
            people = people,
            sportKind = sportKind,
            competitionDate = competitionDate,
            awardGroups = awardGroups,
            emptyFormatLabel = if (rogaine) "без формата" else "без дистанции",
        )
    }
    val removedCps = remember(corrections) { EventStore.removedCps(corrections) }
    val expandedRow = expandedId?.let { id -> results.find { it.queueId == id } }
    LaunchedEffect(pendingQueueId) {
        val id = pendingQueueId ?: return@LaunchedEffect
        if (results.any { it.queueId == id }) expandedId = id
        onPendingQueueConsumed()
    }
    LaunchedEffect(q) {
        if (q.isNotBlank()) collapsed = emptySet()
    }
    LaunchedEffect(expandedRow != null) {
        onEditorOpen(expandedRow != null)
    }
    DisposableEffect(Unit) {
        onDispose { onEditorOpen(false) }
    }
    if (expandedRow != null) {
        ResultRowDetails(
            row = expandedRow,
            courses = courses,
            corrections = corrections.filter { it.logicalId == expandedRow.logicalId },
            removedCps = removedCps,
            startCp = startCp,
            finishCp = finishCp,
            onClose = { expandedId = null },
            onAddCp = onAddCp,
            onSetCpPenalty = onSetCpPenalty,
            onRemoveCp = onRemoveCp,
            onAssignCourse = onAssignCourse,
            onDeleteCorrection = onDeleteCorrection,
            onDeleteFinish = { confirmDelete = expandedRow },
            canChangeNumber = canChangeFinishNumber(
                expandedRow.logicalId,
                expandedRow.uid,
                results.count { it.logicalId != null && it.logicalId == expandedRow.logicalId },
                people.find { it.id == expandedRow.logicalId }?.issuedUid,
            ),
            onChangeNumber = {
                reassignRow = expandedRow
                reassignText = ""
            },
            onCopyTeamPunches = onCopyTeamPunches,
            allResults = results,
            people = people,
            canPrint = canPrint,
            onPrint = onPrint,
            rogaine = rogaine,
            marking = marking,
            penaltyChoices = penaltyChoices,
            startClockSeconds = startClockSeconds,
            legendCps = legendCps,
            cpPositions = cpPositions,
            metersPerUnit = metersPerUnit,
        )
    } else {
    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TextButton(onClick = onSendLive, enabled = results.isNotEmpty()) {
                Text("Отправить в online")
            }
            TextButton(onClick = onPickFinishCsv) {
                Text("Загрузить CSV")
            }
            if (liveNote.isNotBlank() || livePending) {
                Text(
                    if (livePending && liveNote.isBlank()) "в очереди" else liveNote,
                    color = Muted,
                    style = MaterialTheme.typography.bodySmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
            }
        }
        if (liveUrl != null) {
            LiveLinkRow(
                url = liveUrl,
                shareText = liveShareText ?: liveUrl,
                modifier = Modifier.padding(horizontal = 12.dp),
            )
        }
        OutlinedTextField(
            value = query,
            onValueChange = { query = it },
            singleLine = true,
            label = { Text("Номер или фамилия") },
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp),
        )
        LazyColumn(
            contentPadding = PaddingValues(bottom = 16.dp),
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f),
        ) {
            if (results.isEmpty()) {
                item {
                    Text(
                        "Нет считанных финишей. Считайте чип на вкладке «Чип» → «Финиш».",
                        color = Muted,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 12.dp),
                    )
                }
            } else if (filtered.isEmpty()) {
                item {
                    Text(
                        "Никого не найдено",
                        color = Muted,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 12.dp),
                    )
                }
            }
            groups.forEach { group ->
                val groupKey = group.key
                val rows = group.rows
                val open = groupKey !in collapsed
                item(key = "course-$groupKey") {
                    CourseGroupHeader(
                        name = group.name,
                        count = rows.size,
                        expanded = open,
                        groupNoun = if (rogaine && awardGroups.isNotEmpty()) "группу" else "дистанцию",
                        onToggle = {
                            collapsed = if (groupKey in collapsed) collapsed - groupKey else collapsed + groupKey
                        },
                    )
                }
                if (open) {
                    val teamIds = if (rogaine) rows.map { it.teamId } else emptyList()
                    itemsIndexed(rows, key = { _, row -> "${groupKey}:${row.queueId}" }) { index, row ->
                        val live = results.find { it.queueId == row.queueId } ?: row
                        ResultProtocolRow(
                            row = live,
                            onOpen = { expandedId = live.queueId },
                            rogaine = rogaine,
                            marking = marking,
                            teamPos = if (rogaine) teamGroupPosAt(teamIds, index) else TeamGroupPos.None,
                        )
                    }
                }
            }
        }
    }
    }
    confirmDelete?.let { row ->
        val who = buildString {
            val num = row.logicalId?.let { "№ $it" }
            val name = row.name.trim()
            when {
                name.isNotEmpty() && num != null -> append("$num $name")
                name.isNotEmpty() -> append(name)
                num != null -> append(num)
                else -> append("участник без номера")
            }
        }
        AlertDialog(
            onDismissRequest = { confirmDelete = null },
            title = { Text("Удалить из финиша?") },
            text = {
                Text(
                    buildString {
                        append("$who будет убран из финишного протокола.")
                        if (liveUrl != null || livePending) {
                            append(" Запись также пропадёт из online на сайте.")
                        }
                    },
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val id = row.queueId
                        confirmDelete = null
                        expandedId = null
                        onDeleteFinish(id)
                    },
                ) { Text("Удалить", color = Danger) }
            },
            dismissButton = {
                TextButton(onClick = { confirmDelete = null }) { Text("Отмена") }
            },
        )
    }
    reassignRow?.let { row ->
        AlertDialog(
            onDismissRequest = { reassignRow = null },
            title = { Text("Сменить номер") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "Сейчас № ${row.logicalId ?: "—"}. Новый номер должен быть свободным в финише и из диапазона 1…$MAX_LOGICAL_ID.",
                    )
                    OutlinedTextField(
                        value = reassignText,
                        onValueChange = { reassignText = it.filter { ch -> ch.isDigit() }.take(5) },
                        singleLine = true,
                        label = { Text("Новый номер") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val next = reassignText.toIntOrNull()
                        val id = row.queueId
                        reassignRow = null
                        if (next != null) onReassignFinish(id, next)
                    },
                    enabled = reassignText.toIntOrNull() != null,
                ) { Text("Сменить") }
            },
            dismissButton = {
                TextButton(onClick = { reassignRow = null }) { Text("Отмена") }
            },
        )
    }
}

@Composable
private fun CourseGroupHeader(
    name: String,
    count: Int,
    expanded: Boolean,
    onToggle: () -> Unit,
    groupNoun: String = "дистанцию",
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Cream)
            .clickable(onClick = onToggle),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Icon(
                imageVector = if (expanded) Icons.Filled.KeyboardArrowDown else Icons.AutoMirrored.Filled.KeyboardArrowRight,
                contentDescription = if (expanded) "Свернуть $groupNoun" else "Развернуть $groupNoun",
                tint = Muted,
            )
            Text(
                name,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                "$count",
                color = Muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        HorizontalDivider()
    }
}

@Composable
private fun ResultProtocolRow(
    row: ScoredResult,
    onOpen: () -> Unit,
    rogaine: Boolean = false,
    marking: Boolean = false,
    teamPos: TeamGroupPos = TeamGroupPos.None,
) {
    val dq = row.calc.status == STATUS_DQ
    val rowColor = if (dq) Danger else Color.Unspecified
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(IntrinsicSize.Min)
                .background(if (dq) Danger.copy(alpha = 0.12f) else Color.Transparent)
                .clickable(onClick = onOpen)
                .padding(
                    start = if (rogaine) 4.dp else 12.dp,
                    end = 12.dp,
                    top = 8.dp,
                    bottom = 8.dp,
                ),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (rogaine) {
                TeamBrace(teamPos, Modifier.fillMaxHeight())
            }
            Text(
                row.place?.toString() ?: "—",
                modifier = Modifier.width(32.dp),
                textAlign = TextAlign.End,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.SemiBold,
                color = rowColor,
                style = MaterialTheme.typography.bodyMedium,
            )
            Text(
                row.logicalId?.toString() ?: "—",
                modifier = Modifier.width(44.dp),
                textAlign = TextAlign.End,
                fontFamily = FontFamily.Monospace,
                color = rowColor,
                style = MaterialTheme.typography.bodyMedium,
            )
            Text(
                buildString {
                    append(row.name)
                    if (rogaine && row.teamId > 0) append("  Т${row.teamId}")
                },
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 8.dp),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                color = rowColor,
                style = MaterialTheme.typography.bodyMedium,
            )
            if (rogaine) {
                Text(
                    "${row.calc.pointsFinal}",
                    fontFamily = FontFamily.Monospace,
                    fontWeight = FontWeight.SemiBold,
                    color = rowColor,
                    style = MaterialTheme.typography.bodyMedium,
                    modifier = Modifier.padding(end = 8.dp),
                )
            }
            Text(
                formatElapsed(if (marking) row.calc.resultSeconds() else row.calc.elapsedSeconds),
                fontFamily = FontFamily.Monospace,
                color = rowColor,
                style = MaterialTheme.typography.bodyMedium,
            )
            Text(
                statusShort(row.calc.status),
                color = if (dq) Danger else statusColor(row.calc.status),
                style = MaterialTheme.typography.bodySmall,
                maxLines = 1,
                modifier = Modifier
                    .width(56.dp)
                    .padding(start = 6.dp),
                textAlign = TextAlign.End,
            )
            if (row.logicalId == null) {
                Text(
                    "ошибка",
                    color = Warn,
                    fontWeight = FontWeight.Bold,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(start = 4.dp),
                )
            } else if (row.numberConflict) {
                Text(
                    "2×",
                    color = Warn,
                    fontWeight = FontWeight.Bold,
                    style = MaterialTheme.typography.bodyMedium,
                    modifier = Modifier.padding(start = 4.dp),
                )
            } else if (row.chipHint != null) {
                Text(
                    "!",
                    color = Warn,
                    fontWeight = FontWeight.Bold,
                    style = MaterialTheme.typography.bodyMedium,
                    modifier = Modifier.padding(start = 4.dp),
                )
            }
        }
        HorizontalDivider()
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ResultRowDetails(
    row: ScoredResult,
    courses: List<StartCourse>,
    corrections: List<CorrectionEntity>,
    removedCps: Set<Int>,
    startCp: Int,
    finishCp: Int,
    onClose: () -> Unit,
    onAddCp: (Int, String, Int, String?) -> Unit,
    onSetCpPenalty: (Int, Int, Int?) -> Unit = { _, _, _ -> },
    onRemoveCp: (Int?, Int, String) -> Unit = { _, _, _ -> },
    onAssignCourse: (String, String, String) -> Unit,
    onDeleteCorrection: (Long) -> Unit,
    onDeleteFinish: () -> Unit = {},
    canChangeNumber: Boolean = false,
    onChangeNumber: () -> Unit = {},
    onCopyTeamPunches: (String, Int) -> Unit = { _, _ -> },
    allResults: List<ScoredResult> = emptyList(),
    people: List<StartPerson> = emptyList(),
    canPrint: Boolean,
    onPrint: (ScoredResult) -> Unit,
    rogaine: Boolean = false,
    marking: Boolean = false,
    penaltyChoices: List<Int> = emptyList(),
    startClockSeconds: Int? = null,
    legendCps: List<Int> = emptyList(),
    cpPositions: Map<Int, Pair<Double, Double>> = emptyMap(),
    metersPerUnit: Double? = null,
) {
    val id = row.logicalId
    val course = courses.find { it.name.equals(row.course, true) }
    val (required, requiredRandom) = filterCourseWithOrder(
        course?.controls.orEmpty(),
        course?.randomOrder.orEmpty(),
        removedCps,
    )
    val addCounts = EventStore.addCpCounts(id, row.course, corrections)
    val addTimes = EventStore.addCpTimes(id, row.course, corrections)
    val baseMarks = marksWithAddedStart(row.punches, startCp, addCounts, addTimes)
    val window = orientPunchWindow(baseMarks, startCp, finishCp)
    val expanded = applyAddedCps(
        window,
        required,
        addCounts,
        startCp,
        finishCp,
        addTimes,
        requiredRandom,
    )
    val addable = addableCpsFor(row, courses, corrections, removedCps, startCp, finishCp)
    var marksOpen by remember { mutableStateOf(false) }
    var courseChangeOpen by remember { mutableStateOf(false) }
    var pendingStartCp by remember { mutableStateOf<Int?>(null) }
    var startPunchTime by remember { mutableStateOf("") }
    var copyPrompt by remember { mutableStateOf<PunchCopyCandidate?>(null) }
    var copyTakeFrom by remember { mutableStateOf(false) }
    var extraCopyNumber by remember { mutableStateOf("") }
    val copyPeople = remember(people) {
        people.map { PunchCopyPerson(it.id, it.name, it.teamId) }
    }
    val copyFinishes = remember(allResults) {
        allResults.map { PunchCopyFinish(it.queueId, it.logicalId, it.punches.size) }
    }
    val copySources = remember(row.logicalId, row.teamId, copyPeople, copyFinishes, rogaine) {
        if (!rogaine) emptyList() else punchCopySources(row.logicalId, row.teamId, copyPeople, copyFinishes)
    }
    val copyTargets = remember(row.logicalId, row.teamId, copyPeople, copyFinishes, rogaine, row.punches.size) {
        if (!rogaine || row.punches.isEmpty()) emptyList()
        else punchCopyTargets(row.logicalId, row.teamId, copyPeople, copyFinishes)
    }
    val copiedFrom = EventStore.copiedFromLogicalId(row.logicalId, corrections)
    val title = buildString {
        append("№ ${row.logicalId ?: "—"}")
        if (row.name.isNotBlank()) append(" · ${row.name}")
    }
    FullscreenEditor(
        title = title,
        onClose = onClose,
        footer = {
            EditorActionsRow(
                onClose = onClose,
                extra = {
                    if (canChangeNumber) {
                        CompactTextButton("Сменить номер", onChangeNumber, Warn)
                    }
                },
                onDelete = onDeleteFinish,
                deleteLabel = "Удалить",
            )
        },
    ) {
        Text(
            if (rogaine) {
                "${statusLabel(row.calc.status)} · ${row.calc.pointsFinal} оч. (${row.calc.pointsRaw}−${row.calc.penaltyPoints}) · ${row.calc.taken} КП · ${formatElapsed(row.calc.elapsedSeconds)}"
            } else if (marking && row.calc.penaltyMinutes > 0) {
                "${statusLabel(row.calc.status)} · ${row.calc.taken} КП · ${formatElapsed(row.calc.elapsedSeconds)} + ${row.calc.penaltyMinutes} мин = ${formatElapsed(row.calc.resultSeconds())}"
            } else {
                "${statusLabel(row.calc.status)} · ${row.calc.taken} КП · ${formatElapsed(row.calc.elapsedSeconds)}"
            },
            color = statusColor(row.calc.status),
            style = MaterialTheme.typography.bodySmall,
        )
        val penaltyMap = remember(id, corrections) { EventStore.cpPenaltyByCp(id, corrections) }
        val courseSeq = remember(expanded, required, addCounts, requiredRandom) {
            courseProgress(expanded.map { it.cp }, required, addCounts, requiredRandom)
        }
        val clusterGroups = remember(requiredRandom, required.size) {
            parseClusterGroups(requiredRandom, required.size)
        }
        var penaltyCp by remember { mutableStateOf<Int?>(null) }
        if (marking && courseSeq.isNotEmpty()) {
            Text("Порядок дистанции", color = Muted, style = MaterialTheme.typography.bodySmall)
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(2.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                courseSeq.forEachIndexed { index, item ->
                    val canPenalty = id != null &&
                        penaltyChoices.isNotEmpty() &&
                        item.cp != startCp &&
                        item.cp != finishCp
                    val minutes = if (canPenalty) penaltyMap[item.cp] else null
                    val label = buildString {
                        append(item.cp)
                        if (minutes != null) append("+$minutes")
                    }
                    val selected = penaltyCp == item.cp
                    Text(
                        text = label,
                        color = when {
                            selected -> MaterialTheme.colorScheme.onPrimary
                            minutes != null -> Warn
                            item.blocker -> Danger
                            !item.taken -> Muted
                            else -> MaterialTheme.colorScheme.onSurface
                        },
                        fontWeight = FontWeight.Bold,
                        style = MaterialTheme.typography.titleMedium,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .background(
                                if (selected) MaterialTheme.colorScheme.primary
                                else Color.Transparent,
                            )
                            .clickable(enabled = canPenalty) {
                                penaltyCp = if (penaltyCp == item.cp) null else item.cp
                            }
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                    )
                    if (index < courseSeq.lastIndex) {
                        val group = clusterGroups.getOrElse(index) { 0 }
                        Text(
                            if (group > 0 && group == clusterGroups.getOrElse(index + 1) { 0 }) "·" else "→",
                            color = Muted,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.padding(vertical = 4.dp),
                        )
                    }
                }
            }
            val selected = penaltyCp
            if (id != null && selected != null && penaltyChoices.isNotEmpty()) {
                FlowRow(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        "КП $selected",
                        fontWeight = FontWeight.Bold,
                        style = MaterialTheme.typography.titleMedium,
                    )
                    penaltyChoices.forEach { min ->
                        FilterChip(
                            selected = penaltyMap[selected] == min,
                            onClick = {
                                onSetCpPenalty(id, selected, if (penaltyMap[selected] == min) null else min)
                            },
                            label = { Text("+$min") },
                        )
                    }
                }
            }
            if (penaltyChoices.isNotEmpty()) {
                Text(
                    "Нажми КП, затем минуты. Старт и финиш без штрафа.",
                    color = Muted,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
        if (row.calc.diagnostics.isNotEmpty()) {
            Text(row.calc.diagnostics.joinToString(", "), color = Muted, style = MaterialTheme.typography.bodySmall)
        }
        row.chipHint?.let { hint ->
            Text(
                "Возможна ошибка считки: $hint. Полный лог — «Чип» → «Тесты».",
                color = Warn,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (row.logicalId == null) {
            Text(
                "Пометка: ошибка. Укажите логический номер, чтобы поставить в зачёт и отправить в online.",
                color = Warn,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (row.numberConflict) {
            Text(
                "Дубль финиша: один номер на одной дистанции в нескольких записях. " +
                    "Смените дистанцию (или номер) у одной либо удалите лишнюю.",
                color = Warn,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (copiedFrom != null) {
            val fromName = people.find { it.id == copiedFrom }?.name.orEmpty()
            Text(
                if (fromName.isBlank()) "Отметки скопированы с № $copiedFrom"
                else "Отметки скопированы с № $copiedFrom $fromName",
                color = Warn,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (rogaine && !row.numberConflict && row.logicalId != null) {
            copySources.forEach { candidate ->
                CompactTextButton(
                    "Отметки с № ${candidate.logicalId}",
                    onClick = {
                        copyTakeFrom = true
                        copyPrompt = candidate
                    },
                )
            }
            copyTargets.forEach { candidate ->
                CompactTextButton(
                    if (candidate.createNew) {
                        "Добавить № ${candidate.logicalId} с этими отметками"
                    } else {
                        "Скопировать отметки на № ${candidate.logicalId}"
                    },
                    onClick = {
                        copyTakeFrom = false
                        copyPrompt = candidate
                    },
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = extraCopyNumber,
                    onValueChange = { extraCopyNumber = it.filter { ch -> ch.isDigit() }.take(5) },
                    singleLine = true,
                    label = { Text("Другой номер") },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.weight(1f),
                )
                val extra = extraCopyNumber.toIntOrNull()?.let { number ->
                    punchCopyCandidateByNumber(number, row.logicalId, copyPeople, copyFinishes)
                }
                TextButton(
                    enabled = extra != null && (extra.punchCount > 0 || row.punches.isNotEmpty()),
                    onClick = {
                        val candidate = extra ?: return@TextButton
                        copyTakeFrom = row.punches.size < candidate.punchCount
                        copyPrompt = candidate
                    },
                ) {
                    Text("Копировать")
                }
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TextButton(onClick = { marksOpen = true }) { Text("Отметки") }
            if (id != null && courses.isNotEmpty()) {
                TextButton(onClick = { courseChangeOpen = true }) {
                    Text(if (rogaine) "Сменить формат" else "Сменить дистанцию")
                }
            }
        }
        if (id == null) {
            Text("Нет номера в протоколе — персональные корректировки недоступны.", color = Muted)
        } else if (!row.numberConflict) {
            if (rogaine) {
                val formatCps = rogaineFormatCps(row.course, courses, legendCps, startCp, finishCp)
                val added = EventStore.rogaineAddedCps(id, corrections)
                val removed = corrections.mapNotNull { item ->
                    if (item.type == "remove_cp" && item.logicalId == id) EventStore.correctionCp(item) else null
                }.toSet()
                RogainePersonalCorrectionForm(
                    cps = formatCps,
                    added = added,
                    removed = removed,
                    onAdd = { cp -> onAddCp(id, row.course, cp, null) },
                    onRemove = { cp, mode -> onRemoveCp(id, cp, mode) },
                )
            } else if (addable.isNotEmpty()) {
                CourseChoice(
                    "Добавить взятие КП",
                    addable.map { (cp, count) ->
                        val label = when (cp) {
                            startCp -> "$cp старт"
                            finishCp -> "$cp финиш"
                            else -> cp.toString()
                        }
                        if (count > 1) "$label (ещё $count)" else label
                    },
                    "",
                ) { value ->
                    val cp = value.substringBefore(" ").toIntOrNull() ?: return@CourseChoice
                    if (cp == startCp) {
                        pendingStartCp = cp
                        startPunchTime = ""
                    } else {
                        onAddCp(id, row.course, cp, null)
                    }
                }
            }
            val personal = corrections.filter { item ->
                item.logicalId == id && (
                    item.type == "add_cp" ||
                        item.type == CP_PENALTY ||
                        (item.type == "assign_course" && assignCourseMatchesFinish(item, row.queueId)) ||
                        (rogaine && item.type == "remove_cp")
                    ) && item.type != COPY_PUNCHES
            }
            if (personal.isNotEmpty()) {
                Text("Персональные корректировки", color = Muted, style = MaterialTheme.typography.bodySmall)
                personal.forEach { item ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(correctionLabel(item, rogaine), modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodySmall)
                        TextButton(onClick = { onDeleteCorrection(item.id) }) {
                            Text("Отменить")
                        }
                    }
                }
            }
        }
    }
    if (marksOpen) {
        UsedMarksDialog(
            punches = expanded,
            allPunches = baseMarks,
            required = required,
            startCp = startCp,
            finishCp = finishCp,
            onDismiss = { marksOpen = false },
            canPrint = canPrint,
            onPrint = { onPrint(row) },
            rogaine = rogaine,
            pointsRaw = row.calc.pointsRaw,
            penaltyPoints = row.calc.penaltyPoints,
            pointsFinal = row.calc.pointsFinal,
            startClockSeconds = startClockSeconds,
            personName = row.name,
            courseName = row.course,
            status = row.calc.status,
            diagnostics = row.calc.diagnostics,
            elapsedSeconds = row.calc.elapsedSeconds,
            lengthMeters = course?.lengthMeters,
            courseControls = course?.controls.orEmpty(),
            legMeters = course?.legMeters.orEmpty(),
            randomOrder = requiredRandom,
            courseRandomOrder = course?.randomOrder.orEmpty(),
            cpPositions = cpPositions,
            metersPerUnit = metersPerUnit,
        )
    }
    if (courseChangeOpen && id != null) {
        CourseChangeDialog(
            row = row,
            courses = courses.map { it.name },
            onDismiss = { courseChangeOpen = false },
            onConfirm = { next ->
                onAssignCourse(row.queueId, row.course, next)
                courseChangeOpen = false
            },
        )
    }
    if (pendingStartCp != null && id != null) {
        val normalized = normalizeStartTime(startPunchTime)
        val timeOk = isCompleteStartTime(startPunchTime) && parseDaySeconds(normalized) != null
        AlertDialog(
            onDismissRequest = { pendingStartCp = null },
            title = { Text("Время стартового КП") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "Укажите время отметки старта (КП $startCp). От него считается результат.",
                        color = Muted,
                    )
                    OutlinedTextField(
                        value = startPunchTime,
                        onValueChange = { startPunchTime = filterStartTime(it) },
                        singleLine = true,
                        label = { Text("Время старта") },
                        placeholder = { Text("ЧЧ:ММ:СС") },
                        supportingText = { Text("Только цифры, двоеточия подставятся сами") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                TextButton(
                    enabled = timeOk,
                    onClick = {
                        val cp = pendingStartCp ?: return@TextButton
                        pendingStartCp = null
                        onAddCp(id, row.course, cp, normalized)
                    },
                ) { Text("Добавить") }
            },
            dismissButton = {
                TextButton(onClick = { pendingStartCp = null }) { Text("Отмена") }
            },
        )
    }
    copyPrompt?.let { candidate ->
        val takeFrom = copyTakeFrom
        val sourceId = if (takeFrom) candidate.queueId else row.queueId
        val targetId = if (takeFrom) row.logicalId else candidate.logicalId
        val sourceLabel = if (takeFrom) {
            "№ ${candidate.logicalId} ${candidate.name}".trim()
        } else {
            "№ ${row.logicalId ?: "—"} ${row.name}".trim()
        }
        val targetLabel = if (takeFrom) {
            "№ ${row.logicalId ?: "—"} ${row.name}".trim()
        } else {
            "№ ${candidate.logicalId} ${candidate.name}".trim()
        }
        val punchCount = if (takeFrom) candidate.punchCount else row.punches.size
        val createNew = !takeFrom && candidate.createNew
        AlertDialog(
            onDismissRequest = { copyPrompt = null },
            title = {
                Text(if (createNew) "Добавить напарника с отметками?" else "Скопировать отметки?")
            },
            text = {
                Text(
                    buildString {
                        if (createNew) {
                            append("$targetLabel будет добавлен в финиш с $punchCount отметками $sourceLabel.")
                        } else {
                            append("Скопировать $punchCount отметок с $sourceLabel на $targetLabel?")
                            append(" Текущие отметки $targetLabel будут заменены.")
                        }
                        append(" Выдача на этом телефоне не нужна.")
                    },
                )
            },
            confirmButton = {
                TextButton(
                    enabled = sourceId != null && targetId != null && punchCount > 0,
                    onClick = {
                        val from = sourceId
                        val to = targetId
                        copyPrompt = null
                        extraCopyNumber = ""
                        if (from != null && to != null) onCopyTeamPunches(from, to)
                    },
                ) { Text(if (createNew) "Добавить" else "Скопировать") }
            },
            dismissButton = {
                TextButton(onClick = { copyPrompt = null }) { Text("Отмена") }
            },
        )
    }
}

private enum class MarksViewMode { Public, Service }

@Composable
private fun UsedMarksDialog(
    punches: List<OrientMark>,
    allPunches: List<OrientMark>,
    required: List<Int>,
    startCp: Int,
    finishCp: Int,
    onDismiss: () -> Unit,
    canPrint: Boolean,
    onPrint: () -> Unit,
    rogaine: Boolean = false,
    pointsRaw: Int = 0,
    penaltyPoints: Int = 0,
    pointsFinal: Int = 0,
    startClockSeconds: Int? = null,
    personName: String = "",
    courseName: String = "",
    status: String = "",
    diagnostics: List<String> = emptyList(),
    elapsedSeconds: Int = 0,
    lengthMeters: Int? = null,
    courseControls: List<Int> = emptyList(),
    legMeters: List<Int?> = emptyList(),
    randomOrder: List<Int> = emptyList(),
    courseRandomOrder: List<Int> = emptyList(),
    cpPositions: Map<Int, Pair<Double, Double>> = emptyMap(),
    metersPerUnit: Double? = null,
) {
    var mode by remember { mutableStateOf(MarksViewMode.Public) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = null,
        text = {
            Column(
                verticalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier.verticalScroll(rememberScrollState()),
            ) {
                Text(
                    personName.ifBlank { "без ФИО" },
                    fontWeight = FontWeight.SemiBold,
                    style = MaterialTheme.typography.bodyMedium,
                )
                Text(
                    courseName.ifBlank { if (rogaine) "без формата" else "без дистанции" },
                    color = Muted,
                    style = MaterialTheme.typography.bodySmall,
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    FilterChip(
                        selected = mode == MarksViewMode.Public,
                        onClick = { mode = MarksViewMode.Public },
                        label = { Text("Публичный") },
                    )
                    FilterChip(
                        selected = mode == MarksViewMode.Service,
                        onClick = { mode = MarksViewMode.Service },
                        label = { Text("Служебный") },
                    )
                }
                when (mode) {
                    MarksViewMode.Public -> {
                        if (rogaine) {
                            RogaineMarksList(
                                punches = punches,
                                startCp = startCp,
                                finishCp = finishCp,
                                startClockSeconds = startClockSeconds,
                                pointsRaw = pointsRaw,
                                penaltyPoints = penaltyPoints,
                                pointsFinal = pointsFinal,
                            )
                        } else {
                            val print = buildOrientSplitPrint(
                                punches = punches,
                                required = required,
                                startCp = startCp,
                                finishCp = finishCp,
                                elapsedSeconds = elapsedSeconds,
                                status = status,
                                diagnostics = diagnostics,
                                courseControls = courseControls,
                                lengthMeters = lengthMeters,
                                legMeters = legMeters,
                                randomOrder = randomOrder,
                                courseRandomOrder = courseRandomOrder,
                                cpPositions = cpPositions,
                                metersPerUnit = metersPerUnit,
                            )
                            if (print == null) {
                                Text("Нет отметок", color = Muted)
                            } else {
                                print.startLine?.let { line ->
                                    Text(
                                        line,
                                        fontFamily = FontFamily.Monospace,
                                        style = MaterialTheme.typography.bodySmall,
                                    )
                                }
                                Column(modifier = Modifier.horizontalScroll(rememberScrollState())) {
                                    print.rows.forEach { row ->
                                        Text(
                                            row.text,
                                            fontFamily = FontFamily.Monospace,
                                            color = if (row.wrong) Danger else Color.Unspecified,
                                            style = MaterialTheme.typography.bodySmall,
                                            maxLines = 1,
                                            softWrap = false,
                                        )
                                    }
                                }
                                Text(print.resultLine, style = MaterialTheme.typography.bodySmall)
                                print.averageLine?.let { line ->
                                    Text(line, style = MaterialTheme.typography.bodySmall)
                                }
                                Text(
                                    print.statusLine,
                                    color = statusColor(status),
                                    style = MaterialTheme.typography.bodySmall,
                                )
                            }
                        }
                    }
                    MarksViewMode.Service -> {
                        ServiceMarksList(
                            punches = allPunches,
                            courseCps = required,
                            startCp = startCp,
                            finishCp = finishCp,
                            randomOrder = randomOrder,
                        )
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Закрыть") }
        },
        dismissButton = {
            if (canPrint && mode == MarksViewMode.Public) {
                TextButton(onClick = onPrint) { Text("Печать") }
            }
        },
    )
}

@Composable
private fun ServiceMarksList(
    punches: List<OrientMark>,
    courseCps: List<Int>,
    startCp: Int,
    finishCp: Int,
    randomOrder: List<Int>,
) {
    val rows = remember(punches, courseCps, startCp, finishCp, randomOrder) {
        servicePunchRows(punches, courseCps, startCp, finishCp, randomOrder)
    }
    if (rows.isEmpty()) {
        Text("Нет отметок", color = Muted)
        return
    }
    Text(
        "№  КП   время",
        fontFamily = FontFamily.Monospace,
        color = Muted,
        style = MaterialTheme.typography.bodySmall,
    )
    Column(modifier = Modifier.horizontalScroll(rememberScrollState())) {
        rows.forEach { row ->
            ServicePunchLine(row)
        }
    }
    val discarded = rows.count { it.discarded }
    if (discarded > 0) {
        Text(
            "Выброшено из результата: $discarded",
            color = Warn,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

@Composable
private fun ServicePunchLine(row: ServicePunchRow) {
    val flag = servicePunchFlagLabel(row.flag)
    val added = if (row.added) "доб." else ""
    val suffix = listOf(flag, added).filter { it.isNotEmpty() }.joinToString(" · ")
    val line = buildString {
        append(row.index.toString().padStart(2, ' '))
        append("  ")
        append(row.cp.toString().padStart(3, ' '))
        append("  ")
        append(formatDayClock(row.seconds))
        if (suffix.isNotEmpty()) {
            append("  ")
            append(suffix)
        }
    }
    Text(
        line,
        fontFamily = FontFamily.Monospace,
        color = when (row.flag) {
            ServicePunchFlag.None -> Color.Unspecified
            ServicePunchFlag.OutOfOrder -> Danger
            ServicePunchFlag.OutsideWindow, ServicePunchFlag.Extra, ServicePunchFlag.BrokenClock -> Warn
        },
        style = MaterialTheme.typography.bodySmall.copy(
            textDecoration = if (row.discarded) TextDecoration.LineThrough else TextDecoration.None,
        ),
        maxLines = 1,
        softWrap = false,
    )
}

@Composable
private fun RogaineMarksList(
    punches: List<OrientMark>,
    startCp: Int,
    finishCp: Int,
    startClockSeconds: Int?,
    pointsRaw: Int,
    penaltyPoints: Int,
    pointsFinal: Int,
) {
    val rows = rogaineSplitRows(punches, startCp, finishCp, startClockSeconds)
    if (rows.isEmpty()) {
        Text("Нет отметок", color = Muted)
        return
    }
    rows.forEach { row ->
        val time = formatDayClock(row.seconds)
        val leg = row.legSeconds?.let(::formatDayClock) ?: ""
        when (row.kind) {
            RogaineSplitKind.Start -> Row(modifier = Modifier.fillMaxWidth()) {
                Text(
                    "Старт",
                    modifier = Modifier.width(72.dp),
                    style = MaterialTheme.typography.bodySmall,
                    fontWeight = FontWeight.SemiBold,
                )
                Text(
                    time,
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            RogaineSplitKind.Finish -> Row(modifier = Modifier.fillMaxWidth()) {
                Text(
                    "Финиш",
                    modifier = Modifier.width(72.dp),
                    style = MaterialTheme.typography.bodySmall,
                    fontWeight = FontWeight.SemiBold,
                )
                Text(
                    time,
                    modifier = Modifier.weight(1f),
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodySmall,
                )
                Text(
                    leg,
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            RogaineSplitKind.Control -> Row(modifier = Modifier.fillMaxWidth()) {
                Text(
                    "${row.seq ?: ""}",
                    modifier = Modifier.width(28.dp),
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodySmall,
                )
                Text(
                    if (row.added) "${row.cp}*" else "${row.cp ?: ""}",
                    modifier = Modifier.width(44.dp),
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodySmall,
                )
                Text(
                    time,
                    modifier = Modifier.weight(1f),
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodySmall,
                )
                Text(
                    leg.ifBlank { "—" },
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
    Text(
        "Все очки $pointsRaw",
        modifier = Modifier.padding(top = 8.dp),
        style = MaterialTheme.typography.bodySmall,
        fontWeight = FontWeight.SemiBold,
    )
    if (penaltyPoints > 0) {
        Text("Штрафные очки $penaltyPoints", style = MaterialTheme.typography.bodySmall)
    }
    Text(
        "Очки с учётом штрафных $pointsFinal",
        style = MaterialTheme.typography.bodySmall,
        fontWeight = FontWeight.SemiBold,
    )
}

@Composable
private fun CourseChangeDialog(
    row: ScoredResult,
    courses: List<String>,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit,
) {
    var draft by remember { mutableStateOf(row.course) }
    val current = row.course.ifBlank { "без дистанции" }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Сменить дистанцию?") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    "№ ${row.logicalId ?: "—"} ${row.name} сейчас на «$current». Результат будет пересчитан.",
                    style = MaterialTheme.typography.bodySmall,
                )
                CourseChoice("Новая дистанция", courses, draft) { draft = it }
            }
        },
        confirmButton = {
            TextButton(
                enabled = draft.isNotBlank() && !draft.equals(row.course, ignoreCase = true),
                onClick = { onConfirm(draft) },
            ) { Text("Сменить") }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Отмена") }
        },
    )
}

@Composable
fun StartsScreen(
    starts: List<SavedStart>,
    onOpen: (Long) -> Unit,
    onDelete: (Long) -> Unit,
    onExport: (Long) -> Unit,
    onNewStart: () -> Unit,
    archiveLocked: Boolean = false,
) {
    var pendingDelete by remember { mutableStateOf<SavedStart?>(null) }
    LazyColumn(
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        item {
            Text(
                "Текущий старт не удаляется при «Новый старт» — он остаётся в этом списке. CSV читает десктоп: финишный дамп, стартовый протокол и дистанции.",
                color = Muted,
            )
        }
        if (archiveLocked) {
            item {
                Text(
                    "Полевой обмен включён: открыть или удалить другой старт нельзя — сначала выключите обмен.",
                    color = Danger,
                )
            }
        }
        item {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = onNewStart) { Text("Новый старт") }
            }
        }
        if (starts.isEmpty()) {
            item { Text("Сохранённых стартов нет.", color = Muted) }
        }
        items(starts, key = { it.id }) { start ->
            Card(
                colors = CardDefaults.cardColors(containerColor = CardWhite),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(modifier = Modifier.padding(start = 14.dp, end = 6.dp, top = 10.dp, bottom = 10.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .clickable(enabled = !start.current && !archiveLocked) {
                                    onOpen(start.id)
                                },
                        ) {
                            Text(start.label, style = MaterialTheme.typography.titleMedium)
                            val bits = buildList {
                                if (start.date.isNotBlank()) add(start.date)
                                add("${start.personCount} уч.")
                                add("${start.chipCount} чипов")
                                if (start.current) add("текущий")
                            }
                            Text(bits.joinToString(" · "), color = Muted, style = MaterialTheme.typography.bodySmall)
                            if (!start.current && !archiveLocked) {
                                Text("Нажмите, чтобы открыть", color = OkGreen, style = MaterialTheme.typography.bodySmall)
                            }
                        }
                        CompactTextButton("CSV", onClick = { onExport(start.id) })
                        if (!start.current) {
                            IconButton(
                                onClick = { pendingDelete = start },
                                enabled = !archiveLocked,
                            ) {
                                Icon(Icons.Default.Delete, contentDescription = "Удалить старт", tint = Danger)
                            }
                        }
                    }
                }
            }
        }
    }
    pendingDelete?.let { start ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text("Удалить старт?") },
            text = {
                Text(
                    "«${start.label}» будет удалён безвозвратно: протокол, дистанции, считанные чипы и корректировки. " +
                        "Сначала экспортируйте CSV, если данные ещё нужны.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        pendingDelete = null
                        onDelete(start.id)
                    },
                ) {
                    Text("Удалить", color = Danger)
                }
            },
            dismissButton = {
                TextButton(onClick = { pendingDelete = null }) { Text("Отмена") }
            },
        )
    }
}

@Composable
fun MoreMenu(onOpen: (MorePage) -> Unit, sportKind: String = SPORT_ORIENT) {
    val rogaine = isRogaine(sportKind)
    val items = listOf(
        MorePage.Starts to "Старты и экспорт",
        MorePage.Printer to "Принтер",
        MorePage.Removed to if (rogaine) "Общие корректировки" else "Снятые КП",
        MorePage.Exclusions to "Исключение перегонов",
        MorePage.Corrections to "Персональные корректировки",
        MorePage.Publish to "Публикация на сайт",
        MorePage.Settings to "Настройки старта",
        MorePage.FieldSync to "Настройки обмена",
        MorePage.FieldJournal to "Журнал обмена",
    )
    LazyColumn(
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        items(items, key = { it.first.name }) { (page, title) ->
            Card(
                colors = CardDefaults.cardColors(containerColor = CardWhite),
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onOpen(page) },
            ) {
                Text(title, modifier = Modifier.padding(18.dp), style = MaterialTheme.typography.titleMedium)
            }
        }
    }
}

@Composable
fun RemovedCpsScreen(
    courses: List<StartCourse>,
    corrections: List<CorrectionEntity>,
    onAdd: (Int) -> Unit,
    onUndo: (Long) -> Unit,
    sportKind: String = SPORT_ORIENT,
    onAddRogaine: (Int, String) -> Unit = { _, _ -> },
    startCp: Int = CP_START,
    finishCp: Int = CP_FINISH,
    legendCps: List<Int> = emptyList(),
) {
    val rogaine = isRogaine(sportKind)
    val removed = corrections.filter { it.type == "remove_cp" && it.logicalId == null }
    if (rogaine) {
        val formatNames = courses.map { it.name }
        var formatName by remember { mutableStateOf(formatNames.firstOrNull().orEmpty()) }
        LaunchedEffect(formatNames) {
            if (formatName.isNotBlank() && formatNames.none { it.equals(formatName, true) }) {
                formatName = formatNames.firstOrNull().orEmpty()
            }
        }
        val cps = rogaineFormatCps(formatName, courses, legendCps, startCp, finishCp)
        val already = EventStore.removedCps(corrections)
        val available = cps.filter { it !in already }
        var selected by remember { mutableStateOf<Int?>(null) }
        var removeMode by remember { mutableStateOf(ROGAINE_REMOVE_LEGS) }
        LaunchedEffect(available) {
            if (selected != null && selected !in available) selected = null
        }
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(16.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                "Удаление КП для всех участников. Выберите КП формата. Можно убрать только очки или ещё перегоны во времени.",
                color = Muted,
            )
            if (formatNames.size > 1 && courses.any { it.controls.isNotEmpty() }) {
                ChoiceMenu(
                    label = "Формат",
                    options = formatNames,
                    current = formatNames.find { it.equals(formatName, true) },
                    placeholder = "Выберите формат",
                    optionLabel = { it },
                    onSelect = {
                        formatName = it
                        selected = null
                    },
                )
            }
            if (cps.isEmpty()) {
                Text("Нет КП формата. Загрузите легенду КП.", color = Danger)
            } else if (available.isEmpty()) {
                Text("Все КП этого формата уже сняты.", color = Muted)
            } else {
                ChoiceMenu(
                    label = "КП формата",
                    options = available,
                    current = selected,
                    placeholder = "Выберите КП",
                    optionLabel = { "КП $it" },
                    onSelect = { selected = it },
                )
                RogaineRemoveModeChoice(mode = removeMode, onMode = { removeMode = it })
                Button(
                    onClick = {
                        val cp = selected ?: return@Button
                        onAddRogaine(cp, removeMode)
                        selected = null
                    },
                    enabled = selected != null,
                ) {
                    Text("Добавить корректировку")
                }
            }
            if (removed.isEmpty()) {
                Text("Общих корректировок нет", color = Muted)
            } else {
                removed.forEach { row ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(correctionLabel(row, rogaine = true), modifier = Modifier.weight(1f))
                        TextButton(onClick = { onUndo(row.id) }) { Text("Отменить") }
                    }
                }
            }
        }
        return
    }
    val removedNums = EventStore.removedCps(corrections)
    val available = courses.flatMap { it.controls }.distinct().sorted()
        .filter { it !in removedNums && it != startCp && it != finishCp }
    var selected by remember { mutableStateOf<Int?>(null) }
    LaunchedEffect(available) {
        if (selected != null && selected !in available) selected = null
    }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp)
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            "Если станция не срабатывала или КП поставили неправильно — снимите его. Для всех участников этот КП считается несуществующим.",
            color = Muted,
        )
        if (courses.isEmpty()) {
            Text("Сначала загрузите дистанции.", color = Danger)
        } else if (available.isEmpty()) {
            Text("Все КП с дистанций уже сняты.", color = Muted)
        } else {
            ChoiceMenu(
                label = "КП на дистанциях",
                options = available,
                current = selected,
                placeholder = "Выберите КП",
                optionLabel = { "КП $it" },
                onSelect = { selected = it },
            )
            Button(onClick = { selected?.let(onAdd) }, enabled = selected != null) {
                Text("Снять КП")
            }
        }
        if (removed.isEmpty()) {
            Text("Снятых КП нет", color = Muted)
        } else {
            removed.forEach { row ->
                val cp = EventStore.correctionCp(row)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("КП ${cp ?: "—"}")
                    TextButton(onClick = { onUndo(row.id) }) { Text("Вернуть") }
                }
            }
        }
    }
}

@Composable
fun ExclusionsScreen(
    courses: List<StartCourse>,
    settings: EventSettings,
    corrections: List<CorrectionEntity>,
    exclusions: List<ExclusionEntity>,
    onAdd: (String, Int, Int, Int?) -> Unit,
    onDelete: (Long) -> Unit,
) {
    val removed = EventStore.removedCps(corrections)
    var courseName by remember { mutableStateOf(courses.firstOrNull()?.name.orEmpty()) }
    var selectedLeg by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    var maxMinutes by remember { mutableStateOf("") }
    val selectedCourse = courses.find { it.name.equals(courseName, true) }
    val used = exclusions.filter { it.courseName.equals(courseName, true) }
        .map { it.fromCp to it.toCp }
        .toSet()
    val legs = selectedCourse?.let { EventStore.legsFor(it, settings, removed) }.orEmpty()
        .filter { it !in used }
    LaunchedEffect(courseName) {
        selectedLeg = null
    }
    LaunchedEffect(legs) {
        if (selectedLeg != null && selectedLeg !in legs) selectedLeg = null
    }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp)
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            "Исключение задаётся отдельно для каждой дистанции. Время этого перегона не входит в результат.",
            color = Muted,
        )
        if (courses.isEmpty()) {
            Text("Сначала загрузите дистанции.", color = Danger)
        } else {
            ChoiceMenu(
                label = "Дистанция",
                options = courses.map { it.name },
                current = courseName.ifBlank { null },
                placeholder = "Выберите дистанцию",
                optionLabel = { it },
                onSelect = { courseName = it },
            )
            if (legs.isEmpty()) {
                Text(
                    if (selectedCourse == null) "Выберите дистанцию." else "Все перегоны этой дистанции уже исключены.",
                    color = Muted,
                )
            } else {
                ChoiceMenu(
                    label = "Перегон",
                    options = legs,
                    current = selectedLeg,
                    placeholder = "Выберите перегон",
                    optionLabel = { (from, to) ->
                        val course = selectedCourse
                        if (course == null) {
                            "${formatCp(from, settings)} → ${formatCp(to, settings)}"
                        } else {
                            formatOrientLegLabel(
                                from,
                                to,
                                course.controls,
                                settings.startCp,
                                settings.finishCp,
                                course.randomOrder,
                                removed,
                                formatCp = { formatCp(it, settings) },
                            )
                        }
                    },
                    onSelect = { selectedLeg = it },
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                OutlinedTextField(
                    value = maxMinutes,
                    onValueChange = { maxMinutes = it.filter { ch -> ch.isDigit() }.take(3) },
                    singleLine = true,
                    label = { Text("Макс. мин") },
                    placeholder = { Text("нет") },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.width(108.dp),
                )
                Button(
                    onClick = {
                        val leg = selectedLeg ?: return@Button
                        onAdd(courseName, leg.first, leg.second, maxMinutes.toIntOrNull())
                        selectedLeg = null
                        maxMinutes = ""
                    },
                    enabled = selectedLeg != null && courseName.isNotBlank(),
                    modifier = Modifier.weight(1f),
                ) { Text("Добавить") }
            }
        }
        if (exclusions.isEmpty()) {
            Text("Исключённых перегонов нет", color = Muted)
        }
        exclusions.forEach { rule ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    "${rule.courseName}: ${rule.fromCp} → ${rule.toCp}" +
                        (rule.maxLegSeconds?.let { " · макс. ${it / 60} мин" } ?: " · без лимита"),
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = { onDelete(rule.id) }) { Text("Удалить", color = Danger) }
            }
        }
    }
}

@Composable
fun CorrectionsScreen(
    results: List<ScoredResult>,
    people: List<StartPerson>,
    courses: List<StartCourse>,
    corrections: List<CorrectionEntity>,
    startCp: Int,
    finishCp: Int,
    onAddCp: (Int, String, Int, String?) -> Unit,
    onDeleteCorrection: (Long) -> Unit,
    sportKind: String = SPORT_ORIENT,
    onRemoveCp: (Int?, Int, String) -> Unit = { _, _, _ -> },
    legendCps: List<Int> = emptyList(),
) {
    val rogaine = isRogaine(sportKind)
    var pendingStart by remember { mutableStateOf<Triple<Int, String, Int>?>(null) }
    var startPunchTime by remember { mutableStateOf("") }
    val personal = corrections.filter { row ->
        row.logicalId != null && (
            row.type == "add_cp" ||
                row.type == "assign_course" ||
                (rogaine && row.type == "remove_cp")
            )
    }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp)
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (rogaine) {
            val numbered = results.filter { it.logicalId != null }
            var personId by remember { mutableStateOf<Int?>(null) }
            val selected = numbered.find { it.logicalId == personId }
            Text(
                "Добавить или удалить КП у конкретного участника. Список — КП выбранного формата.",
                color = Muted,
            )
            if (numbered.isEmpty()) {
                Text("Нет считанных участников с номером.", color = Muted)
            } else {
                ChoiceMenu(
                    label = "Участник",
                    options = numbered,
                    current = selected,
                    placeholder = "Выберите участника",
                    optionLabel = { row -> "${row.logicalId} · ${row.name}" },
                    onSelect = { personId = it.logicalId },
                )
                if (selected != null) {
                    val id = selected.logicalId
                    if (id != null) {
                        val formatCps = rogaineFormatCps(selected.course, courses, legendCps, startCp, finishCp)
                        val added = EventStore.rogaineAddedCps(id, corrections)
                        val removedPersonal = corrections.mapNotNull { item ->
                            if (item.type == "remove_cp" && item.logicalId == id) {
                                EventStore.correctionCp(item)
                            } else {
                                null
                            }
                        }.toSet()
                        RogainePersonalCorrectionForm(
                            cps = formatCps,
                            added = added,
                            removed = removedPersonal,
                            onAdd = { cp -> onAddCp(id, selected.course, cp, null) },
                            onRemove = { cp, mode -> onRemoveCp(id, cp, mode) },
                        )
                    }
                }
            }
        } else {
            val removedCps = EventStore.removedCps(corrections)
            val candidates = results.mapNotNull { row ->
                val id = row.logicalId ?: return@mapNotNull null
                val missed = addableCpsFor(row, courses, corrections, removedCps, startCp, finishCp)
                if (missed.isEmpty()) null else Triple(row, id, missed)
            }
            var personId by remember { mutableStateOf<Int?>(null) }
            var addCp by remember { mutableStateOf<Int?>(null) }
            LaunchedEffect(candidates.map { it.second }) {
                if (personId != null && candidates.none { it.second == personId }) {
                    personId = null
                    addCp = null
                }
            }
            val selected = candidates.find { it.second == personId }
            val missed = selected?.third.orEmpty()
            Text(
                "Только участники с невзятыми КП. После выбора появляется список пропущенных пунктов — как в финишном протоколе. Для старта нужно указать время.",
                color = Muted,
            )
            if (candidates.isEmpty()) {
                Text("Нет участников с пропущенными КП.", color = Muted)
            } else {
                ChoiceMenu(
                    label = "Участник",
                    options = candidates,
                    current = selected,
                    placeholder = "Выберите участника",
                    optionLabel = { (row, id, rowMissed) ->
                        val left = rowMissed.sumOf { item -> item.second }
                        "$id · ${row.name} · не хватает $left"
                    },
                    onSelect = {
                        personId = it.second
                        addCp = null
                    },
                )
                if (selected != null) {
                    ChoiceMenu(
                        label = "Невзятые КП",
                        options = missed,
                        current = missed.find { it.first == addCp },
                        placeholder = "Выберите КП",
                        optionLabel = { (cp, count) ->
                            val label = when (cp) {
                                startCp -> "КП $cp старт"
                                finishCp -> "КП $cp финиш"
                                else -> "КП $cp"
                            }
                            if (count > 1) "$label (ещё $count)" else label
                        },
                        onSelect = { addCp = it.first },
                    )
                    Button(
                        enabled = addCp != null,
                        onClick = {
                            val id = personId ?: return@Button
                            val cp = addCp ?: return@Button
                            if (cp == startCp) {
                                pendingStart = Triple(id, selected.first.course, cp)
                                startPunchTime = ""
                            } else {
                                onAddCp(id, selected.first.course, cp, null)
                            }
                            addCp = null
                        },
                    ) { Text("Добавить взятие КП") }
                }
            }
        }
        if (pendingStart != null) {
            val normalized = normalizeStartTime(startPunchTime)
            val timeOk = isCompleteStartTime(startPunchTime) && parseDaySeconds(normalized) != null
            AlertDialog(
                onDismissRequest = { pendingStart = null },
                title = { Text("Время стартового КП") },
                text = {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            "Укажите время отметки старта (КП $startCp).",
                            color = Muted,
                        )
                        OutlinedTextField(
                            value = startPunchTime,
                            onValueChange = { startPunchTime = filterStartTime(it) },
                            singleLine = true,
                            label = { Text("Время старта") },
                            placeholder = { Text("ЧЧ:ММ:СС") },
                            supportingText = { Text("Только цифры, двоеточия подставятся сами") },
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                },
                confirmButton = {
                    TextButton(
                        enabled = timeOk,
                        onClick = {
                            val target = pendingStart ?: return@TextButton
                            pendingStart = null
                            onAddCp(target.first, target.second, target.third, normalized)
                        },
                    ) { Text("Добавить") }
                },
                dismissButton = {
                    TextButton(onClick = { pendingStart = null }) { Text("Отмена") }
                },
            )
        }
        if (personal.isEmpty()) {
            Text("Персональных корректировок нет", color = Muted)
        } else {
            personal.forEach { row ->
                val who = results.find { it.logicalId == row.logicalId }?.name
                    ?: people.find { it.id == row.logicalId }?.name
                    ?: ""
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("№ ${row.logicalId} $who · ${correctionLabel(row, rogaine)}", modifier = Modifier.weight(1f))
                    TextButton(onClick = { onDeleteCorrection(row.id) }) { Text("Отменить") }
                }
            }
        }
    }
}

@Composable
fun PublishScreen(
    settings: EventSettings,
    busy: Boolean,
    showLivePublishToggle: Boolean,
    livePublishHint: String? = null,
    onSave: (EventSettings) -> Unit,
    onTest: (String) -> Unit,
    onGenerateSlug: (EventSettings) -> Unit,
    onPublish: (EventSettings) -> Unit,
    onPickFromSite: (String) -> Unit = {},
) {
    var api by remember(settings.apiBaseUrl) { mutableStateOf(settings.apiBaseUrl) }
    var token by remember(settings.publishToken) { mutableStateOf(settings.publishToken) }
    var slug by remember(settings.slug) { mutableStateOf(settings.slug) }
    var title by remember(settings.title) { mutableStateOf(settings.title) }
    var livePublish by remember(settings.livePublishEnabled) {
        mutableStateOf(settings.livePublishEnabled)
    }
    var confirmClearApi by remember { mutableStateOf(false) }
    fun draft(publish: Boolean = livePublish) = settings.copy(
        apiBaseUrl = api,
        publishToken = token,
        slug = slug,
        title = title,
        livePublishEnabled = publish,
    )
    val apiCheck = checkSiteBaseUrl(api)
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp)
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (showLivePublishToggle) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Checkbox(
                    checked = livePublish,
                    onCheckedChange = { livePublish = it },
                )
                Text(
                    "Публиковать результаты на сайт",
                    modifier = Modifier.weight(1f),
                )
            }
            Text(
                "Если выключено — этот телефон не отправляет live, даже при настроенном токене.",
                color = Muted,
            )
        } else if (!livePublishHint.isNullOrBlank()) {
            Text(livePublishHint, color = Muted)
        }
        Text("Доступ к серверу", style = MaterialTheme.typography.titleMedium)
        OutlinedTextField(
            value = api,
            onValueChange = { api = it },
            singleLine = true,
            isError = apiCheck.error != null,
            label = { Text("Адрес API") },
            supportingText = {
                val message = apiCheck.error
                    ?: apiCheck.host?.let { "Сайт: $it" }
                    ?: "http:// или https://, затем домен или IP"
                Text(
                    message,
                    color = if (apiCheck.error != null) {
                        MaterialTheme.colorScheme.error
                    } else {
                        Muted
                    },
                )
            },
            trailingIcon = if (api.isNotEmpty()) {
                {
                    IconButton(onClick = { confirmClearApi = true }) {
                        Icon(Icons.Filled.Close, contentDescription = "Очистить адрес")
                    }
                }
            } else {
                null
            },
            modifier = Modifier.fillMaxWidth(),
        )
        if (confirmClearApi) {
            AlertDialog(
                onDismissRequest = { confirmClearApi = false },
                title = { Text("Очистить адрес?") },
                text = { Text("Адрес сайта будут стёрт.") },
                confirmButton = {
                    TextButton(
                        onClick = {
                            confirmClearApi = false
                            api = ""
                            onSave(draft())
                        },
                    ) { Text("Очистить") }
                },
                dismissButton = {
                    TextButton(onClick = { confirmClearApi = false }) { Text("Отмена") }
                },
            )
        }
        OutlinedTextField(
            value = token,
            onValueChange = { token = it },
            singleLine = true,
            label = { Text("Токен публикации") },
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth(),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
            OutlinedButton(
                onClick = { onSave(draft()) },
                enabled = !busy && apiCheck.error == null,
                modifier = Modifier.weight(1f),
            ) { Text("Сохранить") }
            OutlinedButton(
                onClick = { onTest(api) },
                enabled = !busy && apiCheck.ok,
                modifier = Modifier.weight(1f),
            ) { Text("Проверить") }
        }
        Text("Этот старт", style = MaterialTheme.typography.titleMedium)
        OutlinedButton(
            onClick = {
                onSave(draft())
                onPickFromSite(api)
            },
            enabled = !busy && apiCheck.ok,
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Взять с сайта") }
        OutlinedTextField(
            value = title,
            onValueChange = { title = it },
            singleLine = true,
            label = { Text("Название") },
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = slug,
            onValueChange = { slug = it },
            singleLine = true,
            label = { Text("Slug") },
            modifier = Modifier.fillMaxWidth(),
        )
        TextButton(
            onClick = { onGenerateSlug(draft()) },
            enabled = !busy,
        ) { Text("Собрать slug из даты и названия") }
        val previewUrl = EventStore.liveViewerUrl(api, slug)
        if (previewUrl != null) {
            LiveLinkRow(
                url = previewUrl,
                shareText = EventStore.liveShareText(draft()) ?: previewUrl,
            )
        } else {
            Text("Ссылка на результаты появится, когда заполнены адрес сайта и slug.", color = Muted)
        }
        val canPublish = !showLivePublishToggle || livePublish
        Button(
            onClick = { onPublish(draft()) },
            enabled = !busy && canPublish && apiCheck.ok,
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Опубликовать") }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun EventSettingsScreen(
    settings: EventSettings,
    busy: Boolean,
    onSave: (EventSettings) -> Unit,
    onIssueMode: (String) -> Unit,
) {
    val rogaine = isRogaine(settings.sportKind)
    val marking = isMarking(settings.sportKind)
    var title by remember(settings.title) { mutableStateOf(settings.title) }
    var punchingSystem by remember(settings.punchingSystem) {
        mutableStateOf(normalizePunchingSystem(settings.punchingSystem))
    }
    var startCp by remember(settings.startCp) { mutableStateOf(settings.startCp.takeIf { it > 0 }?.toString().orEmpty()) }
    var finishCp by remember(settings.finishCp) { mutableStateOf(settings.finishCp.toString()) }
    var minutes by remember(settings.controlMinutes) { mutableStateOf(settings.controlMinutes.toString()) }
    var date by remember(settings.competitionDate) { mutableStateOf(settings.competitionDate) }
    var startMode by remember(settings.startMode) {
        mutableStateOf(if (settings.startMode == "time") "time" else "station")
    }
    var startTime by remember(settings.competitionStartTime) {
        mutableStateOf(displayStartTime(settings.competitionStartTime))
    }
    var issueMode by remember(settings.issueMode) {
        mutableStateOf(if (settings.issueMode == ISSUE_MODE_FROST) ISSUE_MODE_FROST else ISSUE_MODE_NORMAL)
    }
    var penalty by remember(settings.penaltyPerMinute) { mutableStateOf(settings.penaltyPerMinute.toString()) }
    var dq by remember(settings.dqMinutes) { mutableStateOf(settings.dqMinutes.toString()) }
    var penaltyChoices by remember(settings.cpPenaltyMinutes) {
        mutableStateOf(settings.cpPenaltyMinutes.toSet())
    }
    var penaltyCustom by remember { mutableStateOf("") }
    val keyboard = LocalSoftwareKeyboardController.current
    fun addCustomPenalty() {
        val n = penaltyCustom.toIntOrNull() ?: return
        if (!isValidCpPenaltyMinutes(n)) return
        penaltyChoices = penaltyChoices + n
        penaltyCustom = ""
        keyboard?.hide()
    }
    val extraPenalties = penaltyChoices.filter { it !in CP_PENALTY_PRESETS }.sorted()
    val timeStart = startMode == "time"
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp)
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            when {
                rogaine -> "Вид: рогейн. Сменить вид можно только через «Новый старт»."
                marking -> "Вид: маркировка. Штрафные минуты на КП. Сменить вид можно только через «Новый старт»."
                else -> "Вид: ориентирование. Параметры расчёта совпадают с десктопом."
            },
            color = Muted,
        )
        if (marking) {
            Text("Штрафные минуты", style = MaterialTheme.typography.labelLarge)
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                CP_PENALTY_PRESETS.forEach { min ->
                    FilterChip(
                        selected = min in penaltyChoices,
                        onClick = {
                            penaltyChoices = if (min in penaltyChoices) penaltyChoices - min else penaltyChoices + min
                        },
                        label = { Text("$min") },
                    )
                }
                extraPenalties.forEach { min ->
                    FilterChip(
                        selected = true,
                        onClick = { penaltyChoices = penaltyChoices - min },
                        label = { Text("$min") },
                    )
                }
            }
            OutlinedTextField(
                value = penaltyCustom,
                onValueChange = { penaltyCustom = it.filter { ch -> ch.isDigit() }.take(2) },
                singleLine = true,
                label = { Text("Другие минуты") },
                keyboardOptions = KeyboardOptions(
                    keyboardType = KeyboardType.Number,
                    imeAction = ImeAction.Done,
                ),
                keyboardActions = KeyboardActions(onDone = { addCustomPenalty() }),
                trailingIcon = {
                    IconButton(
                        onClick = { addCustomPenalty() },
                        enabled = penaltyCustom.toIntOrNull()?.let { isValidCpPenaltyMinutes(it) } == true,
                    ) {
                        Icon(Icons.Filled.Add, contentDescription = "Добавить")
                    }
                },
                modifier = Modifier.fillMaxWidth(),
            )
            Text(
                "1, 2 и 3 — кнопками. Другое число — в поле, затем готово. Судья ставит эти минуты на КП дистанции, кроме старта и финиша. Пустой список — без штрафов.",
                color = Muted,
            )
        }
        Text("Выдача чипа", style = MaterialTheme.typography.labelLarge)
        IssueModeRow(
            selected = issueMode,
            onSelect = { mode ->
                issueMode = mode
                onIssueMode(mode)
            },
        )
        Text(
            if (issueMode == ISSUE_MODE_FROST) {
                "Морозная: кнопки номера и список участников. Фамилия — кнопкой «Найти». Включается сразу на этом телефоне."
            } else {
                "Обычная: номер и фамилия с клавиатуры, как сейчас."
            },
            color = Muted,
        )
        OutlinedTextField(
            value = title,
            onValueChange = { title = it },
            singleLine = true,
            label = { Text("Название старта") },
            modifier = Modifier.fillMaxWidth(),
        )
        Text("Система отметки", style = MaterialTheme.typography.labelLarge)
        PunchingSystemRow(
            selected = punchingSystem,
            onSelect = { next ->
                val swapped = stationsAfterSystemChange(
                    punchingSystem,
                    next,
                    startCp.toIntOrNull() ?: 0,
                    finishCp.toIntOrNull() ?: 0,
                )
                punchingSystem = normalizePunchingSystem(next)
                startCp = swapped.first.takeIf { it > 0 }?.toString().orEmpty()
                finishCp = swapped.second.toString()
            },
        )
        Text(
            if (punchingSystem == PUNCH_SPORTIDUINO) {
                "Sportiduino: заводские номера — старт 240, финиш 245. Номер чипа в протоколе можно задать отдельно."
            } else {
                "SFR: заводские номера — старт 241, финиш 240. Номер чипа совпадает со стартовым номером."
            },
            color = Muted,
        )
        if (rogaine) {
            Text("Тип старта", style = MaterialTheme.typography.labelLarge)
            StartModeRow(
                selected = startMode,
                onSelect = { startMode = it },
            )
        }
        OutlinedTextField(
            value = startCp,
            onValueChange = { startCp = it.filter { ch -> ch.isDigit() }.take(3) },
            singleLine = true,
            label = {
                Text(
                    when {
                        !rogaine || !timeStart -> "Стартовая станция (КП) *"
                        else -> "Стартовая станция (КП)"
                    },
                )
            },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = date,
            onValueChange = { date = it },
            singleLine = true,
            label = { Text(if (rogaine && timeStart) "Дата соревнования * (ГГГГ-ММ-ДД)" else "Дата соревнования (ГГГГ-ММ-ДД)") },
            modifier = Modifier.fillMaxWidth(),
        )
        if (rogaine) {
            OutlinedTextField(
                value = startTime,
                onValueChange = { startTime = filterStartTime(it) },
                singleLine = true,
                label = { Text(if (timeStart) "Стартовое время * (ЧЧ:ММ:СС)" else "Стартовое время (ЧЧ:ММ:СС)") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        OutlinedTextField(
            value = minutes,
            onValueChange = { minutes = it.filter { ch -> ch.isDigit() }.take(4) },
            singleLine = true,
            label = { Text(if (rogaine) "Контроль, мин" else "Контрольное время, мин") },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.fillMaxWidth(),
        )
        if (rogaine) {
            OutlinedTextField(
                value = penalty,
                onValueChange = { penalty = it.filter { ch -> ch.isDigit() }.take(3) },
                singleLine = true,
                label = { Text("Штраф, очков за минуту") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = dq,
                onValueChange = { dq = it.filter { ch -> ch.isDigit() }.take(4) },
                singleLine = true,
                label = { Text("DQ после, мин сверх контроля") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        OutlinedTextField(
            value = finishCp,
            onValueChange = { finishCp = it.filter { ch -> ch.isDigit() }.take(3) },
            singleLine = true,
            label = { Text("КП финиша") },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.fillMaxWidth(),
        )
        Text(
            if (rogaine) {
                if (timeStart) {
                    "По времени: отсчёт от даты и стартового времени. КП до стартовой станции, если она указана, не считаются."
                } else {
                    "По станции: время с первой отметки стартовой станции. КП до неё не считаются."
                }
            } else {
                "Время считается от первой отметки старта до последней отметки финиша."
            },
            color = Muted,
        )
        Button(
            enabled = !busy,
            onClick = {
                onSave(
                    settings.copy(
                        title = title.trim(),
                        punchingSystem = punchingSystem,
                        startCp = startCp.toIntOrNull()
                            ?: if (rogaine && timeStart) 0 else defaultStartCp(punchingSystem),
                        finishCp = finishCp.toIntOrNull() ?: defaultFinishCp(punchingSystem),
                        controlMinutes = minutes.toIntOrNull()?.coerceAtLeast(1) ?: 120,
                        penaltyPerMinute = penalty.toIntOrNull()?.coerceAtLeast(0) ?: 1,
                        dqMinutes = dq.toIntOrNull()?.coerceAtLeast(0) ?: 15,
                        startMode = if (rogaine && timeStart) "time" else "station",
                        competitionStartTime = normalizeStartTime(startTime),
                        competitionDate = date.trim(),
                        issueMode = if (issueMode == ISSUE_MODE_FROST) ISSUE_MODE_FROST else ISSUE_MODE_NORMAL,
                        cpPenaltyMinutes = if (marking) penaltyChoices.sorted() else emptyList(),
                    ),
                )
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Сохранить") }
    }
}

@Composable
private fun PunchingSystemRow(
    selected: String,
    onSelect: (String) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { onSelect(PUNCH_SFR) },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RadioButton(selected = selected != PUNCH_SPORTIDUINO, onClick = { onSelect(PUNCH_SFR) })
            Text("SFR")
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { onSelect(PUNCH_SPORTIDUINO) },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RadioButton(selected = selected == PUNCH_SPORTIDUINO, onClick = { onSelect(PUNCH_SPORTIDUINO) })
            Text("Sportiduino")
        }
    }
}

@Composable
private fun IssueModeRow(
    selected: String,
    onSelect: (String) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { onSelect(ISSUE_MODE_NORMAL) },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RadioButton(selected = selected != ISSUE_MODE_FROST, onClick = { onSelect(ISSUE_MODE_NORMAL) })
            Text("Обычная")
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { onSelect(ISSUE_MODE_FROST) },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RadioButton(selected = selected == ISSUE_MODE_FROST, onClick = { onSelect(ISSUE_MODE_FROST) })
            Text("Морозная")
        }
    }
}

@Composable
private fun StartModeRow(
    selected: String,
    onSelect: (String) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { onSelect("station") },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RadioButton(selected = selected != "time", onClick = { onSelect("station") })
            Text("Старт по станции")
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { onSelect("time") },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RadioButton(selected = selected == "time", onClick = { onSelect("time") })
            Text("Старт по времени")
        }
    }
}

private fun displayStartTime(raw: String): String = raw.trim()

/** Маска ЧЧ:ММ:СС: двоеточия подставляются сами, вводятся только цифры. */
private fun filterStartTime(raw: String): String {
    val digits = raw.filter { it.isDigit() }.take(6)
    return buildString {
        digits.forEachIndexed { index, ch ->
            if (index == 2 || index == 4) append(':')
            append(ch)
        }
    }
}

private fun isCompleteStartTime(raw: String): Boolean =
    raw.filter { it.isDigit() }.length == 6

private fun normalizeStartTime(raw: String): String {
    val digits = raw.filter { it.isDigit() }
    if (digits.isEmpty()) return ""
    val full = digits.padEnd(6, '0').take(6)
    val hour = full.substring(0, 2).toIntOrNull() ?: return ""
    val minute = full.substring(2, 4).toIntOrNull() ?: return ""
    val second = full.substring(4, 6).toIntOrNull() ?: return ""
    if (hour !in 0..23 || minute !in 0..59 || second !in 0..59) return ""
    return "%02d:%02d:%02d".format(hour, minute, second)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun StatusFilterMenu(
    selected: Set<ProtocolRunStatus>,
    onSelected: (Set<ProtocolRunStatus>) -> Unit,
    modifier: Modifier = Modifier,
) {
    var expanded by remember { mutableStateOf(false) }
    val label = when {
        selected.isEmpty() -> "Все"
        selected.size == 1 -> selected.first().label
        else -> ProtocolRunStatus.entries.filter { it in selected }.joinToString(", ") { it.label }
    }
    ExposedDropdownMenuBox(
        expanded = expanded,
        onExpandedChange = { expanded = it },
        modifier = modifier
            .wrapContentHeight()
            .heightIn(max = 72.dp),
    ) {
        OutlinedTextField(
            value = label,
            onValueChange = {},
            readOnly = true,
            singleLine = true,
            label = { Text("Статус") },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded) },
            modifier = Modifier
                .menuAnchor(MenuAnchorType.PrimaryNotEditable)
                .fillMaxWidth(),
        )
        ExposedDropdownMenu(
            expanded = expanded,
            onDismissRequest = { expanded = false },
            containerColor = CardWhite,
            tonalElevation = 0.dp,
        ) {
            DropdownMenuItem(
                text = { Text("Все") },
                leadingIcon = {
                    Checkbox(
                        checked = selected.isEmpty(),
                        onCheckedChange = null,
                    )
                },
                onClick = { onSelected(emptySet()) },
            )
            ProtocolRunStatus.entries.forEach { status ->
                val checked = status in selected
                DropdownMenuItem(
                    text = {
                        Text(status.label, color = protocolStatusColor(status))
                    },
                    leadingIcon = {
                        Checkbox(
                            checked = checked,
                            onCheckedChange = null,
                        )
                    },
                    onClick = {
                        val next = if (checked) selected - status else selected + status
                        onSelected(
                            if (next.size == ProtocolRunStatus.entries.size) emptySet() else next,
                        )
                    },
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun <T> ChoiceMenu(
    label: String,
    options: List<T>,
    current: T?,
    placeholder: String,
    enabled: Boolean = true,
    optionLabel: (T) -> String,
    onSelect: (T) -> Unit,
) {
    var expanded by remember { mutableStateOf(false) }
    val open = expanded && enabled && options.isNotEmpty()
    ExposedDropdownMenuBox(
        expanded = open,
        onExpandedChange = { if (enabled && options.isNotEmpty()) expanded = it },
    ) {
        OutlinedTextField(
            value = current?.let(optionLabel).orEmpty(),
            onValueChange = {},
            readOnly = true,
            enabled = enabled && options.isNotEmpty(),
            singleLine = true,
            label = { Text(label) },
            placeholder = { Text(placeholder) },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(open) },
            modifier = Modifier
                .menuAnchor(MenuAnchorType.PrimaryNotEditable, enabled && options.isNotEmpty())
                .fillMaxWidth(),
        )
        ExposedDropdownMenu(
            expanded = open,
            onDismissRequest = { expanded = false },
        ) {
            options.forEach { option ->
                DropdownMenuItem(
                    text = { Text(optionLabel(option)) },
                    onClick = {
                        onSelect(option)
                        expanded = false
                    },
                )
            }
        }
    }
}

private fun addableCpsFor(
    row: ScoredResult,
    courses: List<StartCourse>,
    corrections: List<CorrectionEntity>,
    removedCps: Set<Int>,
    startCp: Int,
    finishCp: Int,
): List<Pair<Int, Int>> {
    val id = row.logicalId ?: return emptyList()
    val course = courses.find { it.name.equals(row.course, true) }
    val (required, randomOrder) = filterCourseWithOrder(
        course?.controls.orEmpty(),
        course?.randomOrder.orEmpty(),
        removedCps,
    )
    val addCounts = EventStore.addCpCounts(id, row.course, corrections)
    val addTimes = EventStore.addCpTimes(id, row.course, corrections)
    val base = marksWithAddedStart(row.punches, startCp, addCounts, addTimes)
    val window = orientPunchWindow(base, startCp, finishCp)
    val expanded = applyAddedCps(
        window,
        required,
        addCounts,
        startCp,
        finishCp,
        addTimes,
        randomOrder,
    )
    val fromCourse = addableCourseCps(
        courseProgress(expanded.map { it.cp }, required, randomOrder = randomOrder),
    )
    val startMissing = startCp > 0 &&
        row.punches.none { it.cp == startCp } &&
        (addCounts[startCp] ?: 0) == 0
    return if (startMissing) {
        listOf(startCp to 1) + fromCourse.filter { it.first != startCp }
    } else {
        fromCourse
    }
}

@Composable
fun CourseChoice(
    label: String,
    options: List<String>,
    current: String,
    onSelect: (String) -> Unit,
) {
    Text(label, color = Muted, style = MaterialTheme.typography.labelSmall)
    ChipRow(options, current, onSelect)
}

@Composable
internal fun ChipRow(
    options: List<String>,
    current: String,
    onSelect: (String) -> Unit,
) {
    androidx.compose.foundation.lazy.LazyRow(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        items(options.size) { index ->
            val name = options[index]
            FilterChip(
                selected = name.equals(current, ignoreCase = true),
                onClick = { onSelect(name) },
                label = { Text(name) },
            )
        }
    }
}

private fun statusLabel(status: String): String = when (status) {
    STATUS_OK -> "OK"
    STATUS_DQ -> "дискв."
    STATUS_DNS -> "не стартовал"
    STATUS_DNF -> "не финишировал"
    STATUS_ERR -> "ошибка"
    else -> status
}

private fun statusShort(status: String): String = when (status) {
    STATUS_OK -> "OK"
    STATUS_DQ -> "дискв."
    STATUS_DNS -> "н/с"
    STATUS_DNF -> "н/ф"
    STATUS_ERR -> "ошибка"
    else -> status
}

private fun statusColor(status: String): Color = when (status) {
    STATUS_OK -> OkGreen
    STATUS_DQ, STATUS_ERR -> Danger
    STATUS_DNS, STATUS_DNF -> Muted
    else -> Warn
}

private fun formatCp(cp: Int, settings: EventSettings): String = when (cp) {
    settings.startCp -> "$cp старт"
    settings.finishCp -> "$cp финиш"
    else -> cp.toString()
}

private fun assignCourseMatchesFinish(row: CorrectionEntity, queueId: String): Boolean {
    if (row.type != "assign_course") return false
    val bound = runCatching { org.json.JSONObject(row.payloadJson).optString("queue_id").trim() }.getOrDefault("")
    return bound.isEmpty() || bound == queueId
}

internal fun correctionLabel(row: CorrectionEntity, rogaine: Boolean = false): String = when (row.type) {
    COPY_PUNCHES -> "отметки с № ${EventStore.copiedFromLogicalId(row.logicalId, listOf(row)) ?: "—"}"
    DID_NOT_FINISH -> "не финишировал"
    CP_PENALTY -> {
        val cp = EventStore.correctionCp(row) ?: "—"
        val minutes = EventStore.correctionMinutes(row) ?: 0
        "штраф КП $cp +$minutes мин"
    }
    "add_cp" -> {
        val cp = EventStore.correctionCp(row) ?: "—"
        val time = EventStore.correctionTime(row)
        if (time.isNotBlank()) "добавлен КП $cp ($time)" else "добавлен КП $cp"
    }
    "assign_course" -> "дистанция «${EventStore.correctionCourse(row)}»"
    "remove_cp" -> {
        val cp = EventStore.correctionCp(row) ?: "—"
        if (!rogaine) {
            "снят КП $cp"
        } else {
            val mode = if (EventStore.correctionRemoveMode(row) == ROGAINE_REMOVE_POINTS) {
                "только очки"
            } else {
                "очки и перегоны"
            }
            "удалён КП $cp ($mode)"
        }
    }
    else -> row.type
}

@Composable
private fun RogaineRemoveModeChoice(
    mode: String,
    onMode: (String) -> Unit,
) {
    Text("Действие", color = Muted, style = MaterialTheme.typography.labelSmall)
    ChipRow(
        options = listOf("Удалить перегоны", "Удалить только очки"),
        current = if (mode == ROGAINE_REMOVE_POINTS) "Удалить только очки" else "Удалить перегоны",
    ) { label ->
        onMode(if (label == "Удалить только очки") ROGAINE_REMOVE_POINTS else ROGAINE_REMOVE_LEGS)
    }
}

@Composable
private fun RogainePersonalCorrectionForm(
    cps: List<Int>,
    added: Set<Int>,
    removed: Set<Int>,
    onAdd: (Int) -> Unit,
    onRemove: (Int, String) -> Unit,
) {
    val addable = cps.filter { it !in added }
    val removable = cps.filter { it !in removed }
    var addCp by remember { mutableStateOf<Int?>(null) }
    var removeCp by remember { mutableStateOf<Int?>(null) }
    var removeMode by remember { mutableStateOf(ROGAINE_REMOVE_LEGS) }
    LaunchedEffect(addable) {
        if (addCp != null && addCp !in addable) addCp = null
    }
    LaunchedEffect(removable) {
        if (removeCp != null && removeCp !in removable) removeCp = null
    }
    if (cps.isEmpty()) {
        Text("Нет КП формата. Загрузите легенду КП.", color = Danger, style = MaterialTheme.typography.bodySmall)
        return
    }
    ChoiceMenu(
        label = "Добавить КП",
        options = addable,
        current = addCp,
        placeholder = if (addable.isEmpty()) "Все КП уже добавлены" else "Выберите КП",
        enabled = addable.isNotEmpty(),
        optionLabel = { "КП $it" },
        onSelect = { addCp = it },
    )
    Button(
        enabled = addCp != null,
        onClick = {
            val cp = addCp ?: return@Button
            onAdd(cp)
            addCp = null
        },
    ) { Text("Добавить") }
    ChoiceMenu(
        label = "Удалить КП",
        options = removable,
        current = removeCp,
        placeholder = if (removable.isEmpty()) "Все КП уже сняты" else "Выберите КП",
        enabled = removable.isNotEmpty(),
        optionLabel = { "КП $it" },
        onSelect = { removeCp = it },
    )
    RogaineRemoveModeChoice(mode = removeMode, onMode = { removeMode = it })
    Button(
        enabled = removeCp != null,
        onClick = {
            val cp = removeCp ?: return@Button
            onRemove(cp, removeMode)
            removeCp = null
        },
    ) { Text("Удалить") }
}

private fun rogaineFormatCps(
    formatName: String,
    courses: List<StartCourse>,
    legendCps: List<Int>,
    startCp: Int,
    finishCp: Int,
): List<Int> {
    val fromFormat = courses.find { it.name.equals(formatName, true) }?.controls.orEmpty()
    val source = fromFormat.ifEmpty { legendCps }
    return source.filter { cp ->
        cp > 0 && cp != startCp && cp != finishCp && cp != CP_CLEAR
    }.distinct().sorted()
}
