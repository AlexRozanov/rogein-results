package ru.rogein.chip.queue

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import org.json.JSONArray
import org.json.JSONObject
import ru.rogein.chip.parse.AwardCategory
import ru.rogein.chip.parse.AwardGroupCsvRow
import ru.rogein.chip.parse.AwardPerson
import ru.rogein.chip.parse.CP_FINISH
import ru.rogein.chip.parse.CP_START
import ru.rogein.chip.parse.EventPackAwardGroupFile
import ru.rogein.chip.parse.EventPackFile
import ru.rogein.chip.parse.EventPackFormatFile
import ru.rogein.chip.parse.EventPackLegendFile
import ru.rogein.chip.parse.FormatCsvRow
import ru.rogein.chip.parse.LegendCsvRow
import ru.rogein.chip.parse.CP_PENALTY
import ru.rogein.chip.parse.isValidCpPenaltyMinutes
import ru.rogein.chip.parse.SPORT_ORIENT
import ru.rogein.chip.parse.ChipCellLog
import ru.rogein.chip.parse.formatCpPenaltyMinutes
import ru.rogein.chip.parse.isMarking
import ru.rogein.chip.parse.isRogaine
import ru.rogein.chip.parse.normalizeSportKind
import ru.rogein.chip.parse.PUNCH_SFR
import ru.rogein.chip.parse.defaultFinishCp
import ru.rogein.chip.parse.defaultStartCp
import ru.rogein.chip.parse.normalizePunchingSystem
import ru.rogein.chip.parse.parseCpPenaltyMinutes
import ru.rogein.chip.parse.resultSeconds
import ru.rogein.chip.parse.sameCoursePack
import ru.rogein.chip.parse.parseEventPackJson
import java.io.File
import ru.rogein.chip.parse.OrientCalc
import ru.rogein.chip.parse.OrientExclusion
import ru.rogein.chip.parse.OrientMark
import ru.rogein.chip.parse.OrientSettings
import ru.rogein.chip.parse.RogaineCpTypeRule
import ru.rogein.chip.parse.RogaineFormatOverride
import ru.rogein.chip.parse.RogaineSettings
import ru.rogein.chip.parse.STATUS_OK
import ru.rogein.chip.parse.applyRogaineFormat
import ru.rogein.chip.parse.assignPlaces
import ru.rogein.chip.parse.assignRogaineTeamPlaces
import ru.rogein.chip.parse.applyAddedCps
import ru.rogein.chip.parse.calculateOrientResult
import ru.rogein.chip.parse.COPY_PUNCHES
import ru.rogein.chip.parse.DID_NOT_FINISH
import ru.rogein.chip.parse.ROGAINE_REMOVE_LEGS
import ru.rogein.chip.parse.ROGAINE_REMOVE_POINTS
import ru.rogein.chip.parse.STATUS_DNF
import ru.rogein.chip.parse.calculateRogaineResult
import ru.rogein.chip.parse.AssignCourseCorrection
import ru.rogein.chip.parse.FinishQueueRef
import ru.rogein.chip.parse.courseKey
import ru.rogein.chip.parse.effectiveAssignedCourse
import ru.rogein.chip.parse.numberConflictIds
import ru.rogein.chip.parse.filterCourseCps
import ru.rogein.chip.parse.filterCourseWithOrder
import ru.rogein.chip.parse.marksWithAddedStart
import ru.rogein.chip.parse.publishLegMeters
import ru.rogein.chip.parse.resolveMapMetersPerUnit
import ru.rogein.chip.parse.orientCourseLegs
import ru.rogein.chip.parse.orientPunchWindow
import ru.rogein.chip.parse.personAwardAge
import ru.rogein.chip.parse.personAwardCategories
import ru.rogein.chip.parse.protocolStatusRank
import ru.rogein.chip.parse.storedBirthDate
import ru.rogein.chip.field.FieldJournal
import ru.rogein.chip.field.FieldNetPrefer
import ru.rogein.chip.field.FieldNetworkPaths
import ru.rogein.chip.parse.field.correctionIdFromLocalPayload
import ru.rogein.chip.parse.field.newCorrectionId
import ru.rogein.chip.parse.parseDaySeconds
import ru.rogein.chip.startlist.StartCourse
import ru.rogein.chip.startlist.StartPerson
import java.io.BufferedReader
import java.io.InputStreamReader
import java.net.HttpURLConnection
import java.net.URL
import java.time.LocalDate
import java.util.Locale
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.abs
import kotlin.math.hypot

/** Как набирать участника на вкладке «Выдача». Хранится на этом телефоне и в обмен не уходит. */
const val ISSUE_MODE_NORMAL = "normal"
const val ISSUE_MODE_FROST = "frost"

data class EventSettings(
    val startCp: Int = CP_START,
    val finishCp: Int = CP_FINISH,
    val controlMinutes: Int = 120,
    val penaltyPerMinute: Int = 1,
    val dqMinutes: Int = 15,
    val startMode: String = "station",
    val competitionStartTime: String = "",
    val competitionDate: String = LocalDate.now().toString(),
    val apiBaseUrl: String = "",
    val publishToken: String = "",
    val slug: String = "",
    val title: String = "",
    val liveNote: String = "",
    val livePending: Boolean = false,
    /** Этот телефон шлёт live на сайт (если обмен LAN — только хост видит и учитывает флаг). */
    val livePublishEnabled: Boolean = true,
    val sportKind: String = SPORT_ORIENT,
    /** [ISSUE_MODE_NORMAL] или [ISSUE_MODE_FROST]. */
    val issueMode: String = ISSUE_MODE_NORMAL,
    val metersPerPixel: Double? = null,
    /** Знаменатель масштаба карты из IOF (1:4000 → 4000), для MapPosition в мм. */
    val mapScaleDenominator: Int? = null,
    val mapWidth: Int? = null,
    val mapHeight: Int? = null,
    val mapPointsJson: String = "",
    val formatSettingsJson: String = "",
    val legendsJson: String = "",
    val awardGroupsJson: String = "",
    val cpPenaltyMinutes: List<Int> = emptyList(),
    val punchingSystem: String = PUNCH_SFR,
)

data class EventPackDownload(
    val pack: EventPackFile,
    val mapBytes: ByteArray?,
    val mapFileName: String,
)

data class UpcomingSiteStart(
    val slug: String,
    val title: String,
    val competitionDate: String?,
    val sportKind: String,
    val summary: String = "",
)

data class AwardGroupView(
    val name: String,
    val genderMode: String,
    val minAge: Int?,
    val maxAge: Int? = null,
    val formatNames: List<String>,
)

data class LegendView(
    val cp: Int,
    val name: String,
    val type: String,
    val mapX: Double? = null,
    val mapY: Double? = null,
)

data class ScoredResult(
    val queueId: String,
    val logicalId: Int?,
    val name: String,
    val course: String,
    val uid: String,
    val punches: List<OrientMark>,
    val calc: OrientCalc,
    val place: Int?,
    val chipHint: String? = null,
    val teamId: Int = 0,
    val numberConflict: Boolean = false,
)

data class ResultGroup(
    val key: String,
    val name: String,
    val rows: List<ScoredResult>,
)

class EventStore(
    private val filesDir: File,
    private val eventDao: EventDao,
    private val fieldJournal: FieldJournal? = null,
) {
    /** После очистки журнала из‑за смены slug (сбросить lastPostedSeq и т.п.). */
    var onFieldJournalCleared: (() -> Unit)? = null
    private val liveSending = AtomicBoolean(false)
    val settings: Flow<EventSettings> = eventDao.observeSettings().map { it.toSettings() }
    val corrections: Flow<List<CorrectionEntity>> = eventDao.observeCorrections()
    val exclusions: Flow<List<ExclusionEntity>> = eventDao.observeExclusions()

    suspend fun settingsNow(): EventSettings = eventDao.listSettings().toSettings()

    suspend fun correctionsNow(): List<CorrectionEntity> = eventDao.listCorrections()

    suspend fun exclusionsNow(): List<ExclusionEntity> = eventDao.listExclusions()

    suspend fun saveSettings(next: EventSettings) {
        val prev = settingsNow()
        val prevSlug = prev.slug.trim()
        val nextSlug = next.slug.trim()
        eventDao.upsertSetting(SettingEntity("punching_system", normalizePunchingSystem(next.punchingSystem)))
        eventDao.upsertSetting(SettingEntity("start_cp", next.startCp.toString()))
        eventDao.upsertSetting(SettingEntity("finish_cp", next.finishCp.toString()))
        eventDao.upsertSetting(SettingEntity("control_minutes", next.controlMinutes.toString()))
        eventDao.upsertSetting(SettingEntity("penalty_per_minute", next.penaltyPerMinute.toString()))
        eventDao.upsertSetting(SettingEntity("dq_minutes", next.dqMinutes.toString()))
        eventDao.upsertSetting(SettingEntity("start_mode", next.startMode.trim().ifBlank { "station" }))
        eventDao.upsertSetting(SettingEntity("competition_start_time", next.competitionStartTime.trim()))
        eventDao.upsertSetting(SettingEntity("competition_date", next.competitionDate.trim()))
        eventDao.upsertSetting(SettingEntity("api_base_url", next.apiBaseUrl.trim()))
        eventDao.upsertSetting(SettingEntity("publish_token", next.publishToken.trim()))
        eventDao.upsertSetting(SettingEntity("slug", nextSlug))
        eventDao.upsertSetting(SettingEntity("title", next.title.trim()))
        eventDao.upsertSetting(
            SettingEntity("live_publish", if (next.livePublishEnabled) "1" else "0"),
        )
        eventDao.upsertSetting(SettingEntity("sport_kind", normalizeSportKind(next.sportKind)))
        eventDao.upsertSetting(
            SettingEntity("cp_penalty_minutes", formatCpPenaltyMinutes(next.cpPenaltyMinutes)),
        )
        eventDao.upsertSetting(
            SettingEntity(
                "issue_mode",
                if (next.issueMode == ISSUE_MODE_FROST) ISSUE_MODE_FROST else ISSUE_MODE_NORMAL,
            ),
        )
        eventDao.upsertSetting(SettingEntity("meters_per_pixel", next.metersPerPixel?.toString().orEmpty()))
        eventDao.upsertSetting(
            SettingEntity("map_scale_denominator", next.mapScaleDenominator?.toString().orEmpty()),
        )
        eventDao.upsertSetting(SettingEntity("map_image_width", next.mapWidth?.toString().orEmpty()))
        eventDao.upsertSetting(SettingEntity("map_image_height", next.mapHeight?.toString().orEmpty()))
        // Смена slug без очистки журнала → POST ops со старым event_slug на новый путь → HTTP 400.
        if (prevSlug.isNotEmpty() && nextSlug.isNotEmpty() &&
            !prevSlug.equals(nextSlug, ignoreCase = true)
        ) {
            fieldJournal?.clearAll()
            onFieldJournalCleared?.invoke()
        }
        rememberEventConfigIfChanged(prev, next)
    }

    /** Дописать MapPosition/Scale из IOF, не затирая уже заданные координаты легенды. */
    suspend fun applyIofMapGeometry(
        mapScaleDenominator: Int?,
        controlPositionsMm: Map<Int, Pair<Double, Double>>,
    ) {
        if (mapScaleDenominator == null && controlPositionsMm.isEmpty()) return
        val current = settingsNow()
        if (mapScaleDenominator != null && mapScaleDenominator > 0 && current.mapScaleDenominator == null) {
            eventDao.upsertSetting(SettingEntity("map_scale_denominator", mapScaleDenominator.toString()))
        }
        if (controlPositionsMm.isEmpty()) return
        // мм IOF нельзя класть в легенду, если уже есть растровая карта (там 0…1 / пиксели).
        if (current.metersPerPixel != null && current.metersPerPixel > 0) return
        if ((current.mapWidth ?: 0) > 0) return
        val array = try {
            JSONArray(current.legendsJson.ifBlank { "[]" })
        } catch (_: Exception) {
            JSONArray()
        }
        val byCp = LinkedHashMap<Int, JSONObject>()
        for (i in 0 until array.length()) {
            val item = array.optJSONObject(i) ?: continue
            val cp = item.optInt("cp", 0).takeIf { it > 0 }
                ?: item.optInt("cpNumber", 0).takeIf { it > 0 }
                ?: continue
            byCp[cp] = item
        }
        var changed = false
        for ((cp, pos) in controlPositionsMm) {
            val existing = byCp[cp]
            if (existing != null) {
                val hasX = existing.has("mapX") && !existing.isNull("mapX")
                val hasY = existing.has("mapY") && !existing.isNull("mapY")
                if (hasX && hasY) continue
                existing.put("mapX", pos.first)
                existing.put("mapY", pos.second)
                changed = true
            } else {
                byCp[cp] = JSONObject()
                    .put("cp", cp)
                    .put("name", "")
                    .put("type", "")
                    .put("mapX", pos.first)
                    .put("mapY", pos.second)
                changed = true
            }
        }
        if (!changed) return
        val out = JSONArray()
        for (item in byCp.values) out.put(item)
        eventDao.upsertSetting(SettingEntity("cp_legends", out.toString()))
    }

    fun saveChipLog(text: String, logicalId: Int?, uid: String): File {
        val dir = File(filesDir, "chip-logs").apply { mkdirs() }
        val stamp = java.time.LocalDateTime.now()
            .format(java.time.format.DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss"))
        val who = logicalId?.toString()
            ?: uid.replace(":", "").ifBlank { "chip" }
        val file = File(dir, "chip-log-$who-$stamp.txt")
        file.writeText(text)
        val files = dir.listFiles()?.sortedBy { it.lastModified() }.orEmpty()
        if (files.size > 30) {
            files.take(files.size - 30).forEach { it.delete() }
        }
        return file
    }

    suspend fun addRemovedCp(cp: Int) {
        val exists = eventDao.listCorrections().any {
            it.type == "remove_cp" && it.logicalId == null && payloadInt(it.payloadJson, "cp_number") == cp
        }
        if (exists) return
        val correctionId = newCorrectionId()
        val payload = JSONObject()
            .put("correction_id", correctionId)
            .put("cp_number", cp)
            .put("remove_mode", "from_course")
            .toString()
        eventDao.insertCorrection(
            CorrectionEntity(
                type = "remove_cp",
                logicalId = null,
                courseName = "",
                payloadJson = payload,
            ),
        )
        rememberRemoveCp(correctionId, null, cp, "from_course")
    }

    suspend fun addMissingCp(logicalId: Int, courseName: String, cp: Int, time: String? = null) {
        val correctionId = newCorrectionId()
        val payload = JSONObject().put("correction_id", correctionId).put("cp_number", cp)
        val normalized = time?.trim().orEmpty()
        if (normalized.isNotEmpty()) {
            if (parseDaySeconds(normalized) == null) {
                error("Время отметки: ЧЧ:ММ:СС")
            }
            payload.put("time", normalized)
        } else if (cp == settingsNow().startCp) {
            error("Для стартового КП укажите время отметки")
        }
        eventDao.insertCorrection(
            CorrectionEntity(
                type = "add_cp",
                logicalId = logicalId,
                courseName = courseName,
                payloadJson = payload.toString(),
            ),
        )
        rememberAddCp(correctionId, logicalId, cp, courseName, normalized)
    }

    suspend fun addRogainePersonalCp(logicalId: Int, cp: Int) {
        if (cp <= 0) error("Укажите номер КП")
        val exists = eventDao.listCorrections().any {
            it.type == "add_cp" && it.logicalId == logicalId && payloadInt(it.payloadJson, "cp_number") == cp
        }
        if (exists) error("Для № $logicalId корректировка добавления КП $cp уже есть")
        val correctionId = newCorrectionId()
        eventDao.insertCorrection(
            CorrectionEntity(
                type = "add_cp",
                logicalId = logicalId,
                courseName = "",
                payloadJson = JSONObject().put("correction_id", correctionId).put("cp_number", cp).toString(),
            ),
        )
        rememberAddCp(correctionId, logicalId, cp, "", "")
    }

    suspend fun addRogaineRemoveCp(logicalId: Int?, cp: Int, removeMode: String) {
        if (cp <= 0) error("Укажите номер КП")
        val mode = if (removeMode == ROGAINE_REMOVE_POINTS) ROGAINE_REMOVE_POINTS else ROGAINE_REMOVE_LEGS
        val exists = eventDao.listCorrections().any {
            it.type == "remove_cp" && it.logicalId == logicalId && payloadInt(it.payloadJson, "cp_number") == cp
        }
        if (exists) {
            val who = logicalId?.let { "для № $it" } ?: "для всех"
            error("Корректировка удаления КП $cp $who уже есть")
        }
        val correctionId = newCorrectionId()
        eventDao.insertCorrection(
            CorrectionEntity(
                type = "remove_cp",
                logicalId = logicalId,
                courseName = "",
                payloadJson = JSONObject()
                    .put("correction_id", correctionId)
                    .put("cp_number", cp)
                    .put("remove_mode", mode)
                    .toString(),
            ),
        )
        rememberRemoveCp(correctionId, logicalId, cp, mode)
    }

    suspend fun setDidNotFinish(logicalId: Int) {
        if (logicalId <= 0) return
        if (isDidNotFinish(logicalId, eventDao.listCorrections())) return
        val correctionId = newCorrectionId()
        eventDao.insertCorrection(
            CorrectionEntity(
                type = DID_NOT_FINISH,
                logicalId = logicalId,
                courseName = "",
                payloadJson = JSONObject().put("correction_id", correctionId).toString(),
            ),
        )
        rememberDnf(correctionId, logicalId)
    }

    suspend fun clearDidNotFinish(logicalId: Int) {
        val rows = eventDao.listCorrections()
            .filter { it.type == DID_NOT_FINISH && it.logicalId == logicalId }
        if (rows.isEmpty()) return
        rows.forEach { eventDao.deleteCorrection(it.id) }
        rememberClearDnf(logicalId)
    }

    suspend fun setCopyPunchesNote(logicalId: Int, fromLogicalId: Int) {
        if (logicalId <= 0 || fromLogicalId <= 0 || logicalId == fromLogicalId) return
        eventDao.listCorrections()
            .filter { it.type == COPY_PUNCHES && it.logicalId == logicalId }
            .forEach { row ->
                val syncId = correctionIdFromLocalPayload(row.payloadJson)
                eventDao.deleteCorrection(row.id)
                if (syncId.isNotBlank()) rememberDeleteCorrection(syncId)
            }
        val correctionId = newCorrectionId()
        eventDao.insertCorrection(
            CorrectionEntity(
                type = COPY_PUNCHES,
                logicalId = logicalId,
                courseName = "",
                payloadJson = JSONObject()
                    .put("correction_id", correctionId)
                    .put("from_logical_id", fromLogicalId)
                    .toString(),
            ),
        )
        rememberCopyPunches(correctionId, logicalId, fromLogicalId)
    }

    suspend fun assignCourse(
        queueId: String,
        logicalId: Int,
        fromCourse: String,
        toCourse: String,
    ) {
        val correctionId = newCorrectionId()
        val payload = JSONObject()
            .put("correction_id", correctionId)
            .put("course", toCourse)
            .put("to_course", toCourse)
            .put("from_course", fromCourse)
        if (queueId.isNotBlank()) payload.put("queue_id", queueId)
        eventDao.insertCorrection(
            CorrectionEntity(
                type = "assign_course",
                logicalId = logicalId,
                courseName = fromCourse,
                payloadJson = payload.toString(),
            ),
        )
        rememberAssignCourse(correctionId, logicalId, fromCourse, toCourse, queueId)
    }

    suspend fun setCpPenalty(logicalId: Int, cp: Int, minutes: Int?) {
        val existing = eventDao.listCorrections().filter {
            it.logicalId == logicalId && it.type == CP_PENALTY && payloadInt(it.payloadJson, "cp") == cp
        }
        for (row in existing) {
            val syncId = correctionIdFromLocalPayload(row.payloadJson).ifBlank { "local-${row.id}" }
            eventDao.deleteCorrection(row.id)
            rememberDeleteCorrection(syncId)
        }
        val chosen = minutes?.takeIf { isValidCpPenaltyMinutes(it) } ?: return
        val correctionId = newCorrectionId()
        eventDao.insertCorrection(
            CorrectionEntity(
                type = CP_PENALTY,
                logicalId = logicalId,
                courseName = "",
                payloadJson = JSONObject()
                    .put("correction_id", correctionId)
                    .put("cp", cp)
                    .put("minutes", chosen)
                    .toString(),
            ),
        )
        rememberCpPenalty(correctionId, logicalId, cp, chosen)
    }

    /** Drops one correction and returns it, so the caller can undo side effects (e.g. restore a finish course). */
    suspend fun takeCorrection(id: Long): CorrectionEntity? {
        val row = eventDao.listCorrections().find { it.id == id } ?: return null
        val syncId = correctionIdFromLocalPayload(row.payloadJson).ifBlank { "local-$id" }
        eventDao.deleteCorrection(id)
        rememberDeleteCorrection(syncId)
        return row
    }

    suspend fun deleteCorrection(id: Long) {
        takeCorrection(id)
    }

    suspend fun applyCorrectionCpPenalty(
        correctionId: String,
        logicalId: Int,
        cp: Int,
        minutes: Int,
    ) {
        if (!isValidCpPenaltyMinutes(minutes)) return
        if (correctionId.isNotBlank() && findByCorrectionId(correctionId) != null) return
        eventDao.listCorrections()
            .filter { it.logicalId == logicalId && it.type == CP_PENALTY && payloadInt(it.payloadJson, "cp") == cp }
            .forEach { eventDao.deleteCorrection(it.id) }
        eventDao.insertCorrection(
            CorrectionEntity(
                type = CP_PENALTY,
                logicalId = logicalId,
                courseName = "",
                payloadJson = JSONObject()
                    .put("correction_id", correctionId)
                    .put("cp", cp)
                    .put("minutes", minutes)
                    .toString(),
            ),
        )
    }

    suspend fun applyCorrectionAddCp(
        correctionId: String,
        logicalId: Int,
        cp: Int,
        course: String,
        time: String,
    ) {
        if (correctionId.isNotBlank() && findByCorrectionId(correctionId) != null) return
        val payload = JSONObject().put("correction_id", correctionId).put("cp_number", cp)
        if (time.isNotBlank()) payload.put("time", time)
        eventDao.insertCorrection(
            CorrectionEntity(
                type = "add_cp",
                logicalId = logicalId,
                courseName = course,
                payloadJson = payload.toString(),
            ),
        )
    }

    suspend fun applyCorrectionRemoveCp(
        correctionId: String,
        logicalId: Int?,
        cp: Int,
        removeMode: String,
    ) {
        if (correctionId.isNotBlank() && findByCorrectionId(correctionId) != null) return
        eventDao.insertCorrection(
            CorrectionEntity(
                type = "remove_cp",
                logicalId = logicalId,
                courseName = "",
                payloadJson = JSONObject()
                    .put("correction_id", correctionId)
                    .put("cp_number", cp)
                    .put("remove_mode", removeMode)
                    .toString(),
            ),
        )
    }

    suspend fun applyCorrectionDnf(correctionId: String, logicalId: Int) {
        if (isDidNotFinish(logicalId, eventDao.listCorrections())) return
        if (correctionId.isNotBlank() && findByCorrectionId(correctionId) != null) return
        eventDao.insertCorrection(
            CorrectionEntity(
                type = DID_NOT_FINISH,
                logicalId = logicalId,
                courseName = "",
                payloadJson = JSONObject().put("correction_id", correctionId).toString(),
            ),
        )
    }

    suspend fun applyCorrectionClearDnf(logicalId: Int) {
        eventDao.listCorrections()
            .filter { it.type == DID_NOT_FINISH && it.logicalId == logicalId }
            .forEach { eventDao.deleteCorrection(it.id) }
    }

    suspend fun applyCorrectionCopyPunches(correctionId: String, logicalId: Int, fromLogicalId: Int) {
        if (correctionId.isNotBlank() && findByCorrectionId(correctionId) != null) return
        eventDao.listCorrections()
            .filter { it.type == COPY_PUNCHES && it.logicalId == logicalId }
            .forEach { eventDao.deleteCorrection(it.id) }
        eventDao.insertCorrection(
            CorrectionEntity(
                type = COPY_PUNCHES,
                logicalId = logicalId,
                courseName = "",
                payloadJson = JSONObject()
                    .put("correction_id", correctionId)
                    .put("from_logical_id", fromLogicalId)
                    .toString(),
            ),
        )
    }

    suspend fun applyCorrectionAssignCourse(
        correctionId: String,
        logicalId: Int,
        fromCourse: String,
        toCourse: String,
        queueId: String = "",
    ) {
        if (correctionId.isNotBlank() && findByCorrectionId(correctionId) != null) return
        val payload = JSONObject()
            .put("correction_id", correctionId)
            .put("course", toCourse)
            .put("to_course", toCourse)
            .put("from_course", fromCourse)
        if (queueId.isNotBlank()) payload.put("queue_id", queueId)
        eventDao.insertCorrection(
            CorrectionEntity(
                type = "assign_course",
                logicalId = logicalId,
                courseName = fromCourse,
                payloadJson = payload.toString(),
            ),
        )
    }

    suspend fun applyCorrectionDelete(correctionId: String) {
        if (correctionId.isBlank()) return
        findByCorrectionId(correctionId)?.let { eventDao.deleteCorrection(it.id) }
    }

    private suspend fun findByCorrectionId(correctionId: String): CorrectionEntity? =
        eventDao.listCorrections().find { correctionIdFromLocalPayload(it.payloadJson) == correctionId }

    private suspend fun slug(): String = settingsNow().slug

    private suspend fun rememberCpPenalty(
        correctionId: String,
        logicalId: Int,
        cp: Int,
        minutes: Int,
    ) {
        val journal = fieldJournal ?: return
        runCatching {
            journal.recordCorrectionCpPenalty(correctionId, logicalId, cp, minutes, slug())
        }
    }

    private suspend fun rememberAddCp(
        correctionId: String,
        logicalId: Int,
        cp: Int,
        course: String,
        time: String,
    ) {
        val journal = fieldJournal ?: return
        runCatching {
            journal.recordCorrectionAddCp(correctionId, logicalId, cp, course, time, slug())
        }
    }

    private suspend fun rememberRemoveCp(
        correctionId: String,
        logicalId: Int?,
        cp: Int,
        removeMode: String,
    ) {
        val journal = fieldJournal ?: return
        runCatching {
            journal.recordCorrectionRemoveCp(correctionId, logicalId, cp, removeMode, slug())
        }
    }

    private suspend fun rememberDnf(correctionId: String, logicalId: Int) {
        val journal = fieldJournal ?: return
        runCatching { journal.recordCorrectionDnf(correctionId, logicalId, slug()) }
    }

    private suspend fun rememberClearDnf(logicalId: Int) {
        val journal = fieldJournal ?: return
        runCatching { journal.recordCorrectionClearDnf(logicalId, slug()) }
    }

    private suspend fun rememberCopyPunches(correctionId: String, logicalId: Int, fromLogicalId: Int) {
        val journal = fieldJournal ?: return
        runCatching {
            journal.recordCorrectionCopyPunches(correctionId, logicalId, fromLogicalId, slug())
        }
    }

    private suspend fun rememberAssignCourse(
        correctionId: String,
        logicalId: Int,
        fromCourse: String,
        toCourse: String,
        queueId: String,
    ) {
        val journal = fieldJournal ?: return
        runCatching {
            journal.recordCorrectionAssignCourse(correctionId, logicalId, fromCourse, toCourse, slug(), queueId)
        }
    }

    private suspend fun rememberDeleteCorrection(correctionId: String) {
        val journal = fieldJournal ?: return
        runCatching { journal.recordCorrectionDelete(correctionId, slug()) }
    }

    suspend fun addExclusion(courseName: String, fromCp: Int, toCp: Int, maxLegSeconds: Int?) {
        val exists = eventDao.listExclusions().any {
            it.courseName.equals(courseName, true) && it.fromCp == fromCp && it.toCp == toCp
        }
        if (exists) error("Такой перегон уже исключён")
        val exclusionId = UUID.randomUUID().toString()
        eventDao.insertExclusion(
            ExclusionEntity(
                courseName = courseName,
                fromCp = fromCp,
                toCp = toCp,
                maxLegSeconds = maxLegSeconds,
                syncId = exclusionId,
            ),
        )
        rememberExclusionUpsert(exclusionId, courseName, fromCp, toCp, maxLegSeconds)
    }

    suspend fun deleteExclusion(id: Long) {
        val row = eventDao.listExclusions().find { it.id == id } ?: return
        eventDao.deleteExclusion(id)
        rememberExclusionDelete(
            exclusionId = row.syncId.ifBlank { "local-$id" },
            courseName = row.courseName,
            fromCp = row.fromCp,
            toCp = row.toCp,
        )
    }

    suspend fun applyExclusionUpsert(
        exclusionId: String,
        courseName: String,
        fromCp: Int,
        toCp: Int,
        maxLegSeconds: Int?,
    ) {
        val existing = eventDao.listExclusions().find { row ->
            (exclusionId.isNotBlank() && row.syncId == exclusionId) ||
                (row.courseName.equals(courseName, true) && row.fromCp == fromCp && row.toCp == toCp)
        }
        if (existing != null) {
            eventDao.deleteExclusion(existing.id)
        }
        eventDao.insertExclusion(
            ExclusionEntity(
                courseName = courseName,
                fromCp = fromCp,
                toCp = toCp,
                maxLegSeconds = maxLegSeconds,
                syncId = exclusionId.ifBlank { UUID.randomUUID().toString() },
            ),
        )
    }

    suspend fun applyExclusionDelete(
        exclusionId: String,
        courseName: String,
        fromCp: Int,
        toCp: Int,
    ) {
        val row = eventDao.listExclusions().find { item ->
            (exclusionId.isNotBlank() && item.syncId == exclusionId) ||
                (item.courseName.equals(courseName, true) && item.fromCp == fromCp && item.toCp == toCp)
        } ?: return
        eventDao.deleteExclusion(row.id)
    }

    private suspend fun rememberExclusionUpsert(
        exclusionId: String,
        courseName: String,
        fromCp: Int,
        toCp: Int,
        maxLegSeconds: Int?,
    ) {
        val journal = fieldJournal ?: return
        runCatching {
            journal.recordExclusionUpsert(
                exclusionId, courseName, fromCp, toCp, maxLegSeconds, slug(),
            )
        }
    }

    private suspend fun rememberExclusionDelete(
        exclusionId: String,
        courseName: String,
        fromCp: Int,
        toCp: Int,
    ) {
        val journal = fieldJournal ?: return
        runCatching {
            journal.recordExclusionDelete(exclusionId, courseName, fromCp, toCp, slug())
        }
    }

    suspend fun clearEventRules() {
        eventDao.clearCorrections()
        eventDao.clearExclusions()
        eventDao.upsertSetting(SettingEntity("slug", ""))
        eventDao.upsertSetting(SettingEntity("title", ""))
        clearLiveState()
    }

    suspend fun markLivePending() {
        eventDao.upsertSetting(SettingEntity("live_pending", "1"))
    }

    suspend fun setLiveNote(note: String) {
        eventDao.upsertSetting(SettingEntity("live_note", note))
    }

    suspend fun fetchEventPack(settings: EventSettings): EventPackDownload {
        val base = normalizeBase(settings.apiBaseUrl)
        val slug = settings.slug.trim()
        val token = settings.publishToken.trim()
        if (base.isEmpty() || slug.isEmpty() || token.isEmpty()) {
            error("Укажите адрес сайта, токен и slug в настройках")
        }
        val (code, body) = request("GET", "$base/api/packs/$slug", null, token)
        when (code) {
            401, 403 -> error("Нет доступа к пакету. Проверьте токен.")
            404 -> error("Пакет не найден. Отправьте его с компьютера на сайт.")
            else -> if (code !in 200..299) error("Сайт ответил $code: ${body.take(180)}")
        }
        val pack = parseEventPackJson(body)
        val want = normalizeSportKind(settings.sportKind)
        val got = normalizeSportKind(pack.sport)
        if (!sameCoursePack(got, want)) {
            error(
                if (isRogaine(got)) {
                    "На сайте пакет рогейна. Начните старт «Рогейн» или смените slug."
                } else {
                    "На сайте пакет ориентирования или маркировки. Начните старт «Ориентирование» или «Маркировка», или смените slug."
                },
            )
        }
        val map = requestBytes("GET", "$base/api/packs/$slug/map", token)
        return EventPackDownload(
            pack = pack,
            mapBytes = map?.bytes,
            mapFileName = pack.mapFileName.ifBlank { map?.fileName.orEmpty() },
        )
    }

    suspend fun applyPackMeta(pack: EventPackFile) {
        val current = settingsNow()
        saveSettings(
            current.copy(
                punchingSystem = normalizePunchingSystem(pack.settings.punchingSystem),
                startCp = pack.settings.startCp.takeIf { it > 0 } ?: current.startCp,
                finishCp = pack.settings.finishCp.takeIf { it > 0 } ?: current.finishCp,
                controlMinutes = pack.settings.controlMinutes.takeIf { it > 0 } ?: current.controlMinutes,
                penaltyPerMinute = pack.settings.penaltyPerMinute,
                dqMinutes = pack.settings.dqMinutes,
                startMode = pack.settings.startMode.ifBlank { current.startMode },
                competitionStartTime = pack.settings.competitionStartTime,
                competitionDate = pack.settings.competitionDate.ifBlank { current.competitionDate },
                title = pack.title.ifBlank { current.title },
                slug = current.slug.ifBlank { pack.slug.trim() },
                metersPerPixel = pack.metersPerPixel ?: current.metersPerPixel,
                mapScaleDenominator = pack.mapScaleDenominator ?: current.mapScaleDenominator,
                mapWidth = pack.mapWidth ?: current.mapWidth,
                mapHeight = pack.mapHeight ?: current.mapHeight,
                cpPenaltyMinutes = pack.settings.cpPenaltyMinutes,
            ),
        )
        val awardsJson = awardGroupsJson(pack.awardGroups)
        val legendsPayload = legendsJson(pack.legends)
        val formatsPayload = formatsJson(pack.formats)
        val mapPointsPayload = JSONArray().apply {
            pack.mapPoints.forEach { point ->
                put(
                    JSONObject()
                        .put("kind", point.kind)
                        .put("cp", point.cp ?: JSONObject.NULL)
                        .put("name", point.name)
                        .put("mapX", point.mapX)
                        .put("mapY", point.mapY),
                )
            }
        }.toString()
        eventDao.upsertSetting(SettingEntity("award_groups", awardsJson))
        eventDao.upsertSetting(SettingEntity("cp_legends", legendsPayload))
        eventDao.upsertSetting(SettingEntity("format_settings", formatsPayload))
        eventDao.upsertSetting(SettingEntity("map_points", mapPointsPayload))
        runCatching {
            fieldJournal?.recordEventConfig(
                eventSlug = slug(),
                formatSettingsJson = formatsPayload,
                awardGroupsJson = awardsJson,
                legendsJson = legendsPayload,
                mapPointsJson = mapPointsPayload,
            )
        }
        replaceExclusions(pack.exclusions)
    }

    /** Полная замена глобальных исключений перегонов (USB start-pack / пакет с сайта). */
    suspend fun replaceExclusions(rules: List<ru.rogein.chip.parse.EventPackExclusionFile>) {
        val previousExclusions = eventDao.listExclusions()
        for (row in previousExclusions) {
            rememberExclusionDelete(
                exclusionId = row.syncId.ifBlank { "local-${row.id}" },
                courseName = row.courseName,
                fromCp = row.fromCp,
                toCp = row.toCp,
            )
        }
        eventDao.clearExclusions()
        for (rule in rules) {
            val exclusionId = UUID.randomUUID().toString()
            eventDao.insertExclusion(
                ExclusionEntity(
                    courseName = rule.course,
                    fromCp = rule.fromCp,
                    toCp = rule.toCp,
                    maxLegSeconds = rule.maxLegSeconds,
                    syncId = exclusionId,
                ),
            )
            rememberExclusionUpsert(
                exclusionId, rule.course, rule.fromCp, rule.toCp, rule.maxLegSeconds,
            )
        }
    }

    suspend fun saveCourseMap(bytes: ByteArray, fileName: String) {
        if (bytes.isEmpty()) return
        val dest = File(filesDir, COURSE_MAP_FILE)
        dest.writeBytes(bytes)
        eventDao.upsertSetting(SettingEntity("course_map_file_name", fileName.trim().ifBlank { "map.bin" }))
    }

    suspend fun mergeFormatSettings(rows: List<FormatCsvRow>) {
        val root = JSONArray()
        for (row in rows) {
            root.put(
                JSONObject()
                    .put("name", row.name)
                    .put("controlMinutes", row.controlMinutes ?: JSONObject.NULL)
                    .put("penaltyPerMinute", row.penaltyPerMinute ?: JSONObject.NULL)
                    .put("dqMinutes", row.dqMinutes ?: JSONObject.NULL),
            )
        }
        val json = root.toString()
        eventDao.upsertSetting(SettingEntity("format_settings", json))
        rememberFormatSettings(json)
    }

    suspend fun applyEventConfig(payloadJson: String) {
        val obj = try {
            JSONObject(payloadJson)
        } catch (_: Exception) {
            return
        }
        suspend fun putIf(key: String) {
            if (!obj.has(key) || obj.isNull(key)) return
            eventDao.upsertSetting(SettingEntity(key, obj.opt(key).toString()))
        }
        putIf("control_minutes")
        putIf("start_cp")
        putIf("finish_cp")
        putIf("penalty_per_minute")
        putIf("dq_minutes")
        putIf("start_mode")
        putIf("competition_start_time")
        putIf("competition_date")
        putIf("title")
        putIf("sport_kind")
        if (obj.has("punching_system") && !obj.isNull("punching_system")) {
            eventDao.upsertSetting(
                SettingEntity("punching_system", normalizePunchingSystem(obj.optString("punching_system"))),
            )
        }
        if (obj.has("cp_penalty_minutes") && !obj.isNull("cp_penalty_minutes")) {
            eventDao.upsertSetting(
                SettingEntity(
                    "cp_penalty_minutes",
                    formatCpPenaltyMinutes(parseCpPenaltyMinutes(obj.get("cp_penalty_minutes").toString())),
                ),
            )
        }
        if (obj.has("format_settings") && !obj.isNull("format_settings")) {
            eventDao.upsertSetting(SettingEntity("format_settings", obj.optString("format_settings")))
        }
        if (obj.has("award_groups") && !obj.isNull("award_groups")) {
            eventDao.upsertSetting(SettingEntity("award_groups", obj.optString("award_groups")))
        }
        if (obj.has("cp_legends") && !obj.isNull("cp_legends")) {
            eventDao.upsertSetting(SettingEntity("cp_legends", obj.optString("cp_legends")))
        }
        if (obj.has("map_points") && !obj.isNull("map_points")) {
            eventDao.upsertSetting(SettingEntity("map_points", obj.optString("map_points")))
        }
        markLivePending()
    }

    private suspend fun rememberEventConfigIfChanged(prev: EventSettings, next: EventSettings) {
        val journal = fieldJournal ?: return
        val scoringChanged =
            prev.controlMinutes != next.controlMinutes ||
                prev.startCp != next.startCp ||
                prev.finishCp != next.finishCp ||
                prev.penaltyPerMinute != next.penaltyPerMinute ||
                prev.dqMinutes != next.dqMinutes ||
                prev.startMode != next.startMode ||
                prev.competitionStartTime != next.competitionStartTime ||
                prev.competitionDate != next.competitionDate ||
                prev.title != next.title ||
                normalizeSportKind(prev.sportKind) != normalizeSportKind(next.sportKind) ||
                prev.cpPenaltyMinutes != next.cpPenaltyMinutes ||
                normalizePunchingSystem(prev.punchingSystem) != normalizePunchingSystem(next.punchingSystem)
        if (!scoringChanged) return
        runCatching {
            journal.recordEventConfig(
                eventSlug = next.slug.ifBlank { prev.slug },
                controlMinutes = next.controlMinutes,
                startCp = next.startCp,
                finishCp = next.finishCp,
                penaltyPerMinute = next.penaltyPerMinute,
                dqMinutes = next.dqMinutes,
                startMode = next.startMode.trim().ifBlank { "station" },
                competitionStartTime = next.competitionStartTime.trim(),
                competitionDate = next.competitionDate.trim(),
                title = next.title.trim(),
                sportKind = normalizeSportKind(next.sportKind),
                cpPenaltyMinutes = next.cpPenaltyMinutes,
                punchingSystem = normalizePunchingSystem(next.punchingSystem),
            )
        }
    }

    private suspend fun rememberFormatSettings(formatSettingsJson: String) {
        val journal = fieldJournal ?: return
        runCatching {
            journal.recordEventConfig(
                eventSlug = slug(),
                formatSettingsJson = formatSettingsJson,
            )
        }
    }

    suspend fun mergeAwardGroups(rows: List<AwardGroupCsvRow>) {
        val root = JSONArray()
        for (row in rows) {
            root.put(
                JSONObject()
                    .put("name", row.name)
                    .put("genderMode", row.gender)
                    .put("minAge", row.minAge ?: JSONObject.NULL)
                    .put("maxAge", row.maxAge ?: JSONObject.NULL)
                    .put("formatNames", JSONArray(row.formats)),
            )
        }
        val json = root.toString()
        eventDao.upsertSetting(SettingEntity("award_groups", json))
        runCatching {
            fieldJournal?.recordEventConfig(eventSlug = slug(), awardGroupsJson = json)
        }
    }

    suspend fun mergeLegends(rows: List<LegendCsvRow>) {
        val root = JSONArray()
        for (row in rows) {
            root.put(
                JSONObject()
                    .put("cp", row.cp)
                    .put("name", row.name)
                    .put("type", row.type),
            )
        }
        val json = root.toString()
        eventDao.upsertSetting(SettingEntity("cp_legends", json))
        runCatching {
            fieldJournal?.recordEventConfig(eventSlug = slug(), legendsJson = json)
        }
    }

    suspend fun clearLiveState() {
        eventDao.upsertSetting(SettingEntity("live_pending", "0"))
        eventDao.upsertSetting(SettingEntity("live_note", ""))
    }

    fun isLiveSending(): Boolean = liveSending.get()

    suspend fun sendLiveSnapshot(
        settings: EventSettings,
        people: List<StartPerson>,
        courses: List<StartCourse>,
        items: List<QueuedChipEntity>,
        corrections: List<CorrectionEntity>,
        exclusions: List<ExclusionEntity>,
    ): Boolean {
        if (!liveReady(settings)) {
            setLiveNote("online не настроен")
            eventDao.upsertSetting(SettingEntity("live_pending", "0"))
            return true
        }
        if (!liveSending.compareAndSet(false, true)) {
            markLivePending()
            return false
        }
        return try {
            eventDao.upsertSetting(SettingEntity("live_pending", "0"))
            setLiveNote("отправляю…")
            val note = publishLive(settings, people, courses, items, corrections, exclusions)
            setLiveNote(note)
            !settingsNow().livePending
        } catch (e: Exception) {
            markLivePending()
            setLiveNote(e.message ?: "нет связи")
            false
        } finally {
            liveSending.set(false)
        }
    }

    private suspend fun publishLive(
        settings: EventSettings,
        people: List<StartPerson>,
        courses: List<StartCourse>,
        items: List<QueuedChipEntity>,
        corrections: List<CorrectionEntity>,
        exclusions: List<ExclusionEntity>,
    ): String {
        val slug = settings.slug.trim()
        val title = settings.title.trim()
        val scored = score(items, people, courses, settings, corrections, exclusions)
            .filter { it.logicalId != null }
        val removed = removedCps(corrections)
        val payload = buildPublishJson(
            settings,
            title,
            people,
            courses,
            scored,
            removed,
            corrections,
            requireResults = false,
        )
        putLive(settings.apiBaseUrl, slug, payload, settings.publishToken)
        return "online: ${scored.size} результатов"
    }

    /** Opens /live/{slug} with an empty payload (title/date/slug only). */
    suspend fun openLiveShell(settings: EventSettings): String {
        val slug = settings.slug.trim()
        val title = settings.title.trim()
        if (!liveReady(settings)) error("online не настроен")
        val payload = buildLiveShellJson(settings, title)
        putLive(settings.apiBaseUrl, slug, payload, settings.publishToken)
        return "online открыт"
    }

    private fun putLive(baseUrl: String, slug: String, payload: String, token: String) {
        val id = slug.trim()
        if (id.isEmpty()) error("нужен slug")
        val url = "${normalizeBase(baseUrl)}/api/live/${encodePathSegment(id)}"
        val (code, body) = request("PUT", url, payload, token)
        if (code == 409) error("этот старт уже в архиве сайта")
        if (code !in 200..299) error("online $code: ${body.take(200)}")
    }

    suspend fun testSite(baseUrl: String): String {
        val base = normalizeBase(baseUrl)
        val code = request("GET", "$base/api/health", null, null).first
        if (code !in 200..299) error("сайт ответил $code")
        return base
    }

    suspend fun eventExists(baseUrl: String, slug: String): Boolean {
        val code = request("GET", "${normalizeBase(baseUrl)}/api/events/${slug.trim()}", null, null).first
        return code == 200
    }

    suspend fun fetchUpcoming(baseUrl: String, sportKind: String? = null): List<UpcomingSiteStart> {
        val base = normalizeBase(baseUrl)
        if (base.isBlank()) error("укажите адрес сайта")
        val (code, body) = request("GET", "$base/api/upcoming", null, null)
        if (code !in 200..299) error("календарь $code: ${body.take(180)}")
        val want = sportKind?.let { normalizeSportKind(it) }
        val arr = JSONArray(body)
        val out = ArrayList<UpcomingSiteStart>(arr.length())
        for (i in 0 until arr.length()) {
            val o = arr.optJSONObject(i) ?: continue
            val slug = o.optString("slug").trim()
            if (slug.isBlank()) continue
            val kind = normalizeSportKind(o.optString("sport_kind"))
            if (want != null && kind != want) continue
            val dateRaw = if (o.isNull("competition_date")) "" else o.optString("competition_date").trim()
            out += UpcomingSiteStart(
                slug = slug,
                title = o.optString("title").trim(),
                competitionDate = dateRaw.ifBlank { null },
                sportKind = kind,
                summary = o.optString("summary").trim(),
            )
        }
        return out
    }

    suspend fun publish(
        settings: EventSettings,
        people: List<StartPerson>,
        courses: List<StartCourse>,
        items: List<QueuedChipEntity>,
        corrections: List<CorrectionEntity>,
        exclusions: List<ExclusionEntity>,
    ): String {
        val slug = settings.slug.trim()
        val title = settings.title.trim()
        if (slug.isEmpty()) error("Укажите slug")
        if (title.isEmpty()) error("Укажите название старта")
        if (settings.apiBaseUrl.isBlank()) error("Укажите адрес сайта")
        if (settings.publishToken.isBlank()) error("Укажите токен публикации")
        val scored = score(items, people, courses, settings, corrections, exclusions)
        if (scored.isEmpty()) error("Нет считанных результатов")
        val removed = removedCps(corrections)
        val payload = buildPublishJson(settings, title, people, courses, scored, removed, corrections)
        val url = "${normalizeBase(settings.apiBaseUrl)}/api/events/$slug"
        val (code, body) = request("PUT", url, payload, settings.publishToken)
        if (code !in 200..299) error("публикация $code: ${body.take(200)}")
        return "Опубликовано: ${scored.size} результатов, ${courses.size} дистанций."
    }

    companion object {
        fun score(
            items: List<QueuedChipEntity>,
            people: List<StartPerson>,
            courses: List<StartCourse>,
            settings: EventSettings,
            corrections: List<CorrectionEntity>,
            exclusions: List<ExclusionEntity>,
        ): List<ScoredResult> {
            val courseMap = courses.associate { courseKey(it.name) to it.controls }
            val courseRandomOrder = courses.associate { courseKey(it.name) to it.randomOrder }
            val removed = removedCps(corrections)
            val orientSettings = OrientSettings(settings.startCp, settings.finishCp, settings.controlMinutes)
            val rules = exclusions.map {
                OrientExclusion(courseKey(it.courseName), it.fromCp, it.toCp, it.maxLegSeconds)
            }
            val rogaine = isRogaine(settings.sportKind)
            val formatOverrides = parseFormatOverrides(settings.formatSettingsJson)
            val globalRogaine = RogaineSettings(
                startCp = settings.startCp,
                finishCp = settings.finishCp,
                controlMinutes = settings.controlMinutes,
                penaltyPerMinute = settings.penaltyPerMinute,
                dqMinutes = settings.dqMinutes,
                startMode = settings.startMode,
                competitionStartTime = settings.competitionStartTime,
            )
            val conflictIds = numberConflictIds(
                items.map { item ->
                    FinishQueueRef(item.id, item.uid, item.logicalId, item.courseName)
                },
            )
            val raw = items.map { item ->
                val person = item.logicalId?.let { id -> people.find { it.id == id } }
                val assigned = assignedCourse(item.id, item.logicalId, item.courseName, corrections)
                val course = assigned.ifBlank { item.courseName.ifBlank { person?.currentCourse.orEmpty() } }
                val punches = parsePunches(item.punchesJson)
                val adds = addCpCounts(item.logicalId, course, corrections)
                val addTimes = addCpTimes(item.logicalId, course, corrections)
                val dnf = isDidNotFinish(item.logicalId, corrections)
                val calc = if (dnf) {
                    OrientCalc(STATUS_DNF, 0, 0, listOf(DID_NOT_FINISH))
                } else if (rogaine) {
                    val override = formatOverrides[courseKey(course)]
                    calculateRogaineResult(
                        punches,
                        applyRogaineFormat(globalRogaine, override),
                        rogaineRemovedPointCps(item.logicalId, corrections),
                        rogaineAddedCps(item.logicalId, corrections),
                        rules,
                        courseKey(course).takeIf { it.isNotEmpty() },
                        rogaineRemoveLegsCps(item.logicalId, corrections),
                        legendTypeByCp(settings),
                        override?.cpTypeRules.orEmpty(),
                    )
                } else {
                    val raw = calculateOrientResult(
                        punches,
                        orientSettings,
                        course,
                        courseMap,
                        removed,
                        rules,
                        adds,
                        addTimes,
                        courseRandomOrder = courseRandomOrder,
                    )
                    val penalty = if (isMarking(settings.sportKind) && item.logicalId != null) {
                        cpPenaltyTotal(item.logicalId, settings.startCp, settings.finishCp, corrections)
                    } else {
                        0
                    }
                    raw.copy(penaltyMinutes = penalty)
                }
                ScoredResult(
                    queueId = item.id,
                    logicalId = item.logicalId,
                    name = person?.name?.takeIf { it.isNotBlank() }
                        ?: item.personName.takeIf { it.isNotBlank() }
                        ?: item.logicalId?.let { "№ $it" }
                        ?: "без номера",
                    course = course,
                    uid = item.uid,
                    punches = punches,
                    calc = calc,
                    place = null,
                    chipHint = ChipCellLog.hintFromRawHex(item.rawHex)
                        ?.takeIf { ru.rogein.chip.parse.isSfrPunching(item.punchingSystem) },
                    teamId = if (rogaine) person?.teamId ?: 0 else 0,
                    numberConflict = item.id in conflictIds,
                )
            }
            val byCourse = raw.groupBy { courseKey(it.course) }
            val placed = ArrayList<ScoredResult>(raw.size)
            for (group in byCourse.values) {
                val ranked = group.filter { !it.numberConflict && it.logicalId != null }
                val skipped = group.filter { it.numberConflict || it.logicalId == null }
                val places = if (rogaine) {
                    assignRogaineTeamPlaces(ranked.map { it.calc }, ranked.map { it.teamId })
                } else {
                    assignPlaces(ranked.map { it.calc })
                }
                ranked.forEachIndexed { i, row -> placed += row.copy(place = places[i]) }
                skipped.forEach { row -> placed += row.copy(place = null) }
            }
            val teamBestPlace = placed
                .filter { it.teamId > 0 && !it.numberConflict }
                .groupBy { it.teamId to courseKey(it.course) }
                .mapValues { (_, rows) -> rows.mapNotNull { it.place }.minOrNull() ?: Int.MAX_VALUE }
            val teamBestStatus = placed
                .filter { it.teamId > 0 && !it.numberConflict }
                .groupBy { it.teamId to courseKey(it.course) }
                .mapValues { (_, rows) -> rows.minOf { protocolStatusRank(it.calc.status) } }
            return placed.sortedWith(
                compareBy<ScoredResult> { courseKey(it.course) }
                    .thenBy {
                        teamBestStatus[it.teamId to courseKey(it.course)]
                            ?: protocolStatusRank(it.calc.status)
                    }
                    .thenBy { teamBestPlace[it.teamId to courseKey(it.course)] ?: it.place ?: Int.MAX_VALUE }
                    .thenBy { if (it.teamId > 0) 0 else 1 }
                    .thenBy { it.teamId }
                    .thenBy { it.place ?: Int.MAX_VALUE }
                    .thenBy { it.logicalId ?: Int.MAX_VALUE },
            )
        }

        fun legsFor(course: StartCourse, settings: EventSettings, removed: Set<Int>): List<Pair<Int, Int>> =
            orientCourseLegs(
                course.controls,
                settings.startCp,
                settings.finishCp,
                removed,
                course.randomOrder,
            )

        fun removedCps(corrections: List<CorrectionEntity>): Set<Int> =
            corrections.filter { it.type == "remove_cp" && it.logicalId == null }
                .mapNotNull { payloadInt(it.payloadJson, "cp_number") }
                .toSet()

        fun correctionCp(row: CorrectionEntity): Int? =
            payloadInt(row.payloadJson, "cp_number") ?: payloadInt(row.payloadJson, "cp")

        fun correctionMinutes(row: CorrectionEntity): Int? = payloadInt(row.payloadJson, "minutes")

        fun correctionRemoveMode(row: CorrectionEntity): String =
            payloadString(row.payloadJson, "remove_mode").ifBlank { ROGAINE_REMOVE_LEGS }

        fun correctionCourse(row: CorrectionEntity): String = payloadString(row.payloadJson, "course")

        fun isDidNotFinish(logicalId: Int?, corrections: List<CorrectionEntity>): Boolean {
            if (logicalId == null) return false
            return corrections.any { it.type == DID_NOT_FINISH && it.logicalId == logicalId }
        }

        fun copiedFromLogicalId(logicalId: Int?, corrections: List<CorrectionEntity>): Int? {
            if (logicalId == null) return null
            return corrections.lastOrNull { it.type == COPY_PUNCHES && it.logicalId == logicalId }
                ?.let { payloadInt(it.payloadJson, "from_logical_id") }
        }

        fun rogaineAddedCps(logicalId: Int?, corrections: List<CorrectionEntity>): Set<Int> {
            if (logicalId == null) return emptySet()
            return corrections.mapNotNull { row ->
                if (row.type == "add_cp" && row.logicalId == logicalId) correctionCp(row) else null
            }.toSet()
        }

        fun rogaineRemovedPointCps(logicalId: Int?, corrections: List<CorrectionEntity>): Set<Int> =
            corrections.mapNotNull { row ->
                if (row.type == "remove_cp" && (row.logicalId == null || row.logicalId == logicalId)) {
                    correctionCp(row)
                } else {
                    null
                }
            }.toSet()

        fun rogaineRemoveLegsCps(logicalId: Int?, corrections: List<CorrectionEntity>): Set<Int> =
            corrections.mapNotNull { row ->
                if (row.type == "remove_cp" &&
                    (row.logicalId == null || row.logicalId == logicalId) &&
                    correctionRemoveMode(row) == ROGAINE_REMOVE_LEGS
                ) {
                    correctionCp(row)
                } else {
                    null
                }
            }.toSet()

        private fun assignedCourse(
            queueId: String,
            logicalId: Int?,
            itemCourseName: String,
            corrections: List<CorrectionEntity>,
        ): String =
            effectiveAssignedCourse(
                queueId = queueId,
                logicalId = logicalId,
                itemCourseName = itemCourseName,
                corrections = corrections.mapNotNull { row ->
                    if (row.type != "assign_course") return@mapNotNull null
                    AssignCourseCorrection(
                        logicalId = row.logicalId,
                        fromCourse = row.courseName.ifBlank { payloadString(row.payloadJson, "from_course") },
                        toCourse = payloadString(row.payloadJson, "course")
                            .ifBlank { payloadString(row.payloadJson, "to_course") },
                        queueId = payloadString(row.payloadJson, "queue_id"),
                    )
                },
            )

        fun addCpCounts(logicalId: Int?, courseName: String, corrections: List<CorrectionEntity>): Map<Int, Int> {
            if (logicalId == null) return emptyMap()
            val out = HashMap<Int, Int>()
            for (row in corrections) {
                if (row.type != "add_cp" || row.logicalId != logicalId) continue
                if (row.courseName.isNotBlank() && !row.courseName.equals(courseName, true)) continue
                val cp = payloadInt(row.payloadJson, "cp_number") ?: continue
                out[cp] = (out[cp] ?: 0) + 1
            }
            return out
        }

        fun addCpTimes(logicalId: Int?, courseName: String, corrections: List<CorrectionEntity>): Map<Int, Int> {
            if (logicalId == null) return emptyMap()
            val out = HashMap<Int, Int>()
            for (row in corrections) {
                if (row.type != "add_cp" || row.logicalId != logicalId) continue
                if (row.courseName.isNotBlank() && !row.courseName.equals(courseName, true)) continue
                val cp = payloadInt(row.payloadJson, "cp_number") ?: continue
                if (out.containsKey(cp)) continue
                val seconds = correctionTimeSeconds(row) ?: continue
                out[cp] = seconds
            }
            return out
        }

        fun correctionTime(row: CorrectionEntity): String =
            payloadString(row.payloadJson, "time")

        fun correctionTimeSeconds(row: CorrectionEntity): Int? =
            parseDaySeconds(correctionTime(row))

        private fun parsePunches(json: String): List<OrientMark> {
            return try {
                val array = JSONArray(json)
                (0 until array.length()).mapNotNull { i ->
                    val obj = array.optJSONObject(i) ?: return@mapNotNull null
                    val cp = obj.optInt("cp")
                    val seconds = parseDaySeconds(obj.optString("time")) ?: return@mapNotNull null
                    if (cp <= 0) null else OrientMark(cp, seconds, i)
                }
            } catch (_: Exception) {
                emptyList()
            }
        }

        fun cpPenaltyByCp(logicalId: Int?, corrections: List<CorrectionEntity>): Map<Int, Int> {
            if (logicalId == null) return emptyMap()
            val out = LinkedHashMap<Int, Int>()
            for (row in corrections) {
                if (row.logicalId != logicalId || row.type != CP_PENALTY) continue
                val cp = payloadInt(row.payloadJson, "cp") ?: continue
                val minutes = payloadInt(row.payloadJson, "minutes") ?: continue
                if (isValidCpPenaltyMinutes(minutes)) out[cp] = minutes
            }
            return out
        }

        fun cpPenaltyTotal(
            logicalId: Int,
            startCp: Int,
            finishCp: Int,
            corrections: List<CorrectionEntity>,
        ): Int = cpPenaltyByCp(logicalId, corrections)
            .filterKeys { it != startCp && it != finishCp }
            .values
            .sum()

        private fun liveCpPenaltiesJson(
            logicalId: Int?,
            startCp: Int,
            finishCp: Int,
            corrections: List<CorrectionEntity>,
        ): JSONArray {
            val arr = JSONArray()
            for ((cp, minutes) in cpPenaltyByCp(logicalId, corrections)
                .filterKeys { it != startCp && it != finishCp }
            ) {
                arr.put(JSONObject().put("cp", cp).put("minutes", minutes))
            }
            return arr
        }

        private fun payloadInt(json: String, key: String): Int? =
            try {
                JSONObject(json).optInt(key).takeIf { it > 0 }
            } catch (_: Exception) {
                null
            }

        private fun payloadString(json: String, key: String): String =
            try {
                JSONObject(json).optString(key).trim()
            } catch (_: Exception) {
                ""
            }

        private fun List<SettingEntity>.toSettings(): EventSettings {
            val map = associate { it.key to it.value }
            val punchingSystem = normalizePunchingSystem(map["punching_system"])
            return EventSettings(
                startCp = map["start_cp"]?.toIntOrNull() ?: defaultStartCp(punchingSystem),
                finishCp = map["finish_cp"]?.toIntOrNull() ?: defaultFinishCp(punchingSystem),
                controlMinutes = map["control_minutes"]?.toIntOrNull() ?: 120,
                penaltyPerMinute = map["penalty_per_minute"]?.toIntOrNull() ?: 1,
                dqMinutes = map["dq_minutes"]?.toIntOrNull() ?: 15,
                startMode = map["start_mode"].orEmpty().ifBlank { "station" },
                competitionStartTime = map["competition_start_time"].orEmpty(),
                competitionDate = map["competition_date"].orEmpty().ifBlank { LocalDate.now().toString() },
                apiBaseUrl = map["api_base_url"].orEmpty(),
                publishToken = map["publish_token"].orEmpty(),
                slug = map["slug"].orEmpty(),
                title = map["title"].orEmpty(),
                liveNote = map["live_note"].orEmpty(),
                livePending = map["live_pending"] == "1",
                // Нет ключа — как раньше: публиковать (обратная совместимость).
                livePublishEnabled = map["live_publish"] != "0",
                sportKind = normalizeSportKind(map["sport_kind"]),
                issueMode = if (map["issue_mode"] == ISSUE_MODE_FROST) ISSUE_MODE_FROST else ISSUE_MODE_NORMAL,
                metersPerPixel = map["meters_per_pixel"]?.toDoubleOrNull(),
                mapScaleDenominator = map["map_scale_denominator"]?.toIntOrNull()?.takeIf { it > 0 },
                mapWidth = map["map_image_width"]?.toIntOrNull()?.takeIf { it > 0 },
                mapHeight = map["map_image_height"]?.toIntOrNull()?.takeIf { it > 0 },
                mapPointsJson = map["map_points"].orEmpty(),
                formatSettingsJson = map["format_settings"].orEmpty(),
                legendsJson = map["cp_legends"].orEmpty(),
                awardGroupsJson = map["award_groups"].orEmpty(),
                cpPenaltyMinutes = parseCpPenaltyMinutes(map["cp_penalty_minutes"]),
                punchingSystem = punchingSystem,
            )
        }

        fun legends(settings: EventSettings): List<LegendView> {
            return try {
                val array = JSONArray(settings.legendsJson.ifBlank { "[]" })
                (0 until array.length()).mapNotNull { index ->
                    val item = array.optJSONObject(index) ?: return@mapNotNull null
                    val cp = item.optInt("cp", 0).takeIf { it > 0 }
                        ?: item.optInt("cpNumber", 0).takeIf { it > 0 }
                        ?: return@mapNotNull null
                    val mapX = item.optDoubleOrNull("mapX") ?: item.optDoubleOrNull("map_x")
                    val mapY = item.optDoubleOrNull("mapY") ?: item.optDoubleOrNull("map_y")
                    LegendView(
                        cp = cp,
                        name = item.optString("name").trim(),
                        type = item.optString("type").ifBlank { item.optString("cpType") }.trim(),
                        mapX = mapX,
                        mapY = mapY,
                    )
                }.distinctBy { it.cp }
            } catch (_: Exception) {
                emptyList()
            }
        }

        fun legendCps(settings: EventSettings): List<Int> = legends(settings).map { it.cp }

        /** Координаты КП для расчёта темпа (легенда + точки карты старт/финиш). */
        fun cpPositionsForPace(settings: EventSettings): Map<Int, Pair<Double, Double>> {
            val out = LinkedHashMap<Int, Pair<Double, Double>>()
            for (row in legends(settings)) {
                val x = row.mapX ?: continue
                val y = row.mapY ?: continue
                out[row.cp] = x to y
            }
            try {
                val points = JSONArray(settings.mapPointsJson.ifBlank { "[]" })
                for (i in 0 until points.length()) {
                    val item = points.optJSONObject(i) ?: continue
                    val cp = when {
                        item.optInt("cp", 0) > 0 -> item.optInt("cp")
                        item.optString("kind").equals("start", true) -> settings.startCp
                        item.optString("kind").equals("finish", true) -> settings.finishCp
                        else -> continue
                    }
                    if (cp <= 0 || out.containsKey(cp)) continue
                    val x = item.optDoubleOrNull("mapX") ?: item.optDoubleOrNull("map_x") ?: continue
                    val y = item.optDoubleOrNull("mapY") ?: item.optDoubleOrNull("map_y") ?: continue
                    out[cp] = x to y
                }
            } catch (_: Exception) {
                // ignore
            }
            return out
        }

        private fun JSONObject.optDoubleOrNull(key: String): Double? {
            if (!has(key) || isNull(key)) return null
            val v = optDouble(key, Double.NaN)
            return v.takeIf { it.isFinite() }
        }

        fun legendTypeByCp(settings: EventSettings): Map<Int, String> =
            legends(settings).associate { it.cp to it.type }

        fun displayResultGroups(
            results: List<ScoredResult>,
            people: List<StartPerson>,
            sportKind: String,
            competitionDate: String,
            awardGroups: List<AwardGroupView>,
            emptyFormatLabel: String,
        ): List<ResultGroup> {
            return resultBuckets(
                scored = results,
                people = people,
                courses = emptyList(),
                sportKind = sportKind,
                competitionDate = competitionDate,
                awardGroups = awardGroups,
                removed = emptySet(),
                includeEmptyAwardGroups = false,
                includeUnmatched = true,
                emptyFormatLabel = emptyFormatLabel,
            ).map { ResultGroup(it.key, it.name, it.rows) }
        }

        fun awardGroups(settings: EventSettings): List<AwardGroupView> {
            return try {
                val array = JSONArray(settings.awardGroupsJson.ifBlank { "[]" })
                (0 until array.length()).mapNotNull { index ->
                    val item = array.optJSONObject(index) ?: return@mapNotNull null
                    val name = item.optString("name").trim()
                    if (name.isEmpty()) return@mapNotNull null
                    val formats = item.optJSONArray("formatNames") ?: item.optJSONArray("format_names")
                    AwardGroupView(
                        name = name,
                        genderMode = item.optString("genderMode").ifBlank { item.optString("gender_mode") },
                        minAge = item.optInt("minAge").takeIf { item.has("minAge") && !item.isNull("minAge") && it > 0 }
                            ?: item.optInt("min_age").takeIf { item.has("min_age") && !item.isNull("min_age") && it > 0 },
                        maxAge = item.optInt("maxAge").takeIf { item.has("maxAge") && !item.isNull("maxAge") && it > 0 }
                            ?: item.optInt("max_age").takeIf { item.has("max_age") && !item.isNull("max_age") && it > 0 },
                        formatNames = if (formats == null) {
                            emptyList()
                        } else {
                            (0 until formats.length()).mapNotNull { i ->
                                formats.optString(i).trim().takeIf { it.isNotEmpty() }
                            }
                        },
                    )
                }
            } catch (_: Exception) {
                emptyList()
            }
        }

        fun formatTypeRules(settings: EventSettings): Map<String, List<RogaineCpTypeRule>> =
            parseFormatOverrides(settings.formatSettingsJson).mapValues { it.value.cpTypeRules }

        fun parseFormatOverrides(json: String): Map<String, RogaineFormatOverride> {
            if (json.isBlank()) return emptyMap()
            return try {
                val array = JSONArray(json)
                (0 until array.length()).mapNotNull { index ->
                    val obj = array.optJSONObject(index) ?: return@mapNotNull null
                    val name = obj.optString("name").trim()
                    if (name.isEmpty()) return@mapNotNull null
                    courseKey(name) to RogaineFormatOverride(
                        controlMinutes = obj.optIntOrNull("controlMinutes"),
                        penaltyPerMinute = obj.optIntOrNull("penaltyPerMinute"),
                        dqMinutes = obj.optIntOrNull("dqMinutes"),
                        finishCp = obj.optIntOrNull("finishCp"),
                        competitionStartTime = obj.optString("competitionStartTime").trim(),
                        cpTypeRules = parseCpTypeRules(obj.optJSONArray("cpTypeRules") ?: obj.optJSONArray("cp_type_rules")),
                    )
                }.toMap()
            } catch (_: Exception) {
                emptyMap()
            }
        }

        private fun JSONObject.optIntOrNull(key: String): Int? {
            if (!has(key) || isNull(key)) return null
            return optInt(key).takeIf { opt(key) != null }
        }

        private fun parseCpTypeRules(array: JSONArray?): List<RogaineCpTypeRule> {
            if (array == null) return emptyList()
            return (0 until array.length()).mapNotNull { index ->
                val obj = array.optJSONObject(index) ?: return@mapNotNull null
                val type = obj.optString("type").ifBlank { obj.optString("cpType") }.trim()
                if (type.isEmpty()) return@mapNotNull null
                RogaineCpTypeRule(
                    type = type,
                    maxCount = (obj.optIntOrNull("maxCount") ?: obj.optIntOrNull("max_count"))?.takeIf { it > 0 },
                )
            }
        }

        fun liveReady(settings: EventSettings): Boolean =
            settings.apiBaseUrl.isNotBlank() &&
                settings.publishToken.isNotBlank() &&
                settings.slug.isNotBlank() &&
                settings.title.isNotBlank()

        fun liveViewerUrl(baseUrl: String, slug: String): String? {
            val base = baseUrl.trim().trimEnd('/')
            val id = slug.trim()
            if (base.isEmpty() || id.isEmpty()) return null
            return "$base/live/$id"
        }

        fun liveViewerUrl(settings: EventSettings): String? =
            liveViewerUrl(settings.apiBaseUrl, settings.slug)

        fun liveShareText(settings: EventSettings): String? {
            val url = liveViewerUrl(settings) ?: return null
            val title = settings.title.trim()
            return if (title.isEmpty()) url else "$title\n$url"
        }

        private const val COURSE_MAP_FILE = "course_map.bin"

        private fun awardGroupsJson(rows: List<EventPackAwardGroupFile>): String {
            val root = JSONArray()
            for (row in rows) {
                root.put(
                    JSONObject()
                        .put("name", row.name)
                        .put("genderMode", row.genderMode)
                        .put("minAge", row.minAge ?: JSONObject.NULL)
                        .put("maxAge", row.maxAge ?: JSONObject.NULL)
                        .put("sortOrder", row.sortOrder)
                        .put("formatNames", JSONArray(row.formatNames)),
                )
            }
            return root.toString()
        }

        private fun legendsJson(rows: List<EventPackLegendFile>): String {
            val root = JSONArray()
            for (row in rows) {
                root.put(
                    JSONObject()
                        .put("cp", row.cp)
                        .put("name", row.name)
                        .put("type", row.type)
                        .put("mapX", row.mapX ?: JSONObject.NULL)
                        .put("mapY", row.mapY ?: JSONObject.NULL),
                )
            }
            return root.toString()
        }

        private fun formatsJson(rows: List<EventPackFormatFile>): String {
            val root = JSONArray()
            for (row in rows) {
                root.put(
                    JSONObject()
                        .put("name", row.name)
                        .put("controlMinutes", row.controlMinutes ?: JSONObject.NULL)
                        .put("penaltyPerMinute", row.penaltyPerMinute ?: JSONObject.NULL)
                        .put("dqMinutes", row.dqMinutes ?: JSONObject.NULL)
                        .put("finishCp", row.finishCp ?: JSONObject.NULL)
                        .put("competitionStartTime", row.competitionStartTime)
                        .put(
                            "cpTypeRules",
                            JSONArray().apply {
                                row.cpTypeRules.forEach { rule ->
                                    put(
                                        JSONObject()
                                            .put("type", rule.type)
                                            .put("maxCount", rule.maxCount ?: JSONObject.NULL),
                                    )
                                }
                            },
                        ),
                )
            }
            return root.toString()
        }

        private fun normalizeBase(url: String): String = url.trim().trimEnd('/')

        private data class ByteDownload(val bytes: ByteArray, val fileName: String)

        private fun openSiteConnection(url: String, forceWifi: Boolean = false): HttpURLConnection {
            val paths = FieldNetworkPaths.getOrNull()
            return when {
                paths == null -> URL(url).openConnection() as HttpURLConnection
                forceWifi -> paths.openWifiSiteConnection(url)
                else -> paths.openConnection(url, FieldNetPrefer.SITE)
            }
        }

        private fun requestBytes(method: String, url: String, token: String): ByteDownload? {
            return try {
                requestBytesOnce(method, url, token, forceWifi = false)
            } catch (e: Exception) {
                val paths = FieldNetworkPaths.getOrNull()
                if (paths != null && paths.siteUplinkIsCellular()) {
                    requestBytesOnce(method, url, token, forceWifi = true)
                } else {
                    throw e
                }
            }
        }

        private fun requestBytesOnce(
            method: String,
            url: String,
            token: String,
            forceWifi: Boolean,
        ): ByteDownload? {
            val connection = openSiteConnection(url, forceWifi).apply {
                requestMethod = method
                connectTimeout = 12_000
                readTimeout = 30_000
                setRequestProperty("Authorization", "Bearer $token")
            }
            return try {
                val code = connection.responseCode
                if (code == 404) return null
                val stream = if (code in 200..299) connection.inputStream else connection.errorStream
                val bytes = stream?.readBytes() ?: ByteArray(0)
                if (code !in 200..299) {
                    error("Сайт ответил $code: ${bytes.toString(Charsets.UTF_8).take(180)}")
                }
                val name = connection.getHeaderField("X-Map-File-Name").orEmpty()
                ByteDownload(bytes, name)
            } finally {
                connection.disconnect()
            }
        }

        private fun request(method: String, url: String, body: String?, token: String?): Pair<Int, String> {
            return try {
                requestOnce(method, url, body, token, forceWifi = false)
            } catch (e: Exception) {
                val paths = FieldNetworkPaths.getOrNull()
                if (paths != null && paths.siteUplinkIsCellular()) {
                    requestOnce(method, url, body, token, forceWifi = true)
                } else {
                    throw e
                }
            }
        }

        private fun requestOnce(
            method: String,
            url: String,
            body: String?,
            token: String?,
            forceWifi: Boolean,
        ): Pair<Int, String> {
            val connection = openSiteConnection(url, forceWifi).apply {
                requestMethod = method
                connectTimeout = 12_000
                readTimeout = 20_000
                if (!token.isNullOrBlank()) setRequestProperty("Authorization", "Bearer $token")
                if (body != null) {
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json; charset=utf-8")
                    outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
                }
            }
            return try {
                val code = connection.responseCode
                val stream = if (code in 200..299) connection.inputStream else connection.errorStream
                val text = stream?.let { BufferedReader(InputStreamReader(it, Charsets.UTF_8)).readText() }.orEmpty()
                code to text
            } finally {
                connection.disconnect()
            }
        }

        private data class ResultBucket(
            val id: Int,
            val key: String,
            val name: String,
            val genderMode: String,
            val minAge: Int?,
            val maxAge: Int? = null,
            val sortOrder: Int,
            val controls: List<Int>,
            val randomOrder: List<Int> = emptyList(),
            val rows: List<ScoredResult>,
            val lengthMeters: Int? = null,
            val climbMeters: Int? = null,
            val legMeters: List<Int?> = emptyList(),
        )

        private fun resultBuckets(
            scored: List<ScoredResult>,
            people: List<StartPerson>,
            courses: List<StartCourse>,
            sportKind: String,
            competitionDate: String,
            awardGroups: List<AwardGroupView>,
            removed: Set<Int>,
            includeEmptyAwardGroups: Boolean,
            includeUnmatched: Boolean,
            emptyFormatLabel: String = "без дистанции",
            startCp: Int = CP_START,
            finishCp: Int = CP_FINISH,
            cpPositions: Map<Int, Pair<Double, Double>> = emptyMap(),
            metersPerUnit: Double? = null,
        ): List<ResultBucket> {
            val award = awardGroups
            if (isRogaine(sportKind) && award.isNotEmpty()) {
                val categories = award.map { it.toAwardCategory() }
                val membership = scored.associate { row ->
                    row.queueId to matchingAwardGroupNames(row, people, categories, competitionDate)
                }
                val buckets = ArrayList<ResultBucket>(award.size + 1)
                award.forEachIndexed { index, group ->
                    val rows = scored.filter { group.name in membership[it.queueId].orEmpty() }
                    if (rows.isEmpty() && !includeEmptyAwardGroups) return@forEachIndexed
                    buckets += ResultBucket(
                        id = index + 1,
                        key = "award-${index + 1}",
                        name = group.name,
                        genderMode = group.genderMode.ifBlank { "any" },
                        minAge = group.minAge,
                        maxAge = group.maxAge,
                        sortOrder = index,
                        controls = emptyList(),
                        rows = rankRogaineGroup(rows),
                    )
                }
                if (includeUnmatched) {
                    val unmatched = scored.filter { membership[it.queueId].orEmpty().isEmpty() }
                    if (unmatched.isNotEmpty()) {
                        buckets += ResultBucket(
                            id = award.size + 1,
                            key = "ungrouped",
                            name = "без группы",
                            genderMode = "any",
                            minAge = null,
                            maxAge = null,
                            sortOrder = award.size,
                            controls = emptyList(),
                            rows = rankRogaineGroup(unmatched),
                        )
                    }
                }
                return buckets
            }
            val byCourse = scored.groupBy { courseKey(it.course) }
            val buckets = ArrayList<ResultBucket>()
            val publishedKeys = HashSet<String>()
            courses.forEachIndexed { index, course ->
                val key = courseKey(course.name)
                publishedKeys += key
                val rows = byCourse[key].orEmpty()
                if (rows.isEmpty()) return@forEachIndexed
                val (published, publishedRandom) = filterCourseWithOrder(
                    course.controls,
                    course.randomOrder,
                    removed,
                )
                buckets += ResultBucket(
                    id = index + 1,
                    key = key,
                    name = course.name,
                    genderMode = "any",
                    minAge = null,
                    sortOrder = index,
                    controls = published,
                    randomOrder = publishedRandom,
                    rows = rows,
                    lengthMeters = course.lengthMeters,
                    climbMeters = course.climbMeters,
                    legMeters = publishLegMeters(
                        startCp = startCp,
                        finishCp = finishCp,
                        fullControls = course.controls,
                        publishedControls = published,
                        legs = course.legMeters,
                        cpPositions = cpPositions,
                        metersPerUnit = metersPerUnit,
                    ),
                )
            }
            byCourse.entries
                .filter { it.key !in publishedKeys && it.value.isNotEmpty() }
                .forEachIndexed { extraIndex, (_, rows) ->
                    val sortOrder = courses.size + extraIndex
                    buckets += ResultBucket(
                        id = sortOrder + 1,
                        key = "extra-$sortOrder",
                        name = rows.firstOrNull()?.course?.ifBlank { emptyFormatLabel } ?: emptyFormatLabel,
                        genderMode = "any",
                        minAge = null,
                        sortOrder = sortOrder,
                        controls = emptyList(),
                        rows = rows,
                    )
                }
            if (courses.isEmpty() && buckets.isEmpty()) {
                scored.groupBy { courseKey(it.course) }.forEach { (key, rows) ->
                    buckets += ResultBucket(
                        id = buckets.size + 1,
                        key = key.ifBlank { "empty" },
                        name = rows.first().course.ifBlank { emptyFormatLabel },
                        genderMode = "any",
                        minAge = null,
                        sortOrder = buckets.size,
                        controls = emptyList(),
                        rows = rows,
                    )
                }
            }
            return buckets
        }

        private fun matchingAwardGroupNames(
            row: ScoredResult,
            people: List<StartPerson>,
            groups: List<AwardCategory>,
            competitionDate: String,
        ): List<String> {
            val person = row.logicalId?.let { id -> people.find { it.id == id } }
            val teammates = if ((person?.teamId ?: row.teamId) > 0) {
                val teamId = person?.teamId ?: row.teamId
                people.filter { it.teamId == teamId && it.id != person?.id }
                    .map { AwardPerson(it.gender, it.birthDate) }
            } else {
                emptyList()
            }
            return personAwardCategories(
                format = row.course,
                gender = person?.gender.orEmpty(),
                birthDate = person?.birthDate.orEmpty(),
                competitionDate = competitionDate,
                groups = groups,
                teammates = teammates,
            )
        }

        private fun rankRogaineGroup(rows: List<ScoredResult>): List<ScoredResult> {
            if (rows.isEmpty()) return rows
            val places = assignRogaineTeamPlaces(rows.map { it.calc }, rows.map { it.teamId })
            val placed = rows.mapIndexed { index, row -> row.copy(place = places[index]) }
            val teamBestPlace = placed
                .filter { it.teamId > 0 }
                .groupBy { it.teamId }
                .mapValues { (_, teamRows) -> teamRows.mapNotNull { it.place }.minOrNull() ?: Int.MAX_VALUE }
            val teamBestStatus = placed
                .filter { it.teamId > 0 }
                .groupBy { it.teamId }
                .mapValues { (_, teamRows) -> teamRows.minOf { protocolStatusRank(it.calc.status) } }
            return placed.sortedWith(
                compareBy<ScoredResult> {
                    teamBestStatus[it.teamId] ?: protocolStatusRank(it.calc.status)
                }
                    .thenBy { teamBestPlace[it.teamId] ?: it.place ?: Int.MAX_VALUE }
                    .thenBy { if (it.teamId > 0) 0 else 1 }
                    .thenBy { it.teamId }
                    .thenBy { it.place ?: Int.MAX_VALUE }
                    .thenBy { it.logicalId ?: Int.MAX_VALUE },
            )
        }

        private fun AwardGroupView.toAwardCategory(): AwardCategory =
            AwardCategory(
                name = name,
                genderMode = genderMode,
                minAge = minAge,
                formatNames = formatNames,
                maxAge = maxAge,
            )

        internal fun liveMapPoints(mapPointsJson: String, legendsJson: String): JSONArray {
            val fromPoints = parseLiveMapPoints(mapPointsJson)
            if (fromPoints.length() > 0) return fromPoints
            return parseLegendMapPoints(legendsJson)
        }

        internal fun livePath(
            punches: List<OrientMark>,
            mapPoints: JSONArray,
            startCp: Int,
            finishCp: Int,
        ): JSONArray {
            val byCp = HashMap<Int, Triple<Double, Double, String>>()
            var startXy: Triple<Double, Double, String>? = null
            var finishXy: Triple<Double, Double, String>? = null
            for (i in 0 until mapPoints.length()) {
                val point = mapPoints.optJSONObject(i) ?: continue
                val x = point.optDouble("map_x")
                val y = point.optDouble("map_y")
                if (!x.isFinite() || !y.isFinite()) continue
                val kind = point.optString("kind").trim().ifBlank { "cp" }
                val xy = Triple(x, y, kind)
                val cp = if (point.isNull("cp_number")) null else point.optInt("cp_number").takeIf { it > 0 }
                if (cp != null) byCp[cp] = xy
                if (kind == "start") startXy = xy
                if (kind == "finish") finishXy = xy
            }
            fun lookup(cp: Int): Triple<Double, Double, String>? =
                byCp[cp] ?: when (cp) {
                    startCp -> startXy
                    finishCp -> finishXy
                    else -> null
                }
            val path = JSONArray()
            for (punch in punches) {
                val xy = lookup(punch.cp) ?: continue
                if (path.length() > 0) {
                    val last = path.getJSONObject(path.length() - 1)
                    if (abs(last.optDouble("x") - xy.first) < 1e-9 &&
                        abs(last.optDouble("y") - xy.second) < 1e-9
                    ) {
                        continue
                    }
                }
                val kind = when (punch.cp) {
                    startCp -> "start"
                    finishCp -> "finish"
                    else -> xy.third
                }
                path.put(
                    JSONObject()
                        .put("x", xy.first)
                        .put("y", xy.second)
                        .put("cp_number", punch.cp)
                        .put("kind", kind),
                )
            }
            return path
        }

        internal fun liveDistanceM(
            path: JSONArray,
            width: Double?,
            height: Double?,
            metersPerPixel: Double?,
        ): Double? {
            if (path.length() < 2) return null
            val w = width?.takeIf { it > 0 } ?: return null
            val h = height?.takeIf { it > 0 } ?: return null
            val mpp = metersPerPixel?.takeIf { it > 0 } ?: return null
            var distance = 0.0
            for (i in 0 until path.length() - 1) {
                val a = path.getJSONObject(i)
                val b = path.getJSONObject(i + 1)
                val dx = (b.optDouble("x") - a.optDouble("x")) * w
                val dy = (b.optDouble("y") - a.optDouble("y")) * h
                distance += hypot(dx, dy) * mpp
            }
            return distance.takeIf { it.isFinite() && it > 0 }
        }

        private fun parseLiveMapPoints(raw: String): JSONArray {
            val out = JSONArray()
            val array = try {
                JSONArray(raw.ifBlank { "[]" })
            } catch (_: Exception) {
                return out
            }
            for (i in 0 until array.length()) {
                val item = array.optJSONObject(i) ?: continue
                val x = jsonCoord(item, "map_x", "mapX") ?: continue
                val y = jsonCoord(item, "map_y", "mapY") ?: continue
                val kind = item.optString("kind").trim().ifBlank { "cp" }
                val cp = jsonPositiveInt(item, "cp_number", "cp")
                out.put(
                    JSONObject()
                        .put("kind", kind)
                        .put("cp_number", cp ?: JSONObject.NULL)
                        .put("name", item.optString("name"))
                        .put("map_x", x)
                        .put("map_y", y),
                )
            }
            return out
        }

        private fun parseLegendMapPoints(raw: String): JSONArray {
            val out = JSONArray()
            val array = try {
                JSONArray(raw.ifBlank { "[]" })
            } catch (_: Exception) {
                return out
            }
            for (i in 0 until array.length()) {
                val item = array.optJSONObject(i) ?: continue
                val x = jsonCoord(item, "mapX", "map_x") ?: continue
                val y = jsonCoord(item, "mapY", "map_y") ?: continue
                val cp = jsonPositiveInt(item, "cp", "cpNumber", "cp_number") ?: continue
                out.put(
                    JSONObject()
                        .put("kind", "cp")
                        .put("cp_number", cp)
                        .put("name", item.optString("name"))
                        .put("map_x", x)
                        .put("map_y", y),
                )
            }
            return out
        }

        private fun jsonCoord(obj: JSONObject, vararg keys: String): Double? {
            for (key in keys) {
                if (!obj.has(key) || obj.isNull(key)) continue
                val value = obj.optDouble(key)
                if (value.isFinite()) return value
            }
            return null
        }

        private fun jsonPositiveInt(obj: JSONObject, vararg keys: String): Int? {
            for (key in keys) {
                if (!obj.has(key) || obj.isNull(key)) continue
                val parsed = when (val value = obj.opt(key)) {
                    is Number -> value.toInt()
                    is String -> value.trim().toIntOrNull()
                    else -> null
                }
                if (parsed != null && parsed > 0) return parsed
            }
            return null
        }

        private fun publishExpandedPunches(
            row: ScoredResult,
            settings: EventSettings,
            courses: List<StartCourse>,
            corrections: List<CorrectionEntity>,
            removed: Set<Int>,
        ): List<OrientMark> {
            if (isRogaine(settings.sportKind)) return row.punches
            val adds = addCpCounts(row.logicalId, row.course, corrections)
            val addTimes = addCpTimes(row.logicalId, row.course, corrections)
            if (adds.isEmpty()) return row.punches
            val course = courses.find { it.name.equals(row.course, true) }
            val (courseControls, courseGroups) = filterCourseWithOrder(
                course?.controls.orEmpty(),
                course?.randomOrder.orEmpty(),
                removed,
            )
            // В required нужны старт/финиш, иначе корректировки станций не попадут в marks.
            val required = ArrayList<Int>()
            val groups = ArrayList<Int>()
            if (settings.startCp > 0 && courseControls.firstOrNull() != settings.startCp) {
                required += settings.startCp
                groups += 0
            }
            required += courseControls
            groups += courseGroups
            if (settings.finishCp > 0 && required.lastOrNull() != settings.finishCp) {
                required += settings.finishCp
                groups += 0
            }
            val base = marksWithAddedStart(row.punches, settings.startCp, adds, addTimes)
            val window = orientPunchWindow(base, settings.startCp, settings.finishCp)
            return applyAddedCps(
                window,
                required,
                adds,
                settings.startCp,
                settings.finishCp,
                addTimes,
                groups,
            )
        }

        private fun publishAddedCpsJson(
            row: ScoredResult,
            settings: EventSettings,
            corrections: List<CorrectionEntity>,
        ): JSONObject {
            val out = JSONObject()
            if (isRogaine(settings.sportKind)) {
                for (cp in rogaineAddedCps(row.logicalId, corrections)) {
                    out.put(cp.toString(), 1)
                }
            } else {
                for ((cp, count) in addCpCounts(row.logicalId, row.course, corrections)) {
                    out.put(cp.toString(), count)
                }
            }
            return out
        }

        private fun buildPublishJson(
            settings: EventSettings,
            title: String,
            people: List<StartPerson>,
            courses: List<StartCourse>,
            scored: List<ScoredResult>,
            removed: Set<Int>,
            corrections: List<CorrectionEntity>,
            requireResults: Boolean = true,
        ): String {
            val groups = JSONArray()
            val results = JSONArray()
            val participants = JSONArray()
            val usedSourceIds = HashSet<Long>()
            val sourceByQueue = HashMap<String, Long>()
            val mapPoints = liveMapPoints(settings.mapPointsJson, settings.legendsJson)
            val buckets = resultBuckets(
                scored = scored,
                people = people,
                courses = courses,
                sportKind = settings.sportKind,
                competitionDate = settings.competitionDate,
                awardGroups = awardGroups(settings),
                removed = removed,
                includeEmptyAwardGroups = isRogaine(settings.sportKind),
                includeUnmatched = false,
                startCp = settings.startCp,
                finishCp = settings.finishCp,
                cpPositions = cpPositionsForPace(settings),
                metersPerUnit = resolveMapMetersPerUnit(
                    settings.metersPerPixel,
                    settings.mapScaleDenominator,
                ),
            )
            fun participantSource(row: ScoredResult): Long {
                sourceByQueue[row.queueId]?.let { return it }
                val sourceId = uniqueParticipantSourceId(row, usedSourceIds)
                sourceByQueue[row.queueId] = sourceId
                val person = row.logicalId?.let { id -> people.find { it.id == id } }
                val birth = storedBirthDate(person?.birthDate.orEmpty())
                    .takeIf { it.matches(Regex("""^\d{4}-\d{2}-\d{2}$""")) }
                val expanded = publishExpandedPunches(row, settings, courses, corrections, removed)
                val marks = JSONArray()
                expanded.forEachIndexed { seq, punch ->
                    val h = punch.seconds / 3600
                    val m = (punch.seconds % 3600) / 60
                    val s = punch.seconds % 60
                    val obj = JSONObject()
                        .put("seq", seq + 1)
                        .put("cp_number", punch.cp)
                        .put(
                            "mark_time",
                            "%sT%02d:%02d:%02d".format(Locale.US, settings.competitionDate, h, m, s),
                        )
                    if (punch.added) obj.put("added", true)
                    marks.put(obj)
                }
                val path = livePath(expanded, mapPoints, settings.startCp, settings.finishCp)
                val distanceM = liveDistanceM(
                    path,
                    settings.mapWidth?.toDouble(),
                    settings.mapHeight?.toDouble(),
                    settings.metersPerPixel,
                )
                participants.put(
                    JSONObject()
                        .put("source_id", sourceId)
                        .put("bib", row.logicalId?.toString() ?: "")
                        .put("chip_physical", row.uid)
                        .put("chip_logical", row.logicalId?.toString() ?: JSONObject.NULL)
                        .put("name", row.name)
                        .put("gender", person?.gender?.takeIf { it.isNotBlank() } ?: JSONObject.NULL)
                        .put("birth_date", birth ?: JSONObject.NULL)
                        .put("age", personAwardAge(person?.birthDate.orEmpty(), settings.competitionDate) ?: JSONObject.NULL)
                        .put("team_id", if (row.teamId > 0) row.teamId else JSONObject.NULL)
                        .put("format_name", row.course)
                        .put("marks", marks)
                        .put("path", path)
                        .put("distance_m", distanceM ?: JSONObject.NULL)
                        .put("added_cps", publishAddedCpsJson(row, settings, corrections))
                        .put(
                            "cp_penalties",
                            if (isMarking(settings.sportKind)) {
                                liveCpPenaltiesJson(
                                    row.logicalId,
                                    settings.startCp,
                                    settings.finishCp,
                                    corrections,
                                )
                            } else {
                                JSONArray()
                            },
                        ),
                )
                return sourceId
            }
            for (bucket in buckets) {
                groups.put(
                    JSONObject()
                        .put("source_id", bucket.id)
                        .put("name", bucket.name)
                        .put("gender_mode", bucket.genderMode.ifBlank { "any" })
                        .put("min_age", bucket.minAge ?: JSONObject.NULL)
                        .put("max_age", bucket.maxAge ?: JSONObject.NULL)
                        .put("sort_order", bucket.sortOrder)
                        .put("course_cps", JSONArray(bucket.controls))
                        .put("course_random_order", JSONArray(bucket.randomOrder))
                        .put("length_meters", bucket.lengthMeters ?: JSONObject.NULL)
                        .put("climb_meters", bucket.climbMeters ?: JSONObject.NULL)
                        .put("leg_meters", optionalIntJson(bucket.legMeters)),
                )
                for (row in bucket.rows) {
                    results.put(
                        JSONObject()
                            .put("participant_source_id", participantSource(row))
                            .put("award_group_source_id", bucket.id)
                            .put("place", row.place ?: JSONObject.NULL)
                            .put("points_raw", if (isRogaine(settings.sportKind)) row.calc.pointsRaw else row.calc.taken)
                            .put("penalty_points", row.calc.penaltyPoints)
                            .put("points_final", row.calc.pointsFinal)
                            .put("elapsed_seconds", row.calc.elapsedSeconds)
                            .put(
                                "penalty_minutes",
                                if (isMarking(settings.sportKind)) row.calc.penaltyMinutes else 0,
                            )
                            .put(
                                "result_seconds",
                                if (isMarking(settings.sportKind)) {
                                    row.calc.resultSeconds()
                                } else {
                                    row.calc.elapsedSeconds
                                },
                            )
                            .put("status", row.calc.status)
                            .put("diagnostics", JSONArray(row.calc.diagnostics)),
                    )
                }
            }
            if (requireResults && results.length() == 0) {
                error("Нет результатов для публикации")
            }
            return JSONObject()
                .put("title", title)
                .put("competition_date", jsonDateOrNull(settings.competitionDate))
                .put("sport_kind", normalizeSportKind(settings.sportKind))
                .put("start_cp", settings.startCp.takeIf { it > 0 } ?: JSONObject.NULL)
                .put("finish_cp", settings.finishCp.takeIf { it > 0 } ?: JSONObject.NULL)
                .put("award_groups", groups)
                .put("participants", participants)
                .put("results", results)
                .put("map_points", mapPoints)
                .put("meters_per_pixel", settings.metersPerPixel?.takeIf { it.isFinite() && it > 0 } ?: JSONObject.NULL)
                .put("map_width", settings.mapWidth?.takeIf { it > 0 } ?: JSONObject.NULL)
                .put("map_height", settings.mapHeight?.takeIf { it > 0 } ?: JSONObject.NULL)
                .toString()
        }

        private fun buildLiveShellJson(settings: EventSettings, title: String): String {
            return JSONObject()
                .put("title", title)
                .put("competition_date", jsonDateOrNull(settings.competitionDate))
                .put("sport_kind", normalizeSportKind(settings.sportKind))
                .put("start_cp", settings.startCp.takeIf { it > 0 } ?: JSONObject.NULL)
                .put("finish_cp", settings.finishCp.takeIf { it > 0 } ?: JSONObject.NULL)
                .put("award_groups", JSONArray())
                .put("participants", JSONArray())
                .put("results", JSONArray())
                .put("map_points", JSONArray())
                .toString()
        }

        private fun jsonDateOrNull(raw: String): Any {
            val value = raw.trim()
            return if (value.matches(Regex("""^\d{4}-\d{2}-\d{2}$"""))) value else JSONObject.NULL
        }

        private fun encodePathSegment(raw: String): String =
            java.net.URLEncoder.encode(raw, Charsets.UTF_8.name()).replace("+", "%20")

        private fun optionalIntJson(values: List<Int?>): JSONArray {
            val array = JSONArray()
            for (value in values) {
                if (value == null) array.put(JSONObject.NULL) else array.put(value)
            }
            return array
        }

        /** One finish = one site participant. Same chip on D1 and D2 must not share source_id. */
        internal fun uniqueParticipantSourceId(row: ScoredResult, used: MutableSet<Long>): Long {
            var id = stableParticipantSourceId(row.queueId, row.logicalId)
            while (id <= 0L || !used.add(id)) {
                id += 1L
                if (id <= 0L) id = 1L
            }
            return id
        }

        internal fun stableParticipantSourceId(queueId: String, logicalId: Int?): Long {
            val uuid = runCatching { UUID.fromString(queueId) }.getOrNull()
            val hashed = if (uuid != null) {
                uuid.mostSignificantBits xor uuid.leastSignificantBits
            } else {
                queueId.hashCode().toLong()
            }
            // Keep ids inside JS Number.MAX_SAFE_INTEGER so live links survive JSON.parse.
            val positive = hashed and 0x7FFF_FFFFL
            if (positive > 0L) return positive
            val chip = logicalId?.toLong() ?: 0L
            return if (chip > 0L) chip else 1L
        }
    }
}
