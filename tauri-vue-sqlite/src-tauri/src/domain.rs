use std::collections::{BTreeMap, HashMap, HashSet};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc};
use csv::StringRecord;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use rusqlite::functions::FunctionFlags;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const FOOTER_PREFIX: &str = "Результаты выгружены из SFR Reader";

const STATUS_OK: &str = "OK";
const STATUS_DQ: &str = "Дисквалификация";
const STATUS_ERR: &str = "Ошибка";
/// In start protocol, no finish dump row.
const STATUS_DNS: &str = "Не стартовал";
const STATUS_DNF: &str = "DNF";
const DID_NOT_FINISH: &str = "did_not_finish";
/// In finish dump, not matched to start protocol.
const STATUS_NOT_IN_PROTOCOL: &str = "Нет в протоколе";

fn is_known_status(status: &str) -> bool {
    matches!(
        status,
        STATUS_OK | STATUS_DQ | STATUS_ERR | STATUS_DNS | STATUS_DNF | STATUS_NOT_IN_PROTOCOL
    )
}

fn sql_protocol_status_rank(column: &str) -> String {
    format!(
        "CASE {column} WHEN '{STATUS_OK}' THEN 0 WHEN '{STATUS_DQ}' THEN 1 WHEN '{STATUS_DNF}' THEN 2 WHEN '{STATUS_ERR}' THEN 3 WHEN '{STATUS_DNS}' THEN 4 WHEN '{STATUS_NOT_IN_PROTOCOL}' THEN 5 ELSE 6 END"
    )
}

#[derive(Debug, Serialize)]
pub struct ImportSummary {
    pub participants_count: i64,
    pub results_count: i64,
}

#[derive(Debug, Serialize)]
pub struct PhoneImportSummary {
    pub imported: i64,
    pub updated: i64,
    pub already_imported: i64,
    pub unmatched: i64,
    pub skipped_empty: i64,
    pub participants_count: i64,
    pub results_count: i64,
    #[serde(default)]
    pub protocol_added: i64,
    #[serde(default)]
    pub protocol_updated: i64,
}

#[derive(Debug, Serialize)]
pub struct StartProtocolImportSummary {
    pub imported_rows: i64,
    pub total_rows: i64,
    pub missing_course_count: i64,
    pub linked_finish_names: i64,
}

#[derive(Debug)]
pub struct CsvFormatError(pub String);

impl std::fmt::Display for CsvFormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for CsvFormatError {}

#[derive(Debug, Clone)]
struct Mark {
    cp_number: i64,
    mark_time: NaiveDateTime,
    seq: i64,
}

#[derive(Debug, Clone)]
struct ExclusionRule {
    from_cp: i64,
    to_cp: i64,
    direction: String,
    apply_mode: String,
    max_leg_seconds: Option<i64>,
    course_id: Option<i64>,
    source: String,
}

#[derive(Debug, Clone)]
struct ManualCorrection {
    finish_participant_id: Option<i64>,
    correction_type: String,
    payload: Value,
}

#[derive(Debug)]
struct Participant {
    /// Surrogate PK of finish dump row.
    id: i64,
    /// Logical / start-protocol id (CSV column C `id`).
    participant_id: String,
    /// Optional physical chip id (CSV column B `chip raw id`).
    chip_raw_id: Option<String>,
    name: String,
    /// Finish dump column E (`course`) — used in orienteering.
    course_name: String,
    #[allow(dead_code)]
    start_station_id: i64,
    #[allow(dead_code)]
    start_time: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct Settings {
    pub control_minutes: i64,
    pub penalty_per_minute: i64,
    pub dq_minutes: i64,
    pub finish_cp: i64,
    /// "station" | "time"
    pub start_mode: String,
    pub start_cp: Option<i64>,
    pub competition_date: String,
    pub competition_start_time: String,
    /// "rogaine" | "orient" | "marking"
    pub sport_kind: String,
    #[serde(default)]
    pub cp_penalty_minutes: Vec<i64>,
    /// "sfr" | "sportiduino"
    #[serde(default = "default_punching_system")]
    pub punching_system: String,
}

fn default_punching_system() -> String {
    "sfr".to_string()
}

#[derive(Debug, Serialize)]
pub struct ResultRow {
    pub id: i64,
    pub finish_participant_id: Option<i64>,
    pub chip_raw_id: Option<String>,
    pub participant_id: String,
    pub name: String,
    pub status: String,
    pub format_id: Option<i64>,
    pub format_name: String,
    pub team_id: Option<i64>,
    pub team_size: i64,
    pub teammates: String,
    pub gender: Option<String>,
    pub age: Option<i64>,
    pub has_personal_corrections: bool,
    pub has_anomalies: bool,
    pub anomaly_count: i64,
    pub points_raw: i64,
    pub penalty_points: i64,
    pub points_final: i64,
    pub elapsed_seconds: i64,
    pub delay_seconds: i64,
    pub penalty_minutes: i64,
    #[serde(default)]
    pub cp_penalty_minutes: i64,
    pub diagnostics_json: String,
    pub computed_at: String,
    pub place: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ParticipantRow {
    pub participant_id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct SearchSuggestion {
    pub participant_id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct StartProtocolRow {
    pub id: i64,
    pub participant_id: String,
    pub name: String,
    pub format_id: Option<i64>,
    pub format_name: String,
    pub gender: Option<String>,
    pub birth_date_raw: Option<String>,
    pub birth_date_iso: Option<String>,
    pub source_row: Option<i64>,
    pub team_id: Option<i64>,
    pub team_size: i64,
    pub teammates: String,
    pub has_result: bool,
    #[serde(default)]
    pub chip_number: Option<i64>,
    pub is_incomplete: bool,
    pub missing_format: bool,
    #[serde(default)]
    pub courses: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct StartProtocolFormatRow {
    pub id: i64,
    pub format_name: String,
    pub usage_count: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct AwardGroupRow {
    pub id: i64,
    pub name: String,
    pub gender_mode: String,
    /// Minimum age as of 31 Dec of the competition year. `None` = no lower bound.
    pub min_age: Option<i64>,
    /// Exclusive upper age bound (e.g. 18 = younger than 18). `None` = no upper bound.
    pub max_age: Option<i64>,
    pub sort_order: i64,
    pub format_ids: Vec<i64>,
    pub format_names: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct CpLegendRow {
    pub id: i64,
    pub cp_number: i64,
    pub name: String,
    pub cp_type_id: Option<i64>,
    pub cp_type_name: String,
    /// Normalized map X in 0..=1, or null if not placed.
    pub map_x: Option<f64>,
    /// Normalized map Y in 0..=1, or null if not placed.
    pub map_y: Option<f64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct CpLegendTypeRow {
    pub id: i64,
    pub type_name: String,
    pub usage_count: i64,
}

#[derive(Debug, Serialize)]
pub struct CpLegendImportSummary {
    pub imported_rows: i64,
    pub total_rows: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct CourseRow {
    pub id: i64,
    pub name: String,
    pub controls: Vec<i64>,
    /// Parallel to `controls`; 0 = fixed, >0 = cluster group id («гроздь»).
    /// Same id in a row = one cluster; different ids back-to-back = adjacent ordered clusters.
    #[serde(default, skip_serializing_if = "Vec::is_empty", rename = "randomOrder")]
    pub random_order: Vec<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "lengthMeters")]
    pub length_meters: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "climbMeters")]
    pub climb_meters: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty", rename = "legMeters")]
    pub leg_meters: Vec<Option<i64>>,
}

#[derive(Debug, Serialize)]
pub struct CoursesImportSummary {
    pub imported_rows: i64,
    pub total_rows: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct FormatCpTypeRuleItem {
    pub cp_type_id: i64,
    pub cp_type_name: String,
    pub max_count: Option<i64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct FormatCpTypeRulesBundle {
    pub format_id: i64,
    pub format_name: String,
    pub rules: Vec<FormatCpTypeRuleItem>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FormatCpTypeRuleInput {
    pub cp_type_id: i64,
    pub max_count: Option<i64>,
}

/// Gender filter for an award group:
/// - `any` — без ограничения по полу
/// - `male` — мужчины и мужские команды
/// - `female` — женщины и женские команды
/// - `mixed` — только смешанные команды
pub const AWARD_GENDER_ANY: &str = "any";
pub const AWARD_GENDER_MALE: &str = "male";
pub const AWARD_GENDER_FEMALE: &str = "female";
pub const AWARD_GENDER_MIXED: &str = "mixed";

fn normalize_award_gender_mode(raw: &str) -> Result<String, String> {
    let mode = raw.trim().to_lowercase();
    match mode.as_str() {
        "any" | "все" | "" => Ok(AWARD_GENDER_ANY.to_string()),
        "male" | "мужской" | "мужчины" | "мужские" => Ok(AWARD_GENDER_MALE.to_string()),
        "female" | "женский" | "женщины" | "женские" => Ok(AWARD_GENDER_FEMALE.to_string()),
        "mixed" | "смешанный" | "смешанные" => Ok(AWARD_GENDER_MIXED.to_string()),
        _ => Err(format!(
            "Неизвестный режим пола «{raw}». Допустимо: any, male, female, mixed"
        )),
    }
}

fn normalize_award_min_age(raw: Option<i64>) -> Result<Option<i64>, String> {
    normalize_award_age_bound(raw, "Минимальный")
}

fn normalize_award_max_age(raw: Option<i64>) -> Result<Option<i64>, String> {
    normalize_award_age_bound(raw, "Максимальный")
}

fn normalize_award_age_bound(raw: Option<i64>, label: &str) -> Result<Option<i64>, String> {
    match raw {
        None | Some(0) => Ok(None),
        Some(age) if (1..=120).contains(&age) => Ok(Some(age)),
        Some(age) => Err(format!(
            "{label} возраст {age} недопустим. Укажите значение от 1 до 120 или оставьте пустым."
        )),
    }
}

/// Birth year of a start_protocol alias, or NULL if unknown.
fn sql_birth_year(alias: &str) -> String {
    format!(
        r#"CASE
            WHEN TRIM(IFNULL({alias}.birth_date_iso, '')) <> ''
              THEN CAST(strftime('%Y', {alias}.birth_date_iso) AS INTEGER)
            WHEN TRIM(IFNULL({alias}.birth_date_raw, '')) GLOB '[0-9][0-9].[0-9][0-9].[0-9][0-9][0-9][0-9]'
              THEN CAST(substr(TRIM({alias}.birth_date_raw), -4) AS INTEGER)
            ELSE NULL
          END"#
    )
}

/// Personal age on 31 December of the competition year.
fn sql_person_age(alias: &str, competition_year: i64) -> String {
    let birth_year = sql_birth_year(alias);
    format!("({competition_year} - {birth_year})")
}

/// Award age: personal, or team aggregate. NULL if any teammate has no birth date.
/// `agg` is `MIN` (youngest, for veteran floors) or `MAX` (oldest, for junior ceilings).
fn sql_award_age(competition_year: i64, agg: &str) -> String {
    let person = sql_person_age("sp", competition_year);
    let teammate = sql_person_age("tm", competition_year);
    format!(
        r#"(CASE
            WHEN sp.team_id IS NULL THEN {person}
            WHEN EXISTS (
                SELECT 1 FROM start_protocol tm
                WHERE tm.team_id = sp.team_id AND ({teammate}) IS NULL
            ) THEN NULL
            ELSE (
                SELECT {agg}({teammate})
                FROM start_protocol tm
                WHERE tm.team_id = sp.team_id
            )
          END)"#
    )
}

fn competition_year(conn: &Connection) -> Option<i64> {
    let settings = get_settings(conn).ok()?;
    NaiveDate::parse_from_str(settings.competition_date.trim(), "%Y-%m-%d")
        .ok()
        .map(|d| i64::from(d.year()))
}

#[derive(Debug, Serialize, Clone)]
pub struct FormatSettings {
    pub format_id: i64,
    pub format_name: String,
    pub control_minutes: Option<i64>,
    pub penalty_per_minute: Option<i64>,
    pub dq_minutes: Option<i64>,
    pub finish_cp: Option<i64>,
    pub competition_start_time: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct ParticipantMeta {
    pub id: Option<i64>,
    pub chip_raw_id: Option<String>,
    pub participant_id: String,
    pub name: String,
    pub start_station_id: i64,
    pub start_time: String,
    pub source_row: Option<i64>,
    /// Original finish-dump course (CSV). Orienteering scoring may use assign_course instead.
    pub course_name: String,
}

#[derive(Debug, Serialize)]
pub struct MarkRow {
    pub seq: i64,
    pub cp_number: i64,
    pub mark_time: String,
}

#[derive(Debug, Serialize)]
pub struct ExcludedLegRow {
    pub from_cp: i64,
    pub to_cp: i64,
    pub direction: String,
    pub apply_mode: String,
    pub max_leg_seconds: Option<i64>,
    pub source: String,
}

#[derive(Debug, Serialize)]
pub struct CorrectionRow {
    pub id: i64,
    /// Surrogate finish-dump id; NULL = global correction.
    pub finish_participant_id: Option<i64>,
    pub scope: String,
    pub source_table: String,
    pub correction_type: String,
    pub payload: Value,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct ExclusionRuleRow {
    pub id: i64,
    /// Surrogate finish-dump id; NULL = global/format rule.
    pub finish_participant_id: Option<i64>,
    pub format_id: Option<i64>,
    pub format_name: Option<String>,
    pub course_id: Option<i64>,
    pub course_name: Option<String>,
    pub from_cp: i64,
    pub to_cp: i64,
    pub direction: String,
    pub apply_mode: String,
    pub max_leg_seconds: Option<i64>,
    pub created_at: String,
    pub scope: String,
}

#[derive(Debug, Serialize)]
pub struct ParticipantDetails {
    pub participant: ParticipantMeta,
    pub result: Option<ResultRow>,
    pub anomalies: Vec<ParticipantAnomaly>,
    pub anomalies_history: Vec<ParticipantAnomaly>,
    pub raw_marks: Vec<MarkRow>,
    pub corrected_marks: Vec<MarkRow>,
    pub excluded_legs: Vec<ExcludedLegRow>,
    pub corrections: Vec<CorrectionRow>,
}

#[derive(Debug, Serialize, Clone)]
pub struct ParticipantAnomaly {
    pub anomaly_type: String,
    pub title: String,
    pub details: String,
    pub payload: Value,
    pub resolved: bool,
    pub resolved_correction_id: Option<i64>,
    pub resolved_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AnomalyScanSummary {
    pub participants_checked: i64,
    pub participants_with_anomalies: i64,
    pub anomalies_total: i64,
    pub by_type: BTreeMap<String, i64>,
    pub potential_anomalies: Vec<PotentialAnomaly>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PotentialAnomaly {
    pub anomaly_type: String,
    pub title: String,
    pub details: String,
    pub payload: Value,
}

#[derive(Debug, Serialize, Clone)]
pub struct AnomalyListItem {
    pub id: i64,
    pub scope: String,
    pub anomaly_type: String,
    pub title: String,
    pub details: String,
    pub is_potential: bool,
    pub resolved: bool,
    pub participant_id: Option<String>,
    pub name: Option<String>,
    pub result_id: Option<i64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct AnomalyListResponse {
    pub items: Vec<AnomalyListItem>,
    pub day_shift_total: i64,
    pub day_shift_resolved: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct CpRemapSuggestion {
    pub finish_participant_id: i64,
    pub participant_id: String,
    pub name: String,
    pub result_id: Option<i64>,
    pub mark_seq: i64,
    pub mark_time: String,
    pub from_cp: i64,
    pub to_cp: i64,
    pub suggested_cp: i64,
    pub action: String,
    pub confidence: String,
    pub cost_keep: f64,
    pub cost_remap: f64,
    pub reason: String,
    pub already_applied: bool,
    pub prev_cp: Option<i64>,
    pub next_cp: Option<i64>,
    pub context_cps: Vec<i64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct CpRemapAnalyzeSummary {
    pub from_cp: i64,
    pub to_cp: i64,
    pub participants_with_from_cp: i64,
    pub suggestions: Vec<CpRemapSuggestion>,
    pub remap_suggested: i64,
    pub keep_suggested: i64,
    pub high_confidence_remaps: i64,
    pub missing_map_positions: bool,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CpRemapApplyItem {
    pub finish_participant_id: i64,
    pub from_cp: i64,
    pub to_cp: i64,
    pub mark_time: String,
    pub seq: Option<i64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct CpRemapApplySummary {
    pub inserted: i64,
    pub skipped_existing: i64,
    pub failed: i64,
}

#[derive(Debug, Serialize)]
pub struct ErrorRow {
    pub result_id: i64,
    pub participant_id: String,
    pub name: String,
    pub description: String,
    pub diagnostics_json: String,
}

#[derive(Debug, Serialize)]
pub struct BulkAnomalyCorrectionSummary {
    pub participants_with_anomaly: i64,
    pub inserted: i64,
    pub already_corrected: i64,
}

#[derive(Debug, Serialize)]
pub struct BulkAnomalyRollbackSummary {
    pub removed: i64,
}

#[derive(Debug, Serialize)]
pub struct AnomalyBulkActionsState {
    pub can_apply_day_shift_24h: bool,
    pub can_rollback_day_shift_24h: bool,
    pub available_apply_count: i64,
    pub applied_count: i64,
}

pub fn open_and_init_db(db_path: &Path) -> Result<Connection, String> {
    let conn = Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    register_search_functions(&conn)?;
    init_db(&conn)?;
    ensure_schema_extras(&conn)?;
    Ok(conn)
}

/// Unicode-aware lowercase for search (SQLite LOWER/LIKE are ASCII-only for Cyrillic).
fn normalize_search_text(value: &str) -> String {
    value
        .to_lowercase()
        .replace('ё', "е")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn search_like_pattern(query: &str) -> Option<String> {
    let normalized = normalize_search_text(query);
    if normalized.is_empty() {
        None
    } else {
        Some(format!("%{normalized}%"))
    }
}

fn register_search_functions(conn: &Connection) -> Result<(), String> {
    conn.create_scalar_function(
        "u_lower",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let value = ctx.get::<Option<String>>(0)?.unwrap_or_default();
            Ok(normalize_search_text(&value))
        },
    )
    .map_err(|e| format!("register u_lower: {e}"))?;
    Ok(())
}

fn table_has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| format!("pragma table_info({table}): {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| format!("query table_info({table}): {e}"))?;
    for row in rows {
        let name = row.map_err(|e| format!("read table_info({table}): {e}"))?;
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn ensure_schema_extras(conn: &Connection) -> Result<(), String> {
    if !table_has_column(conn, "start_protocol", "team_id")? {
        conn.execute(
            "ALTER TABLE start_protocol ADD COLUMN team_id INTEGER NULL",
            [],
        )
        .map_err(|e| format!("add start_protocol.team_id: {e}"))?;
    }
    if !table_has_column(conn, "start_protocol", "chip_number")? {
        conn.execute(
            "ALTER TABLE start_protocol ADD COLUMN chip_number INTEGER NULL",
            [],
        )
        .map_err(|e| format!("add start_protocol.chip_number: {e}"))?;
    }
    conn.execute(
        r#"
        UPDATE start_protocol
        SET chip_number = CAST(TRIM(participant_id) AS INTEGER)
        WHERE (chip_number IS NULL OR chip_number <= 0)
          AND TRIM(participant_id) GLOB '[0-9]*'
          AND TRIM(participant_id) NOT GLOB '*[^0-9]*'
        "#,
        [],
    )
    .map_err(|e| format!("fill start_protocol.chip_number: {e}"))?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_start_protocol_team ON start_protocol(team_id)",
        [],
    )
    .map_err(|e| format!("create idx_start_protocol_team: {e}"))?;
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS award_groups (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            gender_mode TEXT NOT NULL DEFAULT 'any',
            sort_order INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS award_group_formats (
            award_group_id INTEGER NOT NULL,
            format_id INTEGER NOT NULL,
            PRIMARY KEY (award_group_id, format_id),
            FOREIGN KEY (award_group_id) REFERENCES award_groups(id) ON DELETE CASCADE,
            FOREIGN KEY (format_id) REFERENCES start_protocol_formats(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_award_group_formats_format
            ON award_group_formats(format_id);
        CREATE TABLE IF NOT EXISTS cp_legend_types (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            type_name TEXT NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS cp_legends (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            cp_number INTEGER NOT NULL UNIQUE,
            name TEXT NOT NULL,
            cp_type_id INTEGER NULL,
            map_x REAL NULL,
            map_y REAL NULL,
            FOREIGN KEY (cp_type_id) REFERENCES cp_legend_types(id)
        );
        CREATE INDEX IF NOT EXISTS idx_cp_legends_number ON cp_legends(cp_number);
        "#,
    )
    .map_err(|e| format!("ensure award_groups schema: {e}"))?;
    if !table_has_column(conn, "award_groups", "min_age")? {
        conn.execute(
            "ALTER TABLE award_groups ADD COLUMN min_age INTEGER NULL",
            [],
        )
        .map_err(|e| format!("add award_groups.min_age: {e}"))?;
    }
    if !table_has_column(conn, "award_groups", "max_age")? {
        conn.execute(
            "ALTER TABLE award_groups ADD COLUMN max_age INTEGER NULL",
            [],
        )
        .map_err(|e| format!("add award_groups.max_age: {e}"))?;
    }
    migrate_cp_legends_type_dictionary(conn)?;
    migrate_cp_legends_map_positions(conn)?;
    ensure_map_georef_schema(conn)?;
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS format_cp_type_rules (
            format_id INTEGER NOT NULL,
            cp_type_id INTEGER NOT NULL,
            max_count INTEGER NULL,
            PRIMARY KEY (format_id, cp_type_id),
            FOREIGN KEY (format_id) REFERENCES start_protocol_formats(id) ON DELETE CASCADE,
            FOREIGN KEY (cp_type_id) REFERENCES cp_legend_types(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_format_cp_type_rules_type
            ON format_cp_type_rules(cp_type_id);
        CREATE TABLE IF NOT EXISTS event_anomalies (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            anomaly_type TEXT NOT NULL,
            title TEXT NOT NULL,
            details TEXT NOT NULL,
            payload_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        "#,
    )
    .map_err(|e| format!("ensure format_cp_type_rules schema: {e}"))?;
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS courses (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS course_controls (
            course_id INTEGER NOT NULL,
            seq INTEGER NOT NULL,
            cp_number INTEGER NOT NULL,
            PRIMARY KEY (course_id, seq),
            FOREIGN KEY (course_id) REFERENCES courses(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_course_controls_course ON course_controls(course_id);
        "#,
    )
    .map_err(|e| format!("ensure courses schema: {e}"))?;
    if !table_has_column(conn, "participants", "course_name")? {
        conn.execute(
            "ALTER TABLE participants ADD COLUMN course_name TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|e| format!("add participants.course_name: {e}"))?;
    }
    if !table_has_column(conn, "leg_exclusion_rules", "course_id")? {
        conn.execute(
            "ALTER TABLE leg_exclusion_rules ADD COLUMN course_id INTEGER NULL",
            [],
        )
        .map_err(|e| format!("add leg_exclusion_rules.course_id: {e}"))?;
    }
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_leg_exclusion_rules_course ON leg_exclusion_rules(course_id)",
        [],
    )
        .map_err(|e| format!("create idx_leg_exclusion_rules_course: {e}"))?;
    if !table_has_column(conn, "course_controls", "random_order")? {
        conn.execute(
            "ALTER TABLE course_controls ADD COLUMN random_order INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("add course_controls.random_order: {e}"))?;
    }
    if !table_has_column(conn, "courses", "length_meters")? {
        conn.execute(
            "ALTER TABLE courses ADD COLUMN length_meters INTEGER NULL",
            [],
        )
        .map_err(|e| format!("add courses.length_meters: {e}"))?;
    }
    if !table_has_column(conn, "courses", "climb_meters")? {
        conn.execute(
            "ALTER TABLE courses ADD COLUMN climb_meters INTEGER NULL",
            [],
        )
        .map_err(|e| format!("add courses.climb_meters: {e}"))?;
    }
    if !table_has_column(conn, "courses", "legs_json")? {
        conn.execute(
            "ALTER TABLE courses ADD COLUMN legs_json TEXT NOT NULL DEFAULT '[]'",
            [],
        )
        .map_err(|e| format!("add courses.legs_json: {e}"))?;
    }
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS phone_chip_imports (
            queue_id TEXT PRIMARY KEY,
            imported_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS field_ops (
            op_id TEXT PRIMARY KEY,
            device_id TEXT NOT NULL,
            device_seq INTEGER NOT NULL,
            op_type TEXT NOT NULL,
            clock_ms INTEGER NOT NULL,
            actor TEXT NOT NULL DEFAULT '',
            payload_json TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_field_ops_device_seq
            ON field_ops(device_id, device_seq);
        CREATE TABLE IF NOT EXISTS field_cursors (
            device_id TEXT PRIMARY KEY,
            max_seq INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS field_queue_finishes (
            queue_id TEXT PRIMARY KEY,
            finish_participant_id INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS field_correction_map (
            correction_id TEXT PRIMARY KEY,
            local_correction_id INTEGER NOT NULL,
            source_table TEXT NOT NULL DEFAULT 'manual_corrections'
        );
        CREATE TABLE IF NOT EXISTS field_exclusion_map (
            exclusion_id TEXT PRIMARY KEY,
            local_rule_id INTEGER NOT NULL
        );
        "#,
    )
    .map_err(|e| format!("ensure phone_chip_imports / field_sync: {e}"))?;
    ensure_start_protocol_courses_schema(conn)?;
    Ok(())
}

fn ensure_start_protocol_courses_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS start_protocol_courses (
            protocol_id INTEGER NOT NULL,
            course_name TEXT NOT NULL,
            PRIMARY KEY (protocol_id, course_name),
            FOREIGN KEY (protocol_id) REFERENCES start_protocol(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_start_protocol_courses_name
            ON start_protocol_courses(course_name);
        INSERT OR IGNORE INTO start_protocol_courses(protocol_id, course_name)
        SELECT id, TRIM(format_name)
        FROM start_protocol
        WHERE TRIM(IFNULL(format_name, '')) <> '';
        "#,
    )
    .map_err(|e| format!("ensure start_protocol_courses: {e}"))?;
    Ok(())
}

fn migrate_cp_legends_type_dictionary(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS cp_legend_types (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            type_name TEXT NOT NULL UNIQUE
        );
        "#,
    )
    .map_err(|e| format!("ensure cp_legend_types: {e}"))?;

    if !table_has_column(conn, "cp_legends", "cp_type_id")? {
        conn.execute(
            "ALTER TABLE cp_legends ADD COLUMN cp_type_id INTEGER NULL",
            [],
        )
        .map_err(|e| format!("add cp_legends.cp_type_id: {e}"))?;
    }
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_cp_legends_type ON cp_legends(cp_type_id)",
        [],
    )
    .map_err(|e| format!("create idx_cp_legends_type: {e}"))?;

    // Migrate legacy free-text cp_type column into the dictionary, if present.
    if table_has_column(conn, "cp_legends", "cp_type")? {
        let mut stmt = conn
            .prepare(
                r#"
                SELECT DISTINCT TRIM(cp_type)
                FROM cp_legends
                WHERE cp_type IS NOT NULL
                  AND TRIM(cp_type) <> ''
                  AND cp_type_id IS NULL
                "#,
            )
            .map_err(|e| format!("prepare cp_type migration: {e}"))?;
        let names: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| format!("query distinct cp_type: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("read distinct cp_type: {e}"))?;
        drop(stmt);
        for name in names {
            let type_id = ensure_cp_type_id(conn, &name)?;
            conn.execute(
                r#"
                UPDATE cp_legends
                SET cp_type_id = ?
                WHERE cp_type_id IS NULL
                  AND TRIM(IFNULL(cp_type, '')) = ?
                "#,
                params![type_id, name],
            )
            .map_err(|e| format!("backfill cp_type_id for «{name}»: {e}"))?;
        }
    }
    Ok(())
}

fn migrate_cp_legends_map_positions(conn: &Connection) -> Result<(), String> {
    if !table_has_column(conn, "cp_legends", "map_x")? {
        conn.execute("ALTER TABLE cp_legends ADD COLUMN map_x REAL NULL", [])
            .map_err(|e| format!("add cp_legends.map_x: {e}"))?;
    }
    if !table_has_column(conn, "cp_legends", "map_y")? {
        conn.execute("ALTER TABLE cp_legends ADD COLUMN map_y REAL NULL", [])
            .map_err(|e| format!("add cp_legends.map_y: {e}"))?;
    }
    Ok(())
}

const START_PROTOCOL_ROW_SELECT: &str = r#"
    sp.id,
    sp.participant_id,
    sp.name,
    sp.format_id,
    sp.format_name,
    sp.gender,
    sp.birth_date_raw,
    sp.birth_date_iso,
    sp.source_row,
    sp.team_id,
    CASE
        WHEN sp.team_id IS NULL THEN 0
        ELSE (
            SELECT COUNT(*) FROM start_protocol tsz
            WHERE tsz.team_id = sp.team_id
        )
    END AS team_size,
    CASE
        WHEN sp.team_id IS NULL THEN ''
        ELSE COALESCE((
            SELECT GROUP_CONCAT(tsz.participant_id || ' ' || tsz.name, ' · ')
            FROM start_protocol tsz
            WHERE tsz.team_id = sp.team_id AND tsz.id <> sp.id
        ), '')
    END AS teammates,
    EXISTS(
        SELECT 1 FROM participants p
        WHERE TRIM(p.participant_id) GLOB '[0-9]*'
          AND TRIM(p.participant_id) NOT GLOB '*[^0-9]*'
          AND TRIM(sp.participant_id) GLOB '[0-9]*'
          AND TRIM(sp.participant_id) NOT GLOB '*[^0-9]*'
          AND CAST(TRIM(p.participant_id) AS INTEGER) = CAST(TRIM(sp.participant_id) AS INTEGER)
    ) as has_result,
    sp.chip_number
"#;

fn map_start_protocol_row(
    r: &rusqlite::Row<'_>,
    incomplete_idx: usize,
    missing_idx: usize,
) -> rusqlite::Result<StartProtocolRow> {
    Ok(StartProtocolRow {
        id: r.get(0)?,
        participant_id: r.get(1)?,
        name: r.get(2)?,
        format_id: r.get(3)?,
        format_name: r.get(4)?,
        gender: r.get(5)?,
        birth_date_raw: r.get(6)?,
        birth_date_iso: r.get(7)?,
        source_row: r.get(8)?,
        team_id: r.get(9)?,
        team_size: r.get(10)?,
        teammates: r.get(11)?,
        has_result: r.get(12)?,
        chip_number: r.get(13)?,
        is_incomplete: r.get(incomplete_idx)?,
        missing_format: r.get(missing_idx)?,
        courses: Vec::new(),
    })
}

pub fn init_db(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS participants (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            participant_id TEXT NOT NULL,
            chip_raw_id TEXT NULL,
            name TEXT NOT NULL,
            start_station_id INTEGER NOT NULL,
            start_time TEXT NOT NULL,
            source_row INTEGER,
            course_name TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE IF NOT EXISTS courses (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS course_controls (
            course_id INTEGER NOT NULL,
            seq INTEGER NOT NULL,
            cp_number INTEGER NOT NULL,
            PRIMARY KEY (course_id, seq),
            FOREIGN KEY (course_id) REFERENCES courses(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_course_controls_course ON course_controls(course_id);

        CREATE TABLE IF NOT EXISTS marks_raw (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            finish_participant_id INTEGER NOT NULL,
            seq INTEGER NOT NULL,
            cp_number INTEGER NOT NULL,
            mark_time TEXT NOT NULL,
            FOREIGN KEY (finish_participant_id) REFERENCES participants(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS corrections (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            finish_participant_id INTEGER NOT NULL,
            correction_type TEXT NOT NULL,
            payload_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (finish_participant_id) REFERENCES participants(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS leg_exclusion_rules (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            finish_participant_id INTEGER NULL,
            format_id INTEGER NULL,
            from_cp INTEGER NOT NULL,
            to_cp INTEGER NOT NULL,
            direction TEXT NOT NULL DEFAULT 'forward',
            apply_mode TEXT NOT NULL DEFAULT 'once',
            max_leg_seconds INTEGER NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (finish_participant_id) REFERENCES participants(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS manual_corrections (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            finish_participant_id INTEGER NULL,
            correction_type TEXT NOT NULL,
            payload_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (finish_participant_id) REFERENCES participants(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS results (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            finish_participant_id INTEGER NULL,
            chip_raw_id TEXT NULL,
            participant_id TEXT NOT NULL,
            name TEXT NOT NULL,
            status TEXT NOT NULL,
            points_raw INTEGER NOT NULL,
            penalty_points INTEGER NOT NULL,
            points_final INTEGER NOT NULL,
            elapsed_seconds INTEGER NOT NULL,
            delay_seconds INTEGER NOT NULL,
            penalty_minutes INTEGER NOT NULL,
            diagnostics_json TEXT NOT NULL,
            computed_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_results_chip ON results(participant_id, name);

        CREATE TABLE IF NOT EXISTS participant_anomalies (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            finish_participant_id INTEGER NOT NULL,
            anomaly_type TEXT NOT NULL,
            title TEXT NOT NULL,
            details TEXT NOT NULL,
            payload_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (finish_participant_id) REFERENCES participants(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS event_anomalies (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            anomaly_type TEXT NOT NULL,
            title TEXT NOT NULL,
            details TEXT NOT NULL,
            payload_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE TABLE IF NOT EXISTS start_protocol (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            participant_id TEXT NOT NULL,
            name TEXT NOT NULL,
            format_id INTEGER NULL,
            format_name TEXT NOT NULL DEFAULT '',
            gender TEXT NULL,
            birth_date_raw TEXT NULL,
            birth_date_iso TEXT NULL,
            source_row INTEGER NULL,
            team_id INTEGER NULL,
            UNIQUE(participant_id, name)
        );
        CREATE TABLE IF NOT EXISTS start_protocol_formats (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            format_name TEXT NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS format_settings (
            format_id INTEGER PRIMARY KEY,
            control_minutes INTEGER NULL,
            penalty_per_minute INTEGER NULL,
            dq_minutes INTEGER NULL,
            finish_cp INTEGER NULL,
            competition_start_time TEXT NULL
        );
        CREATE TABLE IF NOT EXISTS award_groups (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            gender_mode TEXT NOT NULL DEFAULT 'any',
            min_age INTEGER NULL,
            max_age INTEGER NULL,
            sort_order INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS award_group_formats (
            award_group_id INTEGER NOT NULL,
            format_id INTEGER NOT NULL,
            PRIMARY KEY (award_group_id, format_id),
            FOREIGN KEY (award_group_id) REFERENCES award_groups(id) ON DELETE CASCADE,
            FOREIGN KEY (format_id) REFERENCES start_protocol_formats(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_award_group_formats_format
            ON award_group_formats(format_id);
        CREATE TABLE IF NOT EXISTS cp_legend_types (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            type_name TEXT NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS cp_legends (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            cp_number INTEGER NOT NULL UNIQUE,
            name TEXT NOT NULL,
            cp_type_id INTEGER NULL,
            map_x REAL NULL,
            map_y REAL NULL,
            FOREIGN KEY (cp_type_id) REFERENCES cp_legend_types(id)
        );
        CREATE INDEX IF NOT EXISTS idx_cp_legends_number ON cp_legends(cp_number);
        CREATE TABLE IF NOT EXISTS format_cp_type_rules (
            format_id INTEGER NOT NULL,
            cp_type_id INTEGER NOT NULL,
            max_count INTEGER NULL,
            PRIMARY KEY (format_id, cp_type_id),
            FOREIGN KEY (format_id) REFERENCES start_protocol_formats(id) ON DELETE CASCADE,
            FOREIGN KEY (cp_type_id) REFERENCES cp_legend_types(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_format_cp_type_rules_type
            ON format_cp_type_rules(cp_type_id);
        CREATE INDEX IF NOT EXISTS idx_participants_bib ON participants(participant_id);
        CREATE INDEX IF NOT EXISTS idx_marks_raw_finish ON marks_raw(finish_participant_id);
        CREATE INDEX IF NOT EXISTS idx_corrections_finish ON corrections(finish_participant_id, id);
        CREATE INDEX IF NOT EXISTS idx_leg_exclusion_rules_finish ON leg_exclusion_rules(finish_participant_id, id);
        CREATE INDEX IF NOT EXISTS idx_leg_exclusion_rules_format ON leg_exclusion_rules(format_id, id);
        CREATE INDEX IF NOT EXISTS idx_manual_corrections_finish ON manual_corrections(finish_participant_id, id);
        CREATE INDEX IF NOT EXISTS idx_results_finish ON results(finish_participant_id);
        CREATE INDEX IF NOT EXISTS idx_results_chip_raw ON results(chip_raw_id);
        CREATE INDEX IF NOT EXISTS idx_participant_anomalies_finish
            ON participant_anomalies(finish_participant_id, anomaly_type);
        CREATE INDEX IF NOT EXISTS idx_start_protocol_chip ON start_protocol(participant_id);
        CREATE INDEX IF NOT EXISTS idx_start_protocol_format ON start_protocol(format_name);
        CREATE INDEX IF NOT EXISTS idx_start_protocol_name ON start_protocol(name);
        CREATE INDEX IF NOT EXISTS idx_start_protocol_format_id ON start_protocol(format_id);
        CREATE TABLE IF NOT EXISTS start_protocol_courses (
            protocol_id INTEGER NOT NULL,
            course_name TEXT NOT NULL,
            PRIMARY KEY (protocol_id, course_name),
            FOREIGN KEY (protocol_id) REFERENCES start_protocol(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_start_protocol_courses_name
            ON start_protocol_courses(course_name);
        "#,
    )
    .map_err(|e| format!("init schema: {e}"))?;

    for (k, v) in [
        ("control_minutes", "240".to_string()),
        ("penalty_per_minute", "1".to_string()),
        ("dq_minutes", "15".to_string()),
        ("finish_cp", "240".to_string()),
        ("start_mode", "station".to_string()),
        ("start_cp", "241".to_string()),
        ("competition_date", "".to_string()),
        ("competition_start_time", "".to_string()),
        ("sport_kind", "rogaine".to_string()),
        ("punching_system", "sfr".to_string()),
    ] {
        conn.execute(
            "INSERT OR IGNORE INTO settings(key, value) VALUES(?, ?)",
            params![k, v],
        )
        .map_err(|e| format!("init settings: {e}"))?;
    }
    Ok(())
}

#[derive(Debug, Serialize, Clone)]
pub struct DataPresenceCounts {
    pub finish_participants: i64,
    pub start_protocol: i64,
    pub cp_legends: i64,
    pub courses: i64,
}

pub fn get_data_presence_counts(conn: &Connection) -> Result<DataPresenceCounts, String> {
    let finish_participants: i64 = conn
        .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
        .map_err(|e| format!("count participants: {e}"))?;
    let start_protocol: i64 = conn
        .query_row("SELECT COUNT(*) FROM start_protocol", [], |r| r.get(0))
        .map_err(|e| format!("count start_protocol: {e}"))?;
    let cp_legends: i64 = conn
        .query_row("SELECT COUNT(*) FROM cp_legends", [], |r| r.get(0))
        .map_err(|e| format!("count cp_legends: {e}"))?;
    let courses: i64 = conn
        .query_row("SELECT COUNT(*) FROM courses", [], |r| r.get(0))
        .map_err(|e| format!("count courses: {e}"))?;
    Ok(DataPresenceCounts {
        finish_participants,
        start_protocol,
        cp_legends,
        courses,
    })
}

pub fn import_csv_content(
    conn: &mut Connection,
    csv_content: &str,
    reset: bool,
) -> Result<ImportSummary, String> {
    let delimiter = detect_csv_delimiter(csv_content);
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(true)
        .flexible(true)
        .from_reader(csv_content.as_bytes());

    let headers = reader
        .headers()
        .map_err(|e| CsvFormatError(format!("CSV read header: {e}")).to_string())?
        .clone();
    if headers.len() < 10 {
        return Err(
            CsvFormatError("CSV header has too few columns (expected at least 10)".into())
                .to_string(),
        );
    }

    // (optional chip_raw_id, bib_id/C, name, course/E, start_station, start_time, source_row, marks)
    let mut rows_to_insert: Vec<(
        Option<String>,
        String,
        String,
        String,
        i64,
        String,
        i64,
        Vec<(i64, i64, String)>,
    )> = Vec::new();

    for (idx, row) in reader.records().enumerate() {
        let source_row = idx as i64 + 2;
        let rec = row.map_err(|e| CsvFormatError(format!("Row {source_row}: {e}")).to_string())?;
        if record_is_blank(&rec) {
            continue;
        }
        let first = rec.get(0).unwrap_or("").trim();
        if first.starts_with(FOOTER_PREFIX) {
            continue;
        }
        if rec.len() < 10 {
            return Err(CsvFormatError(format!(
                "Row {source_row}: too few columns (expected at least 10)"
            ))
            .to_string());
        }

        let chip_raw_id = optional_chip_raw_id(&field(&rec, 1));
        let bib_id = field(&rec, 2);
        let name = field(&rec, 3);
        let course_name = field(&rec, 4);
        let start_station_raw = field(&rec, 7);
        let start_time_raw = field(&rec, 8);

        // Trailing empty / summary rows from SFR export.
        if bib_id.is_empty() && name.is_empty() {
            continue;
        }

        let mut marks: Vec<(i64, i64, String)> = Vec::new();
        let mut seq: i64 = 1;
        let mut i = 9;
        while i + 1 < rec.len() {
            let cp_raw = field(&rec, i);
            let ts_raw = field(&rec, i + 1);
            if cp_raw.is_empty() && ts_raw.is_empty() {
                i += 2;
                continue;
            }
            if cp_raw.is_empty() || ts_raw.is_empty() {
                return Err(CsvFormatError(format!(
                    "Row {source_row}: CP/time pair is incomplete at columns {}/{}",
                    i + 1,
                    i + 2
                ))
                .to_string());
            }
            let cp_number = cp_raw.parse::<i64>().map_err(|_| {
                CsvFormatError(format!("Row {source_row}: invalid CP number '{cp_raw}'"))
                    .to_string()
            })?;
            parse_time(&ts_raw).map_err(|_| {
                CsvFormatError(format!("Row {source_row}: invalid mark time '{ts_raw}'"))
                    .to_string()
            })?;
            marks.push((seq, cp_number, ts_raw));
            seq += 1;
            i += 2;
        }

        // DNS / no start punch: SFR leaves start st id and Start time empty
        // but may still include later punches. Take the first punch as fallback.
        let start_station_id = if start_station_raw.is_empty() {
            match marks.first() {
                Some((_, cp, _)) => *cp,
                None => continue,
            }
        } else {
            start_station_raw.parse::<i64>().map_err(|_| {
                CsvFormatError(format!(
                    "Row {source_row}: invalid start station id '{start_station_raw}'"
                ))
                .to_string()
            })?
        };
        let start_time = if start_time_raw.is_empty() {
            match marks.first() {
                Some((_, _, ts)) => ts.clone(),
                None => continue,
            }
        } else {
            start_time_raw
        };
        if bib_id.is_empty() || name.is_empty() {
            return Err(CsvFormatError(format!(
                "Row {source_row}: required columns invalid (id/name/start station/start time)"
            ))
            .to_string());
        }
        parse_time(&start_time).map_err(|_| {
            CsvFormatError(format!(
                "Row {source_row}: invalid start time '{start_time}'"
            ))
            .to_string()
        })?;

        rows_to_insert.push((
            chip_raw_id,
            bib_id,
            name,
            course_name,
            start_station_id,
            start_time,
            source_row,
            marks,
        ));
    }

    if rows_to_insert.is_empty() {
        return Err(CsvFormatError("CSV has no valid participants".into()).to_string());
    }

    // Orient: one bib per course is required. Rogaine: same bib on two chips is an
    // anomaly after scoring (`duplicate_bib_in_finish`), not an import reject.
    if is_course_order_kind(&get_settings(conn)?.sport_kind) {
        let mut first_row_by_entry: BTreeMap<(String, String), i64> = BTreeMap::new();
        for (_chip_raw_id, bib, _name, course, _st, _st_time, source_row, _) in &rows_to_insert {
            let key = (bib.clone(), course_key(course));
            if let Some(prev_row) = first_row_by_entry.insert(key, *source_row) {
                let course_label = if course.trim().is_empty() {
                    "без дистанции".to_string()
                } else {
                    format!("дистанция «{}»", course.trim())
                };
                return Err(CsvFormatError(format!(
                    "Row {source_row}: повторяется id '{bib}' ({course_label}, также строка {prev_row})."
                ))
                .to_string());
            }
        }
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("start transaction: {e}"))?;
    if reset {
        reset_import_data(&tx).map_err(|e| format!("reset data: {e}"))?;
    }
    // merge (reset=false): keep existing finish dump; only insert new participant_ids below.

    {
        let mut stmt = tx
            .prepare(
                r#"
                INSERT INTO participants(
                    participant_id, chip_raw_id, name, start_station_id, start_time, source_row, course_name
                ) VALUES(?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .map_err(|e| format!("prepare participants insert: {e}"))?;
        let mut mark_stmt = tx
            .prepare(
                "INSERT INTO marks_raw(finish_participant_id, seq, cp_number, mark_time) VALUES(?, ?, ?, ?)",
            )
            .map_err(|e| format!("prepare marks insert: {e}"))?;
        let mut exists_stmt = tx
            .prepare(
                r#"
                SELECT 1 FROM participants
                WHERE participant_id = ?1
                  AND TRIM(IFNULL(course_name, '')) = TRIM(IFNULL(?2, ''))
                LIMIT 1
                "#,
            )
            .map_err(|e| format!("prepare participants exists: {e}"))?;

        for (chip_raw_id, bib_id, name, course_name, st, st_time, source_row, marks) in &rows_to_insert {
            if !reset {
                let exists = exists_stmt
                    .exists(params![bib_id, course_name])
                    .map_err(|e| format!("check existing participant: {e}"))?;
                if exists {
                    continue;
                }
            }
            stmt.execute(params![
                bib_id,
                chip_raw_id,
                name,
                st,
                st_time,
                source_row,
                course_name
            ])
                .map_err(|e| format!("insert participant row {source_row}: {e}"))?;
            let finish_id = tx.last_insert_rowid();
            for (seq, cp_number, mark_time) in marks {
                mark_stmt
                    .execute(params![finish_id, seq, cp_number, mark_time])
                    .map_err(|e| format!("insert mark for finish {finish_id}: {e}"))?;
            }
        }
    }

    recalculate_tx(&tx)?;
    let participants_count: i64 = tx
        .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
        .map_err(|e| format!("count participants: {e}"))?;
    let results_count: i64 = tx
        .query_row("SELECT COUNT(*) FROM results", [], |r| r.get(0))
        .map_err(|e| format!("count results: {e}"))?;

    tx.commit()
        .map_err(|e| format!("commit import transaction: {e}"))?;
    Ok(ImportSummary {
        participants_count,
        results_count,
    })
}

const PHONE_CLEAR_CP: i64 = 243;

#[derive(Debug, Deserialize)]
struct PhoneSnapshotFile {
    /// Идентификатор старта с телефона; проверка — в `gate_phone_usb_import`.
    #[serde(default)]
    #[allow(dead_code)]
    slug: String,
    items: Vec<PhoneSnapshotItem>,
}

#[derive(Debug, Deserialize)]
struct PhoneSnapshotItem {
    id: String,
    uid: String,
    #[serde(rename = "logicalId")]
    logical_id: Option<i64>,
    #[serde(default)]
    punches: Vec<PhoneSnapshotPunch>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default, rename = "courseName")]
    course_name: Option<String>,
    #[serde(default)]
    dnf: bool,
    #[serde(default, rename = "chipNumber", alias = "chip_number")]
    chip_number: Option<i64>,
    /// Снимок везёт систему для журнала и очереди; счёт берёт систему из настроек старта.
    #[serde(default, rename = "punchingSystem", alias = "punching_system")]
    #[allow(dead_code)]
    punching_system: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PhoneSnapshotPunch {
    cp: i64,
    time: String,
}

/// Чипы из снимка телефона. Очередь на телефоне не меняется.
/// Повтор того же `id` пропускается. Каждый новый `queue_id` — отдельный финиш
/// (в т.ч. keep-both: тот же чип/номер на той же дистанции → две записи-конфликт).
/// Перезапись на телефоне переиспользует тот же `id` и сюда снова не попадает.
/// Тот же чип на другой дистанции — отдельный финиш.
/// Полная замена финиша (CSV reset) сбрасывает эту память.
pub fn import_phone_snapshot(conn: &mut Connection, body: &str) -> Result<PhoneImportSummary, String> {
    let snapshot: PhoneSnapshotFile = serde_json::from_str(body)
        .map_err(|e| format!("снимок очереди повреждён: {e}"))?;
    let known = load_phone_import_ids(conn)?;
    let mut seen = HashSet::new();
    let mut already_imported = 0_i64;
    let mut fresh = Vec::new();
    for item in snapshot.items {
        let id = item.id.trim().to_string();
        if id.is_empty() {
            return Err("в снимке чип без id".to_string());
        }
        if !seen.insert(id.clone()) || known.contains(&id) {
            already_imported += 1;
            continue;
        }
        fresh.push(PhoneSnapshotItem { id, ..item });
    }

    if fresh.is_empty() {
        return phone_import_summary(conn, 0, 0, already_imported, 0, 0);
    }

    let settings = get_settings(conn)?;
    let competition_date = NaiveDate::parse_from_str(settings.competition_date.trim(), "%Y-%m-%d")
        .map_err(|_| {
            "Укажите дату соревнования в настройках (ГГГГ-ММ-ДД): на чипе только время суток."
                .to_string()
        })?;
    let orient = is_course_order_kind(&settings.sport_kind);

    let mut prepared = Vec::new();
    let mut skipped_empty = 0_i64;
    let mut empty_labels = Vec::new();
    for item in &fresh {
        match prepare_phone_item(conn, item, competition_date, orient)? {
            Some(row) => prepared.push(row),
            None => {
                skipped_empty += 1;
                empty_labels.push(phone_item_label(item));
            }
        }
    }
    if prepared.is_empty() {
        if skipped_empty > 0 {
            return Err(format!(
                "{}: нет отметок. Чип в очереди телефона без старта/КП — уберите его из очереди или приложите после финиша.",
                empty_labels
                    .iter()
                    .map(|label| format!("чип {label}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        return phone_import_summary(conn, 0, 0, already_imported, 0, skipped_empty);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("start transaction: {e}"))?;
    let mut planned = Vec::new();
    for row in prepared {
        // Each fresh queue_id is its own finish — never merge by uid+bib+course
        // (that would erase keep-both conflicts). Overwrites reuse the same queue_id.
        planned.push((row, Vec::<i64>::new()));
    }
    let mut unmatched = 0_i64;
    let mut imported = 0_i64;
    let mut updated = 0_i64;
    {
        let mut participant_stmt = tx
            .prepare(
                r#"
                INSERT INTO participants(
                    participant_id, chip_raw_id, name, start_station_id, start_time, source_row, course_name
                ) VALUES(?, ?, ?, ?, ?, 0, ?)
                "#,
            )
            .map_err(|e| format!("prepare participants insert: {e}"))?;
        let mut update_stmt = tx
            .prepare(
                r#"
                UPDATE participants
                SET chip_raw_id = ?, name = ?, start_station_id = ?, start_time = ?, course_name = ?
                WHERE id = ?
                "#,
            )
            .map_err(|e| format!("prepare participants update: {e}"))?;
        let mut mark_stmt = tx
            .prepare(
                "INSERT INTO marks_raw(finish_participant_id, seq, cp_number, mark_time) VALUES(?, ?, ?, ?)",
            )
            .map_err(|e| format!("prepare marks insert: {e}"))?;
        let mut delete_marks_stmt = tx
            .prepare("DELETE FROM marks_raw WHERE finish_participant_id = ?")
            .map_err(|e| format!("prepare marks delete: {e}"))?;
        let mut delete_finish_stmt = tx
            .prepare("DELETE FROM participants WHERE id = ?")
            .map_err(|e| format!("prepare finish delete: {e}"))?;
        let mut seen_stmt = tx
            .prepare("INSERT OR IGNORE INTO phone_chip_imports(queue_id) VALUES(?)")
            .map_err(|e| format!("prepare phone import insert: {e}"))?;
        for (row, existing) in &planned {
            let finish_id = if let Some((keep_id, extras)) = existing.split_first() {
                update_stmt
                    .execute(params![
                        row.uid,
                        row.name,
                        row.start_station_id,
                        row.start_time,
                        row.course_name,
                        keep_id
                    ])
                    .map_err(|e| format!("update phone participant {}: {e}", row.bib))?;
                delete_marks_stmt
                    .execute(params![keep_id])
                    .map_err(|e| format!("clear phone marks for {}: {e}", row.bib))?;
                for extra_id in extras {
                    delete_finish_stmt
                        .execute(params![extra_id])
                        .map_err(|e| format!("remove duplicate phone finish {extra_id}: {e}"))?;
                }
                updated += 1;
                *keep_id
            } else {
                if !row.matched {
                    unmatched += 1;
                }
                participant_stmt
                    .execute(params![
                        row.bib,
                        row.uid,
                        row.name,
                        row.start_station_id,
                        row.start_time,
                        row.course_name
                    ])
                    .map_err(|e| format!("insert phone participant {}: {e}", row.bib))?;
                imported += 1;
                tx.last_insert_rowid()
            };
            for (seq, cp, mark_time) in &row.marks {
                mark_stmt
                    .execute(params![finish_id, seq, cp, mark_time])
                    .map_err(|e| format!("insert phone mark for {}: {e}", row.bib))?;
            }
            tx.execute(
                "DELETE FROM manual_corrections WHERE finish_participant_id = ? AND correction_type = ?",
                params![finish_id, DID_NOT_FINISH],
            )
            .map_err(|e| format!("clear dnf note: {e}"))?;
            if row.dnf {
                tx.execute(
                    r#"
                    INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
                    VALUES(?, ?, '{}')
                    "#,
                    params![finish_id, DID_NOT_FINISH],
                )
                .map_err(|e| format!("save dnf note: {e}"))?;
            }
            seen_stmt
                .execute(params![row.queue_id])
                .map_err(|e| format!("remember phone chip {}: {e}", row.queue_id))?;
        }
    }
    recalculate_tx(&tx)?;
    tx.commit()
        .map_err(|e| format!("commit phone import: {e}"))?;
    phone_import_summary(
        conn,
        imported,
        updated,
        already_imported,
        unmatched,
        skipped_empty,
    )
}

struct PreparedPhoneRow {
    queue_id: String,
    logical_id: Option<i64>,
    bib: String,
    uid: String,
    name: String,
    course_name: String,
    start_station_id: i64,
    start_time: String,
    marks: Vec<(i64, i64, String)>,
    matched: bool,
    dnf: bool,
}

fn phone_item_label(item: &PhoneSnapshotItem) -> String {
    item.logical_id
        .map(|id| id.to_string())
        .or_else(|| item.chip_number.filter(|id| *id > 0).map(|id| format!("чип {id}")))
        .unwrap_or_else(|| item.uid.clone())
}

fn phone_resolved_logical_id(
    conn: &Connection,
    item: &PhoneSnapshotItem,
) -> Result<Option<i64>, String> {
    if let Some(logical_id) = item.logical_id.filter(|id| *id > 0) {
        return Ok(Some(logical_id));
    }
    let Some(chip_number) = item.chip_number.filter(|id| *id > 0) else {
        return Ok(None);
    };
    let hits = protocol_hits_for_chip_number(conn, chip_number)?;
    if hits.len() == 1 {
        Ok(hits[0].0.trim().parse::<i64>().ok().filter(|id| *id > 0))
    } else {
        Ok(None)
    }
}

fn prepare_phone_item(
    conn: &Connection,
    item: &PhoneSnapshotItem,
    competition_date: NaiveDate,
    orient: bool,
) -> Result<Option<PreparedPhoneRow>, String> {
    let label = phone_item_label(item);
    let mut punches = Vec::new();
    for punch in &item.punches {
        if punch.cp == PHONE_CLEAR_CP || punch.cp <= 0 {
            continue;
        }
        let clock = NaiveTime::parse_from_str(punch.time.trim(), "%H:%M:%S").map_err(|_| {
            format!("чип {label}: неверное время отметки '{}'", punch.time)
        })?;
        punches.push((punch.cp, clock));
    }
    let dnf = item.dnf || is_dnf_uid(&item.uid);
    if punches.is_empty() {
        if !dnf {
            return Ok(None);
        }
        let (bib, name, course_name, matched) =
            phone_item_identity(conn, item, orient)?;
        let start_time = format!("{} 00:00:00", competition_date.format("%Y-%m-%d"));
        return Ok(Some(PreparedPhoneRow {
            queue_id: item.id.clone(),
            logical_id: phone_resolved_logical_id(conn, item)?,
            bib,
            uid: item.uid.clone(),
            name,
            course_name,
            start_station_id: 0,
            start_time,
            marks: Vec::new(),
            matched,
            dnf: true,
        }));
    }
    let stamped = stamp_clock_times(competition_date, &punches.iter().map(|(_, t)| *t).collect::<Vec<_>>());
    let marks: Vec<(i64, i64, String)> = punches
        .iter()
        .zip(stamped.iter())
        .enumerate()
        .map(|(idx, ((cp, _), dt))| {
            ((idx as i64) + 1, *cp, dt.format("%Y-%m-%d %H:%M:%S").to_string())
        })
        .collect();
    let settings = get_settings(conn)?;
    let start_cp = settings
        .start_cp
        .unwrap_or_else(|| default_start_cp_for(&settings.punching_system));
    let start_idx = punches
        .iter()
        .position(|(cp, _)| *cp == start_cp)
        .unwrap_or(0);
    let resolved_logical_id = phone_resolved_logical_id(conn, item)?;
    let (bib, name, course_name, matched) = match resolved_logical_id {
        Some(logical_id) => {
            let hits = protocol_hits_for_bib(conn, logical_id)?;
            let stamped_course = item
                .course_name
                .as_ref()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty());
            let stamped_name = item
                .name
                .as_ref()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty());
            if hits.len() == 1 {
                let (protocol_bib, protocol_name, format_name) = &hits[0];
                let course = stamped_course.unwrap_or_else(|| {
                    if orient {
                        format_name.clone()
                    } else {
                        String::new()
                    }
                });
                (
                    protocol_bib.clone(),
                    stamped_name.unwrap_or_else(|| protocol_name.clone()),
                    course,
                    true,
                )
            } else if stamped_name.is_some() && stamped_course.is_some() {
                (
                    logical_id.to_string(),
                    stamped_name.unwrap(),
                    stamped_course.unwrap(),
                    !hits.is_empty(),
                )
            } else {
                (
                    logical_id.to_string(),
                    stamped_name.unwrap_or_else(|| format!("чип {logical_id}")),
                    stamped_course.unwrap_or_default(),
                    false,
                )
            }
        }
        None => (item.uid.clone(), format!("чип {}", item.uid), String::new(), false),
    };
    Ok(Some(PreparedPhoneRow {
        queue_id: item.id.clone(),
        logical_id: resolved_logical_id,
        bib,
        uid: item.uid.clone(),
        name,
        course_name,
        start_station_id: punches[start_idx].0,
        start_time: marks[start_idx].2.clone(),
        marks,
        matched,
        dnf,
    }))
}

fn phone_item_identity(
    conn: &Connection,
    item: &PhoneSnapshotItem,
    orient: bool,
) -> Result<(String, String, String, bool), String> {
    let stamped_course = item
        .course_name
        .as_ref()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let stamped_name = item
        .name
        .as_ref()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let resolved_logical_id = phone_resolved_logical_id(conn, item)?;
    Ok(match resolved_logical_id {
        Some(logical_id) => {
            let hits = protocol_hits_for_bib(conn, logical_id)?;
            if hits.len() == 1 {
                let (protocol_bib, protocol_name, format_name) = &hits[0];
                let course = stamped_course.unwrap_or_else(|| {
                    if orient {
                        format_name.clone()
                    } else {
                        String::new()
                    }
                });
                (
                    protocol_bib.clone(),
                    stamped_name.unwrap_or_else(|| protocol_name.clone()),
                    course,
                    true,
                )
            } else if stamped_name.is_some() && stamped_course.is_some() {
                (
                    logical_id.to_string(),
                    stamped_name.unwrap(),
                    stamped_course.unwrap(),
                    !hits.is_empty(),
                )
            } else {
                (
                    logical_id.to_string(),
                    stamped_name.unwrap_or_else(|| format!("чип {logical_id}")),
                    stamped_course.unwrap_or_default(),
                    false,
                )
            }
        }
        None => (item.uid.clone(), format!("чип {}", item.uid), String::new(), false),
    })
}

fn normalize_phone_uid(raw: &str) -> String {
    raw.trim().to_ascii_uppercase()
}

fn find_phone_finish_ids(
    conn: &Connection,
    uid: &str,
    logical_id: i64,
    course_name: &str,
) -> Result<Vec<i64>, String> {
    let uid = normalize_phone_uid(uid);
    if uid.is_empty() || logical_id <= 0 {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare(
            r#"
            SELECT id
            FROM participants
            WHERE UPPER(TRIM(IFNULL(chip_raw_id, ''))) = ?
              AND CAST(TRIM(participant_id) AS INTEGER) = ?
              AND TRIM(IFNULL(course_name, '')) = TRIM(?)
            ORDER BY id
            "#,
        )
        .map_err(|e| format!("prepare phone duplicate lookup: {e}"))?;
    let rows = stmt
        .query_map(params![uid, logical_id, course_name.trim()], |r| r.get(0))
        .map_err(|e| format!("query phone duplicates: {e}"))?;
    let mut ids = Vec::new();
    for row in rows {
        ids.push(row.map_err(|e| format!("read phone duplicate id: {e}"))?);
    }
    Ok(ids)
}

const SECONDS_PER_DAY: i64 = 24 * 3600;
const BROKEN_PUNCH_GAP_SECONDS: i64 = 2 * 3600;

fn clock_secs(time: NaiveTime) -> i64 {
    time.num_seconds_from_midnight() as i64
}

fn clock_gap_short_seconds(previous: i64, clock: i64) -> i64 {
    let raw = (clock - previous).abs();
    raw.min(SECONDS_PER_DAY - raw)
}

fn is_broken_punch_gap(previous: i64, clock: i64) -> bool {
    clock_gap_short_seconds(previous, clock) > BROKEN_PUNCH_GAP_SECONDS
}

fn punch_clock_step(previous: i64, clock: i64) -> Option<i64> {
    if is_broken_punch_gap(previous, clock) {
        return None;
    }
    let raw = clock - previous;
    let wrapped = raw + SECONDS_PER_DAY;
    Some(if raw >= 0 && raw <= BROKEN_PUNCH_GAP_SECONDS {
        raw
    } else if raw < 0 && wrapped <= BROKEN_PUNCH_GAP_SECONDS {
        wrapped
    } else if raw < 0 {
        0
    } else {
        clock_gap_short_seconds(previous, clock)
    })
}

fn stamp_clock_times(start_date: NaiveDate, clocks: &[NaiveTime]) -> Vec<NaiveDateTime> {
    let mut out = Vec::with_capacity(clocks.len());
    let mut prev_clock: Option<i64> = None;
    let mut prev_abs: Option<NaiveDateTime> = None;
    for clock in clocks {
        let clock_s = clock_secs(*clock);
        match (prev_clock, prev_abs) {
            (Some(previous), Some(previous_abs)) => {
                if let Some(step) = punch_clock_step(previous, clock_s) {
                    let abs = previous_abs + Duration::seconds(step);
                    out.push(abs);
                    prev_clock = Some(clock_s);
                    prev_abs = Some(abs);
                } else {
                    out.push(previous_abs.date().and_time(*clock));
                }
            }
            _ => {
                let abs = start_date.and_time(*clock);
                out.push(abs);
                prev_clock = Some(clock_s);
                prev_abs = Some(abs);
            }
        }
    }
    out
}

fn normalize_mark_clocks(marks: &[Mark]) -> Vec<Mark> {
    let mut ordered = marks.to_vec();
    ordered.sort_by_key(|m| (m.seq, m.mark_time, m.cp_number));
    let mut out = Vec::with_capacity(ordered.len());
    let mut prev_clock: Option<i64> = None;
    let mut prev_abs: Option<NaiveDateTime> = None;
    for mark in ordered {
        let clock_s = clock_secs(mark.mark_time.time());
        match (prev_clock, prev_abs) {
            (Some(previous), Some(previous_abs)) => {
                let Some(step) = punch_clock_step(previous, clock_s) else {
                    continue;
                };
                let abs = previous_abs + Duration::seconds(step);
                out.push(Mark {
                    mark_time: abs,
                    ..mark
                });
                prev_clock = Some(clock_s);
                prev_abs = Some(abs);
            }
            _ => {
                prev_clock = Some(clock_s);
                prev_abs = Some(mark.mark_time);
                out.push(mark);
            }
        }
    }
    out
}

fn generated_chip_name_bib(name: &str) -> Option<&str> {
    let name = name.trim();
    let (head, rest) = name.split_once(' ')?;
    if !head.eq_ignore_ascii_case("чип") {
        return None;
    }
    let rest = rest.trim();
    if rest.is_empty() {
        None
    } else {
        Some(rest)
    }
}

fn parse_logical_bib(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    if raw.is_empty() || !raw.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

fn sql_is_numeric_bib(col: &str) -> String {
    format!("(TRIM({col}) GLOB '[0-9]*' AND TRIM({col}) NOT GLOB '*[^0-9]*')")
}

fn sql_numeric_bib(col: &str) -> String {
    let is_num = sql_is_numeric_bib(col);
    format!("CASE WHEN {is_num} THEN CAST(TRIM({col}) AS INTEGER) END")
}

/// Numeric chip/bib order: 1, 2, 10 — not 1, 10, 2. Non-numeric values follow.
fn sql_bib_order(col: &str, dir: &str) -> String {
    let dir_sql = if dir.eq_ignore_ascii_case("desc") {
        "DESC"
    } else {
        "ASC"
    };
    let is_num = sql_is_numeric_bib(col);
    let numeric = sql_numeric_bib(col);
    format!(
        "CASE WHEN {is_num} THEN 0 ELSE 1 END ASC, {numeric} {dir_sql}, TRIM({col}) COLLATE NOCASE {dir_sql}"
    )
}

fn bib_match_key(raw: &str) -> String {
    parse_logical_bib(raw)
        .map(|n| n.to_string())
        .unwrap_or_else(|| raw.trim().to_string())
}

fn should_replace_finish_name(name: &str, bib: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || generated_chip_name_bib(name).is_some() {
        return true;
    }
    match (parse_logical_bib(name), parse_logical_bib(bib)) {
        (Some(a), Some(b)) => a == b,
        _ => name == bib.trim(),
    }
}

fn start_finish_protocol_join(results_alias: &str, protocol_alias: &str) -> String {
    format!(
        r#"
        (
          CASE
            WHEN IFNULL((SELECT value FROM settings WHERE key = 'sport_kind'), '') <> 'rogaine'
            THEN (
              TRIM({protocol_alias}.participant_id) GLOB '[0-9]*'
              AND TRIM({protocol_alias}.participant_id) NOT GLOB '*[^0-9]*'
              AND TRIM({results_alias}.participant_id) GLOB '[0-9]*'
              AND TRIM({results_alias}.participant_id) NOT GLOB '*[^0-9]*'
              AND CAST(TRIM({protocol_alias}.participant_id) AS INTEGER)
                = CAST(TRIM({results_alias}.participant_id) AS INTEGER)
            )
            ELSE (
              {protocol_alias}.participant_id = {results_alias}.participant_id
              AND {protocol_alias}.name = {results_alias}.name
            )
          END
        )
        "#
    )
}

fn apply_placeholder_finish_names_from_protocol_tx(tx: &Transaction<'_>) -> Result<i64, String> {
    let mut stmt = tx
        .prepare(
            r#"
            SELECT id, TRIM(participant_id), name, TRIM(IFNULL(course_name, ''))
            FROM participants
            "#,
        )
        .map_err(|e| format!("prepare placeholder finish names: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| format!("query placeholder finish names: {e}"))?;
    let mut pending = Vec::new();
    for row in rows {
        pending.push(row.map_err(|e| format!("read placeholder finish name: {e}"))?);
    }
    drop(stmt);

    let mut updated = 0_i64;
    for (id, bib, name, course) in pending {
        let logical_id = parse_logical_bib(&bib).or_else(|| {
            generated_chip_name_bib(&name).and_then(parse_logical_bib)
        });
        let Some(logical_id) = logical_id else {
            continue;
        };
        let hits = protocol_hits_for_bib(tx, logical_id)?;
        if hits.len() != 1 {
            continue;
        }
        let protocol_name = hits[0].1.trim();
        let protocol_course = hits[0].2.trim();
        let next_name = if should_replace_finish_name(&name, &bib) && !protocol_name.is_empty() {
            protocol_name.to_string()
        } else {
            name.trim().to_string()
        };
        let next_course = if course.is_empty() && !protocol_course.is_empty() {
            protocol_course.to_string()
        } else {
            course.clone()
        };
        if next_name == name.trim() && next_course == course {
            continue;
        }
        tx.execute(
            "UPDATE participants SET name = ?, course_name = ? WHERE id = ?",
            params![next_name, next_course, id],
        )
        .map_err(|e| format!("link finish identity {id}: {e}"))?;
        updated += 1;
    }
    Ok(updated)
}

fn protocol_hits_for_chip_number(
    conn: &Connection,
    chip_number: i64,
) -> Result<Vec<(String, String, String)>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT TRIM(participant_id), name, TRIM(IFNULL(format_name, ''))
            FROM start_protocol
            WHERE chip_number = ?1
            ORDER BY id
            "#,
        )
        .map_err(|e| format!("prepare chip lookup: {e}"))?;
    let rows = stmt
        .query_map(params![chip_number], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| format!("query chip lookup: {e}"))?;
    let mut hits = Vec::new();
    for row in rows {
        hits.push(row.map_err(|e| format!("read chip lookup: {e}"))?);
    }
    Ok(hits)
}

fn protocol_hits_for_bib(
    conn: &Connection,
    logical_id: i64,
) -> Result<Vec<(String, String, String)>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT TRIM(participant_id), name, TRIM(IFNULL(format_name, ''))
            FROM start_protocol
            WHERE TRIM(participant_id) GLOB '[0-9]*'
              AND TRIM(participant_id) NOT GLOB '*[^0-9]*'
              AND CAST(TRIM(participant_id) AS INTEGER) = ?1
            ORDER BY id
            "#,
        )
        .map_err(|e| format!("prepare protocol lookup: {e}"))?;
    let rows = stmt
        .query_map(params![logical_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| format!("query protocol lookup: {e}"))?;
    let mut hits = Vec::new();
    for row in rows {
        hits.push(row.map_err(|e| format!("read protocol lookup: {e}"))?);
    }
    Ok(hits)
}

fn load_phone_import_ids(conn: &Connection) -> Result<HashSet<String>, String> {
    let mut stmt = conn
        .prepare("SELECT queue_id FROM phone_chip_imports")
        .map_err(|e| format!("prepare phone imports: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| format!("query phone imports: {e}"))?;
    let mut ids = HashSet::new();
    for row in rows {
        ids.insert(row.map_err(|e| format!("read phone import id: {e}"))?);
    }
    Ok(ids)
}

pub fn phone_import_summary(
    conn: &Connection,
    imported: i64,
    updated: i64,
    already_imported: i64,
    unmatched: i64,
    skipped_empty: i64,
) -> Result<PhoneImportSummary, String> {
    let participants_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
        .map_err(|e| format!("count participants: {e}"))?;
    let results_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM results", [], |r| r.get(0))
        .map_err(|e| format!("count results: {e}"))?;
    Ok(PhoneImportSummary {
        imported,
        updated,
        already_imported,
        unmatched,
        skipped_empty,
        participants_count,
        results_count,
        protocol_added: 0,
        protocol_updated: 0,
    })
}

/// Вход chip_read из полевого журнала.
#[derive(Debug, Clone, Default)]
pub struct FieldChipReadInput {
    pub queue_id: String,
    pub uid: String,
    pub logical_id: Option<i64>,
    pub punches: Vec<(i64, i32)>,
    pub course_hint: String,
    pub replace: bool,
    pub name: Option<String>,
    pub chip_number: Option<i64>,
    pub punching_system: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldApplyChange {
    Applied,
    Skipped,
}

fn format_day_clock(seconds: i32) -> String {
    let s = seconds.max(0);
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let sec = s % 60;
    format!("{h:02}:{m:02}:{sec:02}")
}

fn field_queue_finish_id(conn: &Connection, queue_id: &str) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT finish_participant_id FROM field_queue_finishes WHERE queue_id = ?",
        params![queue_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("lookup field queue finish: {e}"))
}

/// Материализует chip_read в participants/marks (как USB-снимок, с upsert по queue_id).
pub fn apply_field_chip_read(
    conn: &mut Connection,
    input: &FieldChipReadInput,
) -> Result<FieldApplyChange, String> {
    let queue_id = input.queue_id.trim();
    if queue_id.is_empty() {
        return Ok(FieldApplyChange::Skipped);
    }
    if let Some(finish_id) = field_queue_finish_id(conn, queue_id)? {
        if !input.replace {
            let existing = mark_count(conn, finish_id)?;
            if existing as usize >= input.punches.len() && !input.punches.is_empty() {
                return Ok(FieldApplyChange::Skipped);
            }
            if existing > 0 && input.punches.is_empty() {
                return Ok(FieldApplyChange::Skipped);
            }
        }
    }
    let settings = get_settings(conn)?;
    let competition_date = NaiveDate::parse_from_str(settings.competition_date.trim(), "%Y-%m-%d")
        .map_err(|_| {
            "Укажите дату соревнования в настройках (ГГГГ-ММ-ДД): на чипе только время суток."
                .to_string()
        })?;
    let orient = is_course_order_kind(&settings.sport_kind);
    let punches: Vec<PhoneSnapshotPunch> = input
        .punches
        .iter()
        .filter(|(cp, _)| *cp > 0 && *cp != PHONE_CLEAR_CP)
        .map(|(cp, sec)| PhoneSnapshotPunch {
            cp: *cp,
            time: format_day_clock(*sec),
        })
        .collect();
    let item = PhoneSnapshotItem {
        id: queue_id.to_string(),
        uid: input.uid.clone(),
        logical_id: input.logical_id.filter(|id| *id > 0),
        punches,
        name: input.name.clone(),
        course_name: {
            let c = input.course_hint.trim();
            if c.is_empty() {
                None
            } else {
                Some(c.to_string())
            }
        },
        dnf: false,
        chip_number: input.chip_number.filter(|id| *id > 0),
        punching_system: {
            let system = input.punching_system.trim();
            if system.is_empty() {
                None
            } else {
                Some(normalize_punching_system(system))
            }
        },
    };
    let Some(row) = prepare_phone_item(conn, &item, competition_date, orient)? else {
        return Ok(FieldApplyChange::Skipped);
    };
    let mapped = field_queue_finish_id(conn, queue_id)?;
    // Update only when this queue_id is already mapped, or judge confirmed replace.
    // Otherwise insert a new finish (keep-both / second phone read → conflict rows).
    let existing = if let Some(id) = mapped {
        vec![id]
    } else if input.replace {
        match row.logical_id {
            Some(logical_id) if logical_id > 0 => {
                find_phone_finish_ids(conn, &row.uid, logical_id, &row.course_name)?
            }
            _ => Vec::new(),
        }
    } else {
        Vec::new()
    };
    let tx = conn
        .transaction()
        .map_err(|e| format!("field chip_read transaction: {e}"))?;
    let finish_id = if let Some((keep_id, extras)) = existing.split_first() {
        tx.execute(
            r#"
            UPDATE participants
            SET chip_raw_id = ?, name = ?, start_station_id = ?, start_time = ?, course_name = ?
            WHERE id = ?
            "#,
            params![
                row.uid,
                row.name,
                row.start_station_id,
                row.start_time,
                row.course_name,
                keep_id
            ],
        )
        .map_err(|e| format!("update field finish: {e}"))?;
        tx.execute(
            "DELETE FROM marks_raw WHERE finish_participant_id = ?",
            params![keep_id],
        )
        .map_err(|e| format!("clear field marks: {e}"))?;
        for extra_id in extras {
            tx.execute("DELETE FROM participants WHERE id = ?", params![extra_id])
                .map_err(|e| format!("remove duplicate field finish: {e}"))?;
        }
        *keep_id
    } else {
        tx.execute(
            r#"
            INSERT INTO participants(
                participant_id, chip_raw_id, name, start_station_id, start_time, source_row, course_name
            ) VALUES(?, ?, ?, ?, ?, 0, ?)
            "#,
            params![
                row.bib,
                row.uid,
                row.name,
                row.start_station_id,
                row.start_time,
                row.course_name
            ],
        )
        .map_err(|e| format!("insert field finish: {e}"))?;
        tx.last_insert_rowid()
    };
    for (seq, cp, mark_time) in &row.marks {
        tx.execute(
            "INSERT INTO marks_raw(finish_participant_id, seq, cp_number, mark_time) VALUES(?, ?, ?, ?)",
            params![finish_id, seq, cp, mark_time],
        )
        .map_err(|e| format!("insert field mark: {e}"))?;
    }
    tx.execute(
        "INSERT OR IGNORE INTO phone_chip_imports(queue_id) VALUES(?)",
        params![queue_id],
    )
    .map_err(|e| format!("remember field queue import: {e}"))?;
    tx.execute(
        r#"
        INSERT INTO field_queue_finishes(queue_id, finish_participant_id)
        VALUES(?, ?)
        ON CONFLICT(queue_id) DO UPDATE SET finish_participant_id = excluded.finish_participant_id
        "#,
        params![queue_id, finish_id],
    )
    .map_err(|e| format!("map field queue finish: {e}"))?;
    tx.commit()
        .map_err(|e| format!("commit field chip_read: {e}"))?;
    Ok(FieldApplyChange::Applied)
}

pub fn apply_field_queue_drop(conn: &mut Connection, queue_id: &str) -> Result<FieldApplyChange, String> {
    let queue_id = queue_id.trim();
    if queue_id.is_empty() {
        return Ok(FieldApplyChange::Skipped);
    }
    let Some(finish_id) = field_queue_finish_id(conn, queue_id)? else {
        return Ok(FieldApplyChange::Skipped);
    };
    let tx = conn
        .transaction()
        .map_err(|e| format!("field queue_drop transaction: {e}"))?;
    tx.execute("DELETE FROM participants WHERE id = ?", params![finish_id])
        .map_err(|e| format!("delete field finish: {e}"))?;
    tx.execute(
        "DELETE FROM field_queue_finishes WHERE queue_id = ?",
        params![queue_id],
    )
    .map_err(|e| format!("clear field queue map: {e}"))?;
    tx.commit()
        .map_err(|e| format!("commit field queue_drop: {e}"))?;
    Ok(FieldApplyChange::Applied)
}

pub fn apply_field_finish_reassign(
    conn: &Connection,
    queue_id: &str,
    new_logical_id: i64,
    uid: &str,
) -> Result<FieldApplyChange, String> {
    let queue_id = queue_id.trim();
    if queue_id.is_empty() || new_logical_id <= 0 {
        return Ok(FieldApplyChange::Skipped);
    }
    let Some(finish_id) = field_queue_finish_id(conn, queue_id)? else {
        return Ok(FieldApplyChange::Skipped);
    };
    let hits = protocol_hits_for_bib(conn, new_logical_id)?;
    let (bib, name, course) = if hits.len() == 1 {
        let (b, n, f) = &hits[0];
        (b.clone(), n.clone(), f.clone())
    } else {
        (
            new_logical_id.to_string(),
            format!("№ {new_logical_id}"),
            String::new(),
        )
    };
    let chip = {
        let u = uid.trim();
        if u.is_empty() {
            None
        } else {
            Some(u.to_string())
        }
    };
    conn.execute(
        r#"
        UPDATE participants
        SET participant_id = ?,
            name = ?,
            course_name = CASE WHEN TRIM(?) = '' THEN course_name ELSE ? END,
            chip_raw_id = COALESCE(?, chip_raw_id)
        WHERE id = ?
        "#,
        params![bib, name, course, course, chip, finish_id],
    )
    .map_err(|e| format!("field finish_reassign: {e}"))?;
    Ok(FieldApplyChange::Applied)
}

pub fn finish_id_for_logical(conn: &Connection, logical_id: i64) -> Result<Option<i64>, String> {
    finish_id_for_logical_course(conn, logical_id, "")
}

/// Prefer the finish whose effective course matches `course` (phone payload).
/// Falls back to the earliest finish for the bib when course is empty or unmatched.
pub fn finish_id_for_logical_course(
    conn: &Connection,
    logical_id: i64,
    course: &str,
) -> Result<Option<i64>, String> {
    if logical_id <= 0 {
        return Ok(None);
    }
    let finishes = finishes_for_bib(conn, logical_id)?;
    let want = course_key(course.trim());
    if !want.is_empty() {
        for (id, _) in &finishes {
            let effective = participant_effective_course(conn, *id)?.1;
            if course_key(&effective) == want {
                return Ok(Some(*id));
            }
        }
    }
    Ok(finishes.first().map(|(id, _)| *id))
}

pub fn remember_field_correction(
    conn: &Connection,
    correction_id: &str,
    local_id: i64,
) -> Result<(), String> {
    let id = correction_id.trim();
    if id.is_empty() || local_id <= 0 {
        return Ok(());
    }
    conn.execute(
        r#"
        INSERT INTO field_correction_map(correction_id, local_correction_id, source_table)
        VALUES(?, ?, 'manual_corrections')
        ON CONFLICT(correction_id) DO UPDATE SET local_correction_id = excluded.local_correction_id
        "#,
        params![id, local_id],
    )
    .map_err(|e| format!("remember field correction: {e}"))?;
    Ok(())
}

pub fn lookup_field_correction(conn: &Connection, correction_id: &str) -> Result<Option<i64>, String> {
    let id = correction_id.trim();
    if id.is_empty() {
        return Ok(None);
    }
    conn.query_row(
        "SELECT local_correction_id FROM field_correction_map WHERE correction_id = ?",
        params![id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("lookup field correction: {e}"))
}

pub fn forget_field_correction(conn: &Connection, correction_id: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM field_correction_map WHERE correction_id = ?",
        params![correction_id.trim()],
    )
    .map_err(|e| format!("forget field correction: {e}"))?;
    Ok(())
}

pub fn last_manual_correction_id(conn: &Connection) -> Result<Option<i64>, String> {
    conn.query_row("SELECT MAX(id) FROM manual_corrections", [], |r| {
        r.get::<_, Option<i64>>(0)
    })
    .map_err(|e| format!("last manual correction id: {e}"))
}

/// person_upsert из журнала → стартовый протокол.
pub fn apply_field_person_upsert(
    conn: &mut Connection,
    logical_id: i64,
    name: &str,
    gender: &str,
    birth_date: &str,
    course: &str,
    courses: &[String],
    chip_number: Option<i64>,
) -> Result<FieldApplyChange, String> {
    if logical_id <= 0 {
        return Ok(FieldApplyChange::Skipped);
    }
    let sfr = is_sfr_system(&get_settings(conn)?.punching_system);
    let resolved_chip = if sfr {
        Some(logical_id)
    } else {
        chip_number.filter(|value| *value > 0)
    };
    let bib = logical_id.to_string();
    let phone_name = name.trim();
    let phone_format = course.trim();
    let primary = if phone_format.is_empty() {
        courses
            .iter()
            .map(|c| c.trim())
            .find(|c| !c.is_empty())
            .unwrap_or("")
            .to_string()
    } else {
        phone_format.to_string()
    };
    let (phone_birth_raw, phone_birth_iso) = parse_phone_birth(birth_date);
    let tx = conn
        .transaction()
        .map_err(|e| format!("field person_upsert transaction: {e}"))?;
    match find_protocol_by_bib_tx(&tx, &bib)? {
        None => {
            let (format_id, format_name) = if primary.is_empty() {
                (None, String::new())
            } else {
                let course_name = ensure_course_name_tx(&tx, &primary)?;
                (Some(ensure_format_id_tx(&tx, &course_name)?), course_name)
            };
            tx.execute(
                r#"
                INSERT INTO start_protocol(
                    participant_id, name, format_id, format_name,
                    gender, birth_date_raw, birth_date_iso, source_row, chip_number
                ) VALUES(?, ?, ?, ?, ?, ?, ?, NULL, ?)
                "#,
                params![
                    bib,
                    phone_name,
                    format_id,
                    format_name,
                    if gender.trim().is_empty() {
                        None
                    } else {
                        Some(gender.trim())
                    },
                    phone_birth_raw.as_deref(),
                    phone_birth_iso.as_deref(),
                    resolved_chip.or(Some(logical_id))
                ],
            )
            .map_err(|e| format!("field person_upsert insert: {e}"))?;
            let entry_id = tx.last_insert_rowid();
            if !format_name.is_empty() {
                link_protocol_course_tx(&tx, entry_id, &format_name)?;
            }
            set_protocol_chip_number_tx(&tx, entry_id, resolved_chip.or(Some(logical_id)))?;
            for extra in courses {
                let c = extra.trim();
                if c.is_empty() || c.eq_ignore_ascii_case(&format_name) {
                    continue;
                }
                let course_name = ensure_course_name_tx(&tx, c)?;
                link_protocol_course_tx(&tx, entry_id, &course_name)?;
            }
        }
        Some((entry_id, _)) => {
            if !phone_name.is_empty() {
                tx.execute(
                    "UPDATE start_protocol SET name = ? WHERE id = ?",
                    params![phone_name, entry_id],
                )
                .map_err(|e| format!("field person_upsert name: {e}"))?;
            }
            if !gender.trim().is_empty() {
                tx.execute(
                    "UPDATE start_protocol SET gender = ? WHERE id = ?",
                    params![gender.trim(), entry_id],
                )
                .map_err(|e| format!("field person_upsert gender: {e}"))?;
            }
            if phone_birth_raw.is_some() || phone_birth_iso.is_some() {
                tx.execute(
                    "UPDATE start_protocol SET birth_date_raw = ?, birth_date_iso = ? WHERE id = ?",
                    params![phone_birth_raw, phone_birth_iso, entry_id],
                )
                .map_err(|e| format!("field person_upsert birth: {e}"))?;
            }
            if !primary.is_empty() {
                let course_name = ensure_course_name_tx(&tx, &primary)?;
                let format_id = ensure_format_id_tx(&tx, &course_name)?;
                tx.execute(
                    "UPDATE start_protocol SET format_id = ?, format_name = ? WHERE id = ?",
                    params![format_id, course_name, entry_id],
                )
                .map_err(|e| format!("field person_upsert course: {e}"))?;
                link_protocol_course_tx(&tx, entry_id, &course_name)?;
            }
            if let Some(chip) = resolved_chip {
                set_protocol_chip_number_tx(&tx, entry_id, Some(chip))?;
            }
        }
    }
    fill_missing_chip_numbers_tx(&tx)?;
    ensure_unique_chip_numbers_tx(&tx)?;
    tx.commit()
        .map_err(|e| format!("commit field person_upsert: {e}"))?;
    Ok(FieldApplyChange::Applied)
}

fn protocol_entry_id_for_logical(conn: &Connection, logical_id: i64) -> Result<Option<i64>, String> {
    if logical_id <= 0 {
        return Ok(None);
    }
    conn.query_row(
        r#"
        SELECT id FROM start_protocol
        WHERE CAST(TRIM(participant_id) AS INTEGER) = ?
        ORDER BY id LIMIT 1
        "#,
        params![logical_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("protocol entry by logical: {e}"))
}

pub fn apply_field_person_delete(
    conn: &Connection,
    logical_id: i64,
) -> Result<FieldApplyChange, String> {
    let Some(entry_id) = protocol_entry_id_for_logical(conn, logical_id)? else {
        return Ok(FieldApplyChange::Skipped);
    };
    delete_start_protocol_entry(conn, entry_id)?;
    Ok(FieldApplyChange::Applied)
}

pub fn apply_field_person_course(
    conn: &mut Connection,
    logical_id: i64,
    course: &str,
    courses: &[String],
) -> Result<FieldApplyChange, String> {
    apply_field_person_upsert(conn, logical_id, "", "", "", course, courses, None)
}

pub fn apply_field_team_join(
    conn: &Connection,
    logical_id: i64,
    other_logical_id: i64,
    team_id: i64,
    dropped_team_id: i64,
) -> Result<FieldApplyChange, String> {
    if team_id <= 0 {
        return Ok(FieldApplyChange::Skipped);
    }
    if dropped_team_id > 0 && dropped_team_id != team_id {
        conn.execute(
            "UPDATE start_protocol SET team_id = ? WHERE team_id = ?",
            params![team_id, dropped_team_id],
        )
        .map_err(|e| format!("field team_join migrate dropped: {e}"))?;
    }
    let mut touched = false;
    for lid in [logical_id, other_logical_id] {
        if let Some(entry_id) = protocol_entry_id_for_logical(conn, lid)? {
            conn.execute(
                "UPDATE start_protocol SET team_id = ? WHERE id = ?",
                params![team_id, entry_id],
            )
            .map_err(|e| format!("field team_join assign: {e}"))?;
            touched = true;
        }
    }
    Ok(if touched {
        FieldApplyChange::Applied
    } else {
        FieldApplyChange::Skipped
    })
}

pub fn apply_field_team_leave(
    conn: &Connection,
    logical_id: i64,
) -> Result<FieldApplyChange, String> {
    let Some(entry_id) = protocol_entry_id_for_logical(conn, logical_id)? else {
        return Ok(FieldApplyChange::Skipped);
    };
    leave_start_protocol_team(conn, entry_id)?;
    Ok(FieldApplyChange::Applied)
}

pub fn apply_field_team_assign(
    conn: &Connection,
    logical_id: i64,
    team_id: i64,
) -> Result<FieldApplyChange, String> {
    let Some(entry_id) = protocol_entry_id_for_logical(conn, logical_id)? else {
        return Ok(FieldApplyChange::Skipped);
    };
    if team_id <= 0 {
        leave_start_protocol_team(conn, entry_id)?;
    } else {
        conn.execute(
            "UPDATE start_protocol SET team_id = ? WHERE id = ?",
            params![team_id, entry_id],
        )
        .map_err(|e| format!("field team_assign: {e}"))?;
    }
    Ok(FieldApplyChange::Applied)
}

pub fn apply_field_event_config(
    conn: &Connection,
    payload: &serde_json::Value,
) -> Result<FieldApplyChange, String> {
    let mut changed = false;
    let mut patch = |key: &str, setting_key: &str| -> Result<(), String> {
        if let Some(v) = payload.get(key) {
            if v.is_null() {
                return Ok(());
            }
            let text = match v {
                serde_json::Value::String(s) => s.trim().to_string(),
                serde_json::Value::Number(n) => n.to_string(),
                serde_json::Value::Bool(b) => b.to_string(),
                other => other.to_string(),
            };
            set_setting_value(conn, setting_key, &text)?;
            changed = true;
        }
        Ok(())
    };
    patch("control_minutes", "control_minutes")?;
    patch("start_cp", "start_cp")?;
    patch("finish_cp", "finish_cp")?;
    patch("penalty_per_minute", "penalty_per_minute")?;
    patch("dq_minutes", "dq_minutes")?;
    patch("start_mode", "start_mode")?;
    patch("competition_start_time", "competition_start_time")?;
    patch("competition_date", "competition_date")?;
    patch("sport_kind", "sport_kind")?;
    if let Some(v) = payload.get("punching_system") {
        if !v.is_null() {
            let system = normalize_punching_system(&match v {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            });
            set_setting_value(conn, "punching_system", &system)?;
            rewrite_sfr_chip_numbers(conn)?;
            changed = true;
        }
    }
    if let Some(v) = payload.get("cp_penalty_minutes") {
        if !v.is_null() {
            let minutes = match v {
                serde_json::Value::String(s) => parse_cp_penalty_minutes(s),
                _ => parse_cp_penalty_minutes(&v.to_string()),
            };
            set_setting_value(
                conn,
                "cp_penalty_minutes",
                &format_cp_penalty_minutes(&minutes),
            )?;
            changed = true;
        }
    }
    if let Some(title) = payload.get("title").and_then(|v| v.as_str()) {
        let title = title.trim();
        if !title.is_empty() {
            let (slug, _) = crate::site_publish::load_event_meta(conn).unwrap_or_default();
            let slug = if slug.is_empty() { title.to_string() } else { slug };
            crate::site_publish::save_event_meta(conn, &slug, title)?;
            changed = true;
        }
    }
    // Nested JSON blobs (formats/awards/legends) — store raw for parity; scoring uses typed tables.
    for (key, setting_key) in [
        ("format_settings", "field_format_settings_json"),
        ("award_groups", "field_award_groups_json"),
        ("cp_legends", "field_cp_legends_json"),
        ("map_points", "field_map_points_json"),
    ] {
        if let Some(v) = payload.get(key) {
            if v.is_null() {
                continue;
            }
            let text = if let Some(s) = v.as_str() {
                s.to_string()
            } else {
                v.to_string()
            };
            set_setting_value(conn, setting_key, &text)?;
            changed = true;
        }
    }
    Ok(if changed {
        FieldApplyChange::Applied
    } else {
        FieldApplyChange::Skipped
    })
}

fn course_id_by_name(conn: &Connection, name: &str) -> Result<Option<i64>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    conn.query_row(
        "SELECT id FROM courses WHERE name = ? COLLATE NOCASE LIMIT 1",
        params![name],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("course by name: {e}"))
}

pub fn apply_field_course_upsert(
    conn: &Connection,
    name: &str,
    previous_name: &str,
    controls: &[i64],
    random_order: &[i32],
    length_meters: Option<i64>,
    climb_meters: Option<i64>,
    legs_json: &str,
) -> Result<FieldApplyChange, String> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(FieldApplyChange::Skipped);
    }
    let prev = previous_name.trim();
    let existing_id = if !prev.is_empty() {
        course_id_by_name(conn, prev)?
    } else {
        course_id_by_name(conn, name)?
    };
    let row = save_course(
        conn,
        existing_id,
        name.to_string(),
        controls.to_vec(),
        random_order.to_vec(),
    )?;
    let legs = if legs_json.trim().is_empty() {
        "[]"
    } else {
        legs_json.trim()
    };
    conn.execute(
        "UPDATE courses SET length_meters = ?, climb_meters = ?, legs_json = ? WHERE id = ?",
        params![length_meters, climb_meters, legs, row.id],
    )
    .map_err(|e| format!("field course geometry: {e}"))?;
    if !prev.is_empty() && !prev.eq_ignore_ascii_case(name) {
        let _ = conn.execute(
            "UPDATE start_protocol SET format_name = ? WHERE format_name = ? COLLATE NOCASE",
            params![name, prev],
        );
        // Drop old course links that would collide with the new name, then rename the rest.
        let _ = conn.execute(
            r#"
            DELETE FROM start_protocol_courses
            WHERE course_name = ? COLLATE NOCASE
              AND protocol_id IN (
                SELECT protocol_id FROM start_protocol_courses AS spc
                WHERE spc.course_name = ? COLLATE NOCASE
              )
            "#,
            params![prev, name],
        );
        let _ = conn.execute(
            "UPDATE start_protocol_courses SET course_name = ? WHERE course_name = ? COLLATE NOCASE",
            params![name, prev],
        );
        let _ = conn.execute(
            "UPDATE start_protocol_formats SET format_name = ? WHERE format_name = ? COLLATE NOCASE",
            params![name, prev],
        );
    }
    Ok(FieldApplyChange::Applied)
}

pub fn apply_field_course_delete(
    conn: &Connection,
    name: &str,
) -> Result<FieldApplyChange, String> {
    let Some(id) = course_id_by_name(conn, name)? else {
        return Ok(FieldApplyChange::Skipped);
    };
    delete_course(conn, id)?;
    Ok(FieldApplyChange::Applied)
}

pub fn apply_field_exclusion_upsert(
    conn: &Connection,
    exclusion_id: &str,
    course_name: &str,
    from_cp: i64,
    to_cp: i64,
    max_leg_seconds: Option<i64>,
) -> Result<FieldApplyChange, String> {
    let exclusion_id = exclusion_id.trim();
    if let Some(local) = lookup_field_exclusion(conn, exclusion_id)? {
        let _ = delete_exclusion_rule(conn, local);
        forget_field_exclusion(conn, exclusion_id)?;
    } else {
        // Also replace by endpoints if no id match.
        if let Some(id) = find_exclusion_rule_id(conn, course_name, from_cp, to_cp)? {
            let _ = delete_exclusion_rule(conn, id);
        }
    }
    let course_id = course_id_by_name(conn, course_name)?;
    add_exclusion_rule(
        conn,
        "all".to_string(),
        None,
        None,
        course_id,
        from_cp,
        to_cp,
        "forward".to_string(),
        "always".to_string(),
        max_leg_seconds,
    )?;
    let local = last_exclusion_rule_id(conn)?.unwrap_or(0);
    if !exclusion_id.is_empty() && local > 0 {
        remember_field_exclusion(conn, exclusion_id, local)?;
    }
    Ok(FieldApplyChange::Applied)
}

pub fn apply_field_exclusion_delete(
    conn: &Connection,
    exclusion_id: &str,
    course_name: &str,
    from_cp: i64,
    to_cp: i64,
) -> Result<FieldApplyChange, String> {
    let exclusion_id = exclusion_id.trim();
    let local = if !exclusion_id.is_empty() {
        lookup_field_exclusion(conn, exclusion_id)?
    } else {
        None
    };
    let local = local.or(find_exclusion_rule_id(conn, course_name, from_cp, to_cp)?);
    let Some(id) = local else {
        return Ok(FieldApplyChange::Skipped);
    };
    delete_exclusion_rule(conn, id)?;
    if !exclusion_id.is_empty() {
        forget_field_exclusion(conn, exclusion_id)?;
    }
    Ok(FieldApplyChange::Applied)
}

fn find_exclusion_rule_id(
    conn: &Connection,
    course_name: &str,
    from_cp: i64,
    to_cp: i64,
) -> Result<Option<i64>, String> {
    let course_id = course_id_by_name(conn, course_name)?;
    if let Some(cid) = course_id {
        if let Some(id) = conn
            .query_row(
                r#"
                SELECT id FROM leg_exclusion_rules
                WHERE course_id = ? AND from_cp = ? AND to_cp = ?
                ORDER BY id DESC LIMIT 1
                "#,
                params![cid, from_cp, to_cp],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("find exclusion by course: {e}"))?
        {
            return Ok(Some(id));
        }
    }
    conn.query_row(
        r#"
        SELECT id FROM leg_exclusion_rules
        WHERE from_cp = ? AND to_cp = ?
        ORDER BY id DESC LIMIT 1
        "#,
        params![from_cp, to_cp],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("find exclusion by cps: {e}"))
}

fn last_exclusion_rule_id(conn: &Connection) -> Result<Option<i64>, String> {
    conn.query_row("SELECT MAX(id) FROM leg_exclusion_rules", [], |r| {
        r.get::<_, Option<i64>>(0)
    })
    .map_err(|e| format!("last exclusion id: {e}"))
}

fn remember_field_exclusion(
    conn: &Connection,
    exclusion_id: &str,
    local_id: i64,
) -> Result<(), String> {
    conn.execute(
        r#"
        INSERT INTO field_exclusion_map(exclusion_id, local_rule_id)
        VALUES(?, ?)
        ON CONFLICT(exclusion_id) DO UPDATE SET local_rule_id = excluded.local_rule_id
        "#,
        params![exclusion_id, local_id],
    )
    .map_err(|e| format!("remember field exclusion: {e}"))?;
    Ok(())
}

fn lookup_field_exclusion(conn: &Connection, exclusion_id: &str) -> Result<Option<i64>, String> {
    if exclusion_id.is_empty() {
        return Ok(None);
    }
    conn.query_row(
        "SELECT local_rule_id FROM field_exclusion_map WHERE exclusion_id = ?",
        params![exclusion_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("lookup field exclusion: {e}"))
}

fn forget_field_exclusion(conn: &Connection, exclusion_id: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM field_exclusion_map WHERE exclusion_id = ?",
        params![exclusion_id],
    )
    .map_err(|e| format!("forget field exclusion: {e}"))?;
    Ok(())
}

/// Есть ли сохранённые курсоры / ops полевого приёма (для USB-guard).
pub fn field_receive_has_progress(conn: &Connection) -> Result<bool, String> {
    let ops: i64 = conn
        .query_row("SELECT COUNT(*) FROM field_ops", [], |r| r.get(0))
        .unwrap_or(0);
    Ok(ops > 0)
}

pub fn load_field_cursors(conn: &Connection) -> Result<std::collections::BTreeMap<String, i64>, String> {
    let mut stmt = conn
        .prepare("SELECT device_id, max_seq FROM field_cursors")
        .map_err(|e| format!("prepare field cursors: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        .map_err(|e| format!("query field cursors: {e}"))?;
    let mut out = std::collections::BTreeMap::new();
    for row in rows {
        let (id, seq) = row.map_err(|e| format!("read field cursor: {e}"))?;
        out.insert(id, seq);
    }
    Ok(out)
}

pub fn field_op_known(conn: &Connection, op_id: &str) -> Result<bool, String> {
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM field_ops WHERE op_id = ?",
            params![op_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("check field op: {e}"))?;
    Ok(n > 0)
}

pub fn store_field_op(
    conn: &Connection,
    op_id: &str,
    device_id: &str,
    device_seq: i64,
    op_type: &str,
    clock_ms: i64,
    actor: &str,
    payload_json: &str,
) -> Result<(), String> {
    conn.execute(
        r#"
        INSERT OR IGNORE INTO field_ops(
            op_id, device_id, device_seq, op_type, clock_ms, actor, payload_json
        ) VALUES(?, ?, ?, ?, ?, ?, ?)
        "#,
        params![
            op_id,
            device_id,
            device_seq,
            op_type,
            clock_ms,
            actor,
            payload_json
        ],
    )
    .map_err(|e| format!("store field op: {e}"))?;
    conn.execute(
        r#"
        INSERT INTO field_cursors(device_id, max_seq) VALUES(?, ?)
        ON CONFLICT(device_id) DO UPDATE SET
          max_seq = CASE
            WHEN excluded.max_seq > field_cursors.max_seq THEN excluded.max_seq
            ELSE field_cursors.max_seq
          END
        "#,
        params![device_id, device_seq],
    )
    .map_err(|e| format!("update field cursor: {e}"))?;
    Ok(())
}

#[derive(Debug, Deserialize)]
struct PhoneProtocolFile {
    /// Идентификатор старта с телефона; проверка — в `gate_phone_usb_import`.
    #[serde(default)]
    #[allow(dead_code)]
    slug: String,
    #[serde(default)]
    people: Vec<PhoneProtocolPerson>,
}

/// Режим импорта USB-снимков с телефона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneImportMode {
    /// Тихий опрос: не заполняет пустой старт и не смешивает разные slug.
    Auto,
    /// Явная кнопка «с телефона»: пустой ПК можно заполнить, разные slug — отказ.
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhoneImportGate {
    Allow,
    /// Не импортировать и не показывать ошибку каждые N секунд.
    SkipSilent,
    /// Показать причину пользователю (ручной импорт или однократное предупреждение).
    Block(String),
}

fn json_top_level_slug(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.get("slug")
                .and_then(|s| s.as_str())
                .map(|s| s.trim().to_string())
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_default()
}

/// Slug из снимка протокола или очереди на телефоне (если есть).
pub fn phone_slug_from_usb_bodies(
    protocol_body: Option<&str>,
    queue_body: Option<&str>,
) -> String {
    protocol_body
        .map(json_top_level_slug)
        .filter(|s| !s.is_empty())
        .or_else(|| queue_body.map(json_top_level_slug).filter(|s| !s.is_empty()))
        .unwrap_or_default()
}

pub fn desktop_publish_slug(conn: &Connection) -> Result<String, String> {
    Ok(get_setting_value(conn, "publish_slug")?
        .unwrap_or_default()
        .trim()
        .to_string())
}

/// Решает, можно ли принять USB JSON с телефона в текущую рабочую базу.
pub fn gate_phone_usb_import(
    conn: &Connection,
    protocol_body: Option<&str>,
    queue_body: Option<&str>,
    mode: PhoneImportMode,
) -> Result<PhoneImportGate, String> {
    if protocol_body.is_none() && queue_body.is_none() {
        return Ok(PhoneImportGate::SkipSilent);
    }
    let has_data = working_start_has_data(conn)?;
    let desktop_slug = desktop_publish_slug(conn)?;
    let phone_slug = phone_slug_from_usb_bodies(protocol_body, queue_body);

    if !desktop_slug.is_empty() && !phone_slug.is_empty() && desktop_slug != phone_slug {
        let msg = format!(
            "Slug не совпадает: на ПК «{desktop_slug}», на телефоне «{phone_slug}». Данные с телефона не приняты."
        );
        return Ok(PhoneImportGate::Block(msg));
    }

    if mode == PhoneImportMode::Auto && !has_data {
        // Пустой десктоп не должен молча наполняться чужим стартом с USB.
        return Ok(PhoneImportGate::SkipSilent);
    }

    Ok(PhoneImportGate::Allow)
}

/// Можно ли пушить start/event-pack на телефон.
/// Пустой slug на ПК — не пушим; известный чужой slug на телефоне — не пушим.
pub fn gate_phone_usb_pack_push(
    conn: &Connection,
    phone_slug: &str,
) -> Result<PhoneImportGate, String> {
    let desktop_slug = desktop_publish_slug(conn)?;
    if desktop_slug.is_empty() {
        return Ok(PhoneImportGate::Block(
            "На ПК не задан slug — пакет на телефон не отправлен.".to_string(),
        ));
    }
    let phone = phone_slug.trim();
    if !phone.is_empty() && desktop_slug != phone {
        return Ok(PhoneImportGate::Block(format!(
            "Slug не совпадает: на ПК «{desktop_slug}», на телефоне «{phone}». Пакет на телефон не отправлен."
        )));
    }
    Ok(PhoneImportGate::Allow)
}

#[derive(Debug, Deserialize)]
struct PhoneProtocolPerson {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    name: String,
    #[serde(default, alias = "formatName", alias = "currentCourse", alias = "course")]
    format: String,
    #[serde(default)]
    gender: String,
    #[serde(default, alias = "birthDate", alias = "birth")]
    birth_date: String,
    #[serde(default, alias = "teamId")]
    team_id: Option<i64>,
    #[serde(default, alias = "chipNumber")]
    chip_number: Option<i64>,
}

pub fn import_phone_protocol(
    conn: &mut Connection,
    body: &str,
) -> Result<(i64, i64), String> {
    let file: PhoneProtocolFile = serde_json::from_str(body)
        .map_err(|e| format!("снимок протокола повреждён: {e}"))?;
    let mut added = 0_i64;
    let mut updated = 0_i64;
    let sfr = is_sfr_system(&get_settings(conn)?.punching_system);
    let tx = conn
        .transaction()
        .map_err(|e| format!("start protocol snapshot transaction: {e}"))?;
    let mut changed = false;
    for person in &file.people {
        let id = person.id;
        if id <= 0 {
            continue;
        }
        let bib = id.to_string();
        let phone_name = person.name.trim();
        let phone_format = person.format.trim();
        let phone_gender = person.gender.trim();
        let (phone_birth_raw, phone_birth_iso) = parse_phone_birth(&person.birth_date);
        match find_protocol_by_bib_tx(&tx, &bib)? {
            None => {
                let (format_id, format_name) = if phone_format.is_empty() {
                    (None, String::new())
                } else {
                    let name = ensure_course_name_tx(&tx, phone_format)?;
                    (Some(ensure_format_id_tx(&tx, &name)?), name)
                };
                tx.execute(
                    r#"
                    INSERT INTO start_protocol(
                        participant_id, name, format_id, format_name,
                        gender, birth_date_raw, birth_date_iso, source_row
                    ) VALUES(?, ?, ?, ?, ?, ?, ?, NULL)
                    "#,
                    params![
                        bib,
                        phone_name,
                        format_id,
                        format_name,
                        if phone_gender.is_empty() {
                            None
                        } else {
                            Some(phone_gender)
                        },
                        phone_birth_raw.as_deref(),
                        phone_birth_iso.as_deref()
                    ],
                )
                .map_err(|e| format!("insert phone protocol № {id}: {e}"))?;
                let entry_id = tx.last_insert_rowid();
                if !format_name.is_empty() {
                    link_protocol_course_tx(&tx, entry_id, &format_name)?;
                }
                let chip = if sfr {
                    Some(id)
                } else {
                    person.chip_number.filter(|value| *value > 0).or(Some(id))
                };
                set_protocol_chip_number_tx(&tx, entry_id, chip)?;
                added += 1;
                changed = true;
            }
            Some((entry_id, existing_name)) => {
                let row: (String, Option<i64>, String, Option<String>, Option<String>, Option<String>) =
                    tx.query_row(
                        r#"
                        SELECT name, format_id, format_name, gender, birth_date_raw, birth_date_iso
                        FROM start_protocol WHERE id = ?
                        "#,
                        params![entry_id],
                        |r| {
                            Ok((
                                r.get(0)?,
                                r.get(1)?,
                                r.get(2)?,
                                r.get(3)?,
                                r.get(4)?,
                                r.get(5)?,
                            ))
                        },
                    )
                    .map_err(|e| format!("load protocol № {id}: {e}"))?;
                let (name, format_id, format_name, gender, birth_raw, birth_iso) = row;
                let mut next_name = name;
                let mut next_format_id = format_id;
                let mut next_format_name = format_name;
                let mut next_gender = gender;
                let mut next_birth_raw = birth_raw;
                let mut next_birth_iso = birth_iso;
                let mut row_changed = false;
                if protocol_name_blank(&next_name) && !phone_name.is_empty() {
                    next_name = phone_name.to_string();
                    row_changed = true;
                }
                if protocol_name_blank(&next_format_name)
                    && format_id_missing(next_format_id)
                    && !phone_format.is_empty()
                {
                    let course = ensure_course_name_tx(&tx, phone_format)?;
                    next_format_id = Some(ensure_format_id_tx(&tx, &course)?);
                    next_format_name = course;
                    row_changed = true;
                }
                if next_gender.as_deref().unwrap_or("").trim().is_empty() && !phone_gender.is_empty()
                {
                    next_gender = Some(phone_gender.to_string());
                    row_changed = true;
                }
                let birth_blank = next_birth_raw
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .is_empty()
                    && next_birth_iso
                        .as_deref()
                        .unwrap_or("")
                        .trim()
                        .is_empty();
                if birth_blank && phone_birth_iso.is_some() {
                    next_birth_raw = phone_birth_raw.clone();
                    next_birth_iso = phone_birth_iso.clone();
                    row_changed = true;
                }
                if row_changed {
                    tx.execute(
                        r#"
                        UPDATE start_protocol
                        SET name = ?, format_id = ?, format_name = ?,
                            gender = ?, birth_date_raw = ?, birth_date_iso = ?
                        WHERE id = ?
                        "#,
                        params![
                            next_name,
                            next_format_id,
                            next_format_name,
                            next_gender,
                            next_birth_raw,
                            next_birth_iso,
                            entry_id
                        ],
                    )
                    .map_err(|e| format!("update phone protocol № {id}: {e}"))?;
                    if !next_format_name.is_empty() {
                        link_protocol_course_tx(&tx, entry_id, &next_format_name)?;
                    }
                    if sfr {
                        set_protocol_chip_number_tx(&tx, entry_id, Some(id))?;
                    } else if let Some(chip) = person.chip_number.filter(|value| *value > 0) {
                        set_protocol_chip_number_tx(&tx, entry_id, Some(chip))?;
                    }
                    let _ = existing_name;
                    updated += 1;
                    changed = true;
                }
            }
        }
    }
    let team_updated = apply_phone_protocol_teams_tx(&tx, &file.people)?;
    updated += team_updated;
    if team_updated > 0 {
        changed = true;
    }
    fill_missing_chip_numbers_tx(&tx)?;
    ensure_unique_chip_numbers_tx(&tx)?;
    if changed {
        apply_placeholder_finish_names_from_protocol_tx(&tx)?;
        recalculate_tx(&tx)?;
    }
    tx.commit()
        .map_err(|e| format!("commit phone protocol snapshot: {e}"))?;
    Ok((added, updated))
}

fn protocol_name_blank(name: &str) -> bool {
    name.trim().is_empty()
}

fn format_id_missing(format_id: Option<i64>) -> bool {
    format_id.unwrap_or(0) <= 0
}

fn parse_phone_birth(value: &str) -> (Option<String>, Option<String>) {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    if let Some(iso) = parse_birth_date_ru(trimmed) {
        return (Some(trimmed.to_string()), Some(iso));
    }
    if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        return (
            Some(date.format("%d.%m.%Y").to_string()),
            Some(date.format("%Y-%m-%d").to_string()),
        );
    }
    (Some(trimmed.to_string()), None)
}

fn apply_phone_protocol_teams_tx(
    tx: &Transaction<'_>,
    people: &[PhoneProtocolPerson],
) -> Result<i64, String> {
    let mut groups: HashMap<i64, Vec<i64>> = HashMap::new();
    for person in people {
        let phone_team = person.team_id.unwrap_or(0);
        if person.id <= 0 || phone_team <= 0 {
            continue;
        }
        groups.entry(phone_team).or_default().push(person.id);
    }
    let mut updated = 0_i64;
    for (_phone_team, members) in groups {
        if members.len() < 2 {
            continue;
        }
        let mut existing_desk: Vec<i64> = Vec::new();
        for bib in &members {
            if let Some((entry_id, _)) = find_protocol_by_bib_tx(tx, &bib.to_string())? {
                let team_id: Option<i64> = tx
                    .query_row(
                        "SELECT team_id FROM start_protocol WHERE id = ?",
                        params![entry_id],
                        |r| r.get(0),
                    )
                    .map_err(|e| format!("load team for № {bib}: {e}"))?;
                if let Some(tid) = team_id {
                    if tid > 0 && !existing_desk.contains(&tid) {
                        existing_desk.push(tid);
                    }
                }
            }
        }
        let desk_team = if let Some(first) = existing_desk.first().copied() {
            first
        } else {
            next_team_id(tx)?
        };
        for bib in members {
            let Some((entry_id, _)) = find_protocol_by_bib_tx(tx, &bib.to_string())? else {
                continue;
            };
            let current: Option<i64> = tx
                .query_row(
                    "SELECT team_id FROM start_protocol WHERE id = ?",
                    params![entry_id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("load team before assign № {bib}: {e}"))?;
            if current.unwrap_or(0) > 0 {
                continue;
            }
            tx.execute(
                "UPDATE start_protocol SET team_id = ? WHERE id = ?",
                params![desk_team, entry_id],
            )
            .map_err(|e| format!("assign phone team № {bib}: {e}"))?;
            updated += 1;
        }
    }
    for person in people {
        if person.id <= 0 || person.team_id.unwrap_or(0) > 0 {
            continue;
        }
        let bib = person.id.to_string();
        let Some((entry_id, _)) = find_protocol_by_bib_tx(tx, &bib)? else {
            continue;
        };
        let current: Option<i64> = tx
            .query_row(
                "SELECT team_id FROM start_protocol WHERE id = ?",
                params![entry_id],
                |r| r.get(0),
            )
            .map_err(|e| format!("load team before leave № {bib}: {e}"))?;
        if current.unwrap_or(0) <= 0 {
            continue;
        }
        tx.execute(
            "UPDATE start_protocol SET team_id = NULL WHERE id = ?",
            params![entry_id],
        )
        .map_err(|e| format!("leave phone team № {bib}: {e}"))?;
        updated += 1;
    }
    Ok(updated)
}

fn detect_csv_delimiter(content: &str) -> u8 {
    let first = content.lines().next().unwrap_or("");
    let commas = first.matches(',').count();
    let semis = first.matches(';').count();
    if commas > semis {
        b','
    } else {
        b';'
    }
}

fn optional_chip_raw_id(raw: &str) -> Option<String> {
    let compact = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.is_empty() {
        None
    } else {
        Some(compact)
    }
}

pub fn import_start_protocol_content(
    conn: &Connection,
    csv_content: &str,
    reset: bool,
) -> Result<StartProtocolImportSummary, String> {
    let settings = get_settings(conn)?;
    let orient = is_course_order_kind(&settings.sport_kind);
    let sfr = is_sfr_system(&settings.punching_system);
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .has_headers(true)
        .flexible(true)
        .from_reader(csv_content.as_bytes());

    let headers = reader
        .headers()
        .map_err(|e| format!("start protocol header read: {e}"))?
        .clone();
    let min_cols = if orient { 2 } else { 5 };
    if headers.len() < min_cols {
        return Err(if orient {
            "Стартовый протокол: ожидаются колонки номер;ФИО (дистанция необязательна)".to_string()
        } else {
            "Стартовый протокол: ожидается минимум 5 колонок".to_string()
        });
    }

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("start protocol transaction: {e}"))?;
    if reset {
        tx.execute("DELETE FROM start_protocol_courses", [])
            .map_err(|e| format!("clear start protocol courses: {e}"))?;
        tx.execute("DELETE FROM start_protocol", [])
            .map_err(|e| format!("clear start protocol: {e}"))?;
    }

    let chip_col = chip_column_index(&headers);
    let (imported_rows, missing_course_count) = if orient {
        import_orient_start_protocol_rows(&tx, &mut reader, reset, chip_col, sfr)?
    } else {
        (
            import_rogaine_start_protocol_rows(&tx, &mut reader, reset, chip_col, sfr)?,
            0,
        )
    };
    fill_missing_chip_numbers_tx(&tx)?;
    ensure_unique_chip_numbers_tx(&tx)?;
    sync_start_protocol_format_ids_tx(&tx)?;
    let linked_finish_names = apply_placeholder_finish_names_from_protocol_tx(&tx)?;
    recalculate_tx(&tx)?;

    let total_rows: i64 = tx
        .query_row("SELECT COUNT(*) FROM start_protocol", [], |r| r.get(0))
        .map_err(|e| format!("count start protocol rows: {e}"))?;
    tx.commit()
        .map_err(|e| format!("commit start protocol import: {e}"))?;

    Ok(StartProtocolImportSummary {
        imported_rows,
        total_rows,
        missing_course_count,
        linked_finish_names,
    })
}

fn import_rogaine_start_protocol_rows<R: std::io::Read>(
    tx: &Transaction<'_>,
    reader: &mut csv::Reader<R>,
    reset: bool,
    chip_col: Option<usize>,
    sfr: bool,
) -> Result<i64, String> {
    let mut imported_rows = 0_i64;
    let upsert_sql = if reset {
        r#"
            INSERT INTO start_protocol(
                participant_id, name, format_id, format_name, gender, birth_date_raw, birth_date_iso, source_row
            ) VALUES(?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(participant_id, name) DO UPDATE SET
                format_id=excluded.format_id,
                format_name=excluded.format_name,
                gender=excluded.gender,
                birth_date_raw=excluded.birth_date_raw,
                birth_date_iso=excluded.birth_date_iso,
                source_row=excluded.source_row
            "#
    } else {
        r#"
            INSERT INTO start_protocol(
                participant_id, name, format_id, format_name, gender, birth_date_raw, birth_date_iso, source_row
            ) VALUES(?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(participant_id, name) DO NOTHING
            "#
    };
    let mut stmt = tx
        .prepare(upsert_sql)
        .map_err(|e| format!("prepare start protocol upsert: {e}"))?;

    for (idx, row) in reader.records().enumerate() {
        let source_row = idx as i64 + 2;
        let rec = row.map_err(|e| format!("Строка {source_row}: {e}"))?;
        if record_is_blank(&rec) {
            continue;
        }
        let participant_id = field(&rec, 0);
        let name = field(&rec, 1);
        let format_name = field(&rec, 2).trim().to_string();
        let gender = field(&rec, 3);
        let birth_date_raw = field(&rec, 4);
        if participant_id.is_empty() || name.is_empty() {
            return Err(format!(
                "Строка {source_row}: обязательные поля id/имя не заполнены"
            ));
        }
        let format_id = if format_name.is_empty() {
            None
        } else {
            Some(ensure_format_id_tx(tx, &format_name)?)
        };
        let birth_date_iso = parse_birth_date_ru(&birth_date_raw);
        let chip_number = chip_number_from_row(&rec, chip_col, &participant_id, source_row, sfr)?;
        let changed = stmt
            .execute(params![
                participant_id,
                name,
                format_id,
                format_name,
                if gender.is_empty() { None::<String> } else { Some(gender) },
                if birth_date_raw.is_empty() {
                    None::<String>
                } else {
                    Some(birth_date_raw)
                },
                birth_date_iso,
                source_row,
            ])
            .map_err(|e| format!("upsert start protocol row {source_row}: {e}"))?;
        if changed > 0 {
            imported_rows += 1;
        }
        if let Some(protocol_id) = find_protocol_id_tx(tx, &participant_id, &name)? {
            set_protocol_chip_number_tx(tx, protocol_id, chip_number)?;
            if !format_name.is_empty() {
                link_protocol_course_tx(tx, protocol_id, &format_name)?;
            }
        }
    }
    Ok(imported_rows)
}

fn import_orient_start_protocol_rows<R: std::io::Read>(
    tx: &Transaction<'_>,
    reader: &mut csv::Reader<R>,
    reset: bool,
    chip_col: Option<usize>,
    sfr: bool,
) -> Result<(i64, i64), String> {
    let mut imported_rows = 0_i64;
    let mut missing_course_count = 0_i64;
    for (idx, row) in reader.records().enumerate() {
        let source_row = idx as i64 + 2;
        let rec = row.map_err(|e| format!("Строка {source_row}: {e}"))?;
        if record_is_blank(&rec) {
            continue;
        }
        let participant_id = field(&rec, 0);
        let name = field(&rec, 1);
        let course_raw = field(&rec, 2);
        if participant_id.is_empty() || name.is_empty() {
            return Err(format!(
                "Строка {source_row}: обязательные поля номер/ФИО не заполнены"
            ));
        }
        let course_name = if course_raw.is_empty() {
            missing_course_count += 1;
            None
        } else {
            Some(ensure_course_name_tx(tx, &course_raw)?)
        };
        let chip_number = chip_number_from_row(&rec, chip_col, &participant_id, source_row, sfr)?;
        let existing = find_protocol_by_bib_tx(tx, &participant_id)?;
        if let Some((protocol_id, old_name)) = existing {
            if old_name != name {
                tx.execute(
                    "UPDATE start_protocol SET name = ? WHERE id = ?",
                    params![name, protocol_id],
                )
                .map_err(|e| format!("update start protocol name {source_row}: {e}"))?;
            }
            let current = tx
                .query_row(
                    "SELECT TRIM(IFNULL(format_name, '')) FROM start_protocol WHERE id = ?",
                    params![protocol_id],
                    |r| r.get::<_, String>(0),
                )
                .map_err(|e| format!("read current course {source_row}: {e}"))?;
            if let Some(ref course) = course_name {
                link_protocol_course_tx(tx, protocol_id, course)?;
                if reset || current.is_empty() {
                    set_protocol_current_course_tx(tx, protocol_id, course)?;
                }
            } else if reset {
                tx.execute(
                    "UPDATE start_protocol SET format_id = NULL, format_name = '' WHERE id = ?",
                    params![protocol_id],
                )
                .map_err(|e| format!("clear start protocol course {source_row}: {e}"))?;
            }
            set_protocol_chip_number_tx(tx, protocol_id, chip_number)?;
            imported_rows += 1;
        } else {
            let (format_id, format_name): (Option<i64>, String) = match &course_name {
                Some(course) => (Some(ensure_format_id_tx(tx, course)?), course.clone()),
                None => (None, String::new()),
            };
            tx.execute(
                r#"
                INSERT INTO start_protocol(
                    participant_id, name, format_id, format_name, gender, birth_date_raw, birth_date_iso, source_row, chip_number
                ) VALUES(?, ?, ?, ?, NULL, NULL, NULL, ?, ?)
                "#,
                params![participant_id, name, format_id, format_name, source_row, chip_number],
            )
            .map_err(|e| format!("insert start protocol row {source_row}: {e}"))?;
            if let Some(course) = course_name {
                link_protocol_course_tx(tx, tx.last_insert_rowid(), &course)?;
            }
            imported_rows += 1;
        }
    }
    Ok((imported_rows, missing_course_count))
}

fn find_protocol_id_tx(
    tx: &Transaction<'_>,
    participant_id: &str,
    name: &str,
) -> Result<Option<i64>, String> {
    tx.query_row(
        "SELECT id FROM start_protocol WHERE participant_id = ? AND name = ? LIMIT 1",
        params![participant_id, name],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("find start protocol id: {e}"))
}

fn find_protocol_by_bib_tx(
    tx: &Transaction<'_>,
    participant_id: &str,
) -> Result<Option<(i64, String)>, String> {
    if let Some(n) = parse_logical_bib(participant_id) {
        return tx
            .query_row(
                r#"
                SELECT id, name FROM start_protocol
                WHERE TRIM(participant_id) GLOB '[0-9]*'
                  AND TRIM(participant_id) NOT GLOB '*[^0-9]*'
                  AND CAST(TRIM(participant_id) AS INTEGER) = ?
                ORDER BY id ASC
                LIMIT 1
                "#,
                params![n],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("find start protocol by bib: {e}"));
    }
    tx.query_row(
        r#"
        SELECT id, name FROM start_protocol
        WHERE TRIM(participant_id) = TRIM(?)
        ORDER BY id ASC
        LIMIT 1
        "#,
        params![participant_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(|e| format!("find start protocol by bib: {e}"))
}

fn ensure_course_name_tx(tx: &Transaction<'_>, raw: &str) -> Result<String, String> {
    let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Укажите название дистанции".to_string());
    }
    let existing = tx
        .query_row(
            "SELECT name FROM courses WHERE name = ? COLLATE NOCASE LIMIT 1",
            params![name],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| format!("check course «{name}»: {e}"))?;
    if let Some(existing_name) = existing {
        return Ok(existing_name);
    }
    tx.execute("INSERT INTO courses(name) VALUES(?)", params![name])
        .map_err(|e| format!("insert course «{name}»: {e}"))?;
    Ok(name)
}

fn link_protocol_course_tx(
    tx: &Transaction<'_>,
    protocol_id: i64,
    course_name: &str,
) -> Result<(), String> {
    tx.execute(
        "INSERT OR IGNORE INTO start_protocol_courses(protocol_id, course_name) VALUES(?, ?)",
        params![protocol_id, course_name],
    )
    .map_err(|e| format!("link course «{course_name}»: {e}"))?;
    Ok(())
}

fn set_protocol_current_course_tx(
    tx: &Transaction<'_>,
    protocol_id: i64,
    course_name: &str,
) -> Result<(), String> {
    let format_id = ensure_format_id_tx(tx, course_name)?;
    tx.execute(
        "UPDATE start_protocol SET format_id = ?, format_name = ? WHERE id = ?",
        params![format_id, course_name, protocol_id],
    )
    .map_err(|e| format!("set current course «{course_name}»: {e}"))?;
    link_protocol_course_tx(tx, protocol_id, course_name)
}

pub fn recalculate(conn: &mut Connection) -> Result<(), String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("start recalculate transaction: {e}"))?;
    recalculate_tx(&tx)?;
    tx.commit()
        .map_err(|e| format!("commit recalculate transaction: {e}"))?;
    Ok(())
}

fn recalculate_tx(tx: &Transaction<'_>) -> Result<(), String> {
    let global_settings = get_settings_tx(tx)?;
    apply_placeholder_finish_names_from_protocol_tx(tx)?;
    tx.execute("DELETE FROM results", [])
        .map_err(|e| format!("clear results: {e}"))?;

    let cp_type_by_number = load_cp_type_by_number_tx(tx)?;
    let format_type_rules = load_format_cp_type_rules_map_tx(tx)?;

    // Start ↔ finish are linked by bib id (CSV column C) only — never by name.
    let mut start_by_bib: BTreeMap<String, Vec<String>> = BTreeMap::new();
    {
        let mut sp_stmt = tx
            .prepare(
                "SELECT participant_id, name FROM start_protocol ORDER BY participant_id, name",
            )
            .map_err(|e| format!("prepare start protocol for recalculate: {e}"))?;
        let sp_rows = sp_stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| format!("query start protocol for recalculate: {e}"))?;
        for row in sp_rows {
            let (bib, name) = row.map_err(|e| format!("read start protocol row: {e}"))?;
            start_by_bib.entry(bib_match_key(&bib)).or_default().push(name);
        }
    }

    let mut participants_stmt = tx
        .prepare(
            r#"
            SELECT id, participant_id, chip_raw_id, name, start_station_id, start_time, course_name
            FROM participants
            ORDER BY id
            "#,
        )
        .map_err(|e| format!("prepare participants query: {e}"))?;

    let participants_iter = participants_stmt
        .query_map([], |row| {
            Ok(Participant {
                id: row.get(0)?,
                participant_id: row.get(1)?,
                chip_raw_id: row.get(2)?,
                name: row.get(3)?,
                start_station_id: row.get(4)?,
                start_time: row.get(5)?,
                course_name: row.get(6)?,
            })
        })
        .map_err(|e| format!("query participants: {e}"))?;

    let mut participants: Vec<Participant> = Vec::new();
    for p in participants_iter {
        participants.push(p.map_err(|e| format!("read participant row: {e}"))?);
    }
    drop(participants_stmt);

    if is_course_order_kind(&global_settings.sport_kind) {
        return recalculate_orient_tx(tx, &global_settings, &participants);
    }

    let mut finish_bib_counts: BTreeMap<String, i64> = BTreeMap::new();
    for p in &participants {
        *finish_bib_counts
            .entry(bib_match_key(&p.participant_id))
            .or_insert(0) += 1;
    }

    // (bib_id, name) pairs that already received a finish-based result.
    let mut emitted_finish_keys: HashSet<(String, String)> = HashSet::new();

    for participant in participants {
        let finish_id = participant.id;
        let bib = participant.participant_id.clone();
        let mut marks = load_marks(tx, finish_id)?;
        let mut exclusion_rules = load_leg_exclusion_rules(tx, finish_id, &bib)?;
        let manual_corrections = load_manual_corrections(tx, finish_id)?;
        apply_legacy_corrections(tx, finish_id, &mut marks, &mut exclusion_rules)?;
        apply_manual_mark_corrections(&mut marks, &manual_corrections);
        marks = normalize_mark_clocks(&marks);
        let has_dup_seq = marks_have_duplicate_seq(&marks);
        let start_names = start_by_bib.get(&bib_match_key(&bib)).cloned().unwrap_or_default();
        let duplicate_finish_bib = finish_bib_counts.get(&bib_match_key(&bib)).copied().unwrap_or(0) > 1;

        let mut result = calculate_result_for_chip_entry(
            tx,
            &global_settings,
            &participant,
            start_names
                .iter()
                .find(|n| *n == &participant.name)
                .map(|n| (bib.as_str(), n.as_str())),
            &marks,
            &exclusion_rules,
            &manual_corrections,
            &cp_type_by_number,
            &format_type_rules,
        )?;
        if has_dup_seq {
            prepend_diag(&mut result, "duplicate_mark_seq");
        }

        if start_names.is_empty() {
            prepend_diag(&mut result, "not_in_start_protocol");
            // Ошибка имеет приоритет над «Нет в протоколе».
            apply_finish_not_in_start_status(&mut result, duplicate_finish_bib);
            insert_result_row(
                tx,
                Some(finish_id),
                participant.chip_raw_id.as_deref(),
                &bib,
                &participant.name,
                &result,
            )?;
            emitted_finish_keys.insert((bib_match_key(&bib), participant.name.clone()));
            continue;
        }

        if start_names.len() > 1 {
            prepend_diag(&mut result, "duplicate_chip_in_start_protocol");
            result.status = STATUS_ERR.to_string();
            insert_result_row(
                tx,
                Some(finish_id),
                participant.chip_raw_id.as_deref(),
                &bib,
                &participant.name,
                &result,
            )?;
            emitted_finish_keys.insert((bib_match_key(&bib), participant.name.clone()));
            continue;
        }

        let start_name = &start_names[0];
        if &participant.name == start_name {
            if start_name_missing_format_tx(tx, &bib, start_name)? {
                prepend_diag(&mut result, "missing_format");
            }
            // Не повышаем missing_format/прочие диагностики до «Ошибка» —
            // «Ошибка» только для явных конфликтных случаев (дубль bib и т.п.).
            insert_result_row(
                tx,
                Some(finish_id),
                participant.chip_raw_id.as_deref(),
                &bib,
                start_name,
                &result,
            )?;
            emitted_finish_keys.insert((bib_match_key(&bib), start_name.clone()));
        } else {
            prepend_diag(&mut result, "not_in_start_protocol");
            apply_finish_not_in_start_status(&mut result, duplicate_finish_bib);
            insert_result_row(
                tx,
                Some(finish_id),
                participant.chip_raw_id.as_deref(),
                &bib,
                &participant.name,
                &result,
            )?;
            emitted_finish_keys.insert((bib_match_key(&bib), participant.name.clone()));
        }
    }

    // Start-protocol people without a matching finish dump (same bib id).
    for (bib, names) in &start_by_bib {
        let duplicate_chip = names.len() > 1;
        for name in names {
            if emitted_finish_keys.contains(&(bib.clone(), name.clone())) {
                continue;
            }
            let mut diagnostics = vec!["no_finish_data".to_string()];
            if duplicate_chip {
                diagnostics.insert(0, "duplicate_chip_in_start_protocol".to_string());
            }
            if start_name_missing_format_tx(tx, bib, name)? {
                diagnostics.insert(0, "missing_format".to_string());
            }
            insert_result_row(
                tx,
                None,
                None,
                bib,
                name,
                &ResultCalc {
                    status: STATUS_DNS.to_string(),
                    points_raw: 0,
                    penalty_points: 0,
                    points_final: 0,
                    elapsed_seconds: 0,
                    delay_seconds: 0,
                    penalty_minutes: 0,
                    diagnostics,
                },
            )?;
        }
    }

    Ok(())
}

fn prepend_diag(result: &mut ResultCalc, code: &str) {
    result.diagnostics.insert(0, code.to_string());
}

fn course_key(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Greedy subsequence: how many required CPs appear in order in `punches`.
#[cfg(test)]
fn course_subsequence_taken(punches: &[i64], required: &[i64]) -> usize {
    course_subsequence_taken_with_adds(punches, required, &[], &HashMap::new())
}

/// Fixed / cluster matcher. Empty `random_order` = classic заданное направление.
fn course_subsequence_taken_with_adds(
    punches: &[i64],
    required: &[i64],
    random_order: &[i32],
    add_counts: &HashMap<i64, usize>,
) -> usize {
    crate::course_order::course_taken_with_groups(punches, required, random_order, add_counts)
}

fn orient_add_cp_counts(
    corrections: &[ManualCorrection],
    required: &[i64],
) -> HashMap<i64, usize> {
    let mut remaining = HashMap::new();
    for c in corrections {
        if c.correction_type != "add_cp" {
            continue;
        }
        let Ok(cp) = payload_int(&c.payload, "cp_number") else {
            continue;
        };
        if !required.contains(&cp) {
            continue;
        }
        *remaining.entry(cp).or_insert(0) += 1;
    }
    remaining
}

fn filter_course_cps(cps: &[i64], removed: &HashSet<i64>) -> Vec<i64> {
    cps.iter()
        .copied()
        .filter(|cp| !removed.contains(cp))
        .collect()
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CourseDef {
    controls: Vec<i64>,
    random_order: Vec<i32>,
}

fn filter_course_def(course: &CourseDef, removed: &HashSet<i64>) -> CourseDef {
    let (controls, random_order) =
        crate::course_order::filter_course_with_groups(&course.controls, &course.random_order, removed);
    CourseDef {
        controls,
        random_order,
    }
}

fn load_global_removed_course_cps(conn: &Connection) -> Result<HashSet<i64>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT CAST(json_extract(payload_json, '$.cp_number') AS INTEGER)
            FROM manual_corrections
            WHERE finish_participant_id IS NULL
              AND correction_type = 'remove_cp'
            "#,
        )
        .map_err(|e| format!("prepare global removed CPs: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, Option<i64>>(0))
        .map_err(|e| format!("query global removed CPs: {e}"))?;
    let mut out = HashSet::new();
    for row in rows {
        if let Some(cp) = row.map_err(|e| format!("read global removed CP: {e}"))? {
            out.insert(cp);
        }
    }
    Ok(out)
}

fn cp_exists_on_any_course(conn: &Connection, cp_number: i64) -> Result<bool, String> {
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM course_controls WHERE cp_number = ?",
            params![cp_number],
            |r| r.get(0),
        )
        .map_err(|e| format!("check CP on courses: {e}"))?;
    Ok(n > 0)
}

fn load_courses_map_tx(tx: &Transaction<'_>) -> Result<HashMap<String, CourseDef>, String> {
    let mut stmt = tx
        .prepare(
            r#"
            SELECT c.name, cc.cp_number, COALESCE(cc.random_order, 0)
            FROM courses c
            JOIN course_controls cc ON cc.course_id = c.id
            ORDER BY c.id ASC, cc.seq ASC
            "#,
        )
        .map_err(|e| format!("prepare courses map: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })
        .map_err(|e| format!("query courses map: {e}"))?;
    let mut out: HashMap<String, CourseDef> = HashMap::new();
    for row in rows {
        let (name, cp, random_order) = row.map_err(|e| format!("read course map row: {e}"))?;
        let entry = out.entry(course_key(&name)).or_default();
        entry.controls.push(cp);
        entry.random_order.push(random_order as i32);
    }
    for entry in out.values_mut() {
        entry.random_order = crate::course_order::normalize_cluster_groups(
            entry.controls.len(),
            &entry.random_order,
        );
    }
    Ok(out)
}

fn load_course_ids_map_tx(tx: &Transaction<'_>) -> Result<HashMap<String, i64>, String> {
    let mut stmt = tx
        .prepare("SELECT id, name FROM courses")
        .map_err(|e| format!("prepare course ids map: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| format!("query course ids map: {e}"))?;
    let mut out = HashMap::new();
    for row in rows {
        let (id, name) = row.map_err(|e| format!("read course id row: {e}"))?;
        out.insert(course_key(&name), id);
    }
    Ok(out)
}

fn recalculate_orient_tx(
    tx: &Transaction<'_>,
    settings: &Settings,
    participants: &[Participant],
) -> Result<(), String> {
    let courses = load_courses_map_tx(tx)?;
    let course_ids = load_course_ids_map_tx(tx)?;
    let removed_cps = load_global_removed_course_cps(tx)?;
    for participant in participants {
        let mut marks = load_marks(tx, participant.id)?;
        let manual_corrections = load_manual_corrections(tx, participant.id)?;
        apply_manual_mark_corrections(&mut marks, &manual_corrections);
        if manual_corrections
            .iter()
            .any(|c| c.correction_type == DID_NOT_FINISH)
        {
            insert_result_row(
                tx,
                Some(participant.id),
                participant.chip_raw_id.as_deref(),
                &participant.participant_id,
                &participant.name,
                &ResultCalc {
                    status: STATUS_DNF.to_string(),
                    points_raw: 0,
                    penalty_points: 0,
                    points_final: 0,
                    elapsed_seconds: 0,
                    delay_seconds: 0,
                    penalty_minutes: 0,
                    diagnostics: vec!["did_not_finish".to_string()],
                },
            )?;
            continue;
        }
        let course_name = effective_course_name(
            &participant.course_name,
            participant.id,
            &manual_corrections,
        );
        let required_def = courses
            .get(&course_key(&course_name))
            .map(|course| filter_course_def(course, &removed_cps))
            .unwrap_or_default();
        let required = required_def.controls.clone();
        let add_cp_counts = orient_add_cp_counts(&manual_corrections, &required);
        marks = normalize_mark_clocks(&marks);
        let exclusion_rules =
            load_leg_exclusion_rules(tx, participant.id, &participant.participant_id)?;
        let course_id = course_ids.get(&course_key(&course_name)).copied();
        let result = calculate_orient_result(
            &marks,
            settings,
            &course_name,
            course_id,
            &courses,
            &removed_cps,
            &exclusion_rules,
            &add_cp_counts,
        );
        insert_result_row(
            tx,
            Some(participant.id),
            participant.chip_raw_id.as_deref(),
            &participant.participant_id,
            &participant.name,
            &result,
        )?;
    }
    Ok(())
}

fn calculate_orient_result(
    marks: &[Mark],
    settings: &Settings,
    course_name: &str,
    course_id: Option<i64>,
    courses: &HashMap<String, CourseDef>,
    removed_cps: &HashSet<i64>,
    exclusion_rules: &[ExclusionRule],
    add_cp_counts: &HashMap<i64, usize>,
) -> ResultCalc {
    let marks = normalize_mark_clocks(marks);
    let mut diagnostics: Vec<String> = Vec::new();
    let course_name = course_name.trim();
    let required_def: Option<CourseDef> = if course_name.is_empty() {
        diagnostics.push("missing_course".to_string());
        None
    } else {
        match courses.get(&course_key(course_name)) {
            Some(course) if !course.controls.is_empty() => {
                Some(filter_course_def(course, removed_cps))
            }
            Some(_) => {
                diagnostics.push("course_empty".to_string());
                None
            }
            None => {
                diagnostics.push("course_unknown".to_string());
                None
            }
        }
    };
    let required = required_def.as_ref().map(|c| c.controls.as_slice());
    let required_random = required_def
        .as_ref()
        .map(|c| c.random_order.as_slice())
        .unwrap_or(&[]);

    let Some(start_cp) = settings.start_cp else {
        diagnostics.push("start_cp_not_configured".to_string());
        return ResultCalc {
            status: STATUS_ERR.to_string(),
            points_raw: 0,
            penalty_points: 0,
            points_final: 0,
            elapsed_seconds: 0,
            delay_seconds: 0,
            penalty_minutes: 0,
            diagnostics,
        };
    };

    if marks.is_empty() {
        diagnostics.push("no_marks".to_string());
        return ResultCalc {
            status: STATUS_DNS.to_string(),
            points_raw: 0,
            penalty_points: 0,
            points_final: 0,
            elapsed_seconds: 0,
            delay_seconds: 0,
            penalty_minutes: 0,
            diagnostics,
        };
    }

    let start_idx = marks.iter().position(|m| m.cp_number == start_cp);
    let Some(start_idx) = start_idx else {
        diagnostics.push("start_missing".to_string());
        return ResultCalc {
            status: STATUS_DNS.to_string(),
            points_raw: 0,
            penalty_points: 0,
            points_final: 0,
            elapsed_seconds: 0,
            delay_seconds: 0,
            penalty_minutes: 0,
            diagnostics,
        };
    };

    let finish_idx = marks
        .iter()
        .enumerate()
        .rev()
        .find(|(i, m)| *i > start_idx && m.cp_number == settings.finish_cp)
        .map(|(i, _)| i);

    let window_end = finish_idx.unwrap_or(marks.len().saturating_sub(1));
    if finish_idx.is_none() {
        diagnostics.push("finish_missing".to_string());
    }

    let window = &marks[start_idx..=window_end];
    let punches: Vec<i64> = window.iter().map(|m| m.cp_number).collect();
    let taken = required
        .map(|cps| {
            course_subsequence_taken_with_adds(&punches, cps, required_random, add_cp_counts)
        })
        .unwrap_or(0);
    let complete = required
        .map(|cps| taken == cps.len())
        .unwrap_or(false);
    if required.is_some() && !complete {
        diagnostics.push("course_incomplete".to_string());
    }

    let start_time = marks[start_idx].mark_time;
    let end_time = marks[window_end].mark_time;
    let elapsed = (end_time - start_time).num_seconds().max(0);
    let elapsed = if let Some(cps) = required {
        apply_orient_exclusion_rules(
            window,
            cps,
            start_cp,
            settings.finish_cp,
            course_id,
            exclusion_rules,
            elapsed,
            required_random,
        )
    } else {
        elapsed
    };
    let control_seconds = settings.control_minutes.max(0) * 60;
    let delay_seconds = (elapsed - control_seconds).max(0);
    let penalty_minutes = if delay_seconds > 0 {
        (delay_seconds + 59) / 60
    } else {
        0
    };
    if elapsed > control_seconds {
        diagnostics.push("overtime".to_string());
    }

    let status = if diagnostics.iter().any(|d| {
        matches!(
            d.as_str(),
            "missing_course" | "course_unknown" | "course_empty" | "start_cp_not_configured"
        )
    }) {
        STATUS_ERR.to_string()
    } else if !complete || finish_idx.is_none() || elapsed > control_seconds {
        STATUS_DQ.to_string()
    } else {
        STATUS_OK.to_string()
    };

    ResultCalc {
        status,
        points_raw: taken as i64,
        penalty_points: 0,
        points_final: 0,
        elapsed_seconds: elapsed,
        delay_seconds,
        penalty_minutes,
        diagnostics,
    }
}

/// Finish row not matched to start: «Нет в протоколе», or «Ошибка» if bib is duplicated in finish.
fn apply_finish_not_in_start_status(result: &mut ResultCalc, duplicate_finish_bib: bool) {
    if duplicate_finish_bib {
        prepend_diag(result, "duplicate_bib_in_finish");
        result.status = STATUS_ERR.to_string();
    } else {
        result.status = STATUS_NOT_IN_PROTOCOL.to_string();
    }
}

fn describe_result_error(
    participant_id: &str,
    name: &str,
    diagnostics: &[String],
) -> String {
    if diagnostics.iter().any(|d| d == "duplicate_bib_in_finish") {
        return format!(
            "В финишном протоколе несколько записей с id {participant_id}. Участник «{name}» отсутствует в стартовом протоколе для этого id."
        );
    }
    if diagnostics
        .iter()
        .any(|d| d == "duplicate_chip_in_start_protocol")
    {
        return format!(
            "В стартовом протоколе несколько записей с id {participant_id}. Конфликт для участника «{name}»."
        );
    }
    if diagnostics.is_empty() {
        format!("Ошибка для участника «{name}» (id {participant_id}).")
    } else {
        format!(
            "Ошибка для участника «{name}» (id {participant_id}): {}.",
            diagnostics.join(", ")
        )
    }
}

fn calculate_result_for_chip_entry(
    tx: &Transaction<'_>,
    global_settings: &Settings,
    finish_participant: &Participant,
    start_entry: Option<(&str, &str)>,
    marks: &[Mark],
    exclusion_rules: &[ExclusionRule],
    manual_corrections: &[ManualCorrection],
    cp_type_by_number: &HashMap<i64, i64>,
    format_type_rules: &HashMap<i64, Vec<(i64, Option<i64>)>>,
) -> Result<ResultCalc, String> {
    let (settings, format_id) = match start_entry {
        Some((chip, name)) => {
            let format_id = load_format_id_for_start_entry_tx(tx, chip, name)?;
            let settings = apply_format_settings_tx(tx, global_settings, format_id)?;
            (settings, format_id)
        }
        None => (global_settings.clone(), None),
    };
    let type_rules = format_id
        .and_then(|fid| format_type_rules.get(&fid))
        .map(|v| v.as_slice())
        .filter(|v| !v.is_empty());
    calculate_result(
        finish_participant,
        marks,
        exclusion_rules,
        manual_corrections,
        &settings,
        cp_type_by_number,
        type_rules,
    )
}

fn load_format_id_for_start_entry_tx(
    tx: &Transaction<'_>,
    participant_id: &str,
    name: &str,
) -> Result<Option<i64>, String> {
    Ok(tx
        .query_row(
            "SELECT format_id FROM start_protocol WHERE participant_id = ? AND name = ? LIMIT 1",
            params![participant_id, name],
            |r| r.get::<_, Option<i64>>(0),
        )
        .optional()
        .map_err(|e| format!("load format_id for start entry: {e}"))?
        .flatten())
}

fn insert_result_row(
    tx: &Transaction<'_>,
    finish_participant_id: Option<i64>,
    chip_raw_id: Option<&str>,
    participant_id: &str,
    name: &str,
    result: &ResultCalc,
) -> Result<(), String> {
    tx.execute(
        r#"
        INSERT INTO results(
            finish_participant_id, chip_raw_id, participant_id, name, status,
            points_raw, penalty_points, points_final,
            elapsed_seconds, delay_seconds, penalty_minutes, diagnostics_json, computed_at
        ) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
        params![
            finish_participant_id,
            chip_raw_id,
            participant_id,
            name,
            result.status,
            result.points_raw,
            result.penalty_points,
            result.points_final,
            result.elapsed_seconds,
            result.delay_seconds,
            result.penalty_minutes,
            serde_json::to_string(&result.diagnostics).map_err(|e| format!("diag json: {e}"))?,
            Utc::now().naive_utc().to_string(),
        ],
    )
    .map_err(|e| format!("insert result: {e}"))?;
    Ok(())
}

fn start_name_missing_format_tx(
    tx: &Transaction<'_>,
    participant_id: &str,
    name: &str,
) -> Result<bool, String> {
    let row = tx
        .query_row(
            r#"
            SELECT format_id, TRIM(IFNULL(format_name, ''))
            FROM start_protocol
            WHERE participant_id = ? AND name = ?
            LIMIT 1
            "#,
            params![participant_id, name],
            |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(|e| format!("check start protocol format: {e}"))?;
    Ok(match row {
        None => true,
        Some((format_id, format_name)) => format_id.is_none() || format_name.is_empty(),
    })
}

fn marks_have_duplicate_seq(marks: &[Mark]) -> bool {
    let mut seen = HashSet::new();
    for m in marks {
        if !seen.insert(m.seq) {
            return true;
        }
    }
    false
}

fn apply_format_settings_tx(
    tx: &Transaction<'_>,
    global: &Settings,
    format_id: Option<i64>,
) -> Result<Settings, String> {
    let Some(format_id) = format_id else {
        return Ok(global.clone());
    };
    let overrides = tx
        .query_row(
            r#"
            SELECT control_minutes, penalty_per_minute, dq_minutes, finish_cp, competition_start_time
            FROM format_settings
            WHERE format_id = ?
            "#,
            params![format_id],
            |r| {
                Ok((
                    r.get::<_, Option<i64>>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("load format settings: {e}"))?;
    let Some((control_minutes, penalty_per_minute, dq_minutes, finish_cp, competition_start_time)) =
        overrides
    else {
        return Ok(global.clone());
    };
    let start_time_override = competition_start_time
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    Ok(Settings {
        control_minutes: control_minutes.unwrap_or(global.control_minutes),
        penalty_per_minute: penalty_per_minute.unwrap_or(global.penalty_per_minute),
        dq_minutes: dq_minutes.unwrap_or(global.dq_minutes),
        finish_cp: finish_cp.unwrap_or(global.finish_cp),
        start_mode: global.start_mode.clone(),
        start_cp: global.start_cp,
        competition_date: global.competition_date.clone(),
        competition_start_time: start_time_override
            .unwrap_or_else(|| global.competition_start_time.clone()),
        sport_kind: global.sport_kind.clone(),
        cp_penalty_minutes: global.cp_penalty_minutes.clone(),
        punching_system: global.punching_system.clone(),
    })
}

#[derive(Debug, Clone)]
struct ResultCalc {
    status: String,
    points_raw: i64,
    penalty_points: i64,
    points_final: i64,
    elapsed_seconds: i64,
    delay_seconds: i64,
    penalty_minutes: i64,
    diagnostics: Vec<String>,
}

fn calculate_result(
    _participant: &Participant,
    marks: &[Mark],
    exclusion_rules: &[ExclusionRule],
    manual_corrections: &[ManualCorrection],
    settings: &Settings,
    cp_type_by_number: &HashMap<i64, i64>,
    type_rules: Option<&[(i64, Option<i64>)]>,
) -> Result<ResultCalc, String> {
    if manual_corrections
        .iter()
        .any(|c| c.correction_type == DID_NOT_FINISH)
    {
        return Ok(ResultCalc {
            status: STATUS_DNF.to_string(),
            points_raw: 0,
            penalty_points: 0,
            points_final: 0,
            elapsed_seconds: 0,
            delay_seconds: 0,
            penalty_minutes: 0,
            diagnostics: vec!["did_not_finish".to_string()],
        });
    }
    let marks = normalize_mark_clocks(marks);
    let mut diagnostics: Vec<String> = Vec::new();
    let control_seconds = settings.control_minutes * 60;
    let dq_seconds = (settings.control_minutes + settings.dq_minutes) * 60;
    let mut adjusted_elapsed = 0_i64;

    // В режиме «старт по времени» номер стартовой станции не режет отметки
    // (значение может оставаться в настройках по умолчанию, например 241).
    let effective_marks: &[Mark] = match (settings.start_mode.as_str(), settings.start_cp) {
        ("station", None) => {
            diagnostics.push("start_cp_not_configured".to_string());
            &[]
        }
        ("station", Some(start_cp)) => match marks.iter().position(|m| m.cp_number == start_cp) {
            Some(idx) => &marks[idx..],
            None => {
                diagnostics.push("start_missing".to_string());
                &[]
            }
        },
        _ => &marks,
    };

    if effective_marks.is_empty() {
        if marks.is_empty() {
            diagnostics.push("no_marks".to_string());
        }
    } else {
        if !effective_marks
            .iter()
            .any(|m| m.cp_number == settings.finish_cp)
        {
            diagnostics.push("finish_missing".to_string());
        }
        if effective_marks
            .last()
            .map(|m| m.cp_number != settings.finish_cp)
            .unwrap_or(false)
        {
            diagnostics.push("finish_not_last".to_string());
        }

        let clock_start = match settings.start_mode.as_str() {
            "time" => match competition_start_datetime(settings) {
                Some(dt) => Some(dt),
                None => {
                    diagnostics.push("start_time_not_configured".to_string());
                    None
                }
            },
            _ => {
                // station mode: from first mark at start station (already trimmed)
                effective_marks.first().map(|m| m.mark_time)
            }
        };

        if let Some(start_time) = clock_start {
            let finish_time = effective_marks
                .last()
                .map(|m| m.mark_time)
                .unwrap_or(start_time);
            adjusted_elapsed = (finish_time - start_time).num_seconds().max(0);
            adjusted_elapsed =
                apply_exclusion_rules(effective_marks, exclusion_rules, adjusted_elapsed);
        }
    }

    let start_cp_for_points = settings.start_cp;
    let mut ordered_cps: Vec<i64> = Vec::new();
    let mut seen_cps: HashSet<i64> = HashSet::new();
    for m in effective_marks {
        if Some(m.cp_number) == start_cp_for_points || m.cp_number == settings.finish_cp {
            continue;
        }
        if seen_cps.insert(m.cp_number) {
            ordered_cps.push(m.cp_number);
        }
    }
    let mut removed_point_cps: HashSet<i64> = HashSet::new();
    let mut added_point_cps: HashSet<i64> = HashSet::new();
    let mut remove_legs_cps: HashSet<i64> = HashSet::new();
    let mut anomaly_elapsed_subtract_seconds = 0_i64;
    for c in manual_corrections {
        match c.correction_type.as_str() {
            "remove_cp" => {
                if let Some(cp) = c.payload.get("cp_number").and_then(|v| v.as_i64()) {
                    removed_point_cps.insert(cp);
                    let mode = c
                        .payload
                        .get("remove_mode")
                        .and_then(|v| v.as_str())
                        .unwrap_or("remove_legs");
                    if mode == "remove_legs" {
                        remove_legs_cps.insert(cp);
                    }
                }
            }
            "add_cp" => {
                if let Some(cp) = c.payload.get("cp_number").and_then(|v| v.as_i64()) {
                    added_point_cps.insert(cp);
                }
            }
            "anomaly_day_shift_24h" => {
                let seconds = c
                    .payload
                    .get("seconds")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(86_400);
                anomaly_elapsed_subtract_seconds += seconds.max(0);
            }
            _ => {}
        }
    }
    if !remove_legs_cps.is_empty() {
        adjusted_elapsed =
            apply_removed_cp_legs(effective_marks, &remove_legs_cps, adjusted_elapsed);
    }
    if anomaly_elapsed_subtract_seconds > 0 {
        adjusted_elapsed = (adjusted_elapsed - anomaly_elapsed_subtract_seconds).max(0);
    }

    ordered_cps.retain(|cp| !removed_point_cps.contains(cp));
    seen_cps = ordered_cps.iter().copied().collect();
    for cp in &added_point_cps {
        if Some(*cp) == start_cp_for_points || *cp == settings.finish_cp {
            continue;
        }
        if seen_cps.insert(*cp) {
            ordered_cps.push(*cp);
        }
    }

    let scored_cps = filter_cps_by_format_type_rules(&ordered_cps, cp_type_by_number, type_rules);

    let points_raw: i64 = scored_cps.iter().map(|cp| cp / 10).sum();
    let delay_seconds = (adjusted_elapsed - control_seconds).max(0);
    let penalty_minutes = if delay_seconds > 0 {
        (delay_seconds + 59) / 60
    } else {
        0
    };
    let penalty_points = penalty_minutes * settings.penalty_per_minute;
    let points_final = points_raw - penalty_points;

    let status = if !diagnostics.is_empty() {
        STATUS_ERR.to_string()
    } else if adjusted_elapsed > dq_seconds {
        STATUS_DQ.to_string()
    } else {
        STATUS_OK.to_string()
    };

    Ok(ResultCalc {
        status,
        points_raw,
        penalty_points,
        points_final,
        elapsed_seconds: adjusted_elapsed,
        delay_seconds,
        penalty_minutes,
        diagnostics,
    })
}

fn load_cp_type_by_number_tx(tx: &Transaction<'_>) -> Result<HashMap<i64, i64>, String> {
    let mut stmt = tx
        .prepare(
            r#"
            SELECT cp_number, cp_type_id
            FROM cp_legends
            WHERE cp_type_id IS NOT NULL
            "#,
        )
        .map_err(|e| format!("prepare cp_legends type map: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
        .map_err(|e| format!("query cp_legends type map: {e}"))?;
    let mut out = HashMap::new();
    for row in rows {
        let (cp_number, cp_type_id) = row.map_err(|e| format!("read cp type map row: {e}"))?;
        out.insert(cp_number, cp_type_id);
    }
    Ok(out)
}

fn load_format_cp_type_rules_map_tx(
    tx: &Transaction<'_>,
) -> Result<HashMap<i64, Vec<(i64, Option<i64>)>>, String> {
    let mut stmt = tx
        .prepare(
            r#"
            SELECT format_id, cp_type_id, max_count
            FROM format_cp_type_rules
            ORDER BY format_id ASC, cp_type_id ASC
            "#,
        )
        .map_err(|e| format!("prepare format_cp_type_rules map: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<i64>>(2)?,
            ))
        })
        .map_err(|e| format!("query format_cp_type_rules map: {e}"))?;
    let mut out: HashMap<i64, Vec<(i64, Option<i64>)>> = HashMap::new();
    for row in rows {
        let (format_id, cp_type_id, max_count) =
            row.map_err(|e| format!("read format_cp_type_rules row: {e}"))?;
        out.entry(format_id).or_default().push((cp_type_id, max_count));
    }
    Ok(out)
}

/// Keep CPs allowed by format type rules, respecting optional per-type max_count.
/// First visits (order of `ordered_cps`) are preferred when capping.
fn filter_cps_by_format_type_rules(
    ordered_cps: &[i64],
    cp_type_by_number: &HashMap<i64, i64>,
    type_rules: Option<&[(i64, Option<i64>)]>,
) -> Vec<i64> {
    let Some(rules) = type_rules.filter(|r| !r.is_empty()) else {
        return ordered_cps.to_vec();
    };
    let mut max_by_type: HashMap<i64, Option<i64>> = HashMap::new();
    for (type_id, max_count) in rules {
        max_by_type.insert(*type_id, *max_count);
    }
    let mut taken_by_type: HashMap<i64, i64> = HashMap::new();
    let mut kept = Vec::new();
    for cp in ordered_cps {
        let Some(&type_id) = cp_type_by_number.get(cp) else {
            // No type in legends → excluded when rules are active.
            continue;
        };
        let Some(max_count) = max_by_type.get(&type_id) else {
            continue;
        };
        let taken = taken_by_type.entry(type_id).or_insert(0);
        if let Some(limit) = *max_count {
            if *taken >= limit {
                continue;
            }
        }
        *taken += 1;
        kept.push(*cp);
    }
    kept
}

fn resolve_orient_leg_to(
    from_cp: i64,
    required: &[i64],
    start_cp: i64,
    finish_cp: i64,
) -> Option<i64> {
    if from_cp == start_cp {
        return required.first().copied();
    }
    let i = required.iter().position(|cp| *cp == from_cp)?;
    Some(required.get(i + 1).copied().unwrap_or(finish_cp))
}

/// Consecutive take-order legs: start → first CP, each course CP to the next, last → finish.
/// The same CP can appear more than once (e.g. 58→68 and later 58→finish).
fn orient_course_sequence(
    controls: &[i64],
    start_cp: Option<i64>,
    finish_cp: i64,
    removed: &HashSet<i64>,
    random_order: &[i32],
) -> (Vec<i64>, Vec<i32>) {
    let flags = crate::course_order::normalize_cluster_groups(controls.len(), random_order);
    let mut kept = Vec::new();
    let mut kept_flags = Vec::new();
    for (i, &cp) in controls.iter().enumerate() {
        if removed.contains(&cp) {
            continue;
        }
        kept.push(cp);
        kept_flags.push(flags[i]);
    }
    let mut seq = Vec::new();
    let mut seq_cluster = Vec::new();
    if let Some(start) = start_cp {
        if kept.first().copied() != Some(start) {
            seq.push(start);
            seq_cluster.push(0);
        }
    }
    for (i, &cp) in kept.iter().enumerate() {
        seq.push(cp);
        seq_cluster.push(kept_flags[i]);
    }
    if seq.last().copied() != Some(finish_cp) && finish_cp > 0 {
        seq.push(finish_cp);
        seq_cluster.push(0);
    }
    (seq, seq_cluster)
}

/// Перегоны для исключения: внутри грозди нет; вход (КП→гроздь) и выход (гроздь→КП) остаются.
fn orient_course_legs(
    controls: &[i64],
    start_cp: Option<i64>,
    finish_cp: i64,
    removed: &HashSet<i64>,
    random_order: &[i32],
) -> Vec<(i64, i64)> {
    use crate::course_order::CourseSegment;
    let (seq, seq_cluster) =
        orient_course_sequence(controls, start_cp, finish_cp, removed, random_order);
    let segments = crate::course_order::course_segments_from_groups(&seq, &seq_cluster);
    let mut out = Vec::new();
    for i in 0..segments.len().saturating_sub(1) {
        match (&segments[i], &segments[i + 1]) {
            (CourseSegment::Fixed(a), CourseSegment::Fixed(b)) => {
                if a != b {
                    out.push((*a, *b));
                }
            }
            (CourseSegment::Fixed(a), CourseSegment::Cluster(cps)) => {
                if let Some(&first) = cps.first() {
                    out.push((*a, first));
                }
            }
            (CourseSegment::Cluster(cps), CourseSegment::Fixed(b)) => {
                if let Some(&last) = cps.last() {
                    out.push((last, *b));
                }
            }
            // Adjacent ordered clusters: representative exit→entry leg.
            (CourseSegment::Cluster(a), CourseSegment::Cluster(b)) => {
                if let (Some(&from), Some(&to)) = (a.last(), b.first()) {
                    out.push((from, to));
                }
            }
        }
    }
    out
}

fn exclusion_endpoint_sets(
    from_cp: i64,
    to_cp: i64,
    controls: &[i64],
    start_cp: i64,
    finish_cp: i64,
    random_order: &[i32],
) -> (HashSet<i64>, HashSet<i64>) {
    use crate::course_order::CourseSegment;
    let (seq, seq_cluster) = orient_course_sequence(
        controls,
        Some(start_cp),
        finish_cp,
        &HashSet::new(),
        random_order,
    );
    let segments = crate::course_order::course_segments_from_groups(&seq, &seq_cluster);
    for i in 0..segments.len().saturating_sub(1) {
        match (&segments[i], &segments[i + 1]) {
            (CourseSegment::Fixed(a), CourseSegment::Cluster(cps))
                if *a == from_cp && cps.contains(&to_cp) =>
            {
                return (
                    HashSet::from([from_cp]),
                    cps.iter().copied().collect(),
                );
            }
            (CourseSegment::Cluster(cps), CourseSegment::Fixed(b))
                if cps.contains(&from_cp) && *b == to_cp =>
            {
                return (
                    cps.iter().copied().collect(),
                    HashSet::from([to_cp]),
                );
            }
            (CourseSegment::Cluster(a), CourseSegment::Cluster(b))
                if a.contains(&from_cp) && b.contains(&to_cp) =>
            {
                return (
                    a.iter().copied().collect(),
                    b.iter().copied().collect(),
                );
            }
            _ => {}
        }
    }
    (HashSet::from([from_cp]), HashSet::from([to_cp]))
}

/// Subtract time from `from_cp` to the next course control (extras in between count).
/// Direction is always forward; every completed crossing is excluded.
fn apply_orient_exclusion_rules(
    window: &[Mark],
    required: &[i64],
    start_cp: i64,
    finish_cp: i64,
    course_id: Option<i64>,
    rules: &[ExclusionRule],
    elapsed_seconds: i64,
    random_order: &[i32],
) -> i64 {
    if window.len() < 2 || rules.is_empty() {
        return elapsed_seconds;
    }
    let mut adjusted = elapsed_seconds;
    for rule in rules {
        if let Some(rule_course_id) = rule.course_id {
            if course_id != Some(rule_course_id) {
                continue;
            }
        } else if course_id.is_some()
            && rules.iter().any(|other| {
                other.from_cp == rule.from_cp && other.course_id == course_id
            })
        {
            continue;
        }
        let to_cp = if rule.to_cp > 0 {
            rule.to_cp
        } else {
            match resolve_orient_leg_to(rule.from_cp, required, start_cp, finish_cp) {
                Some(cp) => cp,
                None => continue,
            }
        };
        let (from_set, to_set) = exclusion_endpoint_sets(
            rule.from_cp,
            to_cp,
            required,
            start_cp,
            finish_cp,
            random_order,
        );
        // Only scored punches — repeats of already-taken CPs must not re-trigger exclusions.
        let punches: Vec<i64> = window.iter().map(|m| m.cp_number).collect();
        let scored = crate::course_order::scored_punch_indices(
            &punches,
            required,
            random_order,
            start_cp,
            finish_cp,
        );
        let mut pending: Option<NaiveDateTime> = None;
        for (i, m) in window.iter().enumerate() {
            if !scored.contains(&i) {
                continue;
            }
            if from_set.contains(&m.cp_number) {
                pending = Some(m.mark_time);
            } else if to_set.contains(&m.cp_number) {
                if let Some(t0) = pending.take() {
                    let delta = (m.mark_time - t0).num_seconds().max(0);
                    let cap = match rule.max_leg_seconds {
                        Some(limit) => delta.min(limit),
                        None => delta,
                    };
                    adjusted = (adjusted - cap).max(0);
                }
            }
        }
    }
    adjusted
}

fn apply_exclusion_rules(marks: &[Mark], rules: &[ExclusionRule], elapsed_seconds: i64) -> i64 {
    if marks.len() < 2 || rules.is_empty() {
        return elapsed_seconds;
    }
    let mut adjusted = elapsed_seconds;
    let legs: Vec<(i64, i64, i64)> = marks
        .windows(2)
        .map(|w| {
            let from = w[0].cp_number;
            let to = w[1].cp_number;
            let delta = (w[1].mark_time - w[0].mark_time).num_seconds().max(0);
            (from, to, delta)
        })
        .collect();
    for rule in rules {
        for (from_cp, to_cp, delta) in &legs {
            if !rule_matches(rule, *from_cp, *to_cp) {
                continue;
            }
            let cap = match rule.max_leg_seconds {
                Some(limit) => (*delta).min(limit),
                None => *delta,
            };
            adjusted = (adjusted - cap.max(0)).max(0);
            if rule.apply_mode == "once" {
                break;
            }
        }
    }
    adjusted
}

fn apply_removed_cp_legs(marks: &[Mark], removed_cps: &HashSet<i64>, elapsed_seconds: i64) -> i64 {
    if marks.len() < 2 || removed_cps.is_empty() {
        return elapsed_seconds;
    }
    let mut leg_indexes: HashSet<usize> = HashSet::new();
    for (idx, m) in marks.iter().enumerate() {
        if !removed_cps.contains(&m.cp_number) {
            continue;
        }
        if idx > 0 {
            leg_indexes.insert(idx - 1);
        }
        if idx + 1 < marks.len() {
            leg_indexes.insert(idx);
        }
    }
    let mut subtract = 0_i64;
    for leg_idx in leg_indexes {
        let delta = (marks[leg_idx + 1].mark_time - marks[leg_idx].mark_time)
            .num_seconds()
            .max(0);
        subtract += delta;
    }
    (elapsed_seconds - subtract).max(0)
}

fn rule_matches(rule: &ExclusionRule, from_cp: i64, to_cp: i64) -> bool {
    match rule.direction.as_str() {
        "forward" => from_cp == rule.from_cp && to_cp == rule.to_cp,
        "reverse" => from_cp == rule.to_cp && to_cp == rule.from_cp,
        "both" => {
            (from_cp == rule.from_cp && to_cp == rule.to_cp)
                || (from_cp == rule.to_cp && to_cp == rule.from_cp)
        }
        _ => false,
    }
}

fn apply_legacy_corrections(
    tx: &Transaction<'_>,
    finish_participant_id: i64,
    marks: &mut Vec<Mark>,
    exclusion_rules: &mut Vec<ExclusionRule>,
) -> Result<(), String> {
    let mut stmt = tx
        .prepare(
            "SELECT id, correction_type, payload_json FROM corrections WHERE finish_participant_id = ? ORDER BY id",
        )
        .map_err(|e| format!("prepare corrections query: {e}"))?;
    let rows = stmt
        .query_map(params![finish_participant_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| format!("query corrections: {e}"))?;

    for row in rows {
        let (id, correction_type, payload_json) =
            row.map_err(|e| format!("read correction row: {e}"))?;
        let payload: Value = serde_json::from_str(&payload_json)
            .map_err(|e| format!("parse correction payload: {e}"))?;
        match correction_type.as_str() {
            "add_cp" => {
                let cp_number = payload_int(&payload, "cp_number")?;
                let mark_time = parse_time(&payload_str(&payload, "mark_time")?)
                    .map_err(|e| format!("parse add_cp time: {e}"))?;
                marks.push(Mark {
                    cp_number,
                    mark_time,
                    seq: 1_000_000 + id,
                });
            }
            "remove_cp" => {
                let cp_number = payload_int(&payload, "cp_number")?;
                let remove_all = payload
                    .get("remove_all")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let mark_time_exact = payload
                    .get("mark_time")
                    .and_then(|v| v.as_str())
                    .and_then(|v| parse_time(v).ok());
                let mut indexes: Vec<usize> = Vec::new();
                for (idx, mark) in marks.iter().enumerate() {
                    if mark.cp_number != cp_number {
                        continue;
                    }
                    if let Some(exact) = mark_time_exact {
                        if mark.mark_time != exact {
                            continue;
                        }
                    }
                    indexes.push(idx);
                    if !remove_all {
                        break;
                    }
                }
                for idx in indexes.into_iter().rev() {
                    marks.remove(idx);
                }
            }
            "exclude_leg_time" => {
                exclusion_rules.push(ExclusionRule {
                    from_cp: payload_int(&payload, "from_cp")?,
                    to_cp: payload_int(&payload, "to_cp")?,
                    direction: payload
                        .get("direction")
                        .and_then(|v| v.as_str())
                        .unwrap_or("forward")
                        .to_string(),
                    apply_mode: payload
                        .get("apply_mode")
                        .and_then(|v| v.as_str())
                        .unwrap_or("once")
                        .to_string(),
                    max_leg_seconds: payload.get("max_leg_seconds").and_then(|v| v.as_i64()),
                    course_id: None,
                    source: format!("legacy:{id}"),
                });
            }
            _ => {}
        }
    }
    Ok(())
}

fn load_leg_exclusion_rules(
    tx: &Transaction<'_>,
    finish_participant_id: i64,
    bib_id: &str,
) -> Result<Vec<ExclusionRule>, String> {
    let format_id: Option<i64> = tx
        .query_row(
            "SELECT format_id FROM start_protocol WHERE participant_id = ? LIMIT 1",
            params![bib_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("load participant format for exclusions: {e}"))?
        .flatten();

    let mut stmt = tx
        .prepare(
            r#"
            SELECT id, finish_participant_id, format_id, from_cp, to_cp, direction, apply_mode, max_leg_seconds, course_id
            FROM leg_exclusion_rules
            WHERE finish_participant_id = ?
               OR (
                    finish_participant_id IS NULL
                    AND (
                        format_id IS NULL
                        OR (? IS NOT NULL AND format_id = ?)
                    )
               )
            ORDER BY id
            "#,
        )
        .map_err(|e| format!("prepare leg exclusion rules query: {e}"))?;
    let rows = stmt
        .query_map(params![finish_participant_id, format_id, format_id], |r| {
            let id: i64 = r.get(0)?;
            let personal: Option<i64> = r.get(1)?;
            let rule_format_id: Option<i64> = r.get(2)?;
            let course_id: Option<i64> = r.get(8)?;
            let source = if personal.is_some() {
                format!("rule:{id}:participant")
            } else if rule_format_id.is_some() {
                format!("rule:{id}:format")
            } else if course_id.is_some() {
                format!("rule:{id}:course")
            } else {
                format!("rule:{id}:global")
            };
            Ok(ExclusionRule {
                from_cp: r.get(3)?,
                to_cp: r.get(4)?,
                direction: r.get::<_, String>(5)?,
                apply_mode: r.get::<_, String>(6)?,
                max_leg_seconds: r.get(7)?,
                course_id,
                source,
            })
        })
        .map_err(|e| format!("query leg exclusion rules: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read leg rule: {e}"))?);
    }
    Ok(out)
}

fn require_course_id(conn: &Connection, course_id: i64) -> Result<(), String> {
    let exists = conn
        .query_row(
            "SELECT id FROM courses WHERE id = ?",
            params![course_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|e| format!("check course exists: {e}"))?;
    if exists.is_none() {
        return Err(format!("Дистанция id={course_id} не найдена"));
    }
    Ok(())
}

fn require_format_id(conn: &Connection, format_id: i64) -> Result<(), String> {
    let exists = conn
        .query_row(
            "SELECT id FROM start_protocol_formats WHERE id = ?",
            params![format_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|e| format!("check format exists: {e}"))?;
    if exists.is_none() {
        return Err(format!("Format {format_id} not found"));
    }
    Ok(())
}

fn resolve_exclusion_scope(
    conn: &Connection,
    participant_scope: &str,
    participant_id: Option<String>,
    format_id: Option<i64>,
) -> Result<(Option<i64>, Option<i64>), String> {
    match participant_scope {
        "one" => {
            if format_id.is_some() {
                return Err(
                    "format_id must be empty for personal exclusion rules (participant_scope=one)"
                        .to_string(),
                );
            }
            let raw = participant_id
                .filter(|x| !x.trim().is_empty())
                .ok_or_else(|| {
                    "finish participant id is required for participant_scope=one".to_string()
                })?;
            let finish_id = parse_finish_participant_id(&raw)?;
            require_finish_participant(conn, finish_id)?;
            Ok((Some(finish_id), None))
        }
        "all" => {
            if let Some(fid) = format_id {
                require_format_id(conn, fid)?;
                Ok((None, Some(fid)))
            } else {
                Ok((None, None))
            }
        }
        "format" => {
            let fid = format_id
                .ok_or_else(|| "format_id is required for participant_scope=format".to_string())?;
            require_format_id(conn, fid)?;
            Ok((None, Some(fid)))
        }
        _ => Err("participant_scope must be one of: one, all, format".to_string()),
    }
}

fn sql_effective_course_name(participant_alias: &str) -> String {
    format!(
        r#"COALESCE(
            NULLIF(TRIM(IFNULL((
                SELECT json_extract(mc.payload_json, '$.to')
                FROM manual_corrections mc
                WHERE mc.finish_participant_id = {participant_alias}.id
                  AND mc.correction_type = 'assign_course'
                ORDER BY mc.id DESC
                LIMIT 1
            ), '')), ''),
            NULLIF(TRIM(IFNULL({participant_alias}.course_name, '')), '')
        )"#
    )
}

fn assigned_course_from_corrections(
    finish_id: i64,
    corrections: &[ManualCorrection],
) -> Option<String> {
    corrections
        .iter()
        .rev()
        .filter(|c| {
            c.correction_type == "assign_course" && c.finish_participant_id == Some(finish_id)
        })
        .find_map(|c| {
            c.payload
                .get("to")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
        })
}

fn effective_course_name(stored: &str, finish_id: i64, corrections: &[ManualCorrection]) -> String {
    assigned_course_from_corrections(finish_id, corrections)
        .unwrap_or_else(|| stored.trim().to_string())
}

fn load_manual_corrections(
    conn: &Connection,
    finish_participant_id: i64,
) -> Result<Vec<ManualCorrection>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT id, finish_participant_id, correction_type, payload_json
            FROM manual_corrections
            WHERE finish_participant_id = ? OR finish_participant_id IS NULL
            ORDER BY id
            "#,
        )
        .map_err(|e| format!("prepare manual corrections query: {e}"))?;
    let rows = stmt
        .query_map(params![finish_participant_id], |r| {
            let payload_raw: String = r.get(3)?;
            let payload: Value = serde_json::from_str(&payload_raw).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    3,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                )
            })?;
            Ok(ManualCorrection {
                finish_participant_id: r.get(1)?,
                correction_type: r.get(2)?,
                payload,
            })
        })
        .map_err(|e| format!("query manual corrections: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read manual correction row: {e}"))?);
    }
    Ok(out)
}

fn load_course_controls_with_order_by_id(
    conn: &Connection,
    course_id: i64,
) -> Result<(Vec<i64>, Vec<i32>), String> {
    let mut stmt = conn
        .prepare(
            "SELECT cp_number, COALESCE(random_order, 0) FROM course_controls WHERE course_id = ? ORDER BY seq ASC",
        )
        .map_err(|e| format!("prepare course controls by id: {e}"))?;
    let rows = stmt
        .query_map(params![course_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })
        .map_err(|e| format!("query course controls by id: {e}"))?;
    let mut controls = Vec::new();
    let mut random_order = Vec::new();
    for row in rows {
        let (cp, flag) = row.map_err(|e| format!("read course control: {e}"))?;
        controls.push(cp);
        random_order.push(flag as i32);
    }
    random_order =
        crate::course_order::normalize_cluster_groups(controls.len(), &random_order);
    Ok((controls, random_order))
}

fn load_course_controls(conn: &Connection, course_name: &str) -> Result<Vec<i64>, String> {
    let key = course_key(course_name);
    if key.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare(
            r#"
            SELECT c.name, cc.cp_number
            FROM courses c
            JOIN course_controls cc ON cc.course_id = c.id
            ORDER BY c.id ASC, cc.seq ASC
            "#,
        )
        .map_err(|e| format!("prepare course controls: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        .map_err(|e| format!("query course controls: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        let (name, cp) = row.map_err(|e| format!("read course control: {e}"))?;
        if course_key(&name) == key {
            out.push(cp);
        }
    }
    Ok(out)
}

fn apply_manual_mark_corrections(marks: &mut Vec<Mark>, corrections: &[ManualCorrection]) {
    for c in corrections {
        match c.correction_type.as_str() {
            "remap_cp" => {
                let Ok(from_cp) = payload_int(&c.payload, "from_cp") else {
                    continue;
                };
                let Ok(to_cp) = payload_int(&c.payload, "to_cp") else {
                    continue;
                };
                let Some(mark_time_raw) = c.payload.get("mark_time").and_then(|v| v.as_str()) else {
                    continue;
                };
                let Ok(mark_time) = parse_time(mark_time_raw) else {
                    continue;
                };
                let seq_filter = c.payload.get("seq").and_then(|v| v.as_i64());
                if let Some(mark) = marks.iter_mut().find(|m| {
                    m.cp_number == from_cp
                        && m.mark_time == mark_time
                        && seq_filter.map(|s| m.seq == s).unwrap_or(true)
                }) {
                    mark.cp_number = to_cp;
                }
            }
            "set_start_mark" => {
                let Ok(cp) = payload_int(&c.payload, "cp_number") else {
                    continue;
                };
                let Some(mark_time_raw) = c.payload.get("mark_time").and_then(|v| v.as_str()) else {
                    continue;
                };
                let Ok(mark_time) = parse_time(mark_time_raw) else {
                    continue;
                };
                if let Some(mark) = marks.iter_mut().find(|m| m.cp_number == cp) {
                    mark.mark_time = mark_time;
                } else {
                    marks.push(Mark {
                        cp_number: cp,
                        mark_time,
                        seq: 0,
                    });
                }
            }
            _ => {}
        }
    }
}

fn load_marks(conn: &Connection, finish_participant_id: i64) -> Result<Vec<Mark>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT cp_number, mark_time, seq FROM marks_raw WHERE finish_participant_id = ? ORDER BY seq",
        )
        .map_err(|e| format!("prepare marks query: {e}"))?;
    let rows = stmt
        .query_map(params![finish_participant_id], |r| {
            let ts: String = r.get(1)?;
            Ok(Mark {
                cp_number: r.get(0)?,
                mark_time: parse_time(&ts).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        1,
                        rusqlite::types::Type::Text,
                        Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                    )
                })?,
                seq: r.get(2)?,
            })
        })
        .map_err(|e| format!("query marks: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read mark row: {e}"))?);
    }
    Ok(out)
}

fn get_settings_tx(tx: &Transaction<'_>) -> Result<Settings, String> {
    let mut stmt = tx
        .prepare("SELECT key, value FROM settings")
        .map_err(|e| format!("prepare settings query: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| format!("query settings: {e}"))?;
    let mut map = BTreeMap::new();
    for row in rows {
        let (k, v) = row.map_err(|e| format!("read settings row: {e}"))?;
        map.insert(k, v);
    }
    settings_from_map(map)
}

pub fn get_settings(conn: &Connection) -> Result<Settings, String> {
    let mut stmt = conn
        .prepare("SELECT key, value FROM settings")
        .map_err(|e| format!("prepare settings query: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| format!("query settings: {e}"))?;
    let mut map = BTreeMap::new();
    for row in rows {
        let (k, v) = row.map_err(|e| format!("read settings row: {e}"))?;
        map.insert(k, v);
    }
    settings_from_map(map)
}

pub fn get_setting_value(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ? LIMIT 1",
        params![key],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(|e| format!("get setting {key}: {e}"))
}

pub fn set_setting_value(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        r#"
        INSERT INTO settings(key, value) VALUES(?, ?)
        ON CONFLICT(key) DO UPDATE SET value=excluded.value
        "#,
        params![key, value],
    )
    .map_err(|e| format!("set setting {key}: {e}"))?;
    Ok(())
}

pub fn delete_setting_value(conn: &Connection, key: &str) -> Result<(), String> {
    conn.execute("DELETE FROM settings WHERE key = ?", params![key])
        .map_err(|e| format!("delete setting {key}: {e}"))?;
    Ok(())
}

fn settings_from_map(map: BTreeMap<String, String>) -> Result<Settings, String> {
    let mut control_minutes = 240_i64;
    let mut penalty_per_minute = 1_i64;
    let mut dq_minutes = 15_i64;
    let mut finish_cp = 240_i64;
    let mut start_mode = "station".to_string();
    let mut start_cp: Option<i64> = None;
    let mut competition_date = String::new();
    let mut competition_start_time = String::new();
    let mut sport_kind = "rogaine".to_string();
    let mut cp_penalty_minutes = Vec::new();
    let mut punching_system = "sfr".to_string();
    for (k, v) in map {
        let parsed = v.parse::<i64>().unwrap_or(0);
        match k.as_str() {
            "control_minutes" => control_minutes = parsed,
            "penalty_per_minute" => penalty_per_minute = parsed,
            "dq_minutes" => dq_minutes = parsed,
            "finish_cp" => finish_cp = parsed,
            "start_mode" => {
                let mode = v.trim().to_ascii_lowercase();
                if mode == "time" || mode == "station" {
                    start_mode = mode;
                }
            }
            "start_cp" => {
                let trimmed = v.trim();
                if trimmed.is_empty() {
                    start_cp = None;
                } else if let Ok(cp) = trimmed.parse::<i64>() {
                    start_cp = if cp > 0 { Some(cp) } else { None };
                }
            }
            "competition_date" => competition_date = v,
            "competition_start_time" => competition_start_time = normalize_competition_time(&v)?,
            "sport_kind" => {
                if let Ok(kind) = normalize_sport_kind(&v) {
                    sport_kind = kind;
                }
            }
            "cp_penalty_minutes" => cp_penalty_minutes = parse_cp_penalty_minutes(&v),
            "punching_system" => punching_system = normalize_punching_system(&v),
            _ => {}
        }
    }
    Ok(Settings {
        control_minutes,
        penalty_per_minute,
        dq_minutes,
        finish_cp,
        start_mode,
        start_cp,
        competition_date,
        competition_start_time,
        sport_kind,
        cp_penalty_minutes,
        punching_system,
    })
}

fn validate_settings(settings: &Settings) -> Result<(), String> {
    match settings.start_mode.as_str() {
        "station" => {
            if settings.start_cp.is_none() {
                return Err(
                    "Для режима «старт по станции» укажите номер стартовой станции.".to_string(),
                );
            }
        }
        "time" => {
            if settings.competition_date.trim().is_empty() {
                return Err(
                    "Для режима «старт по времени» укажите дату соревнования.".to_string(),
                );
            }
            if settings.competition_start_time.trim().is_empty() {
                return Err(
                    "Для режима «старт по времени» укажите стартовое время.".to_string(),
                );
            }
            if competition_start_datetime(settings).is_none() {
                return Err(
                    "Некорректные дата/время старта. Ожидаются: дата YYYY-MM-DD и время HH:MM[:SS]."
                        .to_string(),
                );
            }
        }
        other => {
            return Err(format!("Неизвестный тип старта: {other}"));
        }
    }
    Ok(())
}

pub fn normalize_sport_kind(raw: &str) -> Result<String, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "rogaine" => Ok("rogaine".to_string()),
        "orient" | "orienteering" => Ok("orient".to_string()),
        "marking" | "маркировка" | "markirovka" => Ok("marking".to_string()),
        other => Err(format!(
            "Неизвестный вид соревнования: {other}. Ожидается rogaine, orient или marking."
        )),
    }
}

pub fn is_rogaine_kind(kind: &str) -> bool {
    kind.trim().eq_ignore_ascii_case("rogaine")
}

pub fn is_course_order_kind(kind: &str) -> bool {
    !is_rogaine_kind(kind)
}

pub fn normalize_punching_system(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case("sportiduino") {
        "sportiduino".to_string()
    } else {
        "sfr".to_string()
    }
}

fn is_sfr_system(raw: &str) -> bool {
    normalize_punching_system(raw) == "sfr"
}

fn default_start_cp_for(system: &str) -> i64 {
    if is_sfr_system(system) {
        241
    } else {
        240
    }
}

fn default_finish_cp_for(system: &str) -> i64 {
    if is_sfr_system(system) {
        240
    } else {
        245
    }
}

fn stations_after_system_change(
    old_system: &str,
    new_system: &str,
    start_cp: Option<i64>,
    finish_cp: i64,
) -> (Option<i64>, i64) {
    let from = normalize_punching_system(old_system);
    let to = normalize_punching_system(new_system);
    if from == to {
        return (start_cp, finish_cp);
    }
    let old_start = default_start_cp_for(&from);
    let old_finish = default_finish_cp_for(&from);
    if start_cp == Some(old_start) && finish_cp == old_finish {
        (
            Some(default_start_cp_for(&to)),
            default_finish_cp_for(&to),
        )
    } else {
        (start_cp, finish_cp)
    }
}

fn rewrite_sfr_chip_numbers(conn: &Connection) -> Result<(), String> {
    if !is_sfr_system(&get_settings(conn)?.punching_system) {
        return Ok(());
    }
    conn.execute(
        r#"
        UPDATE start_protocol
        SET chip_number = CAST(TRIM(participant_id) AS INTEGER)
        WHERE CAST(TRIM(participant_id) AS INTEGER) > 0
        "#,
        [],
    )
    .map_err(|e| format!("rewrite sfr chip numbers: {e}"))?;
    Ok(())
}

pub fn is_marking_kind(kind: &str) -> bool {
    matches!(
        kind.trim().to_ascii_lowercase().as_str(),
        "marking" | "маркировка" | "markirovka"
    )
}

const CP_PENALTY_MIN: i64 = 1;
const CP_PENALTY_MAX: i64 = 99;

fn is_valid_cp_penalty_minutes(n: i64) -> bool {
    (CP_PENALTY_MIN..=CP_PENALTY_MAX).contains(&n)
}

pub fn parse_cp_penalty_minutes(raw: &str) -> Vec<i64> {
    let text = raw.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let values: Vec<i64> = if text.starts_with('[') {
        serde_json::from_str::<Vec<i64>>(text).unwrap_or_default()
    } else {
        text.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .filter_map(|part| part.trim().parse::<i64>().ok())
            .collect()
    };
    let mut out = Vec::new();
    for n in values {
        if is_valid_cp_penalty_minutes(n) && !out.contains(&n) {
            out.push(n);
        }
    }
    out.sort_unstable();
    out
}

fn format_cp_penalty_minutes(values: &[i64]) -> String {
    let mut out = Vec::new();
    for &n in values {
        if is_valid_cp_penalty_minutes(n) && !out.contains(&n) {
            out.push(n);
        }
    }
    out.sort_unstable();
    serde_json::to_string(&out).unwrap_or_else(|_| "[]".to_string())
}

fn sql_cp_penalty_minutes(finish_id_expr: &str) -> String {
    format!(
        "COALESCE((SELECT SUM(CAST(json_extract(mc.payload_json, '$.minutes') AS INTEGER)) FROM manual_corrections mc WHERE mc.finish_participant_id = {finish_id_expr} AND mc.correction_type = 'cp_penalty'), 0)"
    )
}

pub fn working_start_has_data(conn: &Connection) -> Result<bool, String> {
    let counts = get_data_presence_counts(conn)?;
    Ok(
        counts.finish_participants > 0
            || counts.start_protocol > 0
            || counts.cp_legends > 0
            || counts.courses > 0,
    )
}

pub fn set_settings(
    conn: &Connection,
    control_minutes: Option<i64>,
    penalty_per_minute: Option<i64>,
    dq_minutes: Option<i64>,
    finish_cp: Option<i64>,
    start_mode: Option<String>,
    start_cp: Option<i64>,
    competition_date: Option<String>,
    competition_start_time: Option<String>,
    sport_kind: Option<String>,
    punching_system: Option<String>,
) -> Result<Settings, String> {
    let prev = get_settings(conn)?;
    let only_sport_kind = sport_kind.is_some()
        && control_minutes.is_none()
        && penalty_per_minute.is_none()
        && dq_minutes.is_none()
        && finish_cp.is_none()
        && start_mode.is_none()
        && start_cp.is_none()
        && competition_date.is_none()
        && competition_start_time.is_none()
        && punching_system.is_none();
    for (key, maybe_value) in [
        ("control_minutes", control_minutes),
        ("penalty_per_minute", penalty_per_minute),
        ("dq_minutes", dq_minutes),
        ("finish_cp", finish_cp),
    ] {
        if let Some(value) = maybe_value {
            conn.execute(
                r#"
                INSERT INTO settings(key, value) VALUES(?, ?)
                ON CONFLICT(key) DO UPDATE SET value=excluded.value
                "#,
                params![key, value.to_string()],
            )
            .map_err(|e| format!("set setting {key}: {e}"))?;
        }
    }
    if let Some(mode_value) = start_mode {
        let mode = mode_value.trim().to_ascii_lowercase();
        if mode != "station" && mode != "time" {
            return Err("start_mode must be 'station' or 'time'".to_string());
        }
        conn.execute(
            r#"
            INSERT INTO settings(key, value) VALUES(?, ?)
            ON CONFLICT(key) DO UPDATE SET value=excluded.value
            "#,
            params!["start_mode", mode],
        )
        .map_err(|e| format!("set setting start_mode: {e}"))?;
        // UI saves start mode together with start station; None/empty clears.
        let cp_value = match start_cp {
            Some(cp) if cp > 0 => cp.to_string(),
            _ => String::new(),
        };
        conn.execute(
            r#"
            INSERT INTO settings(key, value) VALUES(?, ?)
            ON CONFLICT(key) DO UPDATE SET value=excluded.value
            "#,
            params!["start_cp", cp_value],
        )
        .map_err(|e| format!("set setting start_cp: {e}"))?;
    } else if let Some(cp) = start_cp {
        let cp_value = if cp > 0 {
            cp.to_string()
        } else {
            String::new()
        };
        conn.execute(
            r#"
            INSERT INTO settings(key, value) VALUES(?, ?)
            ON CONFLICT(key) DO UPDATE SET value=excluded.value
            "#,
            params!["start_cp", cp_value],
        )
        .map_err(|e| format!("set setting start_cp: {e}"))?;
    }
    if let Some(date_value) = competition_date {
        let normalized_date = date_value.trim().to_string();
        if !normalized_date.is_empty() {
            NaiveDate::parse_from_str(&normalized_date, "%Y-%m-%d")
                .map_err(|_| "competition_date must be in YYYY-MM-DD format".to_string())?;
        }
        conn.execute(
            r#"
            INSERT INTO settings(key, value) VALUES(?, ?)
            ON CONFLICT(key) DO UPDATE SET value=excluded.value
            "#,
            params!["competition_date", normalized_date],
        )
        .map_err(|e| format!("set setting competition_date: {e}"))?;
    }
    if let Some(time_value) = competition_start_time {
        let normalized_time = normalize_competition_time(&time_value)?;
        conn.execute(
            r#"
            INSERT INTO settings(key, value) VALUES(?, ?)
            ON CONFLICT(key) DO UPDATE SET value=excluded.value
            "#,
            params!["competition_start_time", normalized_time],
        )
        .map_err(|e| format!("set setting competition_start_time: {e}"))?;
    }
    if let Some(kind_value) = sport_kind {
        let kind = normalize_sport_kind(&kind_value)?;
        let current = get_settings(conn)?;
        if current.sport_kind != kind && working_start_has_data(conn)? {
            return Err(
                "Смена вида соревнования удалит текущие данные. Сохраните старт в архив или подтвердите очистку."
                    .to_string(),
            );
        }
        conn.execute(
            r#"
            INSERT INTO settings(key, value) VALUES(?, ?)
            ON CONFLICT(key) DO UPDATE SET value=excluded.value
            "#,
            params!["sport_kind", kind],
        )
        .map_err(|e| format!("set setting sport_kind: {e}"))?;
        if is_course_order_kind(&kind) {
            conn.execute(
                r#"
                INSERT INTO settings(key, value) VALUES(?, ?)
                ON CONFLICT(key) DO UPDATE SET value=excluded.value
                "#,
                params!["start_mode", "station"],
            )
            .map_err(|e| format!("set setting start_mode for orient: {e}"))?;
        }
    }
    if let Some(system_value) = punching_system {
        let next_system = normalize_punching_system(&system_value);
        conn.execute(
            r#"
            INSERT INTO settings(key, value) VALUES(?, ?)
            ON CONFLICT(key) DO UPDATE SET value=excluded.value
            "#,
            params!["punching_system", next_system],
        )
        .map_err(|e| format!("set setting punching_system: {e}"))?;
        let after = get_settings(conn)?;
        if next_system != prev.punching_system {
            let (start, finish) = stations_after_system_change(
                &prev.punching_system,
                &next_system,
                after.start_cp,
                after.finish_cp,
            );
            let start_value = match start {
                Some(cp) if cp > 0 => cp.to_string(),
                _ => String::new(),
            };
            conn.execute(
                r#"
                INSERT INTO settings(key, value) VALUES(?, ?)
                ON CONFLICT(key) DO UPDATE SET value=excluded.value
                "#,
                params!["start_cp", start_value],
            )
            .map_err(|e| format!("set setting start_cp for punching system: {e}"))?;
            conn.execute(
                r#"
                INSERT INTO settings(key, value) VALUES(?, ?)
                ON CONFLICT(key) DO UPDATE SET value=excluded.value
                "#,
                params!["finish_cp", finish.to_string()],
            )
            .map_err(|e| format!("set setting finish_cp for punching system: {e}"))?;
        }
        rewrite_sfr_chip_numbers(conn)?;
    }
    let settings = get_settings(conn)?;
    if !only_sport_kind {
        validate_settings(&settings)?;
    }
    Ok(settings)
}

/// Write a full settings snapshot without the "incomplete form" checks.
/// Used after wiping the working start so sport switching does not fail
/// just because start_cp was reset to empty.
pub fn put_settings(conn: &Connection, settings: &Settings) -> Result<Settings, String> {
    let kind = normalize_sport_kind(&settings.sport_kind)?;
    let start_mode = settings.start_mode.trim().to_ascii_lowercase();
    if start_mode != "station" && start_mode != "time" {
        return Err("start_mode must be 'station' or 'time'".to_string());
    }
    let start_cp = match settings.start_cp {
        Some(cp) if cp > 0 => cp.to_string(),
        _ => String::new(),
    };
    let date = settings.competition_date.trim().to_string();
    if !date.is_empty() {
        NaiveDate::parse_from_str(&date, "%Y-%m-%d")
            .map_err(|_| "competition_date must be in YYYY-MM-DD format".to_string())?;
    }
    let time = normalize_competition_time(&settings.competition_start_time)?;
    for (key, value) in [
        ("control_minutes", settings.control_minutes.to_string()),
        ("penalty_per_minute", settings.penalty_per_minute.to_string()),
        ("dq_minutes", settings.dq_minutes.to_string()),
        ("finish_cp", settings.finish_cp.to_string()),
        ("start_mode", start_mode),
        ("start_cp", start_cp),
        ("competition_date", date),
        ("competition_start_time", time),
        ("sport_kind", kind),
        (
            "punching_system",
            normalize_punching_system(&settings.punching_system),
        ),
    ] {
        set_setting_value(conn, key, &value)?;
    }
    rewrite_sfr_chip_numbers(conn)?;
    get_settings(conn)
}

pub fn set_cp_penalty_minutes(conn: &Connection, minutes: Vec<i64>) -> Result<Settings, String> {
    set_setting_value(conn, "cp_penalty_minutes", &format_cp_penalty_minutes(&minutes))?;
    get_settings(conn)
}

fn append_course_name_filter(
    query: &mut String,
    params_dyn: &mut Vec<String>,
    course_name: Option<&str>,
) {
    let Some(name) = course_name.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };
    if name == "__empty__" {
        query.push_str(&format!(" AND {} IS NULL ", sql_effective_course_name("p")));
        return;
    }
    query.push_str(&format!(" AND {} = ? ", sql_effective_course_name("p")));
    params_dyn.push(name.to_string());
}

fn orient_results_order_sql(sort_by: &str, sort_dir: &str) -> String {
    let status_rank = sql_protocol_status_rank("results.status");
    let bib_asc = sql_bib_order("results.participant_id", "asc");
    let bib_desc = sql_bib_order("results.participant_id", "desc");
    match (sort_by, sort_dir) {
        ("participant_id", "desc") => {
            format!("{bib_desc}, results.elapsed_seconds ASC")
        }
        ("participant_id", _) => {
            format!("{bib_asc}, results.elapsed_seconds ASC")
        }
        ("name", "desc") => {
            format!("results.name COLLATE NOCASE DESC, {bib_asc}")
        }
        ("name", _) => {
            format!("results.name COLLATE NOCASE ASC, {bib_asc}")
        }
        ("points_raw", "desc") => {
            format!("results.points_raw DESC, results.elapsed_seconds ASC, {bib_asc}")
        }
        ("points_raw", _) => {
            format!("results.points_raw ASC, results.elapsed_seconds ASC, {bib_asc}")
        }
        ("elapsed_seconds", "desc") => format!(
            "{status_rank} ASC, results.elapsed_seconds DESC, {bib_asc}"
        ),
        ("elapsed_seconds", _) => format!(
            "{status_rank} ASC, results.elapsed_seconds ASC, {bib_asc}"
        ),
        ("place", "desc") => format!(
            "{status_rank} DESC, results.elapsed_seconds DESC, {bib_desc}"
        ),
        _ => format!(
            "{status_rank} ASC, results.elapsed_seconds ASC, {bib_asc}"
        ),
    }
}

pub fn query_results(
    conn: &Connection,
    limit: i64,
    offset: i64,
    status: Option<String>,
    search: Option<String>,
    format_id: Option<i64>,
    only_missing_format: bool,
    award_group_id: Option<i64>,
    course_name: Option<String>,
    sort_by: Option<String>,
    sort_dir: Option<String>,
) -> Result<(Vec<ResultRow>, i64), String> {
    let safe_limit = limit.clamp(1, 2000);
    let safe_offset = offset.max(0);
    let age_sql = match competition_year(conn) {
        Some(year) => sql_person_age("sp", year),
        None => "NULL".to_string(),
    };
    let effective_p = sql_effective_course_name("p");
    let effective_p2 = sql_effective_course_name("p2");
    let protocol_join = start_finish_protocol_join("results", "sp");
    let bib_rank = sql_bib_order("r.participant_id", "asc");
    let cp_pen_results = sql_cp_penalty_minutes("results.finish_participant_id");
    let cp_pen_r = sql_cp_penalty_minutes("r.finish_participant_id");
    let mut query = format!(
        r#"
        SELECT
               results.id,
               results.finish_participant_id,
               results.chip_raw_id,
               results.participant_id,
               results.name,
               results.status,
               sp.format_id,
               COALESCE(
                   CASE
                       WHEN (SELECT value FROM settings WHERE key = 'sport_kind') <> 'rogaine'
                       THEN {effective_p}
                       ELSE NULL
                   END,
                   IFNULL(sp.format_name, '')
               ) AS format_name,
               sp.team_id,
               CASE
                   WHEN sp.team_id IS NULL THEN 0
                   ELSE (
                       SELECT COUNT(*) FROM start_protocol tsz
                       WHERE tsz.team_id = sp.team_id
                   )
               END AS team_size,
               CASE
                   WHEN sp.team_id IS NULL THEN ''
                   ELSE COALESCE((
                       SELECT GROUP_CONCAT(tsz.participant_id || ' ' || tsz.name, ' · ')
                       FROM start_protocol tsz
                       WHERE tsz.team_id = sp.team_id
                         AND NOT (
                             tsz.participant_id = sp.participant_id
                             AND tsz.name = sp.name
                         )
                   ), '')
               END AS teammates,
               sp.gender,
               {age_sql} AS age,
               EXISTS(
                 SELECT 1 FROM corrections c
                 WHERE c.finish_participant_id = results.finish_participant_id
               ) OR EXISTS(
                 SELECT 1 FROM manual_corrections mc
                 WHERE mc.finish_participant_id = results.finish_participant_id
               ) AS has_personal_corrections,
               COALESCE(a.anomaly_count, 0) AS anomaly_count,
               results.points_raw, results.penalty_points, results.points_final,
               results.elapsed_seconds, results.delay_seconds, results.penalty_minutes,
               {cp_pen_results} AS cp_penalty_minutes,
               results.diagnostics_json, results.computed_at,
               ranked.place
        FROM results
        LEFT JOIN start_protocol sp
          ON {protocol_join}
        LEFT JOIN participants p
          ON p.id = results.finish_participant_id
        LEFT JOIN (
            SELECT
                r.id AS result_id,
                RANK() OVER (
                        PARTITION BY {effective_p2}
                    ORDER BY (r.elapsed_seconds + 60 * {cp_pen_r}) ASC, {bib_rank}
                ) AS place
            FROM results r
            LEFT JOIN participants p2 ON p2.id = r.finish_participant_id
            WHERE r.status = 'OK'
        ) ranked ON ranked.result_id = results.id
        LEFT JOIN (
            SELECT pa.finish_participant_id, COUNT(*) AS anomaly_count
            FROM participant_anomalies pa
            WHERE NOT (
                (
                    pa.anomaly_type = 'start_time_day_shift'
                    AND EXISTS (
                        SELECT 1
                        FROM manual_corrections mc
                        WHERE mc.finish_participant_id = pa.finish_participant_id
                          AND mc.correction_type = 'anomaly_day_shift_24h'
                    )
                )
                OR (
                    pa.anomaly_type IN ('start_punch_missing', 'start_punch_after_finish')
                    AND EXISTS (
                        SELECT 1
                        FROM manual_corrections mc
                        WHERE mc.finish_participant_id = pa.finish_participant_id
                          AND mc.correction_type = 'set_start_mark'
                    )
                )
            )
            GROUP BY finish_participant_id
        ) a ON a.finish_participant_id = results.finish_participant_id
        WHERE 1=1
        "#
    );
    let mut params_dyn: Vec<String> = Vec::new();
    let mut int_params: Vec<i64> = Vec::new();
    let mut values: Vec<i64> = Vec::new();

    if let Some(ref s) = status {
        if is_known_status(s) {
            query.push_str(" AND results.status = ? ");
            params_dyn.push(s.clone());
        }
    }
    if let Some(ref s) = search {
        if let Some(wildcard) = search_like_pattern(s) {
            query.push_str(
                " AND (u_lower(results.participant_id) LIKE ? OR u_lower(results.name) LIKE ?) ",
            );
            params_dyn.push(wildcard.clone());
            params_dyn.push(wildcard);
        }
    }
    if only_missing_format {
        query.push_str(
            " AND (sp.format_id IS NULL OR TRIM(IFNULL(sp.format_name, '')) = '') ",
        );
    } else if let Some(fid) = format_id {
        query.push_str(" AND sp.format_id = ? ");
        int_params.push(fid);
    }
    if let Some(ag_id) = award_group_id {
        append_award_group_sql_filter(conn, &mut query, &mut int_params, ag_id)?;
    }
    let mut course_params: Vec<String> = Vec::new();
    append_course_name_filter(&mut query, &mut course_params, course_name.as_deref());
    let is_orient = get_setting_value(conn, "sport_kind")?
        .map(|v| is_course_order_kind(&v))
        .unwrap_or(false);
    let safe_sort_by = match sort_by.as_deref() {
        Some("participant_id") => "participant_id",
        Some("name") => "name",
        Some("points_raw") => "points_raw",
        Some("points_final") => "points_final",
        Some("elapsed_seconds") => "elapsed_seconds",
        Some("place") => "place",
        _ => {
            if is_orient {
                "place"
            } else {
                "points_final"
            }
        }
    };
    let safe_sort_dir = match sort_dir.as_deref() {
        Some("asc") => "asc",
        Some("desc") => "desc",
        _ => {
            if safe_sort_by == "elapsed_seconds" || safe_sort_by == "place" {
                "asc"
            } else {
                "desc"
            }
        }
    };
    // Keep teammates adjacent for every sort: rank the whole team by one aggregate key.
    let team_protocol_join = start_finish_protocol_join("r2", "sp2");
    let team_join = format!(
        r#"
            FROM results r2
            INNER JOIN start_protocol sp2
              ON {team_protocol_join}
            WHERE sp.team_id IS NOT NULL AND sp2.team_id = sp.team_id
    "#
    );
    let team_points_final_key = format!(
        "COALESCE((SELECT MAX(r2.points_final) {team_join}), results.points_final)"
    );
    let team_points_raw_key = format!(
        "COALESCE((SELECT MAX(r2.points_raw) {team_join}), results.points_raw)"
    );
    let team_elapsed_key = format!(
        "COALESCE((SELECT MIN(NULLIF(r2.elapsed_seconds, 0)) {team_join}), results.elapsed_seconds)"
    );
    let team_name_min_key =
        format!("COALESCE((SELECT MIN(r2.name) {team_join}), results.name)");
    let team_name_max_key =
        format!("COALESCE((SELECT MAX(r2.name) {team_join}), results.name)");
    let team_bib_min_key = format!(
        "COALESCE((SELECT MIN({n}) {team_join}), {self_n})",
        n = sql_numeric_bib("r2.participant_id"),
        self_n = sql_numeric_bib("results.participant_id"),
    );
    let team_bib_max_key = format!(
        "COALESCE((SELECT MAX({n}) {team_join}), {self_n})",
        n = sql_numeric_bib("r2.participant_id"),
        self_n = sql_numeric_bib("results.participant_id"),
    );
    let bib_asc = sql_bib_order("results.participant_id", "asc");
    let bib_desc = sql_bib_order("results.participant_id", "desc");
    let status_rank = sql_protocol_status_rank("results.status");
    let team_status_inner = sql_protocol_status_rank("r2.status");
    let team_status_key = format!(
        "COALESCE((SELECT MIN({team_status_inner}) {team_join}), {status_rank})"
    );
    // Must follow the team rank key immediately so members stay contiguous.
    let team_group_tail =
        "CASE WHEN sp.team_id IS NULL THEN 1 ELSE 0 END ASC, IFNULL(sp.team_id, 0) ASC";

    let order_clause = if is_orient {
        orient_results_order_sql(safe_sort_by, safe_sort_dir)
    } else {
        match (safe_sort_by, safe_sort_dir) {
        ("participant_id", "asc") => format!(
            "{team_bib_min_key} ASC, {team_group_tail}, {bib_asc}, results.points_raw DESC, results.elapsed_seconds ASC"
        ),
        ("participant_id", "desc") => format!(
            "{team_bib_max_key} DESC, {team_group_tail}, {bib_desc}, results.points_raw DESC, results.elapsed_seconds ASC"
        ),
        ("name", "asc") => format!(
            "{team_name_min_key} COLLATE NOCASE ASC, {team_group_tail}, results.name COLLATE NOCASE ASC, {bib_asc}"
        ),
        ("name", "desc") => format!(
            "{team_name_max_key} COLLATE NOCASE DESC, {team_group_tail}, results.name COLLATE NOCASE DESC, {bib_asc}"
        ),
        ("points_raw", "asc") => format!(
            "{team_points_raw_key} ASC, {team_group_tail}, results.points_raw ASC, results.elapsed_seconds ASC, {bib_asc}"
        ),
        ("points_raw", "desc") => format!(
            "{team_points_raw_key} DESC, {team_group_tail}, results.points_raw DESC, results.elapsed_seconds ASC, {bib_asc}"
        ),
        ("points_final", "asc") => format!(
            "{team_status_key} ASC, {team_points_final_key} ASC, {team_group_tail}, results.points_final ASC, results.elapsed_seconds ASC, {bib_asc}"
        ),
        ("points_final", "desc") => format!(
            "{team_status_key} ASC, {team_points_final_key} DESC, {team_group_tail}, results.points_final DESC, results.elapsed_seconds ASC, {bib_asc}"
        ),
        ("elapsed_seconds", "desc") => format!(
            "{team_status_key} ASC, {team_elapsed_key} DESC, {team_group_tail}, results.elapsed_seconds DESC, results.points_final DESC, {bib_asc}"
        ),
        _ => format!(
            "{team_status_key} ASC, {team_elapsed_key} ASC, {team_group_tail}, results.elapsed_seconds ASC, results.points_final DESC, {bib_asc}"
        ),
        }
    };
    query.push_str(" ORDER BY ");
    query.push_str(&order_clause);
    query.push_str(" LIMIT ? OFFSET ? ");
    values.push(safe_limit);
    values.push(safe_offset);

    let mut stmt = conn
        .prepare(&query)
        .map_err(|e| format!("prepare query results: {e}"))?;

    let mut bind_values: Vec<rusqlite::types::Value> = params_dyn
        .into_iter()
        .map(rusqlite::types::Value::Text)
        .collect();
    for v in int_params {
        bind_values.push(rusqlite::types::Value::Integer(v));
    }
    for v in course_params {
        bind_values.push(rusqlite::types::Value::Text(v));
    }
    bind_values.push(rusqlite::types::Value::Integer(values[0]));
    bind_values.push(rusqlite::types::Value::Integer(values[1]));
    let rows = stmt
        .query_map(rusqlite::params_from_iter(bind_values), |r| {
            let anomaly_count: i64 = r.get(14)?;
            Ok(ResultRow {
                id: r.get(0)?,
                finish_participant_id: r.get(1)?,
                chip_raw_id: r.get(2)?,
                participant_id: r.get(3)?,
                name: r.get(4)?,
                status: r.get(5)?,
                format_id: r.get(6)?,
                format_name: r.get(7)?,
                team_id: r.get(8)?,
                team_size: r.get(9)?,
                teammates: r.get(10)?,
                gender: r.get(11)?,
                age: r.get(12)?,
                has_personal_corrections: r.get(13)?,
                has_anomalies: anomaly_count > 0,
                anomaly_count,
                points_raw: r.get(15)?,
                penalty_points: r.get(16)?,
                points_final: r.get(17)?,
                elapsed_seconds: r.get(18)?,
                delay_seconds: r.get(19)?,
                penalty_minutes: r.get(20)?,
                cp_penalty_minutes: r.get(21)?,
                diagnostics_json: r.get(22)?,
                computed_at: r.get(23)?,
                place: r.get(24)?,
            })
        })
        .map_err(|e| format!("query results: {e}"))?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read results row: {e}"))?);
    }
    let mut count_query = format!(
        r#"
        SELECT COUNT(*)
        FROM results
        LEFT JOIN start_protocol sp
          ON {protocol_join}
        LEFT JOIN participants p
          ON p.id = results.finish_participant_id
        WHERE 1=1
        "#,
    );
    let mut count_params_dyn: Vec<String> = Vec::new();
    let mut count_int_params: Vec<i64> = Vec::new();
    if let Some(ref s) = status {
        if is_known_status(s) {
            count_query.push_str(" AND results.status = ? ");
            count_params_dyn.push(s.clone());
        }
    }
    if let Some(ref s) = search {
        if let Some(wildcard) = search_like_pattern(s) {
            count_query.push_str(
                " AND (u_lower(results.participant_id) LIKE ? OR u_lower(results.name) LIKE ?) ",
            );
            count_params_dyn.push(wildcard.clone());
            count_params_dyn.push(wildcard);
        }
    }
    if only_missing_format {
        count_query.push_str(
            " AND (sp.format_id IS NULL OR TRIM(IFNULL(sp.format_name, '')) = '') ",
        );
    } else if let Some(fid) = format_id {
        count_query.push_str(" AND sp.format_id = ? ");
        count_int_params.push(fid);
    }
    if let Some(ag_id) = award_group_id {
        append_award_group_sql_filter(conn, &mut count_query, &mut count_int_params, ag_id)?;
    }
    let mut count_course_params: Vec<String> = Vec::new();
    append_course_name_filter(
        &mut count_query,
        &mut count_course_params,
        course_name.as_deref(),
    );
    let mut count_stmt = conn
        .prepare(&count_query)
        .map_err(|e| format!("prepare query results count: {e}"))?;
    let mut count_bind_values: Vec<rusqlite::types::Value> = count_params_dyn
        .into_iter()
        .map(rusqlite::types::Value::Text)
        .collect();
    for v in count_int_params {
        count_bind_values.push(rusqlite::types::Value::Integer(v));
    }
    for v in count_course_params {
        count_bind_values.push(rusqlite::types::Value::Text(v));
    }
    let total_count: i64 = count_stmt
        .query_row(rusqlite::params_from_iter(count_bind_values), |r| r.get(0))
        .map_err(|e| format!("query results count: {e}"))?;

    Ok((out, total_count))
}

pub fn query_status_counts(
    conn: &Connection,
    format_id: Option<i64>,
    only_missing_format: bool,
    award_group_id: Option<i64>,
    course_name: Option<String>,
) -> Result<BTreeMap<String, i64>, String> {
    let mut out = BTreeMap::from([
        (STATUS_OK.to_string(), 0_i64),
        (STATUS_DQ.to_string(), 0_i64),
        (STATUS_ERR.to_string(), 0_i64),
        (STATUS_DNS.to_string(), 0_i64),
        (STATUS_DNF.to_string(), 0_i64),
        (STATUS_NOT_IN_PROTOCOL.to_string(), 0_i64),
    ]);
    let protocol_join = start_finish_protocol_join("results", "sp");
    let mut query = format!(
        r#"
        SELECT results.status, COUNT(*) as cnt
        FROM results
        LEFT JOIN start_protocol sp
          ON {protocol_join}
        LEFT JOIN participants p
          ON p.id = results.finish_participant_id
        WHERE 1=1
        "#,
    );
    let mut bind_values: Vec<rusqlite::types::Value> = Vec::new();
    let mut int_params: Vec<i64> = Vec::new();
    if only_missing_format {
        query.push_str(
            " AND (sp.format_id IS NULL OR TRIM(IFNULL(sp.format_name, '')) = '') ",
        );
    } else if let Some(fid) = format_id {
        query.push_str(" AND sp.format_id = ? ");
        int_params.push(fid);
    }
    if let Some(ag_id) = award_group_id {
        append_award_group_sql_filter(conn, &mut query, &mut int_params, ag_id)?;
    }
    let mut course_params: Vec<String> = Vec::new();
    append_course_name_filter(&mut query, &mut course_params, course_name.as_deref());
    for v in int_params {
        bind_values.push(rusqlite::types::Value::Integer(v));
    }
    for v in course_params {
        bind_values.push(rusqlite::types::Value::Text(v));
    }
    query.push_str(" GROUP BY results.status ");
    let mut stmt = conn
        .prepare(&query)
        .map_err(|e| format!("prepare status counts: {e}"))?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(bind_values), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })
        .map_err(|e| format!("query status counts: {e}"))?;
    for row in rows {
        let (status, cnt) = row.map_err(|e| format!("read status count row: {e}"))?;
        out.insert(status, cnt);
    }
    Ok(out)
}

pub fn query_error_list(conn: &Connection) -> Result<Vec<ErrorRow>, String> {
    let order = sql_bib_order("participant_id", "asc");
    let mut stmt = conn
        .prepare(&format!(
            r#"
            SELECT id, participant_id, name, diagnostics_json
            FROM results
            WHERE status = ?
            ORDER BY {order}, name COLLATE NOCASE ASC, id ASC
            "#,
        ))
        .map_err(|e| format!("prepare error list: {e}"))?;
    let rows = stmt
        .query_map(params![STATUS_ERR], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| format!("query error list: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        let (result_id, participant_id, name, diagnostics_json) =
            row.map_err(|e| format!("read error row: {e}"))?;
        let diagnostics: Vec<String> =
            serde_json::from_str(&diagnostics_json).unwrap_or_default();
        let description = describe_result_error(&participant_id, &name, &diagnostics);
        out.push(ErrorRow {
            result_id,
            participant_id,
            name,
            description,
            diagnostics_json,
        });
    }
    Ok(out)
}

pub fn scan_anomalies(conn: &Connection) -> Result<AnomalyScanSummary, String> {
    let settings = get_settings(conn)?;
    let orient = is_course_order_kind(&settings.sport_kind);
    let date_ok = !settings.competition_date.trim().is_empty()
        && NaiveDate::parse_from_str(settings.competition_date.trim(), "%Y-%m-%d").is_ok();
    if !orient && settings.competition_date.trim().is_empty() {
        return Err(
            "Для поиска аномалии сдвига на сутки заполните 'Дата соревнования' в настройках."
                .to_string(),
        );
    }
    if !orient && !date_ok {
        return Err("Некорректная дата соревнования. Ожидается формат YYYY-MM-DD.".to_string());
    }

    conn.execute("DELETE FROM participant_anomalies", [])
        .map_err(|e| format!("clear participant anomalies: {e}"))?;

    let participants_checked: i64 = conn
        .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
        .map_err(|e| format!("count participants for anomaly scan: {e}"))?;

    if date_ok {
        let mut stmt = conn
            .prepare("SELECT id, start_time FROM participants")
            .map_err(|e| format!("prepare participants anomaly scan: {e}"))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| format!("query participants anomaly scan: {e}"))?;
        for row in rows {
            let (finish_id, start_time) =
                row.map_err(|e| format!("read participants anomaly scan row: {e}"))?;
            for anomaly in detect_anomalies_for_start_time(&start_time, &settings) {
                insert_participant_anomaly(conn, finish_id, &anomaly)?;
            }
        }
    }

    if orient {
        insert_orient_start_punch_anomalies(conn, &settings)?;
    }

    let potential_anomalies = detect_potential_event_anomalies(conn, &settings)?;
    conn.execute("DELETE FROM event_anomalies", [])
        .map_err(|e| format!("clear event anomalies: {e}"))?;
    for anomaly in &potential_anomalies {
        conn.execute(
            r#"
            INSERT INTO event_anomalies(anomaly_type, title, details, payload_json)
            VALUES(?, ?, ?, ?)
            "#,
            params![
                anomaly.anomaly_type,
                anomaly.title,
                anomaly.details,
                anomaly.payload.to_string()
            ],
        )
        .map_err(|e| format!("insert event anomaly: {e}"))?;
    }

    let mut by_type: BTreeMap<String, i64> = BTreeMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT anomaly_type, COUNT(*) FROM participant_anomalies GROUP BY anomaly_type",
            )
            .map_err(|e| format!("prepare anomaly type counts: {e}"))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .map_err(|e| format!("query anomaly type counts: {e}"))?;
        for row in rows {
            let (kind, n) = row.map_err(|e| format!("read anomaly type count: {e}"))?;
            *by_type.entry(kind).or_insert(0) += n;
        }
    }
    for anomaly in &potential_anomalies {
        *by_type.entry(anomaly.anomaly_type.clone()).or_insert(0) += 1;
    }
    let participants_with_anomalies: i64 = conn
        .query_row(
            "SELECT COUNT(DISTINCT finish_participant_id) FROM participant_anomalies",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("count participants with anomalies: {e}"))?;
    let anomalies_total: i64 = conn
        .query_row("SELECT COUNT(*) FROM participant_anomalies", [], |r| r.get(0))
        .map_err(|e| format!("count participant anomalies: {e}"))?;

    Ok(AnomalyScanSummary {
        participants_checked,
        participants_with_anomalies,
        anomalies_total,
        by_type,
        potential_anomalies,
    })
}

fn insert_participant_anomaly(
    conn: &Connection,
    finish_id: i64,
    anomaly: &ParticipantAnomaly,
) -> Result<(), String> {
    conn.execute(
        r#"
        INSERT INTO participant_anomalies(
            finish_participant_id, anomaly_type, title, details, payload_json
        )
        VALUES(?, ?, ?, ?, ?)
        "#,
        params![
            finish_id,
            anomaly.anomaly_type,
            anomaly.title,
            anomaly.details,
            anomaly.payload.to_string()
        ],
    )
    .map_err(|e| format!("insert participant anomaly: {e}"))?;
    Ok(())
}

pub fn query_anomaly_list(conn: &Connection) -> Result<AnomalyListResponse, String> {
    let mut items = Vec::new();

    let mut event_stmt = conn
        .prepare(
            r#"
            SELECT id, anomaly_type, title, details
            FROM event_anomalies
            ORDER BY id ASC
            "#,
        )
        .map_err(|e| format!("prepare event anomalies list: {e}"))?;
    let event_rows = event_stmt
        .query_map([], |r| {
            Ok(AnomalyListItem {
                id: r.get(0)?,
                scope: "event".to_string(),
                anomaly_type: r.get(1)?,
                title: r.get(2)?,
                details: r.get(3)?,
                is_potential: true,
                resolved: false,
                participant_id: None,
                name: None,
                result_id: None,
            })
        })
        .map_err(|e| format!("query event anomalies list: {e}"))?;
    for row in event_rows {
        items.push(row.map_err(|e| format!("read event anomaly row: {e}"))?);
    }

    let day_shift_total: i64 = conn
        .query_row(
            r#"
            SELECT COUNT(*)
            FROM participant_anomalies
            WHERE anomaly_type = 'start_time_day_shift'
            "#,
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("count day-shift anomalies: {e}"))?;
    let day_shift_resolved: i64 = conn
        .query_row(
            r#"
            SELECT COUNT(*)
            FROM participant_anomalies pa
            WHERE pa.anomaly_type = 'start_time_day_shift'
              AND EXISTS (
                SELECT 1
                FROM manual_corrections mc
                WHERE mc.finish_participant_id = pa.finish_participant_id
                  AND mc.correction_type = 'anomaly_day_shift_24h'
              )
            "#,
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("count resolved day-shift anomalies: {e}"))?;

    let mut other_stmt = conn
        .prepare(
            r#"
            SELECT
                pa.id,
                pa.anomaly_type,
                pa.title,
                pa.details,
                p.participant_id,
                p.name,
                (
                    SELECT r.id
                    FROM results r
                    WHERE r.finish_participant_id = p.id
                    ORDER BY r.id DESC
                    LIMIT 1
                ) AS result_id,
                EXISTS (
                    SELECT 1
                    FROM manual_corrections mc
                    WHERE mc.finish_participant_id = p.id
                      AND mc.correction_type = 'set_start_mark'
                      AND pa.anomaly_type IN ('start_punch_missing', 'start_punch_after_finish')
                ) AS resolved
            FROM participant_anomalies pa
            JOIN participants p ON p.id = pa.finish_participant_id
            WHERE pa.anomaly_type != 'start_time_day_shift'
            ORDER BY p.name COLLATE NOCASE ASC, pa.id ASC
            "#,
        )
        .map_err(|e| format!("prepare other participant anomalies list: {e}"))?;
    let other_rows = other_stmt
        .query_map([], |r| {
            Ok(AnomalyListItem {
                id: r.get(0)?,
                scope: "participant".to_string(),
                anomaly_type: r.get(1)?,
                title: r.get(2)?,
                details: r.get(3)?,
                is_potential: false,
                resolved: r.get::<_, i64>(7)? > 0,
                participant_id: r.get(4)?,
                name: r.get(5)?,
                result_id: r.get(6)?,
            })
        })
        .map_err(|e| format!("query other participant anomalies list: {e}"))?;
    for row in other_rows {
        items.push(row.map_err(|e| format!("read other participant anomaly row: {e}"))?);
    }

    Ok(AnomalyListResponse {
        items,
        day_shift_total,
        day_shift_resolved,
    })
}

fn detect_potential_event_anomalies(
    conn: &Connection,
    settings: &Settings,
) -> Result<Vec<PotentialAnomaly>, String> {
    let mut out = Vec::new();
    if is_course_order_kind(&settings.sport_kind) {
        return Ok(out);
    }

    let unused_cps = find_unused_legend_cps(conn, settings)?;
    if !unused_cps.is_empty() {
        let cps_text = unused_cps
            .iter()
            .map(|cp| cp.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        out.push(PotentialAnomaly {
            anomaly_type: "unused_cp_never_taken".to_string(),
            title: "КП из легенды без отметок".to_string(),
            details: format!(
                "Ни один участник не взял КП из легенды: {}. Возможна ошибка в легенде, на карте или в настройках трассы.",
                cps_text
            ),
            payload: json!({
                "cp_numbers": unused_cps,
                "count": unused_cps.len()
            }),
        });
    }

    Ok(out)
}

fn find_unused_legend_cps(conn: &Connection, settings: &Settings) -> Result<Vec<i64>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT l.cp_number
            FROM cp_legends l
            WHERE NOT EXISTS (
                SELECT 1 FROM marks_raw m WHERE m.cp_number = l.cp_number
            )
            ORDER BY l.cp_number ASC
            "#,
        )
        .map_err(|e| format!("prepare unused legend cps: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, i64>(0))
        .map_err(|e| format!("query unused legend cps: {e}"))?;

    let mut out = Vec::new();
    for row in rows {
        let cp = row.map_err(|e| format!("read unused legend cp: {e}"))?;
        if Some(cp) == settings.start_cp || cp == settings.finish_cp {
            continue;
        }
        out.push(cp);
    }
    Ok(out)
}

pub fn query_participants(conn: &Connection, limit: i64) -> Result<Vec<ParticipantRow>, String> {
    let safe_limit = limit.clamp(1, 2000);
    let mut stmt = conn
        .prepare(
            r#"
            SELECT participant_id, name
            FROM participants
            ORDER BY name
            LIMIT ?
            "#,
        )
        .map_err(|e| format!("prepare participants list query: {e}"))?;
    let rows = stmt
        .query_map(params![safe_limit], |r| {
            Ok(ParticipantRow {
                participant_id: r.get(0)?,
                name: r.get(1)?,
            })
        })
        .map_err(|e| format!("query participants list: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read participants list row: {e}"))?);
    }
    Ok(out)
}

fn suggest_from_table(
    conn: &Connection,
    table: &str,
    id_col: &str,
    name_col: &str,
    query: &str,
    limit: i64,
) -> Result<Vec<SearchSuggestion>, String> {
    let normalized = normalize_search_text(query);
    if normalized.is_empty() {
        return Ok(Vec::new());
    }
    let safe_limit = limit.clamp(1, 50);
    let wildcard = format!("%{normalized}%");
    let prefix = format!("{normalized}%");
    let id_order = sql_bib_order(id_col, "asc");
    let sql = format!(
        r#"
        SELECT DISTINCT {id_col}, {name_col}
        FROM {table}
        WHERE u_lower({id_col}) LIKE ? OR u_lower({name_col}) LIKE ?
        ORDER BY
            CASE
                WHEN u_lower({id_col}) LIKE ? THEN 0
                WHEN u_lower({name_col}) LIKE ? THEN 1
                ELSE 2
            END,
            {id_order},
            {name_col} COLLATE NOCASE ASC
        LIMIT ?
        "#
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("prepare search suggestions ({table}): {e}"))?;
    let rows = stmt
        .query_map(
            params![wildcard, wildcard, prefix, prefix, safe_limit],
            |r| {
                Ok(SearchSuggestion {
                    participant_id: r.get(0)?,
                    name: r.get(1)?,
                })
            },
        )
        .map_err(|e| format!("query search suggestions ({table}): {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read search suggestion ({table}): {e}"))?);
    }
    Ok(out)
}

pub fn suggest_results_search(
    conn: &Connection,
    query: &str,
    limit: i64,
) -> Result<Vec<SearchSuggestion>, String> {
    suggest_from_table(conn, "results", "participant_id", "name", query, limit)
}

pub fn suggest_start_protocol_search(
    conn: &Connection,
    query: &str,
    limit: i64,
) -> Result<Vec<SearchSuggestion>, String> {
    suggest_from_table(conn, "start_protocol", "participant_id", "name", query, limit)
}

fn start_protocol_flag_exprs(orient: bool) -> (&'static str, String) {
    let missing_format_expr = r#"
        (
            sp.format_id IS NULL
            OR TRIM(IFNULL(sp.format_name, '')) = ''
        )
    "#;
    let incomplete_expr = if orient {
        format!(
            r#"
        (
            TRIM(IFNULL(sp.name, '')) = ''
            OR {missing_format_expr}
        )
        "#
        )
    } else {
        format!(
            r#"
        (
            TRIM(IFNULL(sp.name, '')) = ''
            OR {missing_format_expr}
            OR TRIM(IFNULL(sp.gender, '')) = ''
            OR (
                TRIM(IFNULL(sp.birth_date_raw, '')) = ''
                AND TRIM(IFNULL(sp.birth_date_iso, '')) = ''
            )
        )
        "#
        )
    };
    (missing_format_expr, incomplete_expr)
}

fn attach_start_protocol_courses(
    conn: &Connection,
    rows: &mut [StartProtocolRow],
) -> Result<(), String> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut by_id: HashMap<i64, Vec<String>> = HashMap::new();
    let mut stmt = conn
        .prepare(
            "SELECT protocol_id, course_name FROM start_protocol_courses ORDER BY course_name COLLATE NOCASE",
        )
        .map_err(|e| format!("prepare protocol courses: {e}"))?;
    let mapped = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| format!("query protocol courses: {e}"))?;
    for row in mapped {
        let (protocol_id, course_name) = row.map_err(|e| format!("read protocol course: {e}"))?;
        if !course_name.trim().is_empty() {
            by_id.entry(protocol_id).or_default().push(course_name);
        }
    }
    for row in rows.iter_mut() {
        let mut courses = by_id.remove(&row.id).unwrap_or_default();
        let current = row.format_name.trim();
        if !current.is_empty()
            && !courses
                .iter()
                .any(|item| item.eq_ignore_ascii_case(current))
        {
            courses.insert(0, current.to_string());
        }
        row.courses = courses;
    }
    Ok(())
}

fn start_protocol_order_sql(sort_by: &str, sort_dir: &str, keep_teams: bool) -> String {
    let desc = sort_dir.eq_ignore_ascii_case("desc");
    let dir = if desc { "DESC" } else { "ASC" };
    let agg = if desc { "MAX" } else { "MIN" };
    let bib = sql_bib_order("sp.participant_id", if desc { "desc" } else { "asc" });
    let bib_asc = sql_bib_order("sp.participant_id", "asc");
    let team_tail =
        "CASE WHEN sp.team_id IS NULL THEN 1 ELSE 0 END ASC, IFNULL(sp.team_id, 0) ASC";
    let team_bib = format!(
        "COALESCE((SELECT {agg}({n}) FROM start_protocol t2 WHERE sp.team_id IS NOT NULL AND t2.team_id = sp.team_id), {own})",
        n = sql_numeric_bib("t2.participant_id"),
        own = sql_numeric_bib("sp.participant_id"),
    );
    let team_bib_min = format!(
        "COALESCE((SELECT MIN({n}) FROM start_protocol t2 WHERE sp.team_id IS NOT NULL AND t2.team_id = sp.team_id), {own})",
        n = sql_numeric_bib("t2.participant_id"),
        own = sql_numeric_bib("sp.participant_id"),
    );
    match sort_by {
        "name" => {
            let key = if keep_teams {
                format!(
                    "COALESCE((SELECT {agg}(t2.name) FROM start_protocol t2 WHERE sp.team_id IS NOT NULL AND t2.team_id = sp.team_id), sp.name) COLLATE NOCASE {dir}"
                )
            } else {
                format!("sp.name COLLATE NOCASE {dir}")
            };
            if keep_teams {
                format!("{key}, {team_tail}, sp.name COLLATE NOCASE {dir}, {bib_asc}")
            } else {
                format!("{key}, {bib_asc}")
            }
        }
        "format_name" => {
            let key = format!("sp.format_name COLLATE NOCASE {dir}");
            if keep_teams {
                format!("{key}, {team_bib_min} ASC, {team_tail}, {bib_asc}")
            } else {
                format!("{key}, {bib_asc}")
            }
        }
        "team_id" => format!(
            "CASE WHEN sp.team_id IS NULL THEN 1 ELSE 0 END ASC, IFNULL(sp.team_id, 0) {dir}, {bib_asc}"
        ),
        "gender" => {
            let key = if keep_teams {
                format!(
                    "COALESCE((SELECT {agg}(IFNULL(t2.gender, '')) FROM start_protocol t2 WHERE sp.team_id IS NOT NULL AND t2.team_id = sp.team_id), IFNULL(sp.gender, '')) COLLATE NOCASE {dir}"
                )
            } else {
                format!("IFNULL(sp.gender, '') COLLATE NOCASE {dir}")
            };
            if keep_teams {
                format!("{key}, {team_tail}, IFNULL(sp.gender, '') COLLATE NOCASE {dir}, {bib_asc}")
            } else {
                format!("{key}, {bib_asc}")
            }
        }
        "birth_date" => {
            let birth_t2 = "IFNULL(t2.birth_date_iso, IFNULL(t2.birth_date_raw, ''))";
            let birth_sp = "IFNULL(sp.birth_date_iso, IFNULL(sp.birth_date_raw, ''))";
            let key = if keep_teams {
                format!(
                    "COALESCE((SELECT {agg}({birth_t2}) FROM start_protocol t2 WHERE sp.team_id IS NOT NULL AND t2.team_id = sp.team_id), {birth_sp}) {dir}"
                )
            } else {
                format!("{birth_sp} {dir}")
            };
            if keep_teams {
                format!("{key}, {team_tail}, {birth_sp} {dir}, {bib_asc}")
            } else {
                format!("{key}, {bib_asc}")
            }
        }
        "has_result" => {
            if keep_teams {
                format!("has_result {dir}, {team_tail}, {bib_asc}")
            } else {
                format!("has_result {dir}, {bib_asc}")
            }
        }
        _ => {
            if keep_teams {
                format!("{team_bib} {dir}, {team_tail}, {bib}")
            } else {
                bib
            }
        }
    }
}

pub fn query_start_protocol(
    conn: &Connection,
    limit: i64,
    offset: i64,
    search: Option<String>,
    format_id: Option<i64>,
    only_incomplete: bool,
    only_missing_format: bool,
    sort_by: Option<String>,
    sort_dir: Option<String>,
) -> Result<(Vec<StartProtocolRow>, i64), String> {
    let safe_limit = limit.clamp(1, 2000);
    let safe_offset = offset.max(0);
    let orient = get_settings(conn)
        .map(|s| is_course_order_kind(&s.sport_kind))
        .unwrap_or(false);
    let (missing_format_expr, incomplete_expr) = start_protocol_flag_exprs(orient);
    let mut query = format!(
        r#"
        SELECT
            {START_PROTOCOL_ROW_SELECT},
            {incomplete_expr} as is_incomplete,
            {missing_format_expr} as missing_format
        FROM start_protocol sp
        WHERE 1=1
        "#
    );
    let mut params_dyn: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(ref s) = search {
        if let Some(wildcard) = search_like_pattern(s) {
            query.push_str(
                " AND (u_lower(sp.participant_id) LIKE ? OR u_lower(sp.name) LIKE ?) ",
            );
            params_dyn.push(rusqlite::types::Value::Text(wildcard.clone()));
            params_dyn.push(rusqlite::types::Value::Text(wildcard));
        }
    }
    if let Some(fid) = format_id {
        query.push_str(" AND sp.format_id = ? ");
        params_dyn.push(rusqlite::types::Value::Integer(fid));
    }
    if only_incomplete {
        query.push_str(" AND ");
        query.push_str(&incomplete_expr);
    }
    if only_missing_format {
        query.push_str(" AND ");
        query.push_str(missing_format_expr);
    }
    let safe_sort_by = match sort_by.as_deref() {
        Some("name") => "name",
        Some("format_name") => "format_name",
        Some("team_id") => "team_id",
        Some("gender") => "gender",
        Some("birth_date") => "birth_date",
        Some("has_result") => "has_result",
        _ => "participant_id",
    };
    let safe_sort_dir = match sort_dir.as_deref() {
        Some("desc") => "desc",
        Some("asc") => "asc",
        _ => {
            if safe_sort_by == "has_result" {
                "desc"
            } else {
                "asc"
            }
        }
    };
    let order = start_protocol_order_sql(safe_sort_by, safe_sort_dir, !orient);
    query.push_str(" ORDER BY ");
    query.push_str(&order);
    query.push_str(" LIMIT ? OFFSET ? ");
    params_dyn.push(rusqlite::types::Value::Integer(safe_limit));
    params_dyn.push(rusqlite::types::Value::Integer(safe_offset));

    let mut stmt = conn
        .prepare(&query)
        .map_err(|e| format!("prepare start protocol query: {e}"))?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(params_dyn), |r| {
            map_start_protocol_row(r, 14, 15)
        })
        .map_err(|e| format!("query start protocol: {e}"))?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read start protocol row: {e}"))?);
    }
    attach_start_protocol_courses(conn, &mut out)?;

    let mut count_query = String::from("SELECT COUNT(*) FROM start_protocol sp WHERE 1=1 ");
    let mut count_params: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(ref s) = search {
        if let Some(wildcard) = search_like_pattern(s) {
            count_query.push_str(
                " AND (u_lower(sp.participant_id) LIKE ? OR u_lower(sp.name) LIKE ?) ",
            );
            count_params.push(rusqlite::types::Value::Text(wildcard.clone()));
            count_params.push(rusqlite::types::Value::Text(wildcard));
        }
    }
    if let Some(fid) = format_id {
        count_query.push_str(" AND sp.format_id = ? ");
        count_params.push(rusqlite::types::Value::Integer(fid));
    }
    if only_incomplete {
        count_query.push_str(" AND ");
        count_query.push_str(&incomplete_expr);
    }
    if only_missing_format {
        count_query.push_str(" AND ");
        count_query.push_str(missing_format_expr);
    }
    let mut count_stmt = conn
        .prepare(&count_query)
        .map_err(|e| format!("prepare start protocol count query: {e}"))?;
    let total_count: i64 = count_stmt
        .query_row(rusqlite::params_from_iter(count_params), |r| r.get(0))
        .map_err(|e| format!("query start protocol count: {e}"))?;

    Ok((out, total_count))
}

pub fn query_start_protocol_formats(conn: &Connection) -> Result<Vec<String>, String> {
    let rows = query_start_protocol_format_rows(conn)?;
    Ok(rows.into_iter().map(|r| r.format_name).collect())
}

pub fn query_start_protocol_format_rows(
    conn: &Connection,
) -> Result<Vec<StartProtocolFormatRow>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT
                f.id,
                f.format_name,
                COALESCE((
                    SELECT COUNT(*)
                    FROM start_protocol sp
                    WHERE sp.format_id = f.id
                ), 0) AS usage_count
            FROM start_protocol_formats f
            ORDER BY f.format_name COLLATE NOCASE ASC
            "#,
        )
        .map_err(|e| format!("prepare start protocol formats query: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(StartProtocolFormatRow {
                id: r.get(0)?,
                format_name: r.get(1)?,
                usage_count: r.get(2)?,
            })
        })
        .map_err(|e| format!("query start protocol formats: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read start protocol format: {e}"))?);
    }
    Ok(out)
}

pub fn add_start_protocol_format(
    conn: &Connection,
    format_name: String,
) -> Result<Vec<StartProtocolFormatRow>, String> {
    let name = format_name.trim().to_string();
    if name.is_empty() {
        return Err("Имя формата не может быть пустым".to_string());
    }
    let exists = conn
        .query_row(
            "SELECT 1 FROM start_protocol_formats WHERE format_name = ? COLLATE NOCASE LIMIT 1",
            params![name],
            |_| Ok(()),
        )
        .optional()
        .map_err(|e| format!("check format exists: {e}"))?;
    if exists.is_some() {
        return Err(format!("Формат «{name}» уже существует"));
    }
    conn.execute(
        "INSERT INTO start_protocol_formats(format_name) VALUES(?)",
        params![name],
    )
    .map_err(|e| format!("insert format: {e}"))?;
    query_start_protocol_format_rows(conn)
}

pub fn rename_start_protocol_format(
    conn: &Connection,
    format_id: i64,
    new_format_name: String,
) -> Result<Vec<StartProtocolFormatRow>, String> {
    let new_name = new_format_name.trim().to_string();
    if new_name.is_empty() {
        return Err("Имя формата не может быть пустым".to_string());
    }
    let old_name: String = conn
        .query_row(
            "SELECT format_name FROM start_protocol_formats WHERE id = ? LIMIT 1",
            params![format_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check format exists: {e}"))?
        .ok_or_else(|| format!("Формат id={format_id} не найден"))?;
    if old_name == new_name {
        return query_start_protocol_format_rows(conn);
    }

    let conflict = conn
        .query_row(
            "SELECT 1 FROM start_protocol_formats WHERE format_name = ? COLLATE NOCASE AND id <> ? LIMIT 1",
            params![new_name, format_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|e| format!("check format rename conflict: {e}"))?;
    if conflict.is_some() {
        return Err(format!("Формат «{new_name}» уже существует"));
    }

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("start format rename transaction: {e}"))?;
    tx.execute(
        "UPDATE start_protocol_formats SET format_name = ? WHERE id = ?",
        params![new_name, format_id],
    )
    .map_err(|e| format!("rename format in dictionary: {e}"))?;
    tx.execute(
        "UPDATE start_protocol SET format_name = ? WHERE format_id = ?",
        params![new_name, format_id],
    )
    .map_err(|e| format!("rename format in protocol: {e}"))?;
    tx.commit()
        .map_err(|e| format!("commit format rename: {e}"))?;
    query_start_protocol_format_rows(conn)
}

pub fn delete_start_protocol_format(
    conn: &Connection,
    format_id: i64,
) -> Result<Vec<StartProtocolFormatRow>, String> {
    let name: String = conn
        .query_row(
            "SELECT format_name FROM start_protocol_formats WHERE id = ? LIMIT 1",
            params![format_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("load format for delete: {e}"))?
        .ok_or_else(|| format!("Формат id={format_id} не найден"))?;
    let usage: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM start_protocol WHERE format_id = ?",
            params![format_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("count format usage: {e}"))?;
    if usage > 0 {
        return Err(format!(
            "Нельзя удалить формат «{name}»: есть зарегистрированные участники ({usage})"
        ));
    }
    conn.execute(
        "DELETE FROM award_group_formats WHERE format_id = ?",
        params![format_id],
    )
    .map_err(|e| format!("delete award links for format: {e}"))?;
    conn.execute(
        "DELETE FROM format_cp_type_rules WHERE format_id = ?",
        params![format_id],
    )
    .map_err(|e| format!("delete format cp type rules: {e}"))?;
    conn.execute(
        "DELETE FROM format_settings WHERE format_id = ?",
        params![format_id],
    )
    .map_err(|e| format!("delete format settings: {e}"))?;
    conn.execute(
        "DELETE FROM leg_exclusion_rules WHERE format_id = ?",
        params![format_id],
    )
    .map_err(|e| format!("delete format exclusions: {e}"))?;
    conn.execute(
        "DELETE FROM start_protocol_formats WHERE id = ?",
        params![format_id],
    )
    .map_err(|e| format!("delete format: {e}"))?;
    query_start_protocol_format_rows(conn)
}

fn sql_col_is_male(col: &str) -> String {
    format!(
        "(u_lower(IFNULL({col}, '')) LIKE '%муж%' OR u_lower(IFNULL({col}, '')) IN ('m', 'male', 'м'))"
    )
}

fn sql_col_is_female(col: &str) -> String {
    format!(
        "(u_lower(IFNULL({col}, '')) LIKE '%жен%' OR u_lower(IFNULL({col}, '')) IN ('f', 'female', 'ж'))"
    )
}

fn append_award_group_sql_filter(
    conn: &Connection,
    query: &mut String,
    int_params: &mut Vec<i64>,
    award_group_id: i64,
) -> Result<(), String> {
    let (gender_mode_raw, min_age_raw, max_age_raw): (String, Option<i64>, Option<i64>) = conn
        .query_row(
            "SELECT gender_mode, min_age, max_age FROM award_groups WHERE id = ? LIMIT 1",
            params![award_group_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| format!("load award group: {e}"))?
        .ok_or_else(|| format!("Группа награждения id={award_group_id} не найдена"))?;
    let mode = normalize_award_gender_mode(&gender_mode_raw)?;
    let min_age = normalize_award_min_age(min_age_raw)?;
    let max_age = normalize_award_max_age(max_age_raw)?;

    query.push_str(
        " AND sp.format_id IN (SELECT format_id FROM award_group_formats WHERE award_group_id = ?) ",
    );
    int_params.push(award_group_id);

    let male_sp = sql_col_is_male("sp.gender");
    let female_sp = sql_col_is_female("sp.gender");
    let male_tm = sql_col_is_male("tm.gender");
    let female_tm = sql_col_is_female("tm.gender");

    match mode.as_str() {
        AWARD_GENDER_MALE => {
            query.push_str(&format!(
                r#" AND (
                    (sp.team_id IS NULL AND {male_sp})
                    OR (
                        sp.team_id IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM start_protocol tm
                            WHERE tm.team_id = sp.team_id AND {male_tm}
                        )
                        AND NOT EXISTS (
                            SELECT 1 FROM start_protocol tm
                            WHERE tm.team_id = sp.team_id AND {female_tm}
                        )
                    )
                ) "#
            ));
        }
        AWARD_GENDER_FEMALE => {
            query.push_str(&format!(
                r#" AND (
                    (sp.team_id IS NULL AND {female_sp})
                    OR (
                        sp.team_id IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM start_protocol tm
                            WHERE tm.team_id = sp.team_id AND {female_tm}
                        )
                        AND NOT EXISTS (
                            SELECT 1 FROM start_protocol tm
                            WHERE tm.team_id = sp.team_id AND {male_tm}
                        )
                    )
                ) "#
            ));
        }
        AWARD_GENDER_MIXED => {
            query.push_str(&format!(
                r#" AND sp.team_id IS NOT NULL
                    AND EXISTS (
                        SELECT 1 FROM start_protocol tm
                        WHERE tm.team_id = sp.team_id AND {male_tm}
                    )
                    AND EXISTS (
                        SELECT 1 FROM start_protocol tm
                        WHERE tm.team_id = sp.team_id AND {female_tm}
                    ) "#
            ));
        }
        _ => {}
    }

    if min_age.is_some() || max_age.is_some() {
        if let Some(year) = competition_year(conn) {
            if let Some(age) = min_age {
                let age_expr = sql_award_age(year, "MIN");
                query.push_str(&format!(
                    " AND {age_expr} IS NOT NULL AND {age_expr} >= ? "
                ));
                int_params.push(age);
            }
            if let Some(age) = max_age {
                let age_expr = sql_award_age(year, "MAX");
                query.push_str(&format!(
                    " AND {age_expr} IS NOT NULL AND {age_expr} < ? "
                ));
                int_params.push(age);
            }
        } else {
            query.push_str(" AND 1=0 ");
        }
    }
    Ok(())
}

fn load_award_group_row(conn: &Connection, group_id: i64) -> Result<AwardGroupRow, String> {
    let (id, name, gender_mode, min_age, max_age, sort_order): (
        i64,
        String,
        String,
        Option<i64>,
        Option<i64>,
        i64,
    ) = conn
        .query_row(
            "SELECT id, name, gender_mode, min_age, max_age, sort_order FROM award_groups WHERE id = ? LIMIT 1",
            params![group_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .map_err(|e| format!("load award group row: {e}"))?;
    let mut stmt = conn
        .prepare(
            r#"
            SELECT f.id, f.format_name
            FROM award_group_formats agf
            JOIN start_protocol_formats f ON f.id = agf.format_id
            WHERE agf.award_group_id = ?
            ORDER BY f.format_name COLLATE NOCASE ASC
            "#,
        )
        .map_err(|e| format!("prepare award group formats: {e}"))?;
    let rows = stmt
        .query_map(params![group_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| format!("query award group formats: {e}"))?;
    let mut format_ids = Vec::new();
    let mut format_names = Vec::new();
    for row in rows {
        let (fid, fname) = row.map_err(|e| format!("read award group format: {e}"))?;
        format_ids.push(fid);
        format_names.push(fname);
    }
    Ok(AwardGroupRow {
        id,
        name,
        gender_mode,
        min_age: normalize_award_min_age(min_age)?,
        max_age: normalize_award_max_age(max_age)?,
        sort_order,
        format_ids,
        format_names,
    })
}

pub fn query_award_groups(conn: &Connection) -> Result<Vec<AwardGroupRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id FROM award_groups ORDER BY sort_order ASC, name COLLATE NOCASE ASC",
        )
        .map_err(|e| format!("prepare award groups: {e}"))?;
    let ids = stmt
        .query_map([], |r| r.get::<_, i64>(0))
        .map_err(|e| format!("query award group ids: {e}"))?;
    let mut out = Vec::new();
    for id in ids {
        let id = id.map_err(|e| format!("read award group id: {e}"))?;
        out.push(load_award_group_row(conn, id)?);
    }
    Ok(out)
}

pub fn upsert_award_group(
    conn: &Connection,
    group_id: Option<i64>,
    name: String,
    gender_mode: String,
    format_ids: Vec<i64>,
    min_age: Option<i64>,
    max_age: Option<i64>,
    sort_order: Option<i64>,
) -> Result<AwardGroupRow, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Название группы награждения обязательно".to_string());
    }
    let mode = normalize_award_gender_mode(&gender_mode)?;
    let min_age = normalize_award_min_age(min_age)?;
    let max_age = normalize_award_max_age(max_age)?;
    if let (Some(min), Some(max)) = (min_age, max_age) {
        if min >= max {
            return Err(
                "Минимальный возраст должен быть меньше верхней границы (возраст «до» не включая)."
                    .to_string(),
            );
        }
    }
    let mut unique_formats: Vec<i64> = format_ids
        .into_iter()
        .filter(|id| *id > 0)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    unique_formats.sort_unstable();
    if unique_formats.is_empty() {
        return Err("Выберите хотя бы один формат".to_string());
    }
    for fid in &unique_formats {
        let exists = conn
            .query_row(
                "SELECT 1 FROM start_protocol_formats WHERE id = ? LIMIT 1",
                params![fid],
                |_| Ok(()),
            )
            .optional()
            .map_err(|e| format!("check format for award group: {e}"))?;
        if exists.is_none() {
            return Err(format!("Формат id={fid} не найден"));
        }
    }

    let id = if let Some(existing_id) = group_id.filter(|v| *v > 0) {
        let order = sort_order.unwrap_or_else(|| {
            conn.query_row(
                "SELECT sort_order FROM award_groups WHERE id = ?",
                params![existing_id],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
        });
        conn.execute(
            "UPDATE award_groups SET name = ?, gender_mode = ?, min_age = ?, max_age = ?, sort_order = ? WHERE id = ?",
            params![name, mode, min_age, max_age, order, existing_id],
        )
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("UNIQUE") {
                format!("Группа с именем «{name}» уже существует")
            } else {
                format!("update award group: {e}")
            }
        })?;
        if conn.changes() == 0 {
            return Err(format!("Группа награждения id={existing_id} не найдена"));
        }
        conn.execute(
            "DELETE FROM award_group_formats WHERE award_group_id = ?",
            params![existing_id],
        )
        .map_err(|e| format!("clear award group formats: {e}"))?;
        existing_id
    } else {
        let order = if let Some(o) = sort_order {
            o
        } else {
            conn.query_row(
                "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM award_groups",
                [],
                |r| r.get(0),
            )
            .map_err(|e| format!("allocate award sort_order: {e}"))?
        };
        conn.execute(
            "INSERT INTO award_groups(name, gender_mode, min_age, max_age, sort_order) VALUES(?, ?, ?, ?, ?)",
            params![name, mode, min_age, max_age, order],
        )
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("UNIQUE") {
                format!("Группа с именем «{name}» уже существует")
            } else {
                format!("insert award group: {e}")
            }
        })?;
        conn.last_insert_rowid()
    };

    for fid in unique_formats {
        conn.execute(
            "INSERT INTO award_group_formats(award_group_id, format_id) VALUES(?, ?)",
            params![id, fid],
        )
        .map_err(|e| format!("link award group format: {e}"))?;
    }
    load_award_group_row(conn, id)
}

pub fn delete_award_group(conn: &Connection, group_id: i64) -> Result<(), String> {
    let changed = conn
        .execute("DELETE FROM award_groups WHERE id = ?", params![group_id])
        .map_err(|e| format!("delete award group: {e}"))?;
    if changed == 0 {
        return Err(format!("Группа награждения id={group_id} не найдена"));
    }
    Ok(())
}

pub fn query_cp_legends(conn: &Connection) -> Result<Vec<CpLegendRow>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT
                l.id,
                l.cp_number,
                l.name,
                l.cp_type_id,
                COALESCE(t.type_name, ''),
                l.map_x,
                l.map_y
            FROM cp_legends l
            LEFT JOIN cp_legend_types t ON t.id = l.cp_type_id
            ORDER BY l.cp_number ASC, l.id ASC
            "#,
        )
        .map_err(|e| format!("prepare cp_legends query: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(CpLegendRow {
                id: r.get(0)?,
                cp_number: r.get(1)?,
                name: r.get(2)?,
                cp_type_id: r.get(3)?,
                cp_type_name: r.get(4)?,
                map_x: r.get(5)?,
                map_y: r.get(6)?,
            })
        })
        .map_err(|e| format!("query cp_legends: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read cp_legend row: {e}"))?);
    }
    Ok(out)
}

fn load_cp_legend_row(conn: &Connection, legend_id: i64) -> Result<CpLegendRow, String> {
    conn.query_row(
        r#"
        SELECT
            l.id,
            l.cp_number,
            l.name,
            l.cp_type_id,
            COALESCE(t.type_name, ''),
            l.map_x,
            l.map_y
        FROM cp_legends l
        LEFT JOIN cp_legend_types t ON t.id = l.cp_type_id
        WHERE l.id = ?
        "#,
        params![legend_id],
        |r| {
            Ok(CpLegendRow {
                id: r.get(0)?,
                cp_number: r.get(1)?,
                name: r.get(2)?,
                cp_type_id: r.get(3)?,
                cp_type_name: r.get(4)?,
                map_x: r.get(5)?,
                map_y: r.get(6)?,
            })
        },
    )
    .map_err(|e| format!("load cp_legend: {e}"))
}

fn parse_cp_number(raw: &str, row_label: &str) -> Result<i64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!("{row_label}: номер КП не заполнен"));
    }
    trimmed.parse::<i64>().map_err(|_| {
        format!("{row_label}: номер КП «{trimmed}» должен быть целым числом")
    })
}

fn ensure_cp_type_id(conn: &Connection, type_name: &str) -> Result<i64, String> {
    let name = type_name.trim().to_string();
    if name.is_empty() {
        return Err("Имя типа КП не может быть пустым".to_string());
    }
    conn.execute(
        "INSERT OR IGNORE INTO cp_legend_types(type_name) VALUES(?)",
        params![name],
    )
    .map_err(|e| format!("insert cp_legend_type: {e}"))?;
    conn.query_row(
        "SELECT id FROM cp_legend_types WHERE type_name = ? COLLATE NOCASE LIMIT 1",
        params![name],
        |r| r.get(0),
    )
    .map_err(|e| format!("lookup cp_legend_type: {e}"))
}

fn ensure_cp_type_id_tx(tx: &Transaction<'_>, type_name: &str) -> Result<i64, String> {
    let name = type_name.trim().to_string();
    if name.is_empty() {
        return Err("Имя типа КП не может быть пустым".to_string());
    }
    tx.execute(
        "INSERT OR IGNORE INTO cp_legend_types(type_name) VALUES(?)",
        params![name],
    )
    .map_err(|e| format!("insert cp_legend_type: {e}"))?;
    tx.query_row(
        "SELECT id FROM cp_legend_types WHERE type_name = ? COLLATE NOCASE LIMIT 1",
        params![name],
        |r| r.get(0),
    )
    .map_err(|e| format!("lookup cp_legend_type: {e}"))
}

fn resolve_cp_type_id(conn: &Connection, cp_type_id: Option<i64>) -> Result<Option<i64>, String> {
    let Some(id) = cp_type_id else {
        return Ok(None);
    };
    if id <= 0 {
        return Ok(None);
    }
    let exists: Option<i64> = conn
        .query_row(
            "SELECT id FROM cp_legend_types WHERE id = ? LIMIT 1",
            params![id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check cp_legend_type: {e}"))?;
    if exists.is_none() {
        return Err(format!("Тип КП id={id} не найден"));
    }
    Ok(Some(id))
}

pub fn query_cp_legend_type_rows(conn: &Connection) -> Result<Vec<CpLegendTypeRow>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT
                t.id,
                t.type_name,
                COALESCE((
                    SELECT COUNT(*)
                    FROM cp_legends l
                    WHERE l.cp_type_id = t.id
                ), 0)
                + COALESCE((
                    SELECT COUNT(*)
                    FROM format_cp_type_rules r
                    WHERE r.cp_type_id = t.id
                ), 0) AS usage_count
            FROM cp_legend_types t
            ORDER BY t.type_name COLLATE NOCASE ASC
            "#,
        )
        .map_err(|e| format!("prepare cp_legend_types query: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(CpLegendTypeRow {
                id: r.get(0)?,
                type_name: r.get(1)?,
                usage_count: r.get(2)?,
            })
        })
        .map_err(|e| format!("query cp_legend_types: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read cp_legend_type: {e}"))?);
    }
    Ok(out)
}

pub fn add_cp_legend_type(
    conn: &Connection,
    type_name: String,
) -> Result<Vec<CpLegendTypeRow>, String> {
    let name = type_name.trim().to_string();
    if name.is_empty() {
        return Err("Имя типа КП не может быть пустым".to_string());
    }
    let exists = conn
        .query_row(
            "SELECT 1 FROM cp_legend_types WHERE type_name = ? COLLATE NOCASE LIMIT 1",
            params![name],
            |_| Ok(()),
        )
        .optional()
        .map_err(|e| format!("check cp type exists: {e}"))?;
    if exists.is_some() {
        return Err(format!("Тип КП «{name}» уже существует"));
    }
    conn.execute(
        "INSERT INTO cp_legend_types(type_name) VALUES(?)",
        params![name],
    )
    .map_err(|e| format!("insert cp type: {e}"))?;
    query_cp_legend_type_rows(conn)
}

pub fn rename_cp_legend_type(
    conn: &Connection,
    type_id: i64,
    new_type_name: String,
) -> Result<Vec<CpLegendTypeRow>, String> {
    let new_name = new_type_name.trim().to_string();
    if new_name.is_empty() {
        return Err("Имя типа КП не может быть пустым".to_string());
    }
    let old_name: String = conn
        .query_row(
            "SELECT type_name FROM cp_legend_types WHERE id = ? LIMIT 1",
            params![type_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check cp type exists: {e}"))?
        .ok_or_else(|| format!("Тип КП id={type_id} не найден"))?;
    if old_name == new_name {
        return query_cp_legend_type_rows(conn);
    }
    let conflict = conn
        .query_row(
            "SELECT 1 FROM cp_legend_types WHERE type_name = ? COLLATE NOCASE AND id <> ? LIMIT 1",
            params![new_name, type_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|e| format!("check cp type rename conflict: {e}"))?;
    if conflict.is_some() {
        return Err(format!("Тип КП «{new_name}» уже существует"));
    }
    conn.execute(
        "UPDATE cp_legend_types SET type_name = ? WHERE id = ?",
        params![new_name, type_id],
    )
    .map_err(|e| format!("rename cp type: {e}"))?;
    // Keep legacy free-text column in sync if it still exists.
    if table_has_column(conn, "cp_legends", "cp_type")? {
        conn.execute(
            "UPDATE cp_legends SET cp_type = ? WHERE cp_type_id = ?",
            params![new_name, type_id],
        )
        .map_err(|e| format!("rename cp type in legends: {e}"))?;
    }
    query_cp_legend_type_rows(conn)
}

pub fn delete_cp_legend_type(
    conn: &Connection,
    type_id: i64,
) -> Result<Vec<CpLegendTypeRow>, String> {
    let name: String = conn
        .query_row(
            "SELECT type_name FROM cp_legend_types WHERE id = ? LIMIT 1",
            params![type_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("load cp type for delete: {e}"))?
        .ok_or_else(|| format!("Тип КП id={type_id} не найден"))?;
    let usage: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM cp_legends WHERE cp_type_id = ?",
            params![type_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("count cp type usage: {e}"))?;
    if usage > 0 {
        return Err(format!(
            "Нельзя удалить тип «{name}»: используется в легендах ({usage})"
        ));
    }
    let rule_usage: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM format_cp_type_rules WHERE cp_type_id = ?",
            params![type_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("count cp type rule usage: {e}"))?;
    if rule_usage > 0 {
        return Err(format!(
            "Нельзя удалить тип «{name}»: используется в правилах форматов ({rule_usage})"
        ));
    }
    conn.execute("DELETE FROM cp_legend_types WHERE id = ?", params![type_id])
        .map_err(|e| format!("delete cp type: {e}"))?;
    query_cp_legend_type_rows(conn)
}

pub fn upsert_cp_legend(
    conn: &Connection,
    legend_id: Option<i64>,
    cp_number: i64,
    name: String,
    cp_type_id: Option<i64>,
) -> Result<CpLegendRow, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Название КП обязательно".to_string());
    }
    let cp_type_id = resolve_cp_type_id(conn, cp_type_id)?;
    let type_name = if let Some(tid) = cp_type_id {
        conn.query_row(
            "SELECT type_name FROM cp_legend_types WHERE id = ?",
            params![tid],
            |r| r.get::<_, String>(0),
        )
        .map_err(|e| format!("load type name: {e}"))?
    } else {
        String::new()
    };
    let has_legacy_type = table_has_column(conn, "cp_legends", "cp_type")?;

    let id = if let Some(id) = legend_id {
        let exists: Option<i64> = conn
            .query_row(
                "SELECT id FROM cp_legends WHERE id = ? LIMIT 1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("check cp_legend exists: {e}"))?;
        if exists.is_none() {
            return Err(format!("Легенда КП id={id} не найдена"));
        }
        if has_legacy_type {
            conn.execute(
                r#"
                UPDATE cp_legends
                SET cp_number = ?, name = ?, cp_type_id = ?, cp_type = ?
                WHERE id = ?
                "#,
                params![
                    cp_number,
                    name,
                    cp_type_id,
                    if type_name.is_empty() {
                        None::<String>
                    } else {
                        Some(type_name)
                    },
                    id
                ],
            )
        } else {
            conn.execute(
                r#"
                UPDATE cp_legends
                SET cp_number = ?, name = ?, cp_type_id = ?
                WHERE id = ?
                "#,
                params![cp_number, name, cp_type_id, id],
            )
        }
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("UNIQUE") {
                format!("КП с номером {cp_number} уже существует")
            } else {
                format!("update cp_legend: {e}")
            }
        })?;
        id
    } else if has_legacy_type {
        conn.execute(
            r#"
            INSERT INTO cp_legends(cp_number, name, cp_type_id, cp_type)
            VALUES(?, ?, ?, ?)
            "#,
            params![
                cp_number,
                name,
                cp_type_id,
                if type_name.is_empty() {
                    None::<String>
                } else {
                    Some(type_name)
                }
            ],
        )
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("UNIQUE") {
                format!("КП с номером {cp_number} уже существует")
            } else {
                format!("insert cp_legend: {e}")
            }
        })?;
        conn.last_insert_rowid()
    } else {
        conn.execute(
            r#"
            INSERT INTO cp_legends(cp_number, name, cp_type_id)
            VALUES(?, ?, ?)
            "#,
            params![cp_number, name, cp_type_id],
        )
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("UNIQUE") {
                format!("КП с номером {cp_number} уже существует")
            } else {
                format!("insert cp_legend: {e}")
            }
        })?;
        conn.last_insert_rowid()
    };

    load_cp_legend_row(conn, id)
}

pub fn set_cp_legend_map_position(
    conn: &Connection,
    legend_id: i64,
    map_x: Option<f64>,
    map_y: Option<f64>,
) -> Result<CpLegendRow, String> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT id FROM cp_legends WHERE id = ? LIMIT 1",
            params![legend_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check cp_legend exists: {e}"))?;
    if exists.is_none() {
        return Err(format!("Легенда КП id={legend_id} не найдена"));
    }

    let (x, y) = match (map_x, map_y) {
        (None, None) => (None, None),
        (Some(x), Some(y)) => {
            if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                return Err("Координаты КП на карте должны быть в диапазоне 0…1".to_string());
            }
            (Some(x), Some(y))
        }
        _ => {
            return Err(
                "Нужно указать обе координаты map_x/map_y или очистить обе (null)".to_string(),
            )
        }
    };

    conn.execute(
        "UPDATE cp_legends SET map_x = ?, map_y = ? WHERE id = ?",
        params![x, y, legend_id],
    )
    .map_err(|e| format!("update cp_legend map position: {e}"))?;
    load_cp_legend_row(conn, legend_id)
}

const MAP_START_X_KEY: &str = "map_start_x";
const MAP_START_Y_KEY: &str = "map_start_y";
const MAP_FINISH_X_KEY: &str = "map_finish_x";
const MAP_FINISH_Y_KEY: &str = "map_finish_y";

#[derive(Debug, Serialize, Clone)]
pub struct CourseMapSpecialPoints {
    pub start_cp: Option<i64>,
    pub finish_cp: i64,
    pub start_map_x: Option<f64>,
    pub start_map_y: Option<f64>,
    pub finish_map_x: Option<f64>,
    pub finish_map_y: Option<f64>,
}

fn parse_optional_norm_coord(raw: Option<String>) -> Option<f64> {
    let value = raw?.trim().to_string();
    if value.is_empty() {
        return None;
    }
    value.parse::<f64>().ok().filter(|v| (0.0..=1.0).contains(v))
}

pub fn get_course_map_special_points(conn: &Connection) -> Result<CourseMapSpecialPoints, String> {
    let settings = get_settings(conn)?;
    Ok(CourseMapSpecialPoints {
        start_cp: settings.start_cp,
        finish_cp: settings.finish_cp,
        start_map_x: parse_optional_norm_coord(get_setting_value(conn, MAP_START_X_KEY)?),
        start_map_y: parse_optional_norm_coord(get_setting_value(conn, MAP_START_Y_KEY)?),
        finish_map_x: parse_optional_norm_coord(get_setting_value(conn, MAP_FINISH_X_KEY)?),
        finish_map_y: parse_optional_norm_coord(get_setting_value(conn, MAP_FINISH_Y_KEY)?),
    })
}

pub fn set_course_map_special_position(
    conn: &Connection,
    point: String,
    map_x: Option<f64>,
    map_y: Option<f64>,
) -> Result<CourseMapSpecialPoints, String> {
    let kind = point.trim().to_ascii_lowercase();
    let (x_key, y_key) = match kind.as_str() {
        "start" => (MAP_START_X_KEY, MAP_START_Y_KEY),
        "finish" => (MAP_FINISH_X_KEY, MAP_FINISH_Y_KEY),
        _ => {
            return Err(
                "point must be \"start\" or \"finish\"".to_string(),
            )
        }
    };

    match (map_x, map_y) {
        (None, None) => {
            delete_setting_value(conn, x_key)?;
            delete_setting_value(conn, y_key)?;
        }
        (Some(x), Some(y)) => {
            if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                return Err("Координаты на карте должны быть в диапазоне 0…1".to_string());
            }
            set_setting_value(conn, x_key, &format!("{x}"))?;
            set_setting_value(conn, y_key, &format!("{y}"))?;
        }
        _ => {
            return Err(
                "Нужно указать обе координаты или очистить обе (null)".to_string(),
            )
        }
    }
    get_course_map_special_points(conn)
}

pub fn clear_all_course_map_positions(conn: &Connection) -> Result<(), String> {
    ensure_map_georef_schema(conn)?;
    conn.execute(
        "UPDATE cp_legends SET map_x = NULL, map_y = NULL WHERE map_x IS NOT NULL OR map_y IS NOT NULL",
        [],
    )
    .map_err(|e| format!("clear cp_legend map positions: {e}"))?;
    delete_setting_value(conn, MAP_START_X_KEY)?;
    delete_setting_value(conn, MAP_START_Y_KEY)?;
    delete_setting_value(conn, MAP_FINISH_X_KEY)?;
    delete_setting_value(conn, MAP_FINISH_Y_KEY)?;
    conn.execute("DELETE FROM map_gps_anchors", [])
        .map_err(|e| format!("clear map gps anchors: {e}"))?;
    delete_setting_value(conn, MAP_IMAGE_WIDTH_KEY)?;
    delete_setting_value(conn, MAP_IMAGE_HEIGHT_KEY)?;
    Ok(())
}

const MAP_SCALE_DENOM_KEY: &str = "map_scale_denominator";
/// Assumed scan resolution when converting printed map scale 1:N ↔ meters/pixel.
const MAP_SCAN_DPI: f64 = 300.0;
const MAP_IMAGE_WIDTH_KEY: &str = "map_image_width";
const MAP_IMAGE_HEIGHT_KEY: &str = "map_image_height";

fn ensure_map_georef_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS map_gps_anchors (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL DEFAULT '',
            map_x REAL NOT NULL,
            map_y REAL NOT NULL,
            lat REAL NULL,
            lon REAL NULL,
            link_kind TEXT NOT NULL DEFAULT 'free',
            legend_id INTEGER NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (legend_id) REFERENCES cp_legends(id) ON DELETE CASCADE
        );
        "#,
    )
    .map_err(|e| format!("ensure map_gps_anchors: {e}"))?;
    if !table_has_column(conn, "map_gps_anchors", "link_kind")? {
        conn.execute(
            "ALTER TABLE map_gps_anchors ADD COLUMN link_kind TEXT NOT NULL DEFAULT 'free'",
            [],
        )
        .map_err(|e| format!("add map_gps_anchors.link_kind: {e}"))?;
    }
    if !table_has_column(conn, "map_gps_anchors", "legend_id")? {
        conn.execute(
            "ALTER TABLE map_gps_anchors ADD COLUMN legend_id INTEGER NULL",
            [],
        )
        .map_err(|e| format!("add map_gps_anchors.legend_id: {e}"))?;
    }
    conn.execute_batch(
        r#"
        CREATE UNIQUE INDEX IF NOT EXISTS idx_map_gps_anchors_legend
            ON map_gps_anchors(legend_id) WHERE legend_id IS NOT NULL;
        CREATE UNIQUE INDEX IF NOT EXISTS idx_map_gps_anchors_start
            ON map_gps_anchors(link_kind) WHERE link_kind = 'start';
        CREATE UNIQUE INDEX IF NOT EXISTS idx_map_gps_anchors_finish
            ON map_gps_anchors(link_kind) WHERE link_kind = 'finish';
        "#,
    )
    .map_err(|e| format!("ensure map_gps_anchors indexes: {e}"))?;
    // Incomplete GPS anchors (without coordinates) are not allowed.
    conn.execute(
        "DELETE FROM map_gps_anchors WHERE lat IS NULL OR lon IS NULL",
        [],
    )
    .map_err(|e| format!("purge incomplete map_gps_anchors: {e}"))?;
    Ok(())
}

#[derive(Debug, Serialize, Clone)]
pub struct MapGpsAnchor {
    pub id: i64,
    pub name: String,
    pub map_x: f64,
    pub map_y: f64,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// free | legend | start | finish
    pub link_kind: String,
    pub legend_id: Option<i64>,
    pub cp_number: Option<i64>,
    /// true if map position is taken from КП/старт/финиш (not freely movable)
    pub map_locked: bool,
    /// false if linked feature is missing map placement
    pub placement_ok: bool,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MapGpsAnchorUpsert {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub map_x: Option<f64>,
    pub map_y: Option<f64>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// free | legend | start | finish (default free)
    pub link_kind: Option<String>,
    pub legend_id: Option<i64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct MapGeorefTransform {
    /// X = a*px - b*py + tx  (east meters)
    pub a: f64,
    pub b: f64,
    pub tx: f64,
    pub ty: f64,
    /// meters per pixel (uniform similarity scale)
    pub meters_per_pixel: f64,
    pub residual_rms_m: f64,
    pub anchors_used: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct MapGeorefInfo {
    pub scale_denominator: Option<i64>,
    pub image_width: Option<f64>,
    pub image_height: Option<f64>,
    pub anchors: Vec<MapGpsAnchor>,
    pub ready: bool,
    pub status: String,
    pub transform: Option<MapGeorefTransform>,
    /// Approximate printed scale 1:N implied by GPS (needs image width).
    pub gps_implied_scale_denominator: Option<f64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct ParticipantPathDistance {
    pub ready: bool,
    pub status: String,
    pub distance_m: Option<f64>,
    pub legs_counted: i64,
    pub legs_missing: i64,
    pub missing_cps: Vec<i64>,
}

struct Helmert2D {
    a: f64,
    b: f64,
    tx: f64,
    ty: f64,
}

impl Helmert2D {
    fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x - self.b * y + self.tx,
            self.b * x + self.a * y + self.ty,
        )
    }

    fn scale(&self) -> f64 {
        (self.a * self.a + self.b * self.b).sqrt()
    }
}

fn fit_helmert_2d(src: &[(f64, f64)], dst: &[(f64, f64)]) -> Result<Helmert2D, String> {
    if src.len() != dst.len() {
        return Err("src/dst length mismatch".to_string());
    }
    if src.len() < 2 {
        return Err("need at least 2 control points".to_string());
    }
    let n = src.len() as f64;
    let (mut sum_sx, mut sum_sy, mut sum_dx, mut sum_dy) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..src.len() {
        sum_sx += src[i].0;
        sum_sy += src[i].1;
        sum_dx += dst[i].0;
        sum_dy += dst[i].1;
    }
    let (mx, my, mean_dx, mean_dy) = (sum_sx / n, sum_sy / n, sum_dx / n, sum_dy / n);
    let (mut sum_uu, mut sum_u_u, mut sum_u_v) = (0.0, 0.0, 0.0);
    for i in 0..src.len() {
        let u = src[i].0 - mx;
        let v = src[i].1 - my;
        let du = dst[i].0 - mean_dx;
        let dv = dst[i].1 - mean_dy;
        sum_uu += u * u + v * v;
        sum_u_u += u * du + v * dv;
        sum_u_v += u * dv - v * du;
    }
    if sum_uu < 1e-18 {
        return Err("опорные точки на карте слишком близко друг к другу".to_string());
    }
    let a = sum_u_u / sum_uu;
    let b = sum_u_v / sum_uu;
    Ok(Helmert2D {
        a,
        b,
        tx: mean_dx - a * mx + b * my,
        ty: mean_dy - b * mx - a * my,
    })
}

fn latlon_to_local_meters(lat: f64, lon: f64, lat0: f64, lon0: f64) -> (f64, f64) {
    const R: f64 = 6_371_000.0;
    let lat0_rad = lat0.to_radians();
    let east = (lon - lon0).to_radians() * lat0_rad.cos() * R;
    let north = (lat - lat0).to_radians() * R;
    (east, north)
}

fn parse_optional_positive_f64(raw: Option<String>) -> Option<f64> {
    let value = raw?.trim().to_string();
    if value.is_empty() {
        return None;
    }
    value.parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0)
}

fn parse_optional_positive_i64(raw: Option<String>) -> Option<i64> {
    let value = raw?.trim().to_string();
    if value.is_empty() {
        return None;
    }
    value.parse::<i64>().ok().filter(|v| *v > 0)
}

pub fn get_map_scale_denominator(conn: &Connection) -> Result<Option<i64>, String> {
    Ok(parse_optional_positive_i64(get_setting_value(
        conn,
        MAP_SCALE_DENOM_KEY,
    )?))
}

pub fn set_map_scale_denominator(conn: &Connection, denominator: Option<i64>) -> Result<(), String> {
    match denominator {
        None => delete_setting_value(conn, MAP_SCALE_DENOM_KEY)?,
        Some(v) if v > 0 => set_setting_value(conn, MAP_SCALE_DENOM_KEY, &v.to_string())?,
        Some(_) => return Err("Масштаб должен быть положительным (например 15000 для 1:15000)".to_string()),
    }
    Ok(())
}

const IOF_CONTROL_POSITIONS_MM_KEY: &str = "iof_control_positions_mm";

/// Save Map/Scale + Control/MapPosition from IOF for straight-line pace (mm × scale/1000).
/// Does not overwrite an existing map scale or already-placed legend coordinates (0…1 map UI).
pub fn apply_iof_map_geometry(
    conn: &Connection,
    map_scale_denominator: Option<i64>,
    control_positions_mm: &std::collections::BTreeMap<i64, (f64, f64)>,
) -> Result<(), String> {
    if let Some(scale) = map_scale_denominator {
        if scale > 0 && get_map_scale_denominator(conn)?.is_none() {
            set_map_scale_denominator(conn, Some(scale))?;
        }
    }
    if control_positions_mm.is_empty() {
        return Ok(());
    }
    let mut root = serde_json::Map::new();
    if let Some(raw) = get_setting_value(conn, IOF_CONTROL_POSITIONS_MM_KEY)? {
        if let Ok(serde_json::Value::Object(existing)) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            root = existing;
        }
    }
    for (cp, (x, y)) in control_positions_mm {
        let key = cp.to_string();
        if root.contains_key(&key) {
            continue;
        }
        root.insert(
            key,
            serde_json::json!([x, y]),
        );
    }
    set_setting_value(
        conn,
        IOF_CONTROL_POSITIONS_MM_KEY,
        &serde_json::Value::Object(root).to_string(),
    )?;

    // Fill empty legend map coords only when there is no raster map (UI expects 0…1 otherwise).
    let has_raster = get_setting_value(conn, MAP_IMAGE_WIDTH_KEY)?
        .and_then(|v| v.parse::<f64>().ok())
        .is_some_and(|w| w > 0.0);
    if has_raster {
        return Ok(());
    }
    for (cp, (x, y)) in control_positions_mm {
        let row: Option<(i64, Option<f64>, Option<f64>)> = conn
            .query_row(
                "SELECT id, map_x, map_y FROM cp_legends WHERE cp_number = ? LIMIT 1",
                params![cp],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| format!("read cp_legend for IOF map pos: {e}"))?;
        match row {
            Some((id, map_x, map_y)) => {
                if map_x.is_some() && map_y.is_some() {
                    continue;
                }
                conn.execute(
                    "UPDATE cp_legends SET map_x = ?, map_y = ? WHERE id = ?",
                    params![x, y, id],
                )
                .map_err(|e| format!("update cp_legend IOF map pos: {e}"))?;
            }
            None => {
                conn.execute(
                    "INSERT INTO cp_legends(cp_number, name, map_x, map_y) VALUES(?, '', ?, ?)",
                    params![cp, x, y],
                )
                .map_err(|e| format!("insert cp_legend IOF map pos: {e}"))?;
            }
        }
    }
    Ok(())
}

pub fn set_course_map_image_size(
    conn: &Connection,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return Err("Размер изображения карты должен быть > 0".to_string());
    }
    set_setting_value(conn, MAP_IMAGE_WIDTH_KEY, &format!("{width}"))?;
    set_setting_value(conn, MAP_IMAGE_HEIGHT_KEY, &format!("{height}"))?;
    Ok(())
}

fn load_map_image_size(conn: &Connection) -> Result<(Option<f64>, Option<f64>), String> {
    Ok((
        parse_optional_positive_f64(get_setting_value(conn, MAP_IMAGE_WIDTH_KEY)?),
        parse_optional_positive_f64(get_setting_value(conn, MAP_IMAGE_HEIGHT_KEY)?),
    ))
}

fn map_anchor_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<(i64, String, f64, f64, Option<f64>, Option<f64>, String, Option<i64>)> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get::<_, Option<String>>(6)?.unwrap_or_else(|| "free".to_string()),
        r.get(7)?,
    ))
}

fn normalize_link_kind(raw: &str) -> Result<String, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "free" => Ok("free".to_string()),
        "legend" => Ok("legend".to_string()),
        "start" => Ok("start".to_string()),
        "finish" => Ok("finish".to_string()),
        other => Err(format!(
            "link_kind должен быть free|legend|start|finish, получено «{other}»"
        )),
    }
}

fn resolve_linked_map_position(
    conn: &Connection,
    link_kind: &str,
    legend_id: Option<i64>,
) -> Result<(f64, f64, String, Option<i64>), String> {
    match link_kind {
        "free" => Err("resolve_linked_map_position: free".to_string()),
        "start" => {
            let special = get_course_map_special_points(conn)?;
            let (x, y) = match (special.start_map_x, special.start_map_y) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(
                        "Старт ещё не размещён на карте — сначала отметьте точку старта."
                            .to_string(),
                    )
                }
            };
            let name = match special.start_cp {
                Some(cp) => format!("Старт (КП {cp})"),
                None => "Старт".to_string(),
            };
            Ok((x, y, name, special.start_cp))
        }
        "finish" => {
            let special = get_course_map_special_points(conn)?;
            let (x, y) = match (special.finish_map_x, special.finish_map_y) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(
                        "Финиш ещё не размещён на карте — сначала отметьте точку финиша."
                            .to_string(),
                    )
                }
            };
            Ok((
                x,
                y,
                format!("Финиш (КП {})", special.finish_cp),
                Some(special.finish_cp),
            ))
        }
        "legend" => {
            let lid = legend_id.ok_or_else(|| "Для link_kind=legend нужен legend_id".to_string())?;
            let row = load_cp_legend_row(conn, lid)?;
            let (x, y) = match (row.map_x, row.map_y) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(format!(
                        "КП {} ещё не размещён на карте — сначала поставьте точку КП.",
                        row.cp_number
                    ))
                }
            };
            Ok((
                x,
                y,
                format!("КП {} — {}", row.cp_number, row.name),
                Some(row.cp_number),
            ))
        }
        other => Err(format!("неизвестный link_kind «{other}»")),
    }
}

fn hydrate_map_gps_anchor(
    conn: &Connection,
    id: i64,
    name: String,
    map_x: f64,
    map_y: f64,
    lat: Option<f64>,
    lon: Option<f64>,
    link_kind: String,
    legend_id: Option<i64>,
) -> Result<MapGpsAnchor, String> {
    let link_kind = normalize_link_kind(&link_kind)?;
    if link_kind == "free" {
        return Ok(MapGpsAnchor {
            id,
            name,
            map_x,
            map_y,
            lat,
            lon,
            link_kind,
            legend_id: None,
            cp_number: None,
            map_locked: false,
            placement_ok: true,
        });
    }
    match resolve_linked_map_position(conn, &link_kind, legend_id) {
        Ok((x, y, resolved_name, cp_number)) => {
            let _ = conn.execute(
                "UPDATE map_gps_anchors SET map_x = ?, map_y = ? WHERE id = ?",
                params![x, y, id],
            );
            let display_name = if name.trim().is_empty() || name.starts_with("GPS ") {
                resolved_name
            } else {
                name
            };
            Ok(MapGpsAnchor {
                id,
                name: display_name,
                map_x: x,
                map_y: y,
                lat,
                lon,
                link_kind: link_kind.clone(),
                legend_id: if link_kind == "legend" { legend_id } else { None },
                cp_number,
                map_locked: true,
                placement_ok: true,
            })
        }
        Err(_) => Ok(MapGpsAnchor {
            id,
            name,
            map_x,
            map_y,
            lat,
            lon,
            link_kind: link_kind.clone(),
            legend_id: if link_kind == "legend" { legend_id } else { None },
            cp_number: None,
            map_locked: true,
            placement_ok: false,
        }),
    }
}

pub fn list_map_gps_anchors(conn: &Connection) -> Result<Vec<MapGpsAnchor>, String> {
    ensure_map_georef_schema(conn)?;
    let mut stmt = conn
        .prepare(
            r#"
            SELECT id, name, map_x, map_y, lat, lon, link_kind, legend_id
            FROM map_gps_anchors
            ORDER BY id
            "#,
        )
        .map_err(|e| format!("prepare map_gps_anchors: {e}"))?;
    let rows = stmt
        .query_map([], map_anchor_from_row)
        .map_err(|e| format!("query map_gps_anchors: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        let (id, name, map_x, map_y, lat, lon, link_kind, legend_id) =
            row.map_err(|e| format!("read map_gps_anchor: {e}"))?;
        out.push(hydrate_map_gps_anchor(
            conn, id, name, map_x, map_y, lat, lon, link_kind, legend_id,
        )?);
    }
    Ok(out)
}

fn validate_map_norm(x: f64, y: f64) -> Result<(), String> {
    if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
        return Err("Координаты на карте должны быть в диапазоне 0…1".to_string());
    }
    Ok(())
}

fn validate_lat_lon_required(lat: Option<f64>, lon: Option<f64>) -> Result<(f64, f64), String> {
    match (lat, lon) {
        (Some(la), Some(lo)) => {
            if !(-90.0..=90.0).contains(&la) || !(-180.0..=180.0).contains(&lo) {
                return Err("Широта −90…90, долгота −180…180".to_string());
            }
            if !la.is_finite() || !lo.is_finite() {
                return Err("GPS-координаты должны быть числами".to_string());
            }
            Ok((la, lo))
        }
        _ => Err("GPS-привязка без широты и долготы не сохраняется".to_string()),
    }
}

fn load_map_gps_anchor(conn: &Connection, id: i64) -> Result<MapGpsAnchor, String> {
    let row = conn
        .query_row(
            r#"
            SELECT id, name, map_x, map_y, lat, lon, link_kind, legend_id
            FROM map_gps_anchors
            WHERE id = ?
            "#,
            params![id],
            map_anchor_from_row,
        )
        .map_err(|e| format!("load map_gps_anchor: {e}"))?;
    let (id, name, map_x, map_y, lat, lon, link_kind, legend_id) = row;
    hydrate_map_gps_anchor(conn, id, name, map_x, map_y, lat, lon, link_kind, legend_id)
}

pub fn upsert_map_gps_anchor(
    conn: &Connection,
    item: MapGpsAnchorUpsert,
) -> Result<MapGpsAnchor, String> {
    ensure_map_georef_schema(conn)?;
    let (lat, lon) = validate_lat_lon_required(item.lat, item.lon)?;

    let existing = if let Some(id) = item.id {
        Some(load_map_gps_anchor(conn, id)?)
    } else {
        None
    };

    let link_kind = normalize_link_kind(
        item.link_kind
            .as_deref()
            .or(existing.as_ref().map(|e| e.link_kind.as_str()))
            .unwrap_or("free"),
    )?;
    let legend_id_opt = if link_kind == "legend" {
        Some(
            item.legend_id
                .or(existing.as_ref().and_then(|e| e.legend_id))
                .ok_or_else(|| "Для привязки к КП укажите legend_id".to_string())?,
        )
    } else {
        None
    };
    let legend_id = legend_id_opt.unwrap_or(0);

    let (map_x, map_y, default_name, _cp) = if link_kind == "free" {
        let x = item
            .map_x
            .or(existing.as_ref().map(|e| e.map_x))
            .ok_or_else(|| "Для свободной GPS-точки нужны map_x/map_y".to_string())?;
        let y = item
            .map_y
            .or(existing.as_ref().map(|e| e.map_y))
            .ok_or_else(|| "Для свободной GPS-точки нужны map_x/map_y".to_string())?;
        validate_map_norm(x, y)?;
        (x, y, "GPS".to_string(), None)
    } else {
        resolve_linked_map_position(conn, &link_kind, legend_id_opt)?
    };

    let name = item
        .name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| existing.as_ref().map(|e| e.name.clone()))
        .filter(|s| !s.is_empty())
        .unwrap_or(default_name);

    // Reuse existing row for the same linked feature when inserting.
    let id = if let Some(existing_id) = item.id {
        let updated = conn
            .execute(
                r#"
                UPDATE map_gps_anchors
                SET name = ?, map_x = ?, map_y = ?, lat = ?, lon = ?, link_kind = ?, legend_id = ?
                WHERE id = ?
                "#,
                params![
                    name,
                    map_x,
                    map_y,
                    lat,
                    lon,
                    link_kind,
                    legend_id_opt,
                    existing_id
                ],
            )
            .map_err(|e| format!("update map_gps_anchor: {e}"))?;
        if updated == 0 {
            return Err(format!("GPS-точка #{existing_id} не найдена"));
        }
        existing_id
    } else {
        // If link already exists, update that row instead of inserting duplicate.
        let existing_link_id: Option<i64> = match link_kind.as_str() {
            "legend" => conn
                .query_row(
                    "SELECT id FROM map_gps_anchors WHERE legend_id = ? LIMIT 1",
                    params![legend_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| format!("find legend gps: {e}"))?,
            "start" | "finish" => conn
                .query_row(
                    "SELECT id FROM map_gps_anchors WHERE link_kind = ? LIMIT 1",
                    params![link_kind],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| format!("find {link_kind} gps: {e}"))?,
            _ => None,
        };
        if let Some(link_id) = existing_link_id {
            conn.execute(
                r#"
                UPDATE map_gps_anchors
                SET name = ?, map_x = ?, map_y = ?, lat = ?, lon = ?,
                    link_kind = ?, legend_id = ?
                WHERE id = ?
                "#,
                params![
                    name,
                    map_x,
                    map_y,
                    lat,
                    lon,
                    link_kind,
                    legend_id_opt,
                    link_id
                ],
            )
            .map_err(|e| format!("update linked map_gps_anchor: {e}"))?;
            link_id
        } else {
            conn.execute(
                r#"
                INSERT INTO map_gps_anchors(name, map_x, map_y, lat, lon, link_kind, legend_id)
                VALUES(?, ?, ?, ?, ?, ?, ?)
                "#,
                params![
                    name,
                    map_x,
                    map_y,
                    lat,
                    lon,
                    link_kind,
                    legend_id_opt
                ],
            )
            .map_err(|e| format!("insert map_gps_anchor: {e}"))?;
            conn.last_insert_rowid()
        }
    };

    load_map_gps_anchor(conn, id)
}

pub fn delete_map_gps_anchor(conn: &Connection, anchor_id: i64) -> Result<(), String> {
    ensure_map_georef_schema(conn)?;
    let n = conn
        .execute(
            "DELETE FROM map_gps_anchors WHERE id = ?",
            params![anchor_id],
        )
        .map_err(|e| format!("delete map_gps_anchor: {e}"))?;
    if n == 0 {
        return Err(format!("GPS-точка #{anchor_id} не найдена"));
    }
    Ok(())
}

fn complete_gps_anchors(anchors: &[MapGpsAnchor]) -> Vec<&MapGpsAnchor> {
    anchors
        .iter()
        .filter(|a| a.lat.is_some() && a.lon.is_some() && a.placement_ok)
        .collect()
}

fn build_map_georef_transform(
    anchors: &[MapGpsAnchor],
    image_width: f64,
    image_height: f64,
) -> Result<MapGeorefTransform, String> {
    let complete = complete_gps_anchors(anchors);
    if complete.len() < 2 {
        return Err("Нужно минимум 2 GPS-точки с широтой и долготой".to_string());
    }
    let lat0 = complete.iter().map(|a| a.lat.unwrap()).sum::<f64>() / complete.len() as f64;
    let lon0 = complete.iter().map(|a| a.lon.unwrap()).sum::<f64>() / complete.len() as f64;

    let mut src = Vec::with_capacity(complete.len());
    let mut dst = Vec::with_capacity(complete.len());
    for a in &complete {
        // Image/CSS Y grows downward; local east-north Y grows northward.
        src.push(map_norm_to_image_pixels(a.map_x, a.map_y, image_width, image_height));
        dst.push(latlon_to_local_meters(a.lat.unwrap(), a.lon.unwrap(), lat0, lon0));
    }
    let helmert = fit_helmert_2d(&src, &dst)?;
    let mut sum_sq = 0.0;
    for i in 0..src.len() {
        let (e, n) = helmert.apply(src[i].0, src[i].1);
        let de = e - dst[i].0;
        let dn = n - dst[i].1;
        sum_sq += de * de + dn * dn;
    }
    let residual_rms_m = (sum_sq / src.len() as f64).sqrt();
    Ok(MapGeorefTransform {
        a: helmert.a,
        b: helmert.b,
        tx: helmert.tx,
        ty: helmert.ty,
        meters_per_pixel: helmert.scale(),
        residual_rms_m,
        anchors_used: complete.len() as i64,
    })
}

/// Soft 1:N estimate from GPS meters/pixel, assuming a ~300 dpi scan of a paper map.
fn gps_implied_scale_denominator(meters_per_pixel: f64) -> Option<f64> {
    if meters_per_pixel <= 1e-12 {
        return None;
    }
    let px_per_cm = MAP_SCAN_DPI / 2.54;
    Some(meters_per_pixel * px_per_cm * 100.0)
}

pub fn get_map_georef_info(conn: &Connection) -> Result<MapGeorefInfo, String> {
    ensure_map_georef_schema(conn)?;
    let scale_denominator = get_map_scale_denominator(conn)?;
    let (image_width, image_height) = load_map_image_size(conn)?;
    let anchors = list_map_gps_anchors(conn)?;
    let complete_n = complete_gps_anchors(&anchors).len();

    let (ready, mut status, transform, gps_implied) = match (image_width, image_height, complete_n)
    {
        (Some(w), Some(h), n) if n >= 2 => match build_map_georef_transform(&anchors, w, h) {
            Ok(t) => {
                let implied = gps_implied_scale_denominator(t.meters_per_pixel);
                let msg = format!(
                    "Привязка готова ({} GPS). Расстояния по GPS: {:.4} м/пкс.",
                    t.anchors_used, t.meters_per_pixel
                );
                (true, msg, Some(t), implied)
            }
            Err(e) => (false, e, None, None),
        },
        (_, _, n) if n < 2 => (
            false,
            format!(
                "Для привязки нужно минимум 2 GPS-точки с широтой/долготой (сейчас {n})."
            ),
            None,
            None,
        ),
        _ => (
            false,
            "Откройте карту один раз, чтобы сохранить размер изображения (пиксели).".to_string(),
            None,
            None,
        ),
    };

    if let Some(implied) = gps_implied {
        status = format!(
            "{status} Оценка масштаба по GPS (~{MAP_SCAN_DPI:.0} dpi) ≈ 1:{implied:.0}."
        );
    } else if let Some(denom) = scale_denominator {
        status = format!("{status} Заявленный масштаб 1:{denom}.");
    }

    Ok(MapGeorefInfo {
        scale_denominator,
        image_width,
        image_height,
        anchors,
        ready,
        status,
        transform,
        gps_implied_scale_denominator: gps_implied,
    })
}

fn map_norm_to_image_pixels(
    map_x: f64,
    map_y: f64,
    image_width: f64,
    image_height: f64,
) -> (f64, f64) {
    // Image/CSS Y grows downward; local east-north meters grow northward.
    (map_x * image_width, (1.0 - map_y) * image_height)
}

fn map_norm_to_meters(
    transform: &MapGeorefTransform,
    image_width: f64,
    image_height: f64,
    map_x: f64,
    map_y: f64,
) -> (f64, f64) {
    let helmert = Helmert2D {
        a: transform.a,
        b: transform.b,
        tx: transform.tx,
        ty: transform.ty,
    };
    let (px, py) = map_norm_to_image_pixels(map_x, map_y, image_width, image_height);
    helmert.apply(px, py)
}

pub fn map_distance_meters(
    conn: &Connection,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
) -> Result<f64, String> {
    let info = get_map_georef_info(conn)?;
    let transform = info
        .transform
        .ok_or_else(|| info.status.clone())?;
    let w = info
        .image_width
        .ok_or_else(|| "Нет размера изображения карты".to_string())?;
    let h = info
        .image_height
        .ok_or_else(|| "Нет размера изображения карты".to_string())?;
    let (e1, n1) = map_norm_to_meters(&transform, w, h, x1, y1);
    let (e2, n2) = map_norm_to_meters(&transform, w, h, x2, y2);
    Ok(((e2 - e1).powi(2) + (n2 - n1).powi(2)).sqrt())
}

pub fn participant_path_distance_m(
    conn: &mut Connection,
    result_id: i64,
) -> Result<ParticipantPathDistance, String> {
    let details = query_participant_details(conn, result_id)?;
    let info = get_map_georef_info(conn)?;
    if !info.ready {
        return Ok(ParticipantPathDistance {
            ready: false,
            status: info.status,
            distance_m: None,
            legs_counted: 0,
            legs_missing: 0,
            missing_cps: vec![],
        });
    }
    let transform = info.transform.expect("ready implies transform");
    let w = info.image_width.expect("ready implies width");
    let h = info.image_height.expect("ready implies height");
    let positions = load_cp_map_positions(conn)?;

    let special = get_course_map_special_points(conn)?;
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut missing: Vec<i64> = Vec::new();

    if let (Some(x), Some(y)) = (special.start_map_x, special.start_map_y) {
        points.push(map_norm_to_meters(&transform, w, h, x, y));
    }

    for mark in &details.corrected_marks {
        match positions.get(&mark.cp_number) {
            Some(&(x, y)) => {
                let p = map_norm_to_meters(&transform, w, h, x, y);
                if let Some(last) = points.last() {
                    if (last.0 - p.0).abs() < 1e-6 && (last.1 - p.1).abs() < 1e-6 {
                        continue;
                    }
                }
                points.push(p);
            }
            None => {
                if !missing.contains(&mark.cp_number) {
                    missing.push(mark.cp_number);
                }
            }
        }
    }

    let mut distance = 0.0;
    let mut legs = 0_i64;
    for i in 0..points.len().saturating_sub(1) {
        let a = points[i];
        let b = points[i + 1];
        distance += ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        legs += 1;
    }

    Ok(ParticipantPathDistance {
        ready: true,
        status: if missing.is_empty() {
            format!("Длина пути ≈ {:.0} м ({} перегонов).", distance, legs)
        } else {
            format!(
                "Длина пути ≈ {:.0} м ({} перегонов); без координат на карте: {}.",
                distance,
                legs,
                missing
                    .iter()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        },
        distance_m: Some(distance),
        legs_counted: legs,
        legs_missing: missing.len() as i64,
        missing_cps: missing,
    })
}

pub fn delete_cp_legend(conn: &Connection, legend_id: i64) -> Result<(), String> {
    let changed = conn
        .execute("DELETE FROM cp_legends WHERE id = ?", params![legend_id])
        .map_err(|e| format!("delete cp_legend: {e}"))?;
    if changed == 0 {
        return Err(format!("Легенда КП id={legend_id} не найдена"));
    }
    Ok(())
}

pub fn import_cp_legends_content(
    conn: &Connection,
    csv_content: &str,
    reset: bool,
) -> Result<CpLegendImportSummary, String> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .has_headers(false)
        .flexible(true)
        .from_reader(csv_content.as_bytes());

    struct ParsedLegend {
        source_row: i64,
        cp_number: i64,
        name: String,
        cp_type: Option<String>,
    }

    let mut parsed = Vec::new();
    let mut errors = Vec::new();
    let mut seen_numbers: BTreeMap<i64, i64> = BTreeMap::new();

    for (idx, row) in reader.records().enumerate() {
        let source_row = idx as i64 + 1;
        let row_label = format!("Строка {source_row}");
        let rec = match row {
            Ok(r) => r,
            Err(e) => {
                errors.push(format!("{row_label}: {e}"));
                continue;
            }
        };
        if record_is_blank(&rec) {
            continue;
        }

        let number_raw = field(&rec, 0);
        let name_raw = field(&rec, 1);
        let type_raw = field(&rec, 2);

        // Optional header row: номер;название;тип
        if idx == 0
            && number_raw.eq_ignore_ascii_case("номер")
            && (name_raw.is_empty()
                || name_raw.eq_ignore_ascii_case("название")
                || name_raw.eq_ignore_ascii_case("name"))
        {
            continue;
        }

        let cp_number = match parse_cp_number(&number_raw, &row_label) {
            Ok(n) => n,
            Err(e) => {
                errors.push(e);
                continue;
            }
        };
        if name_raw.is_empty() {
            errors.push(format!("{row_label}: название КП не заполнено"));
            continue;
        }
        if let Some(prev_row) = seen_numbers.insert(cp_number, source_row) {
            errors.push(format!(
                "{row_label}: номер КП {cp_number} повторяется (ранее в строке {prev_row})"
            ));
            continue;
        }
        let cp_type = if type_raw.is_empty() {
            None
        } else {
            Some(type_raw)
        };
        parsed.push(ParsedLegend {
            source_row,
            cp_number,
            name: name_raw,
            cp_type,
        });
    }

    if !errors.is_empty() {
        let preview: Vec<_> = errors.iter().take(20).cloned().collect();
        let mut msg = preview.join("\n");
        if errors.len() > 20 {
            msg.push_str(&format!("\n… и ещё {} ошибок", errors.len() - 20));
        }
        return Err(msg);
    }
    if parsed.is_empty() {
        return Err("В файле легенд нет данных".to_string());
    }

    let has_legacy_type = table_has_column(conn, "cp_legends", "cp_type")?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("cp_legends transaction: {e}"))?;
    if reset {
        tx.execute("DELETE FROM cp_legends", [])
            .map_err(|e| format!("clear cp_legends: {e}"))?;
    }

    let mut imported_rows = 0_i64;
    for item in &parsed {
        let type_id = match &item.cp_type {
            Some(name) => Some(ensure_cp_type_id_tx(&tx, name)?),
            None => None,
        };
        if has_legacy_type {
            tx.execute(
                r#"
                INSERT INTO cp_legends(cp_number, name, cp_type_id, cp_type)
                VALUES(?, ?, ?, ?)
                ON CONFLICT(cp_number) DO UPDATE SET
                    name = excluded.name,
                    cp_type_id = excluded.cp_type_id,
                    cp_type = excluded.cp_type
                "#,
                params![item.cp_number, item.name, type_id, item.cp_type],
            )
        } else {
            tx.execute(
                r#"
                INSERT INTO cp_legends(cp_number, name, cp_type_id)
                VALUES(?, ?, ?)
                ON CONFLICT(cp_number) DO UPDATE SET
                    name = excluded.name,
                    cp_type_id = excluded.cp_type_id
                "#,
                params![item.cp_number, item.name, type_id],
            )
        }
        .map_err(|e| format!("Строка {}: upsert cp_legend: {e}", item.source_row))?;
        imported_rows += 1;
    }

    let total_rows: i64 = tx
        .query_row("SELECT COUNT(*) FROM cp_legends", [], |r| r.get(0))
        .map_err(|e| format!("count cp_legends: {e}"))?;
    tx.commit()
        .map_err(|e| format!("commit cp_legends import: {e}"))?;

    Ok(CpLegendImportSummary {
        imported_rows,
        total_rows,
    })
}

fn encode_leg_meters(legs: &[Option<i64>]) -> String {
    let parts: Vec<String> = legs
        .iter()
        .map(|value| match value {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        })
        .collect();
    format!("[{}]", parts.join(","))
}

fn decode_leg_meters(raw: &str) -> Vec<Option<i64>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "[]" {
        return Vec::new();
    }
    let inner = trimmed.trim_start_matches('[').trim_end_matches(']');
    if inner.trim().is_empty() {
        return Vec::new();
    }
    inner
        .split(',')
        .map(|part| {
            let part = part.trim();
            if part.is_empty() || part.eq_ignore_ascii_case("null") {
                None
            } else {
                part.parse::<i64>().ok().filter(|n| *n > 0)
            }
        })
        .collect()
}

pub fn list_courses(conn: &Connection) -> Result<Vec<CourseRow>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT c.id, c.name, c.length_meters, c.climb_meters, c.legs_json,
                   cc.seq, cc.cp_number, COALESCE(cc.random_order, 0)
            FROM courses c
            LEFT JOIN course_controls cc ON cc.course_id = c.id
            ORDER BY c.name COLLATE NOCASE ASC, cc.seq ASC
            "#,
        )
        .map_err(|e| format!("prepare list courses: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, String>(4).unwrap_or_else(|_| "[]".to_string()),
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, Option<i64>>(6)?,
                r.get::<_, Option<i64>>(7)?,
            ))
        })
        .map_err(|e| format!("query list courses: {e}"))?;
    let mut by_id: BTreeMap<i64, CourseRow> = BTreeMap::new();
    for row in rows {
        let (id, name, length_meters, climb_meters, legs_json, _seq, cp, random_flag) =
            row.map_err(|e| format!("read course row: {e}"))?;
        let entry = by_id.entry(id).or_insert(CourseRow {
            id,
            name,
            controls: Vec::new(),
            random_order: Vec::new(),
            length_meters,
            climb_meters,
            leg_meters: decode_leg_meters(&legs_json),
        });
        if let Some(cp_number) = cp {
            entry.controls.push(cp_number);
            entry.random_order.push(random_flag.unwrap_or(0) as i32);
        }
    }
    for entry in by_id.values_mut() {
        // SQLite stores our group ids as-is; do not reinterpret 0/1 as legacy bool runs
        // (that would collapse adjacent clusters like [1,1,2,2] if ever remapped wrongly).
        entry.random_order = crate::course_order::normalize_cluster_groups(
            entry.controls.len(),
            &entry.random_order,
        );
    }
    let mut out: Vec<CourseRow> = by_id.into_values().collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

fn replace_course_controls_tx(
    tx: &rusqlite::Transaction<'_>,
    course_id: i64,
    name: &str,
    controls: &[i64],
    random_order: &[i32],
) -> Result<(), String> {
    let flags = crate::course_order::normalize_cluster_groups(controls.len(), random_order);
    tx.execute(
        "DELETE FROM course_controls WHERE course_id = ?",
        params![course_id],
    )
    .map_err(|e| format!("replace course controls «{name}»: {e}"))?;
    for (idx, cp) in controls.iter().enumerate() {
        let flag = flags[idx] as i64;
        tx.execute(
            "INSERT INTO course_controls(course_id, seq, cp_number, random_order) VALUES(?, ?, ?, ?)",
            params![course_id, (idx as i64) + 1, cp, flag],
        )
        .map_err(|e| format!("insert CP {cp} for «{name}»: {e}"))?;
    }
    Ok(())
}

fn normalize_course_controls(controls: &[i64]) -> Result<Vec<i64>, String> {
    if controls.is_empty() {
        return Err("Укажите хотя бы один КП.".to_string());
    }
    let mut out = Vec::with_capacity(controls.len());
    for cp in controls {
        if *cp <= 0 {
            return Err(format!("Номер КП должен быть > 0, получено {cp}."));
        }
        out.push(*cp);
    }
    Ok(out)
}

pub fn save_course(
    conn: &Connection,
    course_id: Option<i64>,
    name: String,
    controls: Vec<i64>,
    random_order: Vec<i32>,
) -> Result<CourseRow, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Укажите название дистанции.".to_string());
    }
    let controls = normalize_course_controls(&controls)?;
    let random_order = crate::course_order::parse_cluster_groups(&random_order, controls.len());
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("save course transaction: {e}"))?;
    let exists = tx
        .query_row(
            "SELECT id FROM courses WHERE name = ? COLLATE NOCASE LIMIT 1",
            params![name],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(|e| format!("check course name: {e}"))?;
    if let Some(existing_id) = exists {
        if course_id != Some(existing_id) {
            return Err(format!("Дистанция «{name}» уже есть."));
        }
    }
    let (old_controls, old_random): (Vec<i64>, Vec<i32>) = if let Some(id) = course_id {
        course_controls_with_order_tx(&tx, id)?
    } else {
        (Vec::new(), Vec::new())
    };
    let id = if let Some(id) = course_id {
        let changed = tx
            .execute(
                "UPDATE courses SET name = ? WHERE id = ?",
                params![name, id],
            )
            .map_err(|e| format!("update course: {e}"))?;
        if changed == 0 {
            return Err(format!("Дистанция id={id} не найдена"));
        }
        id
    } else {
        tx.execute("INSERT INTO courses(name) VALUES(?)", params![name])
            .map_err(|e| format!("insert course: {e}"))?;
        tx.last_insert_rowid()
    };
    replace_course_controls_tx(&tx, id, &name, &controls, &random_order)?;
    // Длины/перегоны из IOF зависят от последовательности КП, не от флагов грозди.
    let _ = old_random;
    let keep_geometry = old_controls == controls;
    if !keep_geometry {
        tx.execute(
            "UPDATE courses SET length_meters = NULL, climb_meters = NULL, legs_json = '[]' WHERE id = ?",
            params![id],
        )
        .map_err(|e| format!("clear course geometry: {e}"))?;
    }
    let (length_meters, climb_meters, legs_json): (Option<i64>, Option<i64>, String) = tx
        .query_row(
            "SELECT length_meters, climb_meters, legs_json FROM courses WHERE id = ?",
            params![id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get::<_, String>(2).unwrap_or_else(|_| "[]".to_string()),
                ))
            },
        )
        .map_err(|e| format!("load course geometry: {e}"))?;
    tx.commit()
        .map_err(|e| format!("commit save course: {e}"))?;
    Ok(CourseRow {
        id,
        name,
        controls,
        random_order,
        length_meters,
        climb_meters,
        leg_meters: decode_leg_meters(&legs_json),
    })
}

pub fn delete_course(conn: &Connection, course_id: i64) -> Result<(), String> {
    conn.execute(
        "DELETE FROM leg_exclusion_rules WHERE course_id = ?",
        params![course_id],
    )
    .map_err(|e| format!("delete course exclusion rules: {e}"))?;
    conn.execute(
        "DELETE FROM course_controls WHERE course_id = ?",
        params![course_id],
    )
    .map_err(|e| format!("delete course controls: {e}"))?;
    let changed = conn
        .execute("DELETE FROM courses WHERE id = ?", params![course_id])
        .map_err(|e| format!("delete course: {e}"))?;
    if changed == 0 {
        return Err(format!("Дистанция id={course_id} не найдена"));
    }
    Ok(())
}

struct ParsedCourse {
    name: String,
    controls: Vec<i64>,
    random_order: Vec<i32>,
    length_meters: Option<i64>,
    climb_meters: Option<i64>,
    leg_meters: Vec<Option<i64>>,
}

impl ParsedCourse {
    fn from_txt(name: String, controls: Vec<i64>) -> Self {
        Self {
            name,
            controls,
            random_order: Vec::new(),
            length_meters: None,
            climb_meters: None,
            leg_meters: Vec::new(),
        }
    }

    fn from_iof(course: crate::iof_course::IofCourse) -> Self {
        let random_order = crate::course_order::cluster_groups_from_flags(
            course.controls.len(),
            &course.random_order,
        );
        Self {
            name: course.name,
            controls: course.controls,
            random_order,
            length_meters: course.length_meters,
            climb_meters: course.climb_meters,
            leg_meters: course.leg_meters,
        }
    }
}

fn is_start_or_finish_token(token: &str) -> bool {
    let t = token.trim();
    if t.len() < 2 {
        return false;
    }
    let first = t.as_bytes()[0].to_ascii_uppercase();
    (first == b'S' || first == b'F') && t[1..].bytes().all(|c| c.is_ascii_digit())
}

fn is_dash_course_path(value: &str) -> bool {
    let parts: Vec<&str> = value
        .split('-')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    parts.len() >= 3
        && (is_start_or_finish_token(parts[0]) || is_start_or_finish_token(parts[parts.len() - 1]))
}

fn split_course_fields(line: &str) -> Vec<String> {
    let delimiter = if line.contains('\t') {
        '\t'
    } else if line.matches(';').count() >= line.matches(',').count() {
        ';'
    } else {
        ','
    };
    let cols: Vec<String> = line
        .split(delimiter)
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect();
    if !cols.is_empty() {
        cols
    } else {
        line.split_whitespace()
            .map(|part| part.trim().to_string())
            .filter(|part| !part.is_empty())
            .collect()
    }
}

fn parse_dash_course_path(path: &str, source_row: i64) -> Result<Vec<i64>, String> {
    let mut controls = Vec::new();
    for token in path.split('-') {
        let token = token.trim();
        if token.is_empty() || is_start_or_finish_token(token) {
            continue;
        }
        let cp = token
            .parse::<i64>()
            .map_err(|_| format!("Строка {source_row}: некорректный номер КП «{token}»"))?;
        if cp <= 0 {
            return Err(format!("Строка {source_row}: номер КП должен быть > 0"));
        }
        controls.push(cp);
    }
    Ok(controls)
}

fn parse_simple_course_controls(cols: &[String], source_row: i64) -> Result<Vec<i64>, String> {
    let mut controls = Vec::new();
    for raw in cols {
        for token in raw.split(|c: char| c == ',' || c.is_whitespace()) {
            let token = token.trim();
            if token.is_empty() {
                continue;
            }
            let cp = token
                .parse::<i64>()
                .map_err(|_| format!("Строка {source_row}: некорректный номер КП «{token}»"))?;
            if cp <= 0 {
                return Err(format!("Строка {source_row}: номер КП должен быть > 0"));
            }
            controls.push(cp);
        }
    }
    Ok(controls)
}

fn parse_course_file_rows(csv_content: &str) -> Result<Vec<ParsedCourse>, String> {
    let mut parsed = Vec::new();
    let mut seen: BTreeMap<String, i64> = BTreeMap::new();
    for (idx, raw_line) in csv_content.lines().enumerate() {
        let source_row = idx as i64 + 1;
        let line = raw_line.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }
        let cols = split_course_fields(line);
        if cols.is_empty() {
            continue;
        }
        let name = cols[0].clone();
        if idx == 0
            && (name.eq_ignore_ascii_case("название")
                || name.eq_ignore_ascii_case("дистанция")
                || name.eq_ignore_ascii_case("course")
                || name.eq_ignore_ascii_case("name"))
        {
            continue;
        }
        if name.is_empty() {
            return Err(format!("Строка {source_row}: не указано название дистанции"));
        }
        let key = course_key(&name);
        if let Some(prev) = seen.insert(key, source_row) {
            return Err(format!(
                "Строка {source_row}: дистанция «{name}» повторяется (ранее строка {prev})"
            ));
        }
        let controls = if let Some(path) = cols.iter().find(|col| is_dash_course_path(col)) {
            parse_dash_course_path(path, source_row)?
        } else {
            parse_simple_course_controls(&cols[1..], source_row)?
        };
        if controls.is_empty() {
            return Err(format!(
                "Строка {source_row}: у дистанции «{name}» нет контрольных пунктов"
            ));
        }
        parsed.push(ParsedCourse::from_txt(name, controls));
    }
    Ok(parsed)
}

pub fn import_courses_content(
    conn: &Connection,
    csv_content: &str,
    reset: bool,
) -> Result<CoursesImportSummary, String> {
    let xml = crate::iof_course::looks_like_iof_course_xml(csv_content);
    let iof_data = if xml {
        Some(crate::iof_course::parse_iof_course_data(csv_content)?)
    } else {
        None
    };
    let parsed = if let Some(ref data) = iof_data {
        data.courses
            .iter()
            .cloned()
            .map(ParsedCourse::from_iof)
            .collect::<Vec<_>>()
    } else {
        parse_course_file_rows(csv_content)?
    };

    if parsed.is_empty() {
        return Err("Файл дистанций пуст".to_string());
    }

    let existing = list_courses(conn)?;
    if xml && !reset && !existing.is_empty() {
        let pairs: Vec<(String, Vec<i64>, Vec<bool>)> = existing
            .iter()
            .map(|row| {
                (
                    row.name.clone(),
                    row.controls.clone(),
                    crate::course_order::groups_to_bool_flags(&row.random_order),
                )
            })
            .collect();
        let incoming: Vec<crate::iof_course::IofCourse> = parsed
            .iter()
            .map(|row| crate::iof_course::IofCourse {
                name: row.name.clone(),
                controls: row.controls.clone(),
                random_order: crate::course_order::groups_to_bool_flags(&row.random_order),
                length_meters: row.length_meters,
                climb_meters: row.climb_meters,
                leg_meters: row.leg_meters.clone(),
            })
            .collect();
        if crate::iof_course::courses_need_replace(&pairs, &incoming) {
            return Err(format!(
                "{}: Порядок КП в XML не совпадает с загруженными дистанциями.",
                crate::iof_course::IOF_COURSE_MISMATCH
            ));
        }
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| format!("courses transaction: {e}"))?;
        let mut imported_rows = 0_i64;
        for course in &parsed {
            upsert_imported_course_tx(&tx, course, false)?;
            imported_rows += 1;
        }
        let total_rows: i64 = tx
            .query_row("SELECT COUNT(*) FROM courses", [], |r| r.get(0))
            .map_err(|e| format!("count courses: {e}"))?;
        tx.commit()
            .map_err(|e| format!("commit courses import: {e}"))?;
        if let Some(data) = iof_data.as_ref() {
            apply_iof_map_geometry(
                conn,
                data.map_scale_denominator,
                &data.control_positions_mm,
            )?;
        }
        return Ok(CoursesImportSummary {
            imported_rows,
            total_rows,
        });
    }

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("courses transaction: {e}"))?;
    if reset {
        tx.execute("DELETE FROM leg_exclusion_rules WHERE course_id IS NOT NULL", [])
            .map_err(|e| format!("clear course exclusion rules: {e}"))?;
        tx.execute("DELETE FROM course_controls", [])
            .map_err(|e| format!("clear course_controls: {e}"))?;
        tx.execute("DELETE FROM courses", [])
            .map_err(|e| format!("clear courses: {e}"))?;
    }

    let mut imported_rows = 0_i64;
    for course in &parsed {
        upsert_imported_course_tx(&tx, course, true)?;
        imported_rows += 1;
    }

    let total_rows: i64 = tx
        .query_row("SELECT COUNT(*) FROM courses", [], |r| r.get(0))
        .map_err(|e| format!("count courses: {e}"))?;
    tx.commit()
        .map_err(|e| format!("commit courses import: {e}"))?;
    if let Some(data) = iof_data.as_ref() {
        apply_iof_map_geometry(
            conn,
            data.map_scale_denominator,
            &data.control_positions_mm,
        )?;
    }
    Ok(CoursesImportSummary {
        imported_rows,
        total_rows,
    })
}

fn upsert_imported_course_tx(
    tx: &rusqlite::Transaction<'_>,
    course: &ParsedCourse,
    replace_controls: bool,
) -> Result<(), String> {
    let existing_meta = tx
        .query_row(
            "SELECT id, length_meters, climb_meters, legs_json FROM courses WHERE name = ? COLLATE NOCASE LIMIT 1",
            params![course.name],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, String>(3).unwrap_or_else(|_| "[]".to_string()),
                ))
            },
        )
        .optional()
        .map_err(|e| format!("load course «{}»: {e}", course.name))?;
    let existing = match existing_meta {
        Some((id, length, climb, legs)) => {
            let (controls, random_order) = course_controls_with_order_tx(tx, id)?;
            Some((id, controls, random_order, length, climb, legs))
        }
        None => None,
    };

    tx.execute(
        r#"
        INSERT INTO courses(name, length_meters, climb_meters, legs_json)
        VALUES(?, NULL, NULL, '[]')
        ON CONFLICT(name) DO UPDATE SET name=excluded.name
        "#,
        params![course.name],
    )
    .map_err(|e| format!("upsert course «{}»: {e}", course.name))?;
    let course_id: i64 = tx
        .query_row(
            "SELECT id FROM courses WHERE name = ? COLLATE NOCASE LIMIT 1",
            params![course.name],
            |r| r.get(0),
        )
        .map_err(|e| format!("load course id «{}»: {e}", course.name))?;
    if replace_controls || existing.is_none() {
        replace_course_controls_tx(
            tx,
            course_id,
            &course.name,
            &course.controls,
            &course.random_order,
        )?;
    }
    let same = existing
        .as_ref()
        .map(|row| row.1 == course.controls && row.2 == course.random_order)
        .unwrap_or(false);
    let length = course
        .length_meters
        .or(if same {
            existing.as_ref().and_then(|row| row.3)
        } else {
            None
        });
    let climb = course
        .climb_meters
        .or(if same {
            existing.as_ref().and_then(|row| row.4)
        } else {
            None
        });
    let legs = if course.leg_meters.iter().any(Option::is_some) {
        course.leg_meters.clone()
    } else if same {
        decode_leg_meters(&existing.as_ref().map(|row| row.5.clone()).unwrap_or_default())
    } else {
        Vec::new()
    };
    tx.execute(
        "UPDATE courses SET length_meters = ?, climb_meters = ?, legs_json = ? WHERE id = ?",
        params![length, climb, encode_leg_meters(&legs), course_id],
    )
    .map_err(|e| format!("update course geometry «{}»: {e}", course.name))?;
    Ok(())
}

fn course_controls_with_order_tx(
    tx: &rusqlite::Transaction<'_>,
    course_id: i64,
) -> Result<(Vec<i64>, Vec<i32>), String> {
    let mut stmt = tx
        .prepare(
            "SELECT cp_number, COALESCE(random_order, 0) FROM course_controls WHERE course_id = ? ORDER BY seq ASC",
        )
        .map_err(|e| format!("prepare course controls: {e}"))?;
    let rows = stmt
        .query_map(params![course_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })
        .map_err(|e| format!("query course controls: {e}"))?;
    let mut controls = Vec::new();
    let mut random_order = Vec::new();
    for row in rows {
        let (cp, flag) = row.map_err(|e| format!("read course control: {e}"))?;
        controls.push(cp);
        random_order.push(flag as i32);
    }
    random_order =
        crate::course_order::normalize_cluster_groups(controls.len(), &random_order);
    Ok((controls, random_order))
}

pub fn query_format_cp_type_rules(
    conn: &Connection,
) -> Result<Vec<FormatCpTypeRulesBundle>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT
                f.id,
                f.format_name,
                r.cp_type_id,
                t.type_name,
                r.max_count
            FROM format_cp_type_rules r
            JOIN start_protocol_formats f ON f.id = r.format_id
            JOIN cp_legend_types t ON t.id = r.cp_type_id
            ORDER BY f.format_name COLLATE NOCASE ASC, t.type_name COLLATE NOCASE ASC
            "#,
        )
        .map_err(|e| format!("prepare format_cp_type_rules query: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<i64>>(4)?,
            ))
        })
        .map_err(|e| format!("query format_cp_type_rules: {e}"))?;

    let mut by_format: BTreeMap<i64, FormatCpTypeRulesBundle> = BTreeMap::new();
    for row in rows {
        let (format_id, format_name, cp_type_id, cp_type_name, max_count) =
            row.map_err(|e| format!("read format_cp_type_rules row: {e}"))?;
        let entry = by_format.entry(format_id).or_insert_with(|| FormatCpTypeRulesBundle {
            format_id,
            format_name: format_name.clone(),
            rules: Vec::new(),
        });
        entry.rules.push(FormatCpTypeRuleItem {
            cp_type_id,
            cp_type_name,
            max_count,
        });
    }
    Ok(by_format.into_values().collect())
}

pub fn set_format_cp_type_rules(
    conn: &Connection,
    format_id: i64,
    rules: Vec<FormatCpTypeRuleInput>,
) -> Result<Vec<FormatCpTypeRulesBundle>, String> {
    require_format_id(conn, format_id)?;

    let mut unique: BTreeMap<i64, Option<i64>> = BTreeMap::new();
    for rule in rules {
        if rule.cp_type_id <= 0 {
            return Err("Некорректный id типа КП".to_string());
        }
        let max_count = match rule.max_count {
            None => None,
            Some(n) if n > 0 => Some(n),
            Some(_) => {
                return Err(
                    "Максимальное количество КП должно быть пустым или целым числом ≥ 1"
                        .to_string(),
                )
            }
        };
        let exists: Option<i64> = conn
            .query_row(
                "SELECT id FROM cp_legend_types WHERE id = ? LIMIT 1",
                params![rule.cp_type_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("check cp type for rule: {e}"))?;
        if exists.is_none() {
            return Err(format!("Тип КП id={} не найден", rule.cp_type_id));
        }
        unique.insert(rule.cp_type_id, max_count);
    }

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("format_cp_type_rules transaction: {e}"))?;
    tx.execute(
        "DELETE FROM format_cp_type_rules WHERE format_id = ?",
        params![format_id],
    )
    .map_err(|e| format!("clear format_cp_type_rules: {e}"))?;
    for (cp_type_id, max_count) in unique {
        tx.execute(
            r#"
            INSERT INTO format_cp_type_rules(format_id, cp_type_id, max_count)
            VALUES(?, ?, ?)
            "#,
            params![format_id, cp_type_id, max_count],
        )
        .map_err(|e| format!("insert format_cp_type_rule: {e}"))?;
    }
    tx.commit()
        .map_err(|e| format!("commit format_cp_type_rules: {e}"))?;
    query_format_cp_type_rules(conn)
}

pub fn delete_format_cp_type_rules(
    conn: &Connection,
    format_id: i64,
) -> Result<Vec<FormatCpTypeRulesBundle>, String> {
    require_format_id(conn, format_id)?;
    conn.execute(
        "DELETE FROM format_cp_type_rules WHERE format_id = ?",
        params![format_id],
    )
    .map_err(|e| format!("delete format_cp_type_rules: {e}"))?;
    query_format_cp_type_rules(conn)
}

pub fn query_format_settings(conn: &Connection) -> Result<Vec<FormatSettings>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT
                f.id,
                f.format_name,
                fs.control_minutes,
                fs.penalty_per_minute,
                fs.dq_minutes,
                fs.finish_cp,
                fs.competition_start_time
            FROM start_protocol_formats f
            LEFT JOIN format_settings fs ON fs.format_id = f.id
            ORDER BY f.format_name COLLATE NOCASE ASC
            "#,
        )
        .map_err(|e| format!("prepare format settings query: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(FormatSettings {
                format_id: r.get(0)?,
                format_name: r.get(1)?,
                control_minutes: r.get(2)?,
                penalty_per_minute: r.get(3)?,
                dq_minutes: r.get(4)?,
                finish_cp: r.get(5)?,
                competition_start_time: r.get(6)?,
            })
        })
        .map_err(|e| format!("query format settings: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read format settings row: {e}"))?);
    }
    Ok(out)
}

pub fn set_format_settings(
    conn: &Connection,
    format_id: i64,
    control_minutes: Option<i64>,
    penalty_per_minute: Option<i64>,
    dq_minutes: Option<i64>,
    finish_cp: Option<i64>,
    competition_start_time: Option<String>,
) -> Result<FormatSettings, String> {
    let format_name: String = conn
        .query_row(
            "SELECT format_name FROM start_protocol_formats WHERE id = ? LIMIT 1",
            params![format_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check format for settings: {e}"))?
        .ok_or_else(|| format!("Формат id={format_id} не найден"))?;

    for (label, value) in [
        ("control_minutes", control_minutes),
        ("penalty_per_minute", penalty_per_minute),
        ("dq_minutes", dq_minutes),
        ("finish_cp", finish_cp),
    ] {
        if let Some(v) = value {
            if v < 0 {
                return Err(format!("{label} не может быть отрицательным"));
            }
        }
    }

    let normalized_start_time = match competition_start_time {
        None => None,
        Some(raw) => {
            let normalized = normalize_competition_time(&raw)?;
            if normalized.is_empty() {
                None
            } else {
                Some(normalized)
            }
        }
    };

    if control_minutes.is_none()
        && penalty_per_minute.is_none()
        && dq_minutes.is_none()
        && finish_cp.is_none()
        && normalized_start_time.is_none()
    {
        conn.execute(
            "DELETE FROM format_settings WHERE format_id = ?",
            params![format_id],
        )
        .map_err(|e| format!("cleanup empty format settings: {e}"))?;
    } else {
        conn.execute(
            r#"
            INSERT INTO format_settings(
                format_id, control_minutes, penalty_per_minute, dq_minutes, finish_cp, competition_start_time
            ) VALUES(?, ?, ?, ?, ?, ?)
            ON CONFLICT(format_id) DO UPDATE SET
                control_minutes=excluded.control_minutes,
                penalty_per_minute=excluded.penalty_per_minute,
                dq_minutes=excluded.dq_minutes,
                finish_cp=excluded.finish_cp,
                competition_start_time=excluded.competition_start_time
            "#,
            params![
                format_id,
                control_minutes,
                penalty_per_minute,
                dq_minutes,
                finish_cp,
                normalized_start_time
            ],
        )
        .map_err(|e| format!("upsert format settings: {e}"))?;
    }

    Ok(FormatSettings {
        format_id,
        format_name,
        control_minutes,
        penalty_per_minute,
        dq_minutes,
        finish_cp,
        competition_start_time: normalized_start_time,
    })
}

fn resolve_start_protocol_format(
    conn: &Connection,
    format_id: Option<i64>,
) -> Result<(Option<i64>, String), String> {
    match format_id {
        Some(fid) => {
            let fname: String = conn
                .query_row(
                    "SELECT format_name FROM start_protocol_formats WHERE id = ? LIMIT 1",
                    params![fid],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| format!("resolve format by id: {e}"))?
                .ok_or_else(|| format!("Формат id={fid} не найден"))?;
            Ok((Some(fid), fname))
        }
        None => Ok((None, String::new())),
    }
}

fn load_start_protocol_row(conn: &Connection, entry_id: i64) -> Result<StartProtocolRow, String> {
    let orient = get_settings(conn)
        .map(|s| is_course_order_kind(&s.sport_kind))
        .unwrap_or(false);
    let (missing_format_expr, incomplete_expr) = start_protocol_flag_exprs(orient);
    let query = format!(
        r#"
        SELECT
            {START_PROTOCOL_ROW_SELECT},
            {incomplete_expr} as is_incomplete,
            {missing_format_expr} as missing_format
        FROM start_protocol sp
        WHERE sp.id = ?
        "#
    );
    conn.query_row(&query, params![entry_id], |r| map_start_protocol_row(r, 14, 15))
        .map_err(|e| format!("load start protocol entry: {e}"))
        .and_then(|mut row| {
            attach_start_protocol_courses(conn, std::slice::from_mut(&mut row))?;
            Ok(row)
        })
}

fn next_team_id(conn: &Connection) -> Result<i64, String> {
    conn.query_row(
        "SELECT COALESCE(MAX(team_id), 0) + 1 FROM start_protocol",
        [],
        |r| r.get(0),
    )
    .map_err(|e| format!("allocate team_id: {e}"))
}

fn cleanup_singleton_teams(conn: &Connection, team_ids: &[i64]) -> Result<(), String> {
    for &team_id in team_ids {
        if team_id <= 0 {
            continue;
        }
        let size: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM start_protocol WHERE team_id = ?",
                params![team_id],
                |r| r.get(0),
            )
            .map_err(|e| format!("count team members: {e}"))?;
        if size < 2 {
            conn.execute(
                "UPDATE start_protocol SET team_id = NULL WHERE team_id = ?",
                params![team_id],
            )
            .map_err(|e| format!("clear singleton team: {e}"))?;
        }
    }
    Ok(())
}

/// Merge selected start-protocol entries into one team. Same non-empty format required.
pub fn merge_start_protocol_team(
    conn: &Connection,
    entry_ids: Vec<i64>,
) -> Result<i64, String> {
    let mut ids: Vec<i64> = entry_ids
        .into_iter()
        .filter(|id| *id > 0)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    ids.sort_unstable();
    if ids.len() < 2 {
        return Err("Выберите минимум двух участников одного формата".to_string());
    }

    let mut format_id: Option<i64> = None;
    let mut existing_team_ids: Vec<i64> = Vec::new();
    for id in &ids {
        let row: (Option<i64>, Option<i64>, String) = conn
            .query_row(
                "SELECT format_id, team_id, format_name FROM start_protocol WHERE id = ? LIMIT 1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| format!("load entry for team merge: {e}"))?
            .ok_or_else(|| format!("Запись стартового протокола id={id} не найдена"))?;
        let (fid, team_id, fname) = row;
        let fid = fid.filter(|v| *v > 0).ok_or_else(|| {
            format!("У участника без формата нельзя создать команду (id={id}, «{fname}»)")
        })?;
        match format_id {
            None => format_id = Some(fid),
            Some(current) if current != fid => {
                return Err(
                    "Объединять в команду можно только участников одного формата".to_string(),
                );
            }
            _ => {}
        }
        if let Some(tid) = team_id {
            if tid > 0 && !existing_team_ids.contains(&tid) {
                existing_team_ids.push(tid);
            }
        }
    }

    let team_id = if let Some(first) = existing_team_ids.first().copied() {
        // Prefer an already used team id; pull in members of all selected teams.
        first
    } else {
        next_team_id(conn)?
    };

    // If merging several existing teams, reassign everyone from those teams too.
    if existing_team_ids.len() > 1 {
        for &old_tid in &existing_team_ids {
            if old_tid == team_id {
                continue;
            }
            conn.execute(
                "UPDATE start_protocol SET team_id = ? WHERE team_id = ?",
                params![team_id, old_tid],
            )
            .map_err(|e| format!("merge existing teams: {e}"))?;
        }
    }

    for id in &ids {
        conn.execute(
            "UPDATE start_protocol SET team_id = ? WHERE id = ?",
            params![team_id, id],
        )
        .map_err(|e| format!("assign team_id: {e}"))?;
    }

    Ok(team_id)
}

pub fn leave_start_protocol_team(conn: &Connection, entry_id: i64) -> Result<(), String> {
    let team_id: Option<i64> = conn
        .query_row(
            "SELECT team_id FROM start_protocol WHERE id = ? LIMIT 1",
            params![entry_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("load team for leave: {e}"))?
        .ok_or_else(|| format!("Запись стартового протокола id={entry_id} не найдена"))?;

    let Some(team_id) = team_id.filter(|v| *v > 0) else {
        return Ok(());
    };

    conn.execute(
        "UPDATE start_protocol SET team_id = NULL WHERE id = ?",
        params![entry_id],
    )
    .map_err(|e| format!("leave team: {e}"))?;
    cleanup_singleton_teams(conn, &[team_id])?;
    Ok(())
}

pub fn leave_start_protocol_teams(
    conn: &Connection,
    entry_ids: Vec<i64>,
) -> Result<i64, String> {
    let mut left = 0_i64;
    let mut seen = HashSet::new();
    for entry_id in entry_ids {
        if entry_id <= 0 || !seen.insert(entry_id) {
            continue;
        }
        leave_start_protocol_team(conn, entry_id)?;
        left += 1;
    }
    Ok(left)
}

pub fn dissolve_start_protocol_team(conn: &Connection, team_id: i64) -> Result<(), String> {
    if team_id <= 0 {
        return Err("Некорректный team_id".to_string());
    }
    let changed = conn
        .execute(
            "UPDATE start_protocol SET team_id = NULL WHERE team_id = ?",
            params![team_id],
        )
        .map_err(|e| format!("dissolve team: {e}"))?;
    if changed == 0 {
        return Err(format!("Команда #{team_id} не найдена"));
    }
    Ok(())
}

pub fn add_start_protocol_entry(
    conn: &Connection,
    participant_id: String,
    name: String,
    format_id: Option<i64>,
    gender: Option<String>,
    birth_date_raw: Option<String>,
    course_name: Option<String>,
    chip_number: Option<i64>,
) -> Result<StartProtocolRow, String> {
    let pid = participant_id.trim().to_string();
    let name = name.trim().to_string();
    if pid.is_empty() || name.is_empty() {
        return Err("Поля id и имя обязательны".to_string());
    }
    let sfr = is_sfr_system(&get_settings(conn)?.punching_system);
    let resolved_chip = if sfr {
        default_chip_from_bib(&pid)
    } else {
        chip_number
            .filter(|value| *value > 0)
            .or_else(|| default_chip_from_bib(&pid))
    };
    if let Some(value) = resolved_chip {
        if !(1..=65_535).contains(&value) {
            return Err("Номер чипа должен быть от 1 до 65535".to_string());
        }
    }
    let orient = is_course_order_kind(&get_settings(conn)?.sport_kind);
    let course = course_name
        .as_ref()
        .map(|v| v.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|v| !v.is_empty());

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("add start protocol transaction: {e}"))?;
    if orient {
        if let Some((existing_id, _)) = find_protocol_by_bib_tx(&tx, &pid)? {
            if let Some(ref course) = course {
                let course = ensure_course_name_tx(&tx, course)?;
                link_protocol_course_tx(&tx, existing_id, &course)?;
                set_protocol_current_course_tx(&tx, existing_id, &course)?;
            }
            tx.execute(
                "UPDATE start_protocol SET name = ? WHERE id = ?",
                params![name, existing_id],
            )
            .map_err(|e| format!("update existing start protocol name: {e}"))?;
            set_protocol_chip_number_tx(&tx, existing_id, resolved_chip)?;
            ensure_unique_chip_numbers_tx(&tx)?;
            apply_placeholder_finish_names_from_protocol_tx(&tx)?;
            recalculate_tx(&tx)?;
            tx.commit()
                .map_err(|e| format!("commit add start protocol: {e}"))?;
            return load_start_protocol_row(conn, existing_id);
        }
    }

    let (resolved_format_id, format_name) = if let Some(ref course) = course {
        let course = ensure_course_name_tx(&tx, course)?;
        let fid = ensure_format_id_tx(&tx, &course)?;
        (Some(fid), course)
    } else {
        resolve_start_protocol_format(&*tx, format_id)?
    };
    let gender_clean = gender.and_then(|g| {
        let t = g.trim().to_string();
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    });
    let birth_raw_clean = birth_date_raw.and_then(|d| {
        let t = d.trim().to_string();
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    });
    let birth_iso = birth_raw_clean
        .as_ref()
        .and_then(|d| parse_birth_date_ru(d));

    tx.execute(
        r#"
        INSERT INTO start_protocol(
            participant_id, name, format_id, format_name, gender, birth_date_raw, birth_date_iso, source_row, chip_number
        ) VALUES(?, ?, ?, ?, ?, ?, ?, NULL, ?)
        "#,
        params![
            pid,
            name,
            resolved_format_id,
            format_name,
            gender_clean,
            birth_raw_clean,
            birth_iso,
            resolved_chip
        ],
    )
    .map_err(|e| {
        let msg = e.to_string();
        if msg.contains("UNIQUE") {
            format!("Уже есть запись с номером «{pid}» и именем «{name}»")
        } else {
            format!("add start protocol entry: {e}")
        }
    })?;
    let entry_id = tx.last_insert_rowid();
    if !format_name.is_empty() {
        link_protocol_course_tx(&tx, entry_id, &format_name)?;
    }
    ensure_unique_chip_numbers_tx(&tx)?;
    apply_placeholder_finish_names_from_protocol_tx(&tx)?;
    recalculate_tx(&tx)?;
    tx.commit()
        .map_err(|e| format!("commit add start protocol: {e}"))?;
    load_start_protocol_row(conn, entry_id)
}

pub fn update_start_protocol_entry(
    conn: &Connection,
    entry_id: i64,
    participant_id: String,
    name: String,
    format_id: Option<i64>,
    gender: Option<String>,
    birth_date_raw: Option<String>,
    course_name: Option<String>,
) -> Result<StartProtocolRow, String> {
    let pid = participant_id.trim().to_string();
    let name = name.trim().to_string();
    if pid.is_empty() || name.is_empty() {
        return Err("Поля id и имя обязательны".to_string());
    }
    let exists = conn
        .query_row(
            "SELECT format_id, team_id, participant_id, chip_number FROM start_protocol WHERE id = ? LIMIT 1",
            params![entry_id],
            |r| {
                Ok((
                    r.get::<_, Option<i64>>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("check start protocol entry exists: {e}"))?;
    let Some((old_format_id, old_team_id, old_pid, old_chip)) = exists else {
        return Err(format!("Запись стартового протокола id={entry_id} не найдена"));
    };

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("update start protocol transaction: {e}"))?;
    let course = course_name
        .as_ref()
        .map(|v| v.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|v| !v.is_empty());
    let (resolved_format_id, format_name) = if let Some(ref course) = course {
        let course = ensure_course_name_tx(&tx, course)?;
        let fid = ensure_format_id_tx(&tx, &course)?;
        (Some(fid), course)
    } else {
        resolve_start_protocol_format(&*tx, format_id)?
    };

    let gender_clean = gender.and_then(|g| {
        let t = g.trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    });
    let birth_raw_clean = birth_date_raw.and_then(|d| {
        let t = d.trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    });
    let birth_iso = birth_raw_clean
        .as_ref()
        .and_then(|d| parse_birth_date_ru(d));

    tx.execute(
        r#"
        UPDATE start_protocol
        SET participant_id = ?, name = ?, format_id = ?, format_name = ?, gender = ?, birth_date_raw = ?, birth_date_iso = ?
        WHERE id = ?
        "#,
        params![
            pid,
            name,
            resolved_format_id,
            format_name,
            gender_clean,
            birth_raw_clean,
            birth_iso,
            entry_id
        ],
    )
    .map_err(|e| {
        let msg = e.to_string();
        if msg.contains("UNIQUE") {
            format!("Уже есть запись с чипом «{pid}» и именем «{name}»")
        } else {
            format!("update start protocol entry: {e}")
        }
    })?;
    if !format_name.is_empty() {
        link_protocol_course_tx(&tx, entry_id, &format_name)?;
    }
    let old_bib = default_chip_from_bib(&old_pid);
    let new_bib = default_chip_from_bib(&pid);
    let sfr = is_sfr_system(&get_settings(conn)?.punching_system);
    if sfr || old_chip.is_none() || old_chip == old_bib {
        set_protocol_chip_number_tx(&tx, entry_id, new_bib)?;
        ensure_unique_chip_numbers_tx(&tx)?;
    }
    apply_placeholder_finish_names_from_protocol_tx(&tx)?;
    recalculate_tx(&tx)?;
    tx.commit()
        .map_err(|e| format!("commit update start protocol: {e}"))?;

    if old_format_id != resolved_format_id {
        if let Some(team_id) = old_team_id.filter(|v| *v > 0) {
            conn.execute(
                "UPDATE start_protocol SET team_id = NULL WHERE id = ?",
                params![entry_id],
            )
            .map_err(|e| format!("detach from team after format change: {e}"))?;
            cleanup_singleton_teams(conn, &[team_id])?;
        }
    }

    load_start_protocol_row(conn, entry_id)
}

pub fn delete_start_protocol_entry(conn: &Connection, entry_id: i64) -> Result<(), String> {
    conn.execute(
        "DELETE FROM start_protocol_courses WHERE protocol_id = ?",
        params![entry_id],
    )
    .map_err(|e| format!("delete start protocol courses: {e}"))?;
    let changed = conn
        .execute("DELETE FROM start_protocol WHERE id = ?", params![entry_id])
        .map_err(|e| format!("delete start protocol entry: {e}"))?;
    if changed == 0 {
        return Err(format!("Запись стартового протокола id={entry_id} не найдена"));
    }
    Ok(())
}

pub fn delete_finish_participant(
    conn: &mut Connection,
    finish_participant_id: i64,
) -> Result<(), String> {
    if finish_participant_id <= 0 {
        return Err("Не указана запись финишного протокола".to_string());
    }
    let tx = conn
        .transaction()
        .map_err(|e| format!("start delete finish transaction: {e}"))?;
    let changed = tx
        .execute(
            "DELETE FROM participants WHERE id = ?",
            params![finish_participant_id],
        )
        .map_err(|e| format!("delete finish participant: {e}"))?;
    if changed == 0 {
        return Err(format!(
            "Запись финишного протокола id={finish_participant_id} не найдена"
        ));
    }
    recalculate_tx(&tx)?;
    tx.commit()
        .map_err(|e| format!("commit delete finish: {e}"))?;
    Ok(())
}

const COPY_PUNCHES: &str = "copy_punches";

#[derive(Debug, Serialize, Clone)]
pub struct TeamPunchCopyPerson {
    pub bib: String,
    pub name: String,
    pub has_finish: bool,
    pub mark_count: i64,
    pub finish_participant_id: Option<i64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct TeamPunchCopyOptions {
    pub current_bib: String,
    pub current_name: String,
    pub current_finish_id: Option<i64>,
    pub current_mark_count: i64,
    pub teammates: Vec<TeamPunchCopyPerson>,
}

pub fn team_punch_copy_options(
    conn: &Connection,
    result_id: i64,
) -> Result<TeamPunchCopyOptions, String> {
    require_rogaine_punch_copy(conn)?;
    let (bib, name, finish_id): (String, String, Option<i64>) = conn
        .query_row(
            "SELECT participant_id, name, finish_participant_id FROM results WHERE id = ?",
            params![result_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| format!("load result {result_id}: {e}"))?
        .ok_or_else(|| format!("result id {result_id} not found"))?;
    let current_mark_count = match finish_id {
        Some(id) => mark_count(conn, id)?,
        None => 0,
    };
    let team_id = start_protocol_team_id(conn, &bib)?;
    let teammates = if let Some(team_id) = team_id {
        list_team_punch_copy_people(conn, team_id, &bib)?
    } else {
        Vec::new()
    };
    Ok(TeamPunchCopyOptions {
        current_bib: bib,
        current_name: name,
        current_finish_id: finish_id,
        current_mark_count,
        teammates,
    })
}

pub fn lookup_team_punch_copy_person(
    conn: &Connection,
    bib: &str,
) -> Result<TeamPunchCopyPerson, String> {
    require_rogaine_punch_copy(conn)?;
    let logical = parse_logical_bib(bib)
        .filter(|id| *id > 0)
        .ok_or_else(|| format!("Некорректный номер «{bib}»"))?;
    let (stored_bib, name): (String, String) = conn
        .query_row(
            r#"
            SELECT participant_id, name
            FROM start_protocol
            WHERE CAST(TRIM(participant_id) AS INTEGER) = ?
            ORDER BY id
            LIMIT 1
            "#,
            params![logical],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("lookup person: {e}"))?
        .ok_or_else(|| format!("№ {logical} нет в стартовом протоколе"))?;
    let existing = finishes_for_bib(conn, logical)?;
    if existing.len() > 1 {
        return Err(format!(
            "У № {logical} несколько записей финиша — сначала разберите конфликт"
        ));
    }
    let (finish_id, mark_count) = if let Some((id, _)) = existing.first() {
        (*id, mark_count(conn, *id)?)
    } else {
        (0, 0)
    };
    Ok(TeamPunchCopyPerson {
        bib: stored_bib,
        name,
        has_finish: finish_id > 0,
        mark_count,
        finish_participant_id: if finish_id > 0 { Some(finish_id) } else { None },
    })
}

pub fn copy_team_punches(
    conn: &mut Connection,
    source_finish_id: i64,
    target_bib: &str,
) -> Result<String, String> {
    require_rogaine_punch_copy(conn)?;
    if source_finish_id <= 0 {
        return Err("Не указан источник отметок".to_string());
    }
    let target_logical = parse_logical_bib(target_bib)
        .filter(|id| *id > 0)
        .ok_or_else(|| format!("Некорректный номер «{target_bib}»"))?;
    let (
        source_bib,
        source_name,
        source_course,
        source_start_station,
        source_start_time,
    ): (String, String, String, i64, String) = conn
        .query_row(
            r#"
            SELECT participant_id, name, IFNULL(course_name, ''), start_station_id, start_time
            FROM participants
            WHERE id = ?
            "#,
            params![source_finish_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(|e| format!("load source finish: {e}"))?
        .ok_or_else(|| "Запись финиша источника не найдена".to_string())?;
    let source_marks = mark_count(conn, source_finish_id)?;
    if source_marks <= 0 {
        return Err("У напарника нет отметок".to_string());
    }
    let source_logical = parse_logical_bib(&source_bib).unwrap_or(0);
    if source_logical == target_logical {
        return Err("Нельзя скопировать отметки на того же участника".to_string());
    }
    let (target_bib_stored, target_name, target_format): (String, String, String) = conn
        .query_row(
            r#"
            SELECT participant_id, name, IFNULL(format_name, '')
            FROM start_protocol
            WHERE CAST(TRIM(participant_id) AS INTEGER) = ?
            ORDER BY id
            LIMIT 1
            "#,
            params![target_logical],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| format!("lookup start protocol: {e}"))?
        .ok_or_else(|| format!("№ {target_logical} нет в стартовом протоколе"))?;
    let existing = finishes_for_bib(conn, target_logical)?;
    if existing.len() > 1 {
        return Err(format!(
            "У № {target_logical} несколько записей финиша — сначала разберите конфликт"
        ));
    }
    let tx = conn
        .transaction()
        .map_err(|e| format!("start copy punches transaction: {e}"))?;
    let created = existing.is_empty();
    let target_finish_id = if let Some((keep_id, chip_raw)) = existing.first().cloned() {
        let uid = chip_raw
            .filter(|uid| !uid.is_empty() && !is_team_copy_uid(uid))
            .unwrap_or_else(|| format!("COPY{target_logical}"));
        tx.execute(
            r#"
            UPDATE participants
            SET chip_raw_id = ?, name = ?, start_station_id = ?, start_time = ?, course_name = ?
            WHERE id = ?
            "#,
            params![
                uid,
                target_name,
                source_start_station,
                source_start_time,
                if source_course.is_empty() {
                    target_format.clone()
                } else {
                    source_course.clone()
                },
                keep_id
            ],
        )
        .map_err(|e| format!("update target finish: {e}"))?;
        tx.execute(
            "DELETE FROM marks_raw WHERE finish_participant_id = ?",
            params![keep_id],
        )
        .map_err(|e| format!("clear target marks: {e}"))?;
        keep_id
    } else {
        let course = if source_course.is_empty() {
            target_format.clone()
        } else {
            source_course.clone()
        };
        tx.execute(
            r#"
            INSERT INTO participants(
                participant_id, chip_raw_id, name, start_station_id, start_time, source_row, course_name
            ) VALUES(?, ?, ?, ?, ?, 0, ?)
            "#,
            params![
                target_bib_stored,
                format!("COPY{target_logical}"),
                target_name,
                source_start_station,
                source_start_time,
                course
            ],
        )
        .map_err(|e| format!("insert target finish: {e}"))?;
        tx.last_insert_rowid()
    };
    tx.execute(
        r#"
        INSERT INTO marks_raw(finish_participant_id, seq, cp_number, mark_time)
        SELECT ?, seq, cp_number, mark_time
        FROM marks_raw
        WHERE finish_participant_id = ?
        "#,
        params![target_finish_id, source_finish_id],
    )
    .map_err(|e| format!("copy marks: {e}"))?;
    tx.execute(
        r#"
        DELETE FROM manual_corrections
        WHERE finish_participant_id = ?
          AND correction_type IN (?, ?)
        "#,
        params![target_finish_id, COPY_PUNCHES, DID_NOT_FINISH],
    )
    .map_err(|e| format!("clear copy note: {e}"))?;
    tx.execute(
        r#"
        INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
        VALUES(?, ?, ?)
        "#,
        params![
            target_finish_id,
            COPY_PUNCHES,
            json!({ "from_bib": source_bib }).to_string()
        ],
    )
    .map_err(|e| format!("save copy note: {e}"))?;
    recalculate_tx(&tx)?;
    tx.commit()
        .map_err(|e| format!("commit copy punches: {e}"))?;
    let who = if target_name.trim().is_empty() {
        format!("№ {target_logical}")
    } else {
        format!("№ {target_logical} {target_name}")
    };
    let from = if source_name.trim().is_empty() {
        format!("№ {source_bib}")
    } else {
        format!("№ {source_bib} {source_name}")
    };
    if created {
        Ok(format!(
            "{who} добавлен в финиш с отметками {from} ({source_marks} КП)."
        ))
    } else {
        Ok(format!(
            "Отметки {from} скопированы на {who} ({source_marks} КП)."
        ))
    }
}

pub fn mark_did_not_finish(conn: &mut Connection, bib: &str) -> Result<String, String> {
    let logical = parse_logical_bib(bib)
        .filter(|id| *id > 0)
        .ok_or_else(|| format!("Некорректный номер «{bib}»"))?;
    let (stored_bib, name, format_name): (String, String, String) = conn
        .query_row(
            r#"
            SELECT participant_id, name, IFNULL(format_name, '')
            FROM start_protocol
            WHERE CAST(TRIM(participant_id) AS INTEGER) = ?
            ORDER BY id
            LIMIT 1
            "#,
            params![logical],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| format!("lookup start protocol: {e}"))?
        .ok_or_else(|| format!("№ {logical} нет в стартовом протоколе"))?;
    let existing = finishes_for_bib(conn, logical)?;
    if existing.len() > 1 {
        return Err(format!(
            "У № {logical} несколько записей финиша — сначала разберите конфликт"
        ));
    }
    if let Some((id, _)) = existing.first() {
        let marks = mark_count(conn, *id)?;
        if marks > 0 {
            return Err(format!(
                "У № {logical} уже есть отметки. Сначала удалите финиш, если это ошибка."
            ));
        }
    }
    let settings = get_settings(conn)?;
    let start_time = match NaiveDate::parse_from_str(settings.competition_date.trim(), "%Y-%m-%d") {
        Ok(date) => format!("{} 00:00:00", date.format("%Y-%m-%d")),
        Err(_) => "1970-01-01 00:00:00".to_string(),
    };
    let tx = conn
        .transaction()
        .map_err(|e| format!("start dnf transaction: {e}"))?;
    let finish_id = if let Some((keep_id, chip_raw)) = existing.first().cloned() {
        let uid = chip_raw
            .filter(|uid| !uid.is_empty() && !is_team_copy_uid(uid))
            .unwrap_or_else(|| format!("DNF{logical}"));
        tx.execute(
            r#"
            UPDATE participants
            SET chip_raw_id = ?, name = ?, start_station_id = 0, start_time = ?, course_name = ?
            WHERE id = ?
            "#,
            params![uid, name, start_time, format_name, keep_id],
        )
        .map_err(|e| format!("update dnf finish: {e}"))?;
        keep_id
    } else {
        tx.execute(
            r#"
            INSERT INTO participants(
                participant_id, chip_raw_id, name, start_station_id, start_time, source_row, course_name
            ) VALUES(?, ?, ?, 0, ?, 0, ?)
            "#,
            params![stored_bib, format!("DNF{logical}"), name, start_time, format_name],
        )
        .map_err(|e| format!("insert dnf finish: {e}"))?;
        tx.last_insert_rowid()
    };
    tx.execute(
        "DELETE FROM manual_corrections WHERE finish_participant_id = ? AND correction_type = ?",
        params![finish_id, DID_NOT_FINISH],
    )
    .map_err(|e| format!("clear dnf note: {e}"))?;
    tx.execute(
        r#"
        INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
        VALUES(?, ?, '{}')
        "#,
        params![finish_id, DID_NOT_FINISH],
    )
    .map_err(|e| format!("save dnf note: {e}"))?;
    recalculate_tx(&tx)?;
    tx.commit()
        .map_err(|e| format!("commit dnf: {e}"))?;
    let who = if name.trim().is_empty() {
        format!("№ {logical}")
    } else {
        format!("№ {logical} {name}")
    };
    Ok(format!(
        "{who} добавлен в финиш со статусом «не финишировал»."
    ))
}

fn require_rogaine_punch_copy(conn: &Connection) -> Result<(), String> {
    let settings = get_settings(conn)?;
    if is_course_order_kind(&settings.sport_kind) {
        Err("Копирование отметок напарника доступно только в рогейне".to_string())
    } else {
        Ok(())
    }
}

fn is_team_copy_uid(uid: &str) -> bool {
    let n = uid.trim().to_ascii_uppercase();
    n.starts_with("COPY") && n[4..].chars().all(|ch| ch.is_ascii_digit()) && n.len() > 4
}

fn is_dnf_uid(uid: &str) -> bool {
    let n = uid.trim().to_ascii_uppercase();
    n.starts_with("DNF") && n.len() > 3 && n[3..].chars().all(|ch| ch.is_ascii_digit())
}

fn mark_count(conn: &Connection, finish_id: i64) -> Result<i64, String> {
    conn.query_row(
        "SELECT COUNT(*) FROM marks_raw WHERE finish_participant_id = ?",
        params![finish_id],
        |r| r.get(0),
    )
    .map_err(|e| format!("count marks: {e}"))
}

fn start_protocol_team_id(conn: &Connection, bib: &str) -> Result<Option<i64>, String> {
    let Some(logical) = parse_logical_bib(bib) else {
        return Ok(None);
    };
    conn.query_row(
        "SELECT team_id FROM start_protocol WHERE CAST(TRIM(participant_id) AS INTEGER) = ? LIMIT 1",
        params![logical],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("lookup team: {e}"))
}

fn list_team_punch_copy_people(
    conn: &Connection,
    team_id: i64,
    skip_bib: &str,
) -> Result<Vec<TeamPunchCopyPerson>, String> {
    let skip = parse_logical_bib(skip_bib).unwrap_or(0);
    let mut stmt = conn
        .prepare(
            r#"
            SELECT
                sp.participant_id,
                sp.name,
                p.id,
                IFNULL((SELECT COUNT(*) FROM marks_raw m WHERE m.finish_participant_id = p.id), 0)
            FROM start_protocol sp
            LEFT JOIN participants p
              ON CAST(TRIM(p.participant_id) AS INTEGER) = CAST(TRIM(sp.participant_id) AS INTEGER)
            WHERE sp.team_id = ?
              AND CAST(TRIM(sp.participant_id) AS INTEGER) <> ?
            ORDER BY CAST(TRIM(sp.participant_id) AS INTEGER)
            "#,
        )
        .map_err(|e| format!("prepare teammates: {e}"))?;
    let rows = stmt
        .query_map(params![team_id, skip], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(|e| format!("query teammates: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        let (bib, name, finish_id, mark_count) =
            row.map_err(|e| format!("read teammate: {e}"))?;
        out.push(TeamPunchCopyPerson {
            bib,
            name,
            has_finish: finish_id.is_some(),
            mark_count,
            finish_participant_id: finish_id,
        });
    }
    Ok(out)
}

fn finishes_for_bib(
    conn: &Connection,
    logical_id: i64,
) -> Result<Vec<(i64, Option<String>)>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT id, chip_raw_id
            FROM participants
            WHERE CAST(TRIM(participant_id) AS INTEGER) = ?
            ORDER BY id
            "#,
        )
        .map_err(|e| format!("prepare finish lookup: {e}"))?;
    let rows = stmt
        .query_map(params![logical_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| format!("query finishes: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read finish: {e}"))?);
    }
    Ok(out)
}

pub fn add_start_protocol_course(
    conn: &Connection,
    entry_id: i64,
    course_name: String,
    make_current: bool,
) -> Result<StartProtocolRow, String> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("add protocol course transaction: {e}"))?;
    let exists: Option<i64> = tx
        .query_row(
            "SELECT id FROM start_protocol WHERE id = ? LIMIT 1",
            params![entry_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check protocol for course: {e}"))?;
    if exists.is_none() {
        return Err(format!("Запись стартового протокола id={entry_id} не найдена"));
    }
    let course = ensure_course_name_tx(&tx, &course_name)?;
    link_protocol_course_tx(&tx, entry_id, &course)?;
    if make_current {
        set_protocol_current_course_tx(&tx, entry_id, &course)?;
    }
    tx.commit()
        .map_err(|e| format!("commit protocol course: {e}"))?;
    load_start_protocol_row(conn, entry_id)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StartPack {
    pub revision: i64,
    pub sport: String,
    /// Идентификатор старта (publish slug); телефон сверяет со своим.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub slug: String,
    pub courses: Vec<StartPackCourse>,
    pub people: Vec<StartPackPerson>,
    /// IOF Map/Scale — для темпа внутри грозди по прямой (мм × scale/1000).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "mapScaleDenominator"
    )]
    pub map_scale_denominator: Option<i64>,
    /// Control/MapPosition из IOF (мм на карте), ключ — номер КП.
    #[serde(
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        rename = "controlPositionsMm"
    )]
    pub control_positions_mm: std::collections::BTreeMap<i64, [f64; 2]>,
    /// Исключения перегонов (глобальные, по дистанции). Всегда в пакете, даже пустой список.
    #[serde(default)]
    pub exclusions: Vec<EventPackExclusion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty", rename = "cpPenaltyMinutes")]
    pub cp_penalty_minutes: Vec<i64>,
    #[serde(default = "default_punching_system", rename = "punchingSystem")]
    pub punching_system: String,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "startCp")]
    pub start_cp: Option<i64>,
    #[serde(default, rename = "finishCp")]
    pub finish_cp: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StartPackCourse {
    pub name: String,
    pub controls: Vec<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty", rename = "randomOrder")]
    pub random_order: Vec<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "lengthMeters")]
    pub length_meters: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "climbMeters")]
    pub climb_meters: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty", rename = "legMeters")]
    pub leg_meters: Vec<Option<i64>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StartPackPerson {
    pub id: i64,
    pub name: String,
    pub courses: Vec<String>,
    pub current_course: String,
    #[serde(default)]
    pub chip_number: i64,
}

pub fn build_start_pack(conn: &Connection) -> Result<StartPack, String> {
    let settings = get_settings(conn)?;
    let courses = list_courses(conn)?
        .into_iter()
        .map(|row| StartPackCourse {
            name: row.name,
            controls: row.controls,
            random_order: row.random_order,
            length_meters: row.length_meters,
            climb_meters: row.climb_meters,
            leg_meters: row.leg_meters,
        })
        .collect::<Vec<_>>();
    let (rows, _) = query_start_protocol(conn, 2000, 0, None, None, false, false, None, None)?;
    let mut people = Vec::new();
    for row in rows {
        let Ok(id) = row.participant_id.trim().parse::<i64>() else {
            continue;
        };
        if id <= 0 {
            continue;
        }
        people.push(StartPackPerson {
            id,
            name: row.name,
            courses: if row.courses.is_empty() && !row.format_name.trim().is_empty() {
                vec![row.format_name.trim().to_string()]
            } else {
                row.courses
            },
            current_course: row.format_name.trim().to_string(),
            chip_number: row.chip_number.filter(|value| *value > 0).unwrap_or(id),
        });
    }
    let map_scale_denominator = get_map_scale_denominator(conn)?;
    let control_positions_mm = load_iof_control_positions_mm(conn)?;
    let exclusions = query_event_pack_exclusions(conn)?;
    let slug = desktop_publish_slug(conn)?;
    Ok(StartPack {
        revision: start_pack_revision(
            settings.sport_kind.as_str(),
            &slug,
            &courses,
            &people,
            map_scale_denominator,
            &control_positions_mm,
            &exclusions,
            &settings.cp_penalty_minutes,
            &settings.punching_system,
            settings.start_cp,
            settings.finish_cp,
        ),
        sport: settings.sport_kind,
        slug,
        courses,
        people,
        map_scale_denominator,
        control_positions_mm,
        exclusions,
        cp_penalty_minutes: settings.cp_penalty_minutes,
        punching_system: settings.punching_system,
        start_cp: settings.start_cp,
        finish_cp: settings.finish_cp,
    })
}

fn load_iof_control_positions_mm(
    conn: &Connection,
) -> Result<std::collections::BTreeMap<i64, [f64; 2]>, String> {
    let mut out = std::collections::BTreeMap::new();
    let Some(raw) = get_setting_value(conn, IOF_CONTROL_POSITIONS_MM_KEY)? else {
        return Ok(out);
    };
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Ok(out);
    };
    for (key, value) in map {
        let Ok(cp) = key.parse::<i64>() else {
            continue;
        };
        if cp <= 0 {
            continue;
        }
        let pair = match value {
            serde_json::Value::Array(arr) if arr.len() >= 2 => {
                let x = arr[0].as_f64();
                let y = arr[1].as_f64();
                match (x, y) {
                    (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Some([x, y]),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(xy) = pair {
            out.insert(cp, xy);
        }
    }
    Ok(out)
}

fn start_pack_revision(
    sport: &str,
    slug: &str,
    courses: &[StartPackCourse],
    people: &[StartPackPerson],
    map_scale_denominator: Option<i64>,
    control_positions_mm: &std::collections::BTreeMap<i64, [f64; 2]>,
    exclusions: &[EventPackExclusion],
    cp_penalty_minutes: &[i64],
    punching_system: &str,
    start_cp: Option<i64>,
    finish_cp: i64,
) -> i64 {
    let mut hasher = DefaultHasher::new();
    sport.hash(&mut hasher);
    slug.hash(&mut hasher);
    for course in courses {
        course.name.hash(&mut hasher);
        course.controls.hash(&mut hasher);
        course.random_order.hash(&mut hasher);
        course.length_meters.hash(&mut hasher);
        course.climb_meters.hash(&mut hasher);
        course.leg_meters.hash(&mut hasher);
    }
    for person in people {
        person.id.hash(&mut hasher);
        person.name.hash(&mut hasher);
        person.courses.hash(&mut hasher);
        person.current_course.hash(&mut hasher);
        person.chip_number.hash(&mut hasher);
    }
    map_scale_denominator.hash(&mut hasher);
    for (cp, xy) in control_positions_mm {
        cp.hash(&mut hasher);
        xy[0].to_bits().hash(&mut hasher);
        xy[1].to_bits().hash(&mut hasher);
    }
    for rule in exclusions {
        rule.course.hash(&mut hasher);
        rule.from_cp.hash(&mut hasher);
        rule.to_cp.hash(&mut hasher);
        rule.max_leg_seconds.hash(&mut hasher);
    }
    cp_penalty_minutes.hash(&mut hasher);
    punching_system.hash(&mut hasher);
    start_cp.hash(&mut hasher);
    finish_cp.hash(&mut hasher);
    hasher.finish() as i64
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EventPack {
    pub revision: i64,
    pub sport: String,
    /// Идентификатор старта (publish slug); телефон сверяет со своим.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub slug: String,
    pub title: String,
    pub settings: EventPackSettings,
    pub formats: Vec<EventPackFormat>,
    pub award_groups: Vec<EventPackAwardGroup>,
    pub people: Vec<EventPackPerson>,
    pub legends: Vec<EventPackLegend>,
    pub exclusions: Vec<EventPackExclusion>,
    pub map_points: Vec<EventPackMapPoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meters_per_pixel: Option<f64>,
    /// Знаменатель масштаба IOF, 1:4000 → 4000. Для координат КП в миллиметрах.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_scale_denominator: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_width: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_height: Option<i32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub map_file_name: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EventPackSettings {
    pub control_minutes: i64,
    pub penalty_per_minute: i64,
    pub dq_minutes: i64,
    pub start_cp: Option<i64>,
    pub finish_cp: i64,
    pub start_mode: String,
    pub competition_date: String,
    pub competition_start_time: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cp_penalty_minutes: Vec<i64>,
    #[serde(default = "default_punching_system")]
    pub punching_system: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EventPackFormat {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control_minutes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub penalty_per_minute: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dq_minutes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_cp: Option<i64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub competition_start_time: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub random_order: Vec<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_meters: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub climb_meters: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leg_meters: Vec<Option<i64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cp_type_rules: Vec<EventPackCpTypeRule>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EventPackCpTypeRule {
    pub r#type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_count: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EventPackAwardGroup {
    pub name: String,
    pub gender_mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_age: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_age: Option<i64>,
    pub sort_order: i64,
    pub format_names: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EventPackPerson {
    pub id: i64,
    pub name: String,
    pub format: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gender: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub birth_date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<i64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub team: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EventPackLegend {
    pub cp: i64,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub r#type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_y: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EventPackExclusion {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub course: String,
    pub from_cp: i64,
    pub to_cp: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_leg_seconds: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EventPackMapPoint {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cp: Option<i64>,
    pub name: String,
    pub map_x: f64,
    pub map_y: f64,
}

pub fn build_event_pack(conn: &Connection, title: &str) -> Result<EventPack, String> {
    let settings = get_settings(conn)?;
    let orient = is_course_order_kind(&settings.sport_kind);
    let legends = query_cp_legends(conn)?
        .into_iter()
        .map(|row| EventPackLegend {
            cp: row.cp_number,
            name: row.name,
            r#type: row.cp_type_name,
            map_x: row.map_x,
            map_y: row.map_y,
        })
        .collect::<Vec<_>>();
    let formats = if orient {
        // Для ориентирования дистанции = courses; в event-pack они идут как formats.controls.
        list_courses(conn)?
            .into_iter()
            .map(|row| EventPackFormat {
                name: row.name,
                control_minutes: None,
                penalty_per_minute: None,
                dq_minutes: None,
                finish_cp: None,
                competition_start_time: String::new(),
                controls: row.controls,
                random_order: row.random_order,
                length_meters: row.length_meters,
                climb_meters: row.climb_meters,
                leg_meters: row.leg_meters,
                cp_type_rules: Vec::new(),
            })
            .collect::<Vec<_>>()
    } else {
        let type_rules_by_format = event_pack_type_rules_by_format(conn)?;
        query_format_settings(conn)?
            .into_iter()
            .map(|row| {
                let cp_type_rules = type_rules_by_format
                    .get(&row.format_name.trim().to_lowercase())
                    .cloned()
                    .unwrap_or_default();
                EventPackFormat {
                    name: row.format_name,
                    control_minutes: row.control_minutes,
                    penalty_per_minute: row.penalty_per_minute,
                    dq_minutes: row.dq_minutes,
                    finish_cp: row.finish_cp,
                    competition_start_time: row.competition_start_time.unwrap_or_default(),
                    controls: event_pack_format_cps(
                        &legends,
                        settings.start_cp,
                        settings.finish_cp,
                        &cp_type_rules,
                    ),
                    random_order: Vec::new(),
                    length_meters: None,
                    climb_meters: None,
                    leg_meters: Vec::new(),
                    cp_type_rules,
                }
            })
            .collect::<Vec<_>>()
    };
    let award_groups = if orient {
        Vec::new()
    } else {
        query_award_groups(conn)?
            .into_iter()
            .map(|row| EventPackAwardGroup {
                name: row.name,
                gender_mode: row.gender_mode,
                min_age: row.min_age,
                max_age: row.max_age,
                sort_order: row.sort_order,
                format_names: row.format_names,
            })
            .collect::<Vec<_>>()
    };
    let (rows, _) = query_start_protocol(conn, 2000, 0, None, None, false, false, None, None)?;
    let mut people = Vec::new();
    for row in rows {
        let Ok(id) = row.participant_id.trim().parse::<i64>() else {
            continue;
        };
        if id <= 0 {
            continue;
        }
        people.push(EventPackPerson {
            id,
            name: row.name,
            format: row.format_name.trim().to_string(),
            gender: row.gender.unwrap_or_default(),
            birth_date: row
                .birth_date_iso
                .or(row.birth_date_raw)
                .unwrap_or_default(),
            team_id: row.team_id.filter(|id| *id > 0),
            team: row.teammates,
        });
    }
    // И ориентирование, и рогейн: глобальные исключения перегонов (course_id / format_id).
    let exclusions = query_event_pack_exclusions(conn)?;
    let map_points = collect_event_pack_map_points(conn)?;
    let meters_per_pixel = get_map_georef_info(conn)
        .ok()
        .and_then(|info| info.transform)
        .map(|t| t.meters_per_pixel)
        .filter(|v| v.is_finite() && *v > 0.0);
    let (map_width, map_height) = load_map_image_size(conn)?;
    let map_width = map_width
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| v.round() as i32);
    let map_height = map_height
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| v.round() as i32);
    let map_file_name = get_setting_value(conn, "course_map_file_name")?
        .unwrap_or_default()
        .trim()
        .to_string();
    let slug = desktop_publish_slug(conn)?;
    let pack = EventPack {
        revision: 0,
        sport: settings.sport_kind.clone(),
        slug,
        title: title.trim().to_string(),
        settings: EventPackSettings {
            control_minutes: settings.control_minutes,
            penalty_per_minute: settings.penalty_per_minute,
            dq_minutes: settings.dq_minutes,
            start_cp: settings.start_cp,
            finish_cp: settings.finish_cp,
            start_mode: settings.start_mode,
            competition_date: settings.competition_date,
            competition_start_time: settings.competition_start_time,
            cp_penalty_minutes: settings.cp_penalty_minutes.clone(),
            punching_system: settings.punching_system.clone(),
        },
        formats,
        award_groups,
        people,
        legends,
        exclusions,
        map_points,
        meters_per_pixel,
        map_scale_denominator: get_map_scale_denominator(conn)?.filter(|scale| *scale > 0),
        map_width,
        map_height,
        map_file_name,
    };
    Ok(EventPack {
        revision: event_pack_revision(&pack),
        ..pack
    })
}

fn event_pack_type_rules_by_format(
    conn: &Connection,
) -> Result<HashMap<String, Vec<EventPackCpTypeRule>>, String> {
    let mut map: HashMap<String, Vec<EventPackCpTypeRule>> = HashMap::new();
    for bundle in query_format_cp_type_rules(conn)? {
        map.insert(
            bundle.format_name.trim().to_lowercase(),
            bundle
                .rules
                .into_iter()
                .filter(|rule| !rule.cp_type_name.trim().is_empty())
                .map(|rule| EventPackCpTypeRule {
                    r#type: rule.cp_type_name,
                    max_count: rule.max_count,
                })
                .collect(),
        );
    }
    Ok(map)
}

fn event_pack_format_cps(
    legends: &[EventPackLegend],
    start_cp: Option<i64>,
    finish_cp: i64,
    rules: &[EventPackCpTypeRule],
) -> Vec<i64> {
    let allowed: HashSet<String> = rules
        .iter()
        .map(|rule| rule.r#type.trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for row in legends {
        if row.cp <= 0 || start_cp == Some(row.cp) || row.cp == finish_cp {
            continue;
        }
        if !allowed.is_empty() {
            let kind = row.r#type.trim().to_lowercase();
            if kind.is_empty() || !allowed.contains(&kind) {
                continue;
            }
        }
        if seen.insert(row.cp) {
            out.push(row.cp);
        }
    }
    out
}

fn event_pack_revision(pack: &EventPack) -> i64 {
    let mut hasher = DefaultHasher::new();
    pack.sport.hash(&mut hasher);
    pack.slug.hash(&mut hasher);
    pack.title.hash(&mut hasher);
    pack.settings.control_minutes.hash(&mut hasher);
    pack.settings.penalty_per_minute.hash(&mut hasher);
    pack.settings.dq_minutes.hash(&mut hasher);
    pack.settings.start_cp.hash(&mut hasher);
    pack.settings.finish_cp.hash(&mut hasher);
    pack.settings.start_mode.hash(&mut hasher);
    pack.settings.competition_date.hash(&mut hasher);
    pack.settings.competition_start_time.hash(&mut hasher);
    pack.settings.punching_system.hash(&mut hasher);
    for format in &pack.formats {
        format.name.hash(&mut hasher);
        format.control_minutes.hash(&mut hasher);
        format.penalty_per_minute.hash(&mut hasher);
        format.dq_minutes.hash(&mut hasher);
        format.finish_cp.hash(&mut hasher);
        format.competition_start_time.hash(&mut hasher);
        format.controls.hash(&mut hasher);
        format.length_meters.hash(&mut hasher);
        format.climb_meters.hash(&mut hasher);
        format.leg_meters.hash(&mut hasher);
        for rule in &format.cp_type_rules {
            rule.r#type.hash(&mut hasher);
            rule.max_count.hash(&mut hasher);
        }
    }
    for group in &pack.award_groups {
        group.name.hash(&mut hasher);
        group.gender_mode.hash(&mut hasher);
        group.min_age.hash(&mut hasher);
        group.max_age.hash(&mut hasher);
        group.sort_order.hash(&mut hasher);
        group.format_names.hash(&mut hasher);
    }
    for person in &pack.people {
        person.id.hash(&mut hasher);
        person.name.hash(&mut hasher);
        person.format.hash(&mut hasher);
        person.gender.hash(&mut hasher);
        person.birth_date.hash(&mut hasher);
        person.team_id.hash(&mut hasher);
        person.team.hash(&mut hasher);
    }
    for legend in &pack.legends {
        legend.cp.hash(&mut hasher);
        legend.name.hash(&mut hasher);
        legend.r#type.hash(&mut hasher);
    }
    for rule in &pack.exclusions {
        rule.course.hash(&mut hasher);
        rule.from_cp.hash(&mut hasher);
        rule.to_cp.hash(&mut hasher);
        rule.max_leg_seconds.hash(&mut hasher);
    }
    for point in &pack.map_points {
        point.kind.hash(&mut hasher);
        point.cp.hash(&mut hasher);
        point.name.hash(&mut hasher);
        point.map_x.to_bits().hash(&mut hasher);
        point.map_y.to_bits().hash(&mut hasher);
    }
    pack.meters_per_pixel.map(f64::to_bits).hash(&mut hasher);
    pack.map_scale_denominator.hash(&mut hasher);
    pack.map_width.hash(&mut hasher);
    pack.map_height.hash(&mut hasher);
    hasher.finish() as i64
}

fn query_event_pack_exclusions(conn: &Connection) -> Result<Vec<EventPackExclusion>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT IFNULL(c.name, IFNULL(f.format_name, '')), r.from_cp, r.to_cp, r.max_leg_seconds
            FROM leg_exclusion_rules r
            LEFT JOIN courses c ON c.id = r.course_id
            LEFT JOIN start_protocol_formats f ON f.id = r.format_id
            WHERE r.finish_participant_id IS NULL
            ORDER BY r.id
            "#,
        )
        .map_err(|e| format!("prepare event pack exclusions: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(EventPackExclusion {
                course: r.get(0)?,
                from_cp: r.get(1)?,
                to_cp: r.get(2)?,
                max_leg_seconds: r.get(3)?,
            })
        })
        .map_err(|e| format!("query event pack exclusions: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read event pack exclusion: {e}"))?);
    }
    Ok(out)
}

fn collect_event_pack_map_points(conn: &Connection) -> Result<Vec<EventPackMapPoint>, String> {
    let special = get_course_map_special_points(conn)?;
    let mut points = Vec::new();
    if let (Some(x), Some(y)) = (special.start_map_x, special.start_map_y) {
        points.push(EventPackMapPoint {
            kind: "start".into(),
            cp: special.start_cp,
            name: "Старт".into(),
            map_x: x,
            map_y: y,
        });
    }
    if let (Some(x), Some(y)) = (special.finish_map_x, special.finish_map_y) {
        points.push(EventPackMapPoint {
            kind: "finish".into(),
            cp: Some(special.finish_cp),
            name: "Финиш".into(),
            map_x: x,
            map_y: y,
        });
    }
    for row in query_cp_legends(conn)? {
        if let (Some(x), Some(y)) = (row.map_x, row.map_y) {
            points.push(EventPackMapPoint {
                kind: "cp".into(),
                cp: Some(row.cp_number),
                name: row.name,
                map_x: x,
                map_y: y,
            });
        }
    }
    Ok(points)
}

fn sync_start_protocol_format_ids_tx(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute(
        r#"
        INSERT OR IGNORE INTO start_protocol_formats(format_name)
        SELECT DISTINCT TRIM(format_name)
        FROM start_protocol
        WHERE TRIM(format_name) <> ''
        "#,
        [],
    )
    .map_err(|e| format!("sync formats from protocol: {e}"))?;
    tx.execute(
        r#"
        UPDATE start_protocol
        SET format_id = (
            SELECT f.id FROM start_protocol_formats f
            WHERE f.format_name = start_protocol.format_name
        )
        WHERE TRIM(IFNULL(format_name, '')) <> ''
        "#,
        [],
    )
    .map_err(|e| format!("backfill format_id: {e}"))?;
    tx.execute(
        r#"
        UPDATE start_protocol
        SET format_id = NULL
        WHERE TRIM(IFNULL(format_name, '')) = ''
        "#,
        [],
    )
    .map_err(|e| format!("clear empty format_id: {e}"))?;
    Ok(())
}

fn ensure_format_id_tx(tx: &Transaction<'_>, format_name: &str) -> Result<i64, String> {
    let name = format_name.trim();
    if name.is_empty() {
        return Err("Имя формата не может быть пустым".to_string());
    }
    tx.execute(
        "INSERT OR IGNORE INTO start_protocol_formats(format_name) VALUES(?)",
        params![name],
    )
    .map_err(|e| format!("ensure format: {e}"))?;
    tx.query_row(
        "SELECT id FROM start_protocol_formats WHERE format_name = ? LIMIT 1",
        params![name],
        |r| r.get(0),
    )
    .map_err(|e| format!("load format id: {e}"))
}

pub fn find_result_id(
    conn: &Connection,
    participant_id: &str,
    name: &str,
) -> Result<Option<i64>, String> {
    conn.query_row(
        r#"
        SELECT id
        FROM results
        WHERE participant_id = ? AND name = ?
        ORDER BY id ASC
        LIMIT 1
        "#,
        params![participant_id, name],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("find result id: {e}"))
}

pub fn query_participant_details(
    conn: &mut Connection,
    result_id: i64,
) -> Result<ParticipantDetails, String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("start participant details transaction: {e}"))?;

    let age_sql = match competition_year(&tx) {
        Some(year) => sql_person_age("sp", year),
        None => "NULL".to_string(),
    };
    let effective_p = sql_effective_course_name("p");
    let effective_p2 = sql_effective_course_name("p2");
    let protocol_join = start_finish_protocol_join("results", "sp");
    let bib_rank = sql_bib_order("r.participant_id", "asc");
    let cp_pen_results = sql_cp_penalty_minutes("results.finish_participant_id");
    let cp_pen_r = sql_cp_penalty_minutes("r.finish_participant_id");
    let mut result = tx
        .query_row(
            &format!(
                r#"
            SELECT
                   results.id,
                   results.finish_participant_id,
                   results.chip_raw_id,
                   results.participant_id,
                   results.name,
                   results.status,
                   sp.format_id,
                   COALESCE(
                       CASE
                           WHEN (SELECT value FROM settings WHERE key = 'sport_kind') <> 'rogaine'
                           THEN {effective_p}
                           ELSE NULL
                       END,
                       IFNULL(sp.format_name, '')
                   ) AS format_name,
                   sp.team_id,
                   CASE
                       WHEN sp.team_id IS NULL THEN 0
                       ELSE (
                           SELECT COUNT(*) FROM start_protocol tsz
                           WHERE tsz.team_id = sp.team_id
                       )
                   END AS team_size,
                   CASE
                       WHEN sp.team_id IS NULL THEN ''
                       ELSE COALESCE((
                           SELECT GROUP_CONCAT(tsz.participant_id || ' ' || tsz.name, ' · ')
                           FROM start_protocol tsz
                           WHERE tsz.team_id = sp.team_id
                             AND NOT (
                                 tsz.participant_id = sp.participant_id
                                 AND tsz.name = sp.name
                             )
                       ), '')
                   END AS teammates,
                   sp.gender,
                   {age_sql} AS age,
                   EXISTS(
                     SELECT 1 FROM corrections c
                     WHERE c.finish_participant_id = results.finish_participant_id
                   ) OR EXISTS(
                     SELECT 1 FROM manual_corrections mc
                     WHERE mc.finish_participant_id = results.finish_participant_id
                   ) AS has_personal_corrections,
                   results.points_raw, results.penalty_points, results.points_final,
                   results.elapsed_seconds, results.delay_seconds, results.penalty_minutes,
                   {cp_pen_results} AS cp_penalty_minutes,
                   results.diagnostics_json, results.computed_at,
                   ranked.place
            FROM results
            LEFT JOIN start_protocol sp
              ON {protocol_join}
            LEFT JOIN participants p
              ON p.id = results.finish_participant_id
            LEFT JOIN (
                SELECT
                    r.id AS result_id,
                    RANK() OVER (
                        PARTITION BY {effective_p2}
                        ORDER BY (r.elapsed_seconds + 60 * {cp_pen_r}) ASC, {bib_rank}
                    ) AS place
                FROM results r
                LEFT JOIN participants p2 ON p2.id = r.finish_participant_id
                WHERE r.status = 'OK'
            ) ranked ON ranked.result_id = results.id
            WHERE results.id = ?
            "#
            ),
            params![result_id],
            |r| {
                Ok(ResultRow {
                    id: r.get(0)?,
                    finish_participant_id: r.get(1)?,
                    chip_raw_id: r.get(2)?,
                    participant_id: r.get(3)?,
                    name: r.get(4)?,
                    status: r.get(5)?,
                    format_id: r.get(6)?,
                    format_name: r.get(7)?,
                    team_id: r.get(8)?,
                    team_size: r.get(9)?,
                    teammates: r.get(10)?,
                    gender: r.get(11)?,
                    age: r.get(12)?,
                    has_personal_corrections: r.get(13)?,
                    has_anomalies: false,
                    anomaly_count: 0,
                    points_raw: r.get(14)?,
                    penalty_points: r.get(15)?,
                    points_final: r.get(16)?,
                    elapsed_seconds: r.get(17)?,
                    delay_seconds: r.get(18)?,
                    penalty_minutes: r.get(19)?,
                    cp_penalty_minutes: r.get(20)?,
                    diagnostics_json: r.get(21)?,
                    computed_at: r.get(22)?,
                    place: r.get(23)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("query result {result_id}: {e}"))?
        .ok_or_else(|| format!("result id {result_id} not found"))?;

    let bib_id = result.participant_id.clone();
    let result_name = result.name.clone();
    let finish_id = result.finish_participant_id;
    let chip_raw_id = result.chip_raw_id.clone();

    let finish_participant = if let Some(fid) = finish_id {
        tx.query_row(
            r#"
            SELECT id, participant_id, chip_raw_id, name, start_station_id, start_time, source_row, IFNULL(course_name, '')
            FROM participants
            WHERE id = ?
            "#,
            params![fid],
            |r| {
                Ok(ParticipantMeta {
                    id: Some(r.get(0)?),
                    participant_id: r.get(1)?,
                    chip_raw_id: r.get(2)?,
                    name: r.get(3)?,
                    start_station_id: r.get(4)?,
                    start_time: r.get(5)?,
                    source_row: r.get(6)?,
                    course_name: r.get(7)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("load finish participant id {fid}: {e}"))?
    } else {
        None
    };

    // Show marks for finish-linked result rows; hide for empty no_finish placeholders.
    let owns_chip_marks = {
        let diags: Vec<String> =
            serde_json::from_str(&result.diagnostics_json).unwrap_or_default();
        finish_id.is_some() && !diags.iter().any(|d| d == "no_finish_data")
    };

    let participant = if let Some(fp) = finish_participant.as_ref() {
        ParticipantMeta {
            id: fp.id,
            chip_raw_id: fp.chip_raw_id.clone(),
            participant_id: bib_id.clone(),
            name: result_name.clone(),
            start_station_id: if owns_chip_marks {
                fp.start_station_id
            } else {
                0
            },
            start_time: if owns_chip_marks {
                fp.start_time.clone()
            } else {
                String::new()
            },
            source_row: if owns_chip_marks { fp.source_row } else { None },
            course_name: fp.course_name.clone(),
        }
    } else {
        ParticipantMeta {
            id: None,
            chip_raw_id: chip_raw_id.clone(),
            participant_id: bib_id.clone(),
            name: result_name.clone(),
            start_station_id: 0,
            start_time: String::new(),
            source_row: None,
            course_name: String::new(),
        }
    };

    let (raw_marks, corrected_marks, exclusion_rules) =
        if owns_chip_marks && finish_id.is_some() {
        let fid = finish_id.unwrap();
        let raw_marks = {
            let mut raw_stmt = tx
                .prepare(
                    r#"
                    SELECT seq, cp_number, mark_time
                    FROM marks_raw
                    WHERE finish_participant_id = ?
                    ORDER BY seq
                    "#,
                )
                .map_err(|e| format!("prepare raw marks query: {e}"))?;
            let raw_rows = raw_stmt
                .query_map(params![fid], |r| {
                    Ok(MarkRow {
                        seq: r.get(0)?,
                        cp_number: r.get(1)?,
                        mark_time: r.get(2)?,
                    })
                })
                .map_err(|e| format!("query raw marks: {e}"))?;
            let mut raw_marks = Vec::new();
            for row in raw_rows {
                raw_marks.push(row.map_err(|e| format!("read raw mark row: {e}"))?);
            }
            raw_marks
        };

        let marks = load_marks(&tx, fid)?;
        let mut corrected_marks = marks.clone();
        let mut exclusion_rules = load_leg_exclusion_rules(&tx, fid, &bib_id)?;
        apply_legacy_corrections(&tx, fid, &mut corrected_marks, &mut exclusion_rules)?;
        let manual_corrections = load_manual_corrections(&tx, fid)?;
        apply_manual_mark_corrections(&mut corrected_marks, &manual_corrections);
        corrected_marks = normalize_mark_clocks(&corrected_marks);
        (raw_marks, corrected_marks, exclusion_rules)
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };

    let corrections = if owns_chip_marks {
        if let Some(fid) = finish_id {
        let mut correction_stmt = tx
            .prepare(
                r#"
                SELECT id, finish_participant_id, correction_type, payload_json, created_at, 'legacy_corrections' as source_table
                FROM corrections
                WHERE finish_participant_id = ?
                UNION ALL
                SELECT id, finish_participant_id, correction_type, payload_json, created_at, 'manual_corrections' as source_table
                FROM manual_corrections
                WHERE finish_participant_id = ? OR finish_participant_id IS NULL
                ORDER BY id
                "#,
            )
            .map_err(|e| format!("prepare corrections list query: {e}"))?;
        let correction_rows = correction_stmt
            .query_map(params![fid, fid], |r| {
                let payload_raw: String = r.get(3)?;
                let payload: Value = serde_json::from_str(&payload_raw).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        3,
                        rusqlite::types::Type::Text,
                        Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                    )
                })?;
                let source_table: String = r.get(5)?;
                let finish_scope: Option<i64> = r.get(1)?;
                Ok(CorrectionRow {
                    id: r.get(0)?,
                    finish_participant_id: finish_scope,
                    scope: if finish_scope.is_some() {
                        "personal".to_string()
                    } else {
                        "global".to_string()
                    },
                    source_table,
                    correction_type: r.get(2)?,
                    payload,
                    created_at: r.get(4)?,
                })
            })
            .map_err(|e| format!("query corrections list: {e}"))?;
        let mut corrections = Vec::new();
        for row in correction_rows {
            corrections.push(row.map_err(|e| format!("read correction row: {e}"))?);
        }
        corrections
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let all_anomalies = if owns_chip_marks {
        if let Some(fid) = finish_id {
        let mut anomalies_stmt = tx
            .prepare(
                r#"
                SELECT pa.anomaly_type, pa.title, pa.details, pa.payload_json, mc.id, mc.created_at
                FROM participant_anomalies pa
                LEFT JOIN manual_corrections mc
                  ON mc.finish_participant_id = pa.finish_participant_id
                 AND (
                    (mc.correction_type = 'anomaly_day_shift_24h' AND pa.anomaly_type = 'start_time_day_shift')
                    OR (
                        mc.correction_type = 'set_start_mark'
                        AND pa.anomaly_type IN ('start_punch_missing', 'start_punch_after_finish')
                    )
                 )
                WHERE pa.finish_participant_id = ?
                ORDER BY pa.id
                "#,
            )
            .map_err(|e| format!("prepare participant anomalies query: {e}"))?;
        let anomalies_rows = anomalies_stmt
            .query_map(params![fid], |r| {
                let payload_raw: String = r.get(3)?;
                let payload: Value = serde_json::from_str(&payload_raw).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        3,
                        rusqlite::types::Type::Text,
                        Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                    )
                })?;
                let resolved_correction_id: Option<i64> = r.get(4)?;
                let resolved_at: Option<String> = r.get(5)?;
                Ok(ParticipantAnomaly {
                    anomaly_type: r.get(0)?,
                    title: r.get(1)?,
                    details: r.get(2)?,
                    payload,
                    resolved: resolved_correction_id.is_some(),
                    resolved_correction_id,
                    resolved_at,
                })
            })
            .map_err(|e| format!("query participant anomalies: {e}"))?;
        let mut anomalies = Vec::new();
        for row in anomalies_rows {
            anomalies.push(row.map_err(|e| format!("read participant anomaly row: {e}"))?);
        }
        anomalies
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    let mut anomalies = Vec::new();
    let mut anomalies_history = Vec::new();
    for anomaly in all_anomalies {
        if anomaly.resolved {
            anomalies_history.push(anomaly);
        } else {
            anomalies.push(anomaly);
        }
    }
    result.has_anomalies = !anomalies.is_empty();
    result.anomaly_count = anomalies.len() as i64;
    tx.rollback()
        .map_err(|e| format!("rollback participant details transaction: {e}"))?;

    Ok(ParticipantDetails {
        participant,
        result: Some(result),
        anomalies,
        anomalies_history,
        raw_marks,
        corrected_marks: corrected_marks
            .into_iter()
            .map(|m| MarkRow {
                seq: m.seq,
                cp_number: m.cp_number,
                mark_time: m.mark_time.format("%Y-%m-%d %H:%M:%S").to_string(),
            })
            .collect(),
        excluded_legs: exclusion_rules
            .into_iter()
            .map(|r| ExcludedLegRow {
                from_cp: r.from_cp,
                to_cp: r.to_cp,
                direction: r.direction,
                apply_mode: r.apply_mode,
                max_leg_seconds: r.max_leg_seconds,
                source: r.source,
            })
            .collect(),
        corrections,
    })
}

fn parse_finish_participant_id(raw: &str) -> Result<i64, String> {
    raw.trim()
        .parse::<i64>()
        .map_err(|_| format!("Invalid finish participant id '{raw}'"))
}

fn require_finish_participant(conn: &Connection, finish_participant_id: i64) -> Result<(), String> {
    let exists = conn
        .query_row(
            "SELECT 1 FROM participants WHERE id = ? LIMIT 1",
            params![finish_participant_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|e| format!("check finish participant exists: {e}"))?;
    if exists.is_none() {
        return Err(format!(
            "Finish participant id {finish_participant_id} not found"
        ));
    }
    Ok(())
}

fn validate_rule_fields(
    direction: &str,
    apply_mode: &str,
    max_leg_seconds: Option<i64>,
) -> Result<(), String> {
    if direction != "forward" && direction != "reverse" && direction != "both" {
        return Err("direction must be one of: forward, reverse, both".to_string());
    }
    if apply_mode != "once" && apply_mode != "always" {
        return Err("apply_mode must be one of: once, always".to_string());
    }
    if let Some(v) = max_leg_seconds {
        if v < 0 {
            return Err("max_leg_seconds must be >= 0".to_string());
        }
    }
    Ok(())
}

fn prepare_orient_exclusion_fields(
    conn: &Connection,
    from_cp: i64,
    to_cp: i64,
    course_id: Option<i64>,
    exclude_rule_id: Option<i64>,
) -> Result<(i64, i64, String, String, i64), String> {
    if from_cp <= 0 || to_cp <= 0 {
        return Err("Выберите перегон".to_string());
    }
    if from_cp == to_cp {
        return Err("Перегон должен быть между разными КП".to_string());
    }
    let course_id = course_id.ok_or_else(|| "Выберите дистанцию".to_string())?;
    require_course_id(conn, course_id)?;
    let settings = get_settings(conn)?;
    let (controls, random_order) = load_course_controls_with_order_by_id(conn, course_id)?;
    let removed = load_global_removed_course_cps(conn)?;
    let legs = orient_course_legs(
        &controls,
        settings.start_cp,
        settings.finish_cp,
        &removed,
        &random_order,
    );
    if !legs.iter().any(|(from, to)| *from == from_cp && *to == to_cp) {
        return Err(format!(
            "Перегона {from_cp} → {to_cp} нет на выбранной дистанции"
        ));
    }
    let dup: i64 = match exclude_rule_id {
        Some(id) => conn.query_row(
            r#"
            SELECT COUNT(*) FROM leg_exclusion_rules
            WHERE finish_participant_id IS NULL
              AND format_id IS NULL
              AND course_id = ?
              AND from_cp = ?
              AND to_cp = ?
              AND id != ?
            "#,
            params![course_id, from_cp, to_cp, id],
            |r| r.get(0),
        ),
        None => conn.query_row(
            r#"
            SELECT COUNT(*) FROM leg_exclusion_rules
            WHERE finish_participant_id IS NULL
              AND format_id IS NULL
              AND course_id = ?
              AND from_cp = ?
              AND to_cp = ?
            "#,
            params![course_id, from_cp, to_cp],
            |r| r.get(0),
        ),
    }
    .map_err(|e| format!("check duplicate orient exclusion: {e}"))?;
    if dup > 0 {
        return Err(format!(
            "Перегон {from_cp} → {to_cp} на этой дистанции уже исключён"
        ));
    }
    Ok((
        from_cp,
        to_cp,
        "forward".to_string(),
        "always".to_string(),
        course_id,
    ))
}

fn participant_effective_course(
    conn: &Connection,
    finish_id: i64,
) -> Result<(String, String), String> {
    let stored: String = conn
        .query_row(
            "SELECT TRIM(IFNULL(course_name, '')) FROM participants WHERE id = ?",
            params![finish_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("load participant course: {e}"))?;
    let corrections = load_manual_corrections(conn, finish_id)?;
    Ok((
        stored.clone(),
        effective_course_name(&stored, finish_id, &corrections),
    ))
}

pub fn add_cp_correction(
    conn: &Connection,
    participant_id: &str,
    cp_number: i64,
    _mark_time: &str,
) -> Result<(), String> {
    let finish_id = parse_finish_participant_id(participant_id)?;
    require_finish_participant(conn, finish_id)?;
    let settings = get_settings(conn)?;
    if is_course_order_kind(&settings.sport_kind) {
        let course_name = participant_effective_course(conn, finish_id)?.1;
        let removed_cps = load_global_removed_course_cps(conn)?;
        let controls = filter_course_cps(
            &load_course_controls(conn, &course_name)?,
            &removed_cps,
        );
        if controls.is_empty() {
            return Err("У участника нет дистанции или в ней нет КП".to_string());
        }
        let on_course = controls.iter().filter(|cp| **cp == cp_number).count();
        if on_course == 0 {
            return Err(format!(
                "КП {cp_number} не входит в дистанцию «{course_name}»"
            ));
        }
        let marks = load_marks(conn, finish_id)?;
        let punched = marks.iter().filter(|m| m.cp_number == cp_number).count();
        let already_added: i64 = conn
            .query_row(
                r#"
                SELECT COUNT(*)
                FROM manual_corrections
                WHERE finish_participant_id = ?
                  AND correction_type = 'add_cp'
                  AND json_extract(payload_json, '$.cp_number') = ?
                "#,
                params![finish_id, cp_number],
                |r| r.get(0),
            )
            .map_err(|e| format!("count add_cp corrections: {e}"))?;
        let used = punched + already_added as usize;
        if used >= on_course {
            return Err(format!(
                "КП {cp_number} на дистанции «{course_name}» встречается {on_course} раз, уже учтено {used}."
            ));
        }
    } else {
        let duplicate: Option<i64> = conn
            .query_row(
                r#"
                SELECT id
                FROM manual_corrections
                WHERE finish_participant_id = ?
                  AND correction_type = 'add_cp'
                  AND json_extract(payload_json, '$.cp_number') = ?
                LIMIT 1
                "#,
                params![finish_id, cp_number],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("check duplicate add_cp correction: {e}"))?;
        if duplicate.is_some() {
            return Err(format!(
                "Для участника {finish_id} корректировка добавления КП {cp_number} уже существует"
            ));
        }
    }
    conn.execute(
        r#"
        INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
        VALUES(?, 'add_cp', ?)
        "#,
        params![
            finish_id,
            json!({
                "cp_number": cp_number
            })
            .to_string()
        ],
    )
    .map_err(|e| format!("insert personal add_cp correction: {e}"))?;
    Ok(())
}

pub fn add_cp_penalty_correction(
    conn: &Connection,
    participant_id: &str,
    cp_number: i64,
    minutes: i64,
) -> Result<(), String> {
    let finish_id = parse_finish_participant_id(participant_id)?;
    require_finish_participant(conn, finish_id)?;
    let settings = get_settings(conn)?;
    if !is_marking_kind(&settings.sport_kind) {
        return Err("Штрафные минуты доступны только в маркировке".to_string());
    }
    if settings.start_cp == Some(cp_number) || cp_number == settings.finish_cp {
        return Err("Штраф нельзя ставить на старт и финиш".to_string());
    }
    conn.execute(
        r#"
        DELETE FROM manual_corrections
        WHERE finish_participant_id = ?
          AND correction_type = 'cp_penalty'
          AND (
            json_extract(payload_json, '$.cp') = ?
            OR json_extract(payload_json, '$.cp_number') = ?
          )
        "#,
        params![finish_id, cp_number, cp_number],
    )
    .map_err(|e| format!("clear previous cp_penalty: {e}"))?;
    if minutes <= 0 {
        return Ok(());
    }
    if !is_valid_cp_penalty_minutes(minutes) {
        return Err("Штрафные минуты: целое число от 1 до 99".to_string());
    }
    if !settings.cp_penalty_minutes.is_empty() && !settings.cp_penalty_minutes.contains(&minutes) {
        return Err("Эти минуты не входят в список старта".to_string());
    }
    conn.execute(
        r#"
        INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
        VALUES(?, 'cp_penalty', ?)
        "#,
        params![
            finish_id,
            json!({
                "cp": cp_number,
                "minutes": minutes
            })
            .to_string()
        ],
    )
    .map_err(|e| format!("insert cp_penalty correction: {e}"))?;
    Ok(())
}

pub fn assign_course_correction(
    conn: &Connection,
    participant_id: &str,
    course_name: &str,
) -> Result<(), String> {
    let settings = get_settings(conn)?;
    if !is_course_order_kind(&settings.sport_kind) {
        return Err("Смена дистанции доступна только в ориентировании".to_string());
    }
    let finish_id = parse_finish_participant_id(participant_id)?;
    require_finish_participant(conn, finish_id)?;
    let target_raw = course_name.trim();
    if target_raw.is_empty() {
        return Err("Укажите дистанцию".to_string());
    }
    let courses = list_courses(conn)?;
    let Some(canonical) = courses
        .iter()
        .find(|c| course_key(&c.name) == course_key(target_raw))
        .map(|c| c.name.clone())
    else {
        return Err(format!("Дистанция «{target_raw}» не найдена"));
    };
    let bib: String = conn
        .query_row(
            "SELECT participant_id FROM participants WHERE id = ?",
            params![finish_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("load finish bib: {e}"))?;
    let (stored, current) = participant_effective_course(conn, finish_id)?;
    if course_key(&canonical) == course_key(&stored) {
        conn.execute(
            r#"
            DELETE FROM manual_corrections
            WHERE finish_participant_id = ?
              AND correction_type = 'assign_course'
            "#,
            params![finish_id],
        )
        .map_err(|e| format!("clear assign_course: {e}"))?;
        return Ok(());
    }
    if course_key(&canonical) == course_key(&current) {
        return Ok(());
    }
    let others: Vec<(i64, String)> = {
        let mut stmt = conn
            .prepare(
                r#"
                SELECT id, IFNULL(name, '')
                FROM participants
                WHERE participant_id = ?
                  AND id != ?
                "#,
            )
            .map_err(|e| format!("prepare course conflict query: {e}"))?;
        let rows = stmt
            .query_map(params![bib, finish_id], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| format!("query course conflicts: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("read course conflict: {e}"))?);
        }
        out
    };
    for (other_id, other_name) in others {
        let other_effective = participant_effective_course(conn, other_id)?.1;
        if course_key(&other_effective) == course_key(&canonical) {
            return Err(format!(
                "У номера {bib} уже есть финиш на дистанции «{canonical}» ({other_name}). Оставьте оба результата или сначала разберите дубль."
            ));
        }
    }
    conn.execute(
        r#"
        DELETE FROM manual_corrections
        WHERE finish_participant_id = ?
          AND correction_type = 'assign_course'
        "#,
        params![finish_id],
    )
    .map_err(|e| format!("replace assign_course: {e}"))?;
    conn.execute(
        r#"
        INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
        VALUES(?, 'assign_course', ?)
        "#,
        params![
            finish_id,
            json!({
                "from": stored,
                "to": canonical
            })
            .to_string()
        ],
    )
    .map_err(|e| format!("insert assign_course: {e}"))?;
    Ok(())
}

fn map_coord_distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    (dx * dx + dy * dy).sqrt()
}

fn path_cost_via(
    prev: Option<(f64, f64)>,
    via: (f64, f64),
    next: Option<(f64, f64)>,
) -> f64 {
    let mut cost = 0.0;
    if let Some(p) = prev {
        cost += map_coord_distance(p, via);
    }
    if let Some(n) = next {
        cost += map_coord_distance(via, n);
    }
    cost
}

fn load_cp_map_positions(conn: &Connection) -> Result<HashMap<i64, (f64, f64)>, String> {
    let mut out: HashMap<i64, (f64, f64)> = HashMap::new();
    let mut stmt = conn
        .prepare(
            r#"
            SELECT cp_number, map_x, map_y
            FROM cp_legends
            WHERE map_x IS NOT NULL AND map_y IS NOT NULL
            "#,
        )
        .map_err(|e| format!("prepare cp map positions: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?)))
        .map_err(|e| format!("query cp map positions: {e}"))?;
    for row in rows {
        let (cp, x, y) = row.map_err(|e| format!("read cp map position: {e}"))?;
        out.insert(cp, (x, y));
    }

    let special = get_course_map_special_points(conn)?;
    if let (Some(cp), Some(x), Some(y)) =
        (special.start_cp, special.start_map_x, special.start_map_y)
    {
        out.entry(cp).or_insert((x, y));
    }
    if let (Some(x), Some(y)) = (special.finish_map_x, special.finish_map_y) {
        out.entry(special.finish_cp).or_insert((x, y));
    }
    Ok(out)
}

fn nearest_mapped_neighbor(
    marks: &[Mark],
    index: usize,
    direction: i32,
    positions: &HashMap<i64, (f64, f64)>,
) -> Option<(f64, f64)> {
    if direction < 0 {
        for m in marks[..index].iter().rev() {
            if let Some(pos) = positions.get(&m.cp_number) {
                return Some(*pos);
            }
        }
    } else {
        for m in marks.iter().skip(index + 1) {
            if let Some(pos) = positions.get(&m.cp_number) {
                return Some(*pos);
            }
        }
    }
    None
}

fn classify_remap_confidence(
    cost_keep: f64,
    cost_remap: f64,
    has_both_sides: bool,
) -> (String, String) {
    let delta = cost_keep - cost_remap;
    let relative = if cost_keep > 1e-9 {
        delta / cost_keep
    } else {
        0.0
    };
    if !has_both_sides {
        if delta > 0.04 {
            (
                "medium".to_string(),
                "Есть только один сосед с координатами; перегон короче через целевой КП"
                    .to_string(),
            )
        } else if delta < -0.04 {
            (
                "medium".to_string(),
                "Есть только один сосед с координатами; перегон короче через исходный КП"
                    .to_string(),
            )
        } else {
            (
                "low".to_string(),
                "Мало геометрии для уверенного решения — нужна ручная проверка".to_string(),
            )
        }
    } else if delta > 0.035 || relative > 0.18 {
        (
            "high".to_string(),
            format!("Путь через целевой КП заметно короче (Δ={delta:.3}, относит. {:.0}%)", relative * 100.0),
        )
    } else if delta < -0.035 || relative < -0.18 {
        (
            "high".to_string(),
            format!("Путь через исходный КП заметно короче (Δ={delta:.3}, относит. {:.0}%)", relative * 100.0),
        )
    } else if delta.abs() > 0.012 || relative.abs() > 0.07 {
        (
            "medium".to_string(),
            format!("Небольшая разница длин перегонов (Δ={delta:.3})"),
        )
    } else {
        (
            "low".to_string(),
            "Длины перегонов почти равны — нужна ручная проверка".to_string(),
        )
    }
}

pub fn analyze_cp_station_remap(
    conn: &Connection,
    from_cp: i64,
    to_cp: i64,
) -> Result<CpRemapAnalyzeSummary, String> {
    if from_cp <= 0 || to_cp <= 0 {
        return Err("Номера КП должны быть положительными".to_string());
    }
    if from_cp == to_cp {
        return Err("Исходный и целевой КП должны различаться".to_string());
    }

    let positions = load_cp_map_positions(conn)?;
    let missing_map_positions =
        !positions.contains_key(&from_cp) || !positions.contains_key(&to_cp);
    let from_pos = positions.get(&from_cp).copied();
    let to_pos = positions.get(&to_cp).copied();

    let mut participants_stmt = conn
        .prepare(
            r#"
            SELECT DISTINCT p.id, p.participant_id, p.name
            FROM participants p
            JOIN marks_raw m ON m.finish_participant_id = p.id
            WHERE m.cp_number = ?
            ORDER BY p.name COLLATE NOCASE, p.id
            "#,
        )
        .map_err(|e| format!("prepare participants with from_cp: {e}"))?;
    let participant_rows = participants_stmt
        .query_map(params![from_cp], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| format!("query participants with from_cp: {e}"))?;

    let mut suggestions = Vec::new();
    let mut participants_with_from_cp = 0_i64;
    let mut remap_suggested = 0_i64;
    let mut keep_suggested = 0_i64;
    let mut high_confidence_remaps = 0_i64;

    for row in participant_rows {
        let (finish_id, bib, name) =
            row.map_err(|e| format!("read participant with from_cp: {e}"))?;
        participants_with_from_cp += 1;

        let result_id: Option<i64> = conn
            .query_row(
                r#"
                SELECT id FROM results
                WHERE finish_participant_id = ?
                ORDER BY id DESC
                LIMIT 1
                "#,
                params![finish_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("lookup result id: {e}"))?;

        let tx = conn
            .unchecked_transaction()
            .map_err(|e| format!("start remap analyze tx: {e}"))?;
        let mut marks = load_marks(&tx, finish_id)?;
        let mut exclusion_rules = load_leg_exclusion_rules(&tx, finish_id, &bib)?;
        apply_legacy_corrections(&tx, finish_id, &mut marks, &mut exclusion_rules)?;
        let manual_corrections = load_manual_corrections(&tx, finish_id)?;
        apply_manual_mark_corrections(&mut marks, &manual_corrections);
        marks = normalize_mark_clocks(&marks);
        tx.commit()
            .map_err(|e| format!("commit remap analyze tx: {e}"))?;

        let candidate_indexes: Vec<usize> = marks
            .iter()
            .enumerate()
            .filter(|(_, m)| m.cp_number == from_cp)
            .map(|(idx, _)| idx)
            .collect();

        for index in candidate_indexes {
            let mark = &marks[index];
            let mark_time = mark.mark_time.format("%Y-%m-%d %H:%M:%S").to_string();
            let already_applied = manual_corrections.iter().any(|c| {
                c.correction_type == "remap_cp"
                    && c.payload.get("from_cp").and_then(|v| v.as_i64()) == Some(from_cp)
                    && c.payload.get("to_cp").and_then(|v| v.as_i64()) == Some(to_cp)
                    && c.payload.get("mark_time").and_then(|v| v.as_str())
                        == Some(mark_time.as_str())
            });

            let prev = nearest_mapped_neighbor(&marks, index, -1, &positions);
            let next = nearest_mapped_neighbor(&marks, index, 1, &positions);
            let has_both_sides = prev.is_some() && next.is_some();

            let (suggested_cp, action, confidence, cost_keep, cost_remap, reason) =
                match (from_pos, to_pos) {
                    (Some(fp), Some(tp)) => {
                        let cost_keep = path_cost_via(prev, fp, next);
                        let cost_remap = path_cost_via(prev, tp, next);
                        let (confidence, reason) =
                            classify_remap_confidence(cost_keep, cost_remap, has_both_sides);
                        if cost_remap + 1e-9 < cost_keep {
                            (
                                to_cp,
                                "remap".to_string(),
                                confidence,
                                cost_keep,
                                cost_remap,
                                reason,
                            )
                        } else {
                            (
                                from_cp,
                                "keep".to_string(),
                                confidence,
                                cost_keep,
                                cost_remap,
                                reason,
                            )
                        }
                    }
                    _ => (
                        from_cp,
                        "keep".to_string(),
                        "low".to_string(),
                        0.0,
                        0.0,
                        "На карте нет координат исходного и/или целевого КП — автоматика недоступна"
                            .to_string(),
                    ),
                };

            if action == "remap" {
                remap_suggested += 1;
                if confidence == "high" {
                    high_confidence_remaps += 1;
                }
            } else {
                keep_suggested += 1;
            }

            let prev_cp = if index > 0 {
                Some(marks[index - 1].cp_number)
            } else {
                None
            };
            let next_cp = marks.get(index + 1).map(|m| m.cp_number);
            let context_start = index.saturating_sub(3);
            let context_end = (index + 4).min(marks.len());
            let context_cps: Vec<i64> = marks[context_start..context_end]
                .iter()
                .map(|m| m.cp_number)
                .collect();

            suggestions.push(CpRemapSuggestion {
                finish_participant_id: finish_id,
                participant_id: bib.clone(),
                name: name.clone(),
                result_id,
                mark_seq: mark.seq,
                mark_time,
                from_cp,
                to_cp,
                suggested_cp,
                action,
                confidence,
                cost_keep,
                cost_remap,
                reason,
                already_applied,
                prev_cp,
                next_cp,
                context_cps,
            });
        }
    }

    Ok(CpRemapAnalyzeSummary {
        from_cp,
        to_cp,
        participants_with_from_cp,
        suggestions,
        remap_suggested,
        keep_suggested,
        high_confidence_remaps,
        missing_map_positions,
    })
}

pub fn apply_cp_remap_corrections(
    conn: &Connection,
    items: &[CpRemapApplyItem],
) -> Result<CpRemapApplySummary, String> {
    let mut inserted = 0_i64;
    let mut skipped_existing = 0_i64;
    let mut failed = 0_i64;

    for item in items {
        if item.from_cp == item.to_cp {
            failed += 1;
            continue;
        }
        if parse_time(&item.mark_time).is_err() {
            failed += 1;
            continue;
        }
        if require_finish_participant(conn, item.finish_participant_id).is_err() {
            failed += 1;
            continue;
        }

        let duplicate: Option<i64> = conn
            .query_row(
                r#"
                SELECT id
                FROM manual_corrections
                WHERE finish_participant_id = ?
                  AND correction_type = 'remap_cp'
                  AND json_extract(payload_json, '$.from_cp') = ?
                  AND json_extract(payload_json, '$.to_cp') = ?
                  AND json_extract(payload_json, '$.mark_time') = ?
                LIMIT 1
                "#,
                params![
                    item.finish_participant_id,
                    item.from_cp,
                    item.to_cp,
                    item.mark_time
                ],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("check duplicate remap_cp: {e}"))?;
        if duplicate.is_some() {
            skipped_existing += 1;
            continue;
        }

        let mut payload = json!({
            "from_cp": item.from_cp,
            "to_cp": item.to_cp,
            "mark_time": item.mark_time,
        });
        if let Some(seq) = item.seq {
            payload["seq"] = json!(seq);
        }

        match conn.execute(
            r#"
            INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
            VALUES(?, 'remap_cp', ?)
            "#,
            params![item.finish_participant_id, payload.to_string()],
        ) {
            Ok(_) => inserted += 1,
            Err(_) => failed += 1,
        }
    }

    Ok(CpRemapApplySummary {
        inserted,
        skipped_existing,
        failed,
    })
}

pub fn add_anomaly_day_shift_correction(conn: &Connection, participant_id: &str) -> Result<(), String> {
    let finish_id = parse_finish_participant_id(participant_id)?;
    require_finish_participant(conn, finish_id)?;
    let anomaly_exists: Option<i64> = conn
        .query_row(
            r#"
            SELECT id
            FROM participant_anomalies
            WHERE finish_participant_id = ?
              AND anomaly_type = 'start_time_day_shift'
            LIMIT 1
            "#,
            params![finish_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check participant anomaly exists: {e}"))?;
    if anomaly_exists.is_none() {
        return Err(
            "Для участника нет аномалии 'сдвиг даты старта'. Запустите поиск аномалий."
                .to_string(),
        );
    }
    let duplicate: Option<i64> = conn
        .query_row(
            r#"
            SELECT id
            FROM manual_corrections
            WHERE finish_participant_id = ?
              AND correction_type = 'anomaly_day_shift_24h'
            LIMIT 1
            "#,
            params![finish_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check duplicate anomaly correction: {e}"))?;
    if duplicate.is_some() {
        return Err("Корректировка аномалии (-24ч) уже существует для этого участника".to_string());
    }
    conn.execute(
        r#"
        INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
        VALUES(?, 'anomaly_day_shift_24h', ?)
        "#,
        params![
            finish_id,
            json!({
                "seconds": 86400,
                "anomaly_type": "start_time_day_shift"
            })
            .to_string()
        ],
    )
    .map_err(|e| format!("insert anomaly correction: {e}"))?;
    Ok(())
}

fn resolve_start_mark_time(conn: &Connection, mark_time: &str) -> Result<String, String> {
    let raw = mark_time.trim();
    if raw.is_empty() {
        return Err("Некорректное время старта. Ожидается YYYY-MM-DD HH:MM:SS или ЧЧ:ММ:СС.".to_string());
    }
    if let Ok(parsed) = parse_time(raw) {
        return Ok(parsed.format("%Y-%m-%d %H:%M:%S").to_string());
    }
    // Phone field sync sends HH:MM:SS; stamp with competition_date.
    let settings = get_settings(conn)?;
    let date = settings.competition_date.trim();
    if date.is_empty() {
        return Err("Не задана дата соревнования для стартовой отметки.".to_string());
    }
    let combined = format!("{date} {raw}");
    let parsed = parse_time(&combined).map_err(|_| {
        "Некорректное время старта. Ожидается YYYY-MM-DD HH:MM:SS или ЧЧ:ММ:СС.".to_string()
    })?;
    Ok(parsed.format("%Y-%m-%d %H:%M:%S").to_string())
}

fn upsert_set_start_mark(
    conn: &Connection,
    finish_id: i64,
    start_cp: i64,
    mark_time: &str,
) -> Result<(), String> {
    let payload = json!({
        "cp_number": start_cp,
        "mark_time": mark_time
    })
    .to_string();
    let existing: Option<i64> = conn
        .query_row(
            r#"
            SELECT id
            FROM manual_corrections
            WHERE finish_participant_id = ?
              AND correction_type = 'set_start_mark'
            LIMIT 1
            "#,
            params![finish_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check existing set_start_mark: {e}"))?;
    if let Some(id) = existing {
        conn.execute(
            "UPDATE manual_corrections SET payload_json = ? WHERE id = ?",
            params![payload, id],
        )
        .map_err(|e| format!("update set_start_mark correction: {e}"))?;
    } else {
        conn.execute(
            r#"
            INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
            VALUES(?, 'set_start_mark', ?)
            "#,
            params![finish_id, payload],
        )
        .map_err(|e| format!("insert set_start_mark correction: {e}"))?;
    }
    Ok(())
}

pub fn set_start_mark_correction(
    conn: &Connection,
    participant_id: &str,
    mark_time: String,
) -> Result<(), String> {
    let finish_id = parse_finish_participant_id(participant_id)?;
    require_finish_participant(conn, finish_id)?;
    let settings = get_settings(conn)?;
    if !is_course_order_kind(&settings.sport_kind) {
        return Err("Правка стартовой отметки доступна только для заданного направления.".to_string());
    }
    let Some(start_cp) = settings.start_cp else {
        return Err("Не задана стартовая станция в настройках.".to_string());
    };
    let anomaly_exists: Option<i64> = conn
        .query_row(
            r#"
            SELECT id
            FROM participant_anomalies
            WHERE finish_participant_id = ?
              AND anomaly_type IN ('start_punch_missing', 'start_punch_after_finish')
            LIMIT 1
            "#,
            params![finish_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check start punch anomaly exists: {e}"))?;
    if anomaly_exists.is_none() {
        return Err(
            "Для участника нет аномалии стартовой отметки. Запустите поиск аномалий.".to_string(),
        );
    }
    let mark_time = resolve_start_mark_time(conn, &mark_time)?;
    upsert_set_start_mark(conn, finish_id, start_cp, &mark_time)
}

/// Field-journal path: phone `correction_add_cp` for the configured start station.
/// Does not require a prior anomaly scan (phones never create desktop anomalies).
pub fn apply_field_set_start_mark(
    conn: &Connection,
    finish_id: i64,
    mark_time: &str,
) -> Result<(), String> {
    require_finish_participant(conn, finish_id)?;
    let settings = get_settings(conn)?;
    if !is_course_order_kind(&settings.sport_kind) {
        return Err("Правка стартовой отметки доступна только для заданного направления.".to_string());
    }
    let Some(start_cp) = settings.start_cp else {
        return Err("Не задана стартовая станция в настройках.".to_string());
    };
    let mark_time = resolve_start_mark_time(conn, mark_time)?;
    upsert_set_start_mark(conn, finish_id, start_cp, &mark_time)
}

pub fn add_anomaly_day_shift_corrections_for_all(
    conn: &Connection,
) -> Result<BulkAnomalyCorrectionSummary, String> {
    let participants_with_anomaly: i64 = conn
        .query_row(
            r#"
            SELECT COUNT(*)
            FROM (
                SELECT DISTINCT finish_participant_id
                FROM participant_anomalies
                WHERE anomaly_type = 'start_time_day_shift'
            )
            "#,
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("count participants with anomaly: {e}"))?;
    let payload = json!({
        "seconds": 86400,
        "anomaly_type": "start_time_day_shift"
    })
    .to_string();
    let inserted = conn
        .execute(
            r#"
            INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
            SELECT a.finish_participant_id, 'anomaly_day_shift_24h', ?
            FROM (
                SELECT DISTINCT finish_participant_id
                FROM participant_anomalies
                WHERE anomaly_type = 'start_time_day_shift'
            ) a
            WHERE NOT EXISTS (
                SELECT 1
                FROM manual_corrections mc
                WHERE mc.finish_participant_id = a.finish_participant_id
                  AND mc.correction_type = 'anomaly_day_shift_24h'
            )
            "#,
            params![payload],
        )
        .map_err(|e| format!("insert bulk anomaly corrections: {e}"))? as i64;
    if inserted == 0 {
        return Err(
            "Нет участников, к которым можно применить -24ч (либо аномалий нет, либо корректировки уже применены)."
                .to_string(),
        );
    }
    Ok(BulkAnomalyCorrectionSummary {
        participants_with_anomaly,
        inserted,
        already_corrected: (participants_with_anomaly - inserted).max(0),
    })
}

pub fn rollback_anomaly_day_shift_corrections_for_all(
    conn: &Connection,
) -> Result<BulkAnomalyRollbackSummary, String> {
    let removed = conn
        .execute(
            "DELETE FROM manual_corrections WHERE correction_type = 'anomaly_day_shift_24h'",
            [],
        )
        .map_err(|e| format!("delete bulk anomaly corrections: {e}"))? as i64;
    if removed == 0 {
        return Err("Нет примененных корректировок -24ч для отката.".to_string());
    }
    Ok(BulkAnomalyRollbackSummary { removed })
}

pub fn get_anomaly_bulk_actions_state(conn: &Connection) -> Result<AnomalyBulkActionsState, String> {
    let available_apply_count: i64 = conn
        .query_row(
            r#"
            SELECT COUNT(*)
            FROM (
                SELECT DISTINCT a.finish_participant_id
                FROM participant_anomalies a
                WHERE a.anomaly_type = 'start_time_day_shift'
                  AND NOT EXISTS (
                    SELECT 1
                    FROM manual_corrections mc
                    WHERE mc.finish_participant_id = a.finish_participant_id
                      AND mc.correction_type = 'anomaly_day_shift_24h'
                  )
            )
            "#,
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("count available anomaly apply actions: {e}"))?;
    let applied_count: i64 = conn
        .query_row(
            r#"
            SELECT COUNT(*)
            FROM (
                SELECT DISTINCT finish_participant_id
                FROM manual_corrections
                WHERE correction_type = 'anomaly_day_shift_24h'
                  AND finish_participant_id IS NOT NULL
            )
            "#,
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("count applied anomaly corrections: {e}"))?;
    Ok(AnomalyBulkActionsState {
        can_apply_day_shift_24h: available_apply_count > 0,
        can_rollback_day_shift_24h: applied_count > 0,
        available_apply_count,
        applied_count,
    })
}

pub fn remove_cp_correction(
    conn: &Connection,
    participant_id: Option<String>,
    cp_number: i64,
    remove_mode: String,
    participant_scope: String,
) -> Result<(), String> {
    let scoped_finish_id = if participant_scope == "one" {
        let raw = participant_id
            .filter(|x| !x.trim().is_empty())
            .ok_or_else(|| {
                "finish participant id is required for participant_scope=one".to_string()
            })?;
        let finish_id = parse_finish_participant_id(&raw)?;
        require_finish_participant(conn, finish_id)?;
        Some(finish_id)
    } else if participant_scope == "all" {
        None
    } else {
        return Err("participant_scope must be one of: one, all".to_string());
    };
    let settings = get_settings(conn)?;
    let remove_mode = if is_course_order_kind(&settings.sport_kind) {
        if participant_scope != "all" {
            return Err(
                "В заданном направлении КП снимается только для всех участников — в настройках."
                    .to_string(),
            );
        }
        if !cp_exists_on_any_course(conn, cp_number)? {
            return Err(format!(
                "КП {cp_number} нет ни на одной дистанции. Снять можно только существующий КП."
            ));
        }
        "from_course".to_string()
    } else if remove_mode == "remove_legs" || remove_mode == "points_only" {
        remove_mode
    } else {
        return Err("remove_mode must be one of: remove_legs, points_only".to_string());
    };
    let duplicate: Option<i64> = if let Some(finish_id) = scoped_finish_id {
        conn.query_row(
            r#"
            SELECT id
            FROM manual_corrections
            WHERE finish_participant_id = ?
              AND correction_type = 'remove_cp'
              AND json_extract(payload_json, '$.cp_number') = ?
            LIMIT 1
            "#,
            params![finish_id, cp_number],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check duplicate personal remove_cp correction: {e}"))?
    } else {
        conn.query_row(
            r#"
            SELECT id
            FROM manual_corrections
            WHERE finish_participant_id IS NULL
              AND correction_type = 'remove_cp'
              AND json_extract(payload_json, '$.cp_number') = ?
            LIMIT 1
            "#,
            params![cp_number],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check duplicate global remove_cp correction: {e}"))?
    };
    if duplicate.is_some() {
        return Err(format!(
            "Корректировка удаления КП {cp_number} для данной области уже существует"
        ));
    }
    conn.execute(
        r#"
        INSERT INTO manual_corrections(finish_participant_id, correction_type, payload_json)
        VALUES(?, 'remove_cp', ?)
        "#,
        params![
            scoped_finish_id,
            json!({
                "cp_number": cp_number,
                "remove_mode": remove_mode
            })
            .to_string()
        ],
    )
    .map_err(|e| format!("insert remove_cp correction: {e}"))?;
    Ok(())
}

pub fn add_exclusion_rule(
    conn: &Connection,
    participant_scope: String,
    participant_id: Option<String>,
    format_id: Option<i64>,
    course_id: Option<i64>,
    from_cp: i64,
    to_cp: i64,
    direction: String,
    apply_mode: String,
    max_leg_seconds: Option<i64>,
) -> Result<(), String> {
    let settings = get_settings(conn)?;
    let (from_cp, to_cp, direction, apply_mode, participant_scope, format_id, course_id) =
        if is_course_order_kind(&settings.sport_kind) {
            let (from_cp, to_cp, direction, apply_mode, course_id) =
                prepare_orient_exclusion_fields(conn, from_cp, to_cp, course_id, None)?;
            (
                from_cp,
                to_cp,
                direction,
                apply_mode,
                "all".to_string(),
                None,
                Some(course_id),
            )
        } else {
            (
                from_cp,
                to_cp,
                direction,
                apply_mode,
                participant_scope,
                format_id,
                None,
            )
        };
    validate_rule_fields(&direction, &apply_mode, max_leg_seconds)?;
    let (scoped_finish_id, scoped_format_id) =
        resolve_exclusion_scope(conn, &participant_scope, participant_id, format_id)?;
    conn.execute(
        r#"
        INSERT INTO leg_exclusion_rules(
            finish_participant_id, format_id, course_id, from_cp, to_cp, direction, apply_mode, max_leg_seconds
        ) VALUES(?, ?, ?, ?, ?, ?, ?, ?)
        "#,
        params![
            scoped_finish_id,
            scoped_format_id,
            course_id,
            from_cp,
            to_cp,
            direction,
            apply_mode,
            max_leg_seconds
        ],
    )
    .map_err(|e| format!("insert exclusion rule: {e}"))?;
    Ok(())
}

pub fn update_exclusion_rule(
    conn: &Connection,
    rule_id: i64,
    participant_scope: String,
    participant_id: Option<String>,
    format_id: Option<i64>,
    course_id: Option<i64>,
    from_cp: i64,
    to_cp: i64,
    direction: String,
    apply_mode: String,
    max_leg_seconds: Option<i64>,
) -> Result<(), String> {
    let settings = get_settings(conn)?;
    let (from_cp, to_cp, direction, apply_mode, participant_scope, format_id, course_id) =
        if is_course_order_kind(&settings.sport_kind) {
            let (from_cp, to_cp, direction, apply_mode, course_id) =
                prepare_orient_exclusion_fields(conn, from_cp, to_cp, course_id, Some(rule_id))?;
            (
                from_cp,
                to_cp,
                direction,
                apply_mode,
                "all".to_string(),
                None,
                Some(course_id),
            )
        } else {
            (
                from_cp,
                to_cp,
                direction,
                apply_mode,
                participant_scope,
                format_id,
                None,
            )
        };
    validate_rule_fields(&direction, &apply_mode, max_leg_seconds)?;
    let existing = conn
        .query_row(
            "SELECT id FROM leg_exclusion_rules WHERE id = ?",
            params![rule_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|e| format!("check rule exists: {e}"))?;
    if existing.is_none() {
        return Err(format!("Rule {rule_id} not found"));
    }
    let (scoped_finish_id, scoped_format_id) =
        resolve_exclusion_scope(conn, &participant_scope, participant_id, format_id)?;
    conn.execute(
        r#"
        UPDATE leg_exclusion_rules
        SET finish_participant_id = ?, format_id = ?, course_id = ?, from_cp = ?, to_cp = ?, direction = ?, apply_mode = ?, max_leg_seconds = ?
        WHERE id = ?
        "#,
        params![
            scoped_finish_id,
            scoped_format_id,
            course_id,
            from_cp,
            to_cp,
            direction,
            apply_mode,
            max_leg_seconds,
            rule_id
        ],
    )
    .map_err(|e| format!("update exclusion rule: {e}"))?;
    Ok(())
}

pub fn delete_exclusion_rule(conn: &Connection, rule_id: i64) -> Result<(), String> {
    let existing = conn
        .query_row(
            "SELECT id FROM leg_exclusion_rules WHERE id = ?",
            params![rule_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|e| format!("check rule exists: {e}"))?;
    if existing.is_none() {
        return Err(format!("Rule {rule_id} not found"));
    }
    conn.execute(
        "DELETE FROM leg_exclusion_rules WHERE id = ?",
        params![rule_id],
    )
    .map_err(|e| format!("delete exclusion rule: {e}"))?;
    Ok(())
}

pub fn query_exclusion_rules(
    conn: &Connection,
    participant_id: Option<String>,
    format_id: Option<i64>,
) -> Result<Vec<ExclusionRuleRow>, String> {
    let (sql, params_vec): (&str, Vec<rusqlite::types::Value>) =
        if let Some(pid) = participant_id {
            let finish_id = parse_finish_participant_id(&pid)?;
            (
                r#"
                SELECT r.id, r.finish_participant_id, r.format_id, f.format_name,
                       r.from_cp, r.to_cp, r.direction, r.apply_mode, r.max_leg_seconds, r.created_at,
                       r.course_id, c.name
                FROM leg_exclusion_rules r
                LEFT JOIN start_protocol_formats f ON f.id = r.format_id
                LEFT JOIN courses c ON c.id = r.course_id
                WHERE r.finish_participant_id = ?
                   OR (
                        r.finish_participant_id IS NULL
                        AND (
                            r.format_id IS NULL
                            OR r.format_id = (
                                SELECT sp.format_id
                                FROM start_protocol sp
                                JOIN participants p ON p.participant_id = sp.participant_id
                                WHERE p.id = ?
                                LIMIT 1
                            )
                        )
                   )
                ORDER BY r.id
                "#,
                vec![
                    rusqlite::types::Value::Integer(finish_id),
                    rusqlite::types::Value::Integer(finish_id),
                ],
            )
        } else if let Some(fid) = format_id {
            (
                r#"
                SELECT r.id, r.finish_participant_id, r.format_id, f.format_name,
                       r.from_cp, r.to_cp, r.direction, r.apply_mode, r.max_leg_seconds, r.created_at,
                       r.course_id, c.name
                FROM leg_exclusion_rules r
                LEFT JOIN start_protocol_formats f ON f.id = r.format_id
                LEFT JOIN courses c ON c.id = r.course_id
                WHERE r.finish_participant_id IS NULL AND r.format_id = ?
                ORDER BY r.id
                "#,
                vec![rusqlite::types::Value::Integer(fid)],
            )
        } else {
            (
                r#"
                SELECT r.id, r.finish_participant_id, r.format_id, f.format_name,
                       r.from_cp, r.to_cp, r.direction, r.apply_mode, r.max_leg_seconds, r.created_at,
                       r.course_id, c.name
                FROM leg_exclusion_rules r
                LEFT JOIN start_protocol_formats f ON f.id = r.format_id
                LEFT JOIN courses c ON c.id = r.course_id
                WHERE r.finish_participant_id IS NULL
                ORDER BY CASE WHEN r.format_id IS NULL THEN 0 ELSE 1 END,
                         IFNULL(c.name, ''),
                         IFNULL(f.format_name, ''),
                         r.id
                "#,
                vec![],
            )
        };
    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| format!("prepare exclusion rules query: {e}"))?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(params_vec), |r| {
            let finish_participant_id: Option<i64> = r.get(1)?;
            let format_id: Option<i64> = r.get(2)?;
            let course_id: Option<i64> = r.get(10)?;
            let scope = if finish_participant_id.is_some() {
                "personal".to_string()
            } else if format_id.is_some() {
                "format".to_string()
            } else if course_id.is_some() {
                "course".to_string()
            } else {
                "global".to_string()
            };
            Ok(ExclusionRuleRow {
                id: r.get(0)?,
                finish_participant_id,
                format_id,
                format_name: r.get(3)?,
                course_id,
                course_name: r.get(11)?,
                from_cp: r.get(4)?,
                to_cp: r.get(5)?,
                direction: r.get(6)?,
                apply_mode: r.get(7)?,
                max_leg_seconds: r.get(8)?,
                created_at: r.get(9)?,
                scope,
            })
        })
        .map_err(|e| format!("query exclusion rules: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read exclusion rule row: {e}"))?);
    }
    Ok(out)
}

pub fn query_manual_corrections(
    conn: &Connection,
    participant_id: Option<String>,
) -> Result<Vec<CorrectionRow>, String> {
    let (sql, params_vec): (&str, Vec<rusqlite::types::Value>) = if let Some(pid) = participant_id {
        let finish_id = parse_finish_participant_id(&pid)?;
        (
            r#"
            SELECT id, finish_participant_id, correction_type, payload_json, created_at
            FROM manual_corrections
            WHERE finish_participant_id = ? OR finish_participant_id IS NULL
            ORDER BY id DESC
            "#,
            vec![rusqlite::types::Value::Integer(finish_id)],
        )
    } else {
        (
            r#"
            SELECT id, finish_participant_id, correction_type, payload_json, created_at
            FROM manual_corrections
            WHERE finish_participant_id IS NULL
            ORDER BY id DESC
            "#,
            vec![],
        )
    };
    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| format!("prepare manual corrections query: {e}"))?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(params_vec), |r| {
            let payload_raw: String = r.get(3)?;
            let payload: Value = serde_json::from_str(&payload_raw).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    3,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                )
            })?;
            let finish_id: Option<i64> = r.get(1)?;
            Ok(CorrectionRow {
                id: r.get(0)?,
                finish_participant_id: finish_id,
                scope: if finish_id.is_some() {
                    "personal".to_string()
                } else {
                    "global".to_string()
                },
                source_table: "manual_corrections".to_string(),
                correction_type: r.get(2)?,
                payload,
                created_at: r.get(4)?,
            })
        })
        .map_err(|e| format!("query manual corrections: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read manual correction row: {e}"))?);
    }
    Ok(out)
}

pub fn delete_correction_entry(conn: &Connection, source_table: String, correction_id: i64) -> Result<(), String> {
    let table = match source_table.as_str() {
        "manual_corrections" => "manual_corrections",
        "legacy_corrections" => "corrections",
        _ => return Err("source_table must be one of: manual_corrections, legacy_corrections".to_string()),
    };
    let exists: Option<i64> = conn
        .query_row(
            &format!("SELECT id FROM {table} WHERE id = ?"),
            params![correction_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("check correction exists: {e}"))?;
    if exists.is_none() {
        return Err(format!("Correction {correction_id} not found"));
    }
    conn.execute(
        &format!("DELETE FROM {table} WHERE id = ?"),
        params![correction_id],
    )
    .map_err(|e| format!("delete correction entry: {e}"))?;
    Ok(())
}

fn reset_import_data(tx: &Transaction<'_>) -> Result<(), rusqlite::Error> {
    clear_finish_import_data(tx)?;
    tx.execute("DELETE FROM leg_exclusion_rules", [])?;
    Ok(())
}

fn clear_finish_import_data(tx: &Transaction<'_>) -> Result<(), rusqlite::Error> {
    // Personal corrections/anomalies/rules cascade via finish_participant_id FK.
    tx.execute("DELETE FROM results", [])?;
    tx.execute("DELETE FROM participants", [])?;
    tx.execute(
        "DELETE FROM manual_corrections WHERE finish_participant_id IS NOT NULL",
        [],
    )?;
    tx.execute("DELETE FROM phone_chip_imports", [])?;
    Ok(())
}

fn record_is_blank(rec: &StringRecord) -> bool {
    rec.iter().all(|c| c.trim().is_empty())
}

fn field(rec: &StringRecord, idx: usize) -> String {
    rec.get(idx).unwrap_or("").trim().to_string()
}

fn chip_column_index(headers: &csv::StringRecord) -> Option<usize> {
    headers.iter().position(|header| {
        let text = header.trim().to_lowercase();
        text.contains("чип") || text == "chip" || text == "chip_number" || text == "chipnumber"
    })
}

fn default_chip_from_bib(participant_id: &str) -> Option<i64> {
    participant_id
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|value| *value > 0)
}

fn parse_optional_chip_number(raw: &str, source_row: i64) -> Result<Option<i64>, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let value = text.parse::<i64>().map_err(|_| {
        format!("Строка {source_row}: некорректный номер чипа «{text}»")
    })?;
    if !(1..=65_535).contains(&value) {
        return Err(format!(
            "Строка {source_row}: номер чипа должен быть от 1 до 65535"
        ));
    }
    Ok(Some(value))
}

fn chip_number_from_row(
    rec: &StringRecord,
    chip_col: Option<usize>,
    participant_id: &str,
    source_row: i64,
    sfr: bool,
) -> Result<Option<i64>, String> {
    if !sfr {
        if let Some(idx) = chip_col {
            if let Some(value) = parse_optional_chip_number(&field(rec, idx), source_row)? {
                return Ok(Some(value));
            }
        }
    }
    Ok(default_chip_from_bib(participant_id))
}

fn set_protocol_chip_number_tx(
    tx: &Transaction<'_>,
    protocol_id: i64,
    chip_number: Option<i64>,
) -> Result<(), String> {
    tx.execute(
        "UPDATE start_protocol SET chip_number = ? WHERE id = ?",
        params![chip_number, protocol_id],
    )
    .map_err(|e| format!("set chip_number: {e}"))?;
    Ok(())
}

fn fill_missing_chip_numbers_tx(tx: &Transaction<'_>) -> Result<(), String> {
    tx.execute(
        r#"
        UPDATE start_protocol
        SET chip_number = CAST(TRIM(participant_id) AS INTEGER)
        WHERE (chip_number IS NULL OR chip_number <= 0)
          AND TRIM(participant_id) GLOB '[0-9]*'
          AND TRIM(participant_id) NOT GLOB '*[^0-9]*'
        "#,
        [],
    )
    .map_err(|e| format!("fill chip_number: {e}"))?;
    Ok(())
}

fn ensure_unique_chip_numbers_tx(tx: &Transaction<'_>) -> Result<(), String> {
    let mut stmt = tx
        .prepare(
            r#"
            SELECT chip_number, COUNT(*)
            FROM start_protocol
            WHERE chip_number IS NOT NULL AND chip_number > 0
            GROUP BY chip_number
            HAVING COUNT(*) > 1
            "#,
        )
        .map_err(|e| format!("prepare unique chip_number: {e}"))?;
    let mut rows = stmt
        .query([])
        .map_err(|e| format!("query unique chip_number: {e}"))?;
    if let Some(row) = rows.next().map_err(|e| format!("read unique chip_number: {e}"))? {
        let chip: i64 = row.get(0).map_err(|e| format!("chip_number: {e}"))?;
        return Err(format!("Номер чипа {chip} стоит у нескольких участников"));
    }
    Ok(())
}

fn normalize_competition_time(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if NaiveTime::parse_from_str(trimmed, "%H:%M:%S").is_ok() {
        return Ok(trimmed.to_string());
    }
    if let Ok(parsed) = NaiveTime::parse_from_str(trimmed, "%H:%M") {
        return Ok(parsed.format("%H:%M:%S").to_string());
    }
    Err("competition_start_time must be in HH:MM or HH:MM:SS format".to_string())
}

fn competition_start_datetime(settings: &Settings) -> Option<NaiveDateTime> {
    if settings.competition_date.trim().is_empty() || settings.competition_start_time.trim().is_empty() {
        return None;
    }
    let date = NaiveDate::parse_from_str(settings.competition_date.trim(), "%Y-%m-%d").ok()?;
    let time = NaiveTime::parse_from_str(settings.competition_start_time.trim(), "%H:%M:%S").ok()?;
    Some(date.and_time(time))
}

fn parse_birth_date_ru(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    NaiveDate::parse_from_str(trimmed, "%d.%m.%Y")
        .ok()
        .map(|d| d.format("%Y-%m-%d").to_string())
}

const FALLBACK_START_LEG_SECONDS: i64 = 60;

fn insert_orient_start_punch_anomalies(
    conn: &Connection,
    settings: &Settings,
) -> Result<(), String> {
    let Some(start_cp) = settings.start_cp else {
        return Ok(());
    };
    let finish_cp = settings.finish_cp;
    let mut marks_by_participant: BTreeMap<i64, Vec<Mark>> = BTreeMap::new();
    {
        let mut stmt = conn
            .prepare(
                r#"
                SELECT finish_participant_id, cp_number, mark_time, seq
                FROM marks_raw
                ORDER BY finish_participant_id, mark_time, seq
                "#,
            )
            .map_err(|e| format!("prepare marks for start-punch anomalies: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                let ts: String = r.get(2)?;
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    ts,
                    r.get::<_, i64>(3)?,
                ))
            })
            .map_err(|e| format!("query marks for start-punch anomalies: {e}"))?;
        for row in rows {
            let (finish_id, cp_number, ts, seq) =
                row.map_err(|e| format!("read mark for start-punch anomalies: {e}"))?;
            let Ok(mark_time) = parse_time(&ts) else {
                continue;
            };
            marks_by_participant
                .entry(finish_id)
                .or_default()
                .push(Mark {
                    cp_number,
                    mark_time,
                    seq,
                });
        }
    }
    let worst_leg = worst_start_to_cp_seconds(&marks_by_participant, start_cp, finish_cp);
    for (finish_id, marks) in &marks_by_participant {
        let Some(kind) = orient_start_punch_kind(marks, start_cp, finish_cp) else {
            continue;
        };
        let Some(first) = first_course_mark(marks, start_cp, finish_cp) else {
            continue;
        };
        let worst = *worst_leg.get(&first.cp_number).unwrap_or(&FALLBACK_START_LEG_SECONDS);
        let suggested = suggested_start_time(first.mark_time, worst);
        let start_time = marks
            .iter()
            .find(|m| m.cp_number == start_cp)
            .map(|m| m.mark_time.format("%Y-%m-%d %H:%M:%S").to_string());
        let finish_time = marks
            .iter()
            .rev()
            .find(|m| m.cp_number == finish_cp)
            .map(|m| m.mark_time.format("%Y-%m-%d %H:%M:%S").to_string());
        let (title, details) = if kind == "start_punch_missing" {
            (
                "Нет отметки стартовой станции".to_string(),
                format!(
                    "Нет отметки старта {}, есть финиш и другие КП. Первый КП {} в {}. Предлагаемое время старта {} (худший перегон старт→{}: {} с).",
                    start_cp,
                    first.cp_number,
                    first.mark_time.format("%Y-%m-%d %H:%M:%S"),
                    suggested.format("%Y-%m-%d %H:%M:%S"),
                    first.cp_number,
                    worst
                ),
            )
        } else {
            (
                "Старт позже финиша".to_string(),
                format!(
                    "Отметка старта {} в {} позже финиша {} в {}. Предлагаемое время старта {} (худший перегон старт→{}: {} с).",
                    start_cp,
                    start_time.as_deref().unwrap_or("—"),
                    finish_cp,
                    finish_time.as_deref().unwrap_or("—"),
                    suggested.format("%Y-%m-%d %H:%M:%S"),
                    first.cp_number,
                    worst
                ),
            )
        };
        insert_participant_anomaly(
            conn,
            *finish_id,
            &ParticipantAnomaly {
                anomaly_type: kind.to_string(),
                title,
                details,
                payload: json!({
                    "start_cp": start_cp,
                    "finish_cp": finish_cp,
                    "first_cp": first.cp_number,
                    "first_cp_time": first.mark_time.format("%Y-%m-%d %H:%M:%S").to_string(),
                    "worst_leg_seconds": worst,
                    "suggested_start_time": suggested.format("%Y-%m-%d %H:%M:%S").to_string(),
                    "existing_start_time": start_time,
                    "finish_time": finish_time
                }),
                resolved: false,
                resolved_correction_id: None,
                resolved_at: None,
            },
        )?;
    }
    Ok(())
}

fn orient_start_punch_kind(marks: &[Mark], start_cp: i64, finish_cp: i64) -> Option<&'static str> {
    let has_other = marks
        .iter()
        .any(|m| m.cp_number != start_cp && m.cp_number != finish_cp);
    let start_time = marks.iter().find(|m| m.cp_number == start_cp).map(|m| m.mark_time);
    let finish_time = marks
        .iter()
        .rev()
        .find(|m| m.cp_number == finish_cp)
        .map(|m| m.mark_time);
    if !has_other || finish_time.is_none() {
        return None;
    }
    match (start_time, finish_time) {
        (None, Some(_)) => Some("start_punch_missing"),
        (Some(start), Some(finish)) if start > finish => Some("start_punch_after_finish"),
        _ => None,
    }
}

fn first_course_mark(marks: &[Mark], start_cp: i64, finish_cp: i64) -> Option<&Mark> {
    marks
        .iter()
        .find(|m| m.cp_number != start_cp && m.cp_number != finish_cp)
}

fn worst_start_to_cp_seconds(
    marks_by_participant: &BTreeMap<i64, Vec<Mark>>,
    start_cp: i64,
    finish_cp: i64,
) -> HashMap<i64, i64> {
    let mut worst: HashMap<i64, i64> = HashMap::new();
    for marks in marks_by_participant.values() {
        if orient_start_punch_kind(marks, start_cp, finish_cp).is_some() {
            continue;
        }
        let Some(start_time) = marks.iter().find(|m| m.cp_number == start_cp).map(|m| m.mark_time)
        else {
            continue;
        };
        let Some(first) = first_course_mark(marks, start_cp, finish_cp) else {
            continue;
        };
        if first.mark_time <= start_time {
            continue;
        }
        let secs = (first.mark_time - start_time).num_seconds().max(1);
        let entry = worst.entry(first.cp_number).or_insert(secs);
        if secs > *entry {
            *entry = secs;
        }
    }
    worst
}

fn suggested_start_time(first_cp_time: NaiveDateTime, worst_leg_seconds: i64) -> NaiveDateTime {
    first_cp_time - Duration::seconds(worst_leg_seconds.max(1))
}

fn detect_anomalies_for_start_time(start_time: &str, settings: &Settings) -> Vec<ParticipantAnomaly> {
    let mut anomalies = Vec::new();
    let Ok(competition_date) =
        NaiveDate::parse_from_str(settings.competition_date.trim(), "%Y-%m-%d")
    else {
        return anomalies;
    };
    let Ok(participant_start_dt) = parse_time(start_time) else {
        return anomalies;
    };
    if participant_start_dt.date() != competition_date {
        let competition_midnight = competition_date.and_hms_opt(0, 0, 0).unwrap();
        let diff_seconds = (participant_start_dt - competition_midnight).num_seconds();
        anomalies.push(ParticipantAnomaly {
            anomaly_type: "start_time_day_shift".to_string(),
            title: "Сдвиг даты старта".to_string(),
            details: format!(
                "Дата старта участника {} не совпадает с датой соревнования {}",
                participant_start_dt.format("%Y-%m-%d %H:%M:%S"),
                competition_date.format("%Y-%m-%d")
            ),
            payload: json!({
                "participant_start_time": participant_start_dt.format("%Y-%m-%d %H:%M:%S").to_string(),
                "competition_date": competition_date.format("%Y-%m-%d").to_string(),
                "difference_seconds": diff_seconds
            }),
            resolved: false,
            resolved_correction_id: None,
            resolved_at: None,
        });
    }
    anomalies
}

fn parse_time(value: &str) -> Result<NaiveDateTime, chrono::ParseError> {
    NaiveDateTime::parse_from_str(value.trim(), "%Y-%m-%d %H:%M:%S")
}

fn payload_int(payload: &Value, key: &str) -> Result<i64, String> {
    payload
        .get(key)
        .and_then(|v| v.as_i64())
        .ok_or_else(|| format!("payload missing int field: {key}"))
}

fn payload_str(payload: &Value, key: &str) -> Result<String, String> {
    payload
        .get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("payload missing string field: {key}"))
}

#[cfg(test)]
mod tests {
    use super::{
        apply_orient_exclusion_rules, assign_course_correction,
        add_cp_correction, add_exclusion_rule, calculate_orient_result, CourseDef, ManualCorrection,
        course_subsequence_taken, course_subsequence_taken_with_adds, orient_add_cp_counts,
        ensure_schema_extras, filter_course_cps, first_course_mark,
        import_courses_content, import_csv_content, import_phone_snapshot, import_phone_protocol,
        import_start_protocol_content, import_cp_legends_content, init_db, build_event_pack,
        delete_finish_participant, copy_team_punches, mark_did_not_finish, team_punch_copy_options,
        build_start_pack, calculate_result, merge_start_protocol_team, set_format_cp_type_rules, upsert_award_group, EventPack,
        gate_phone_usb_pack_push, get_settings, PhoneImportGate, Participant,
        apply_field_chip_read, apply_field_course_upsert, apply_field_event_config,
        apply_field_exclusion_delete, apply_field_exclusion_upsert, apply_field_person_course,
        apply_field_person_delete, apply_field_team_join, FieldApplyChange, FieldChipReadInput,
        field_op_known, finish_id_for_logical, forget_field_correction, last_manual_correction_id,
        lookup_field_correction, remember_field_correction, store_field_op,
        delete_correction_entry,
        FormatCpTypeRuleInput,
        list_courses, orient_course_legs, orient_start_punch_kind, parse_cp_penalty_minutes, parse_logical_bib, parse_time,
        query_participant_details, query_results, query_start_protocol, recalculate, register_search_functions, resolve_orient_leg_to,
        STATUS_DNS, STATUS_DNF, STATUS_DQ, STATUS_OK,
        set_setting_value, set_settings, suggested_start_time, stamp_clock_times, normalize_mark_clocks,
        ExclusionRule, Mark, Settings,
    };
    use chrono::{Duration, NaiveDate, NaiveTime};
    use rusqlite::Connection;
    use std::collections::{HashMap, HashSet};

    fn memory_db() -> Connection {
        let conn = Connection::open_in_memory().expect("memory db");
        init_db(&conn).expect("init db");
        ensure_schema_extras(&conn).expect("schema extras");
        conn
    }

    #[test]
    fn parse_cp_penalty_minutes_keeps_custom_values() {
        assert_eq!(parse_cp_penalty_minutes("[1,3]"), vec![1, 3]);
        assert_eq!(parse_cp_penalty_minutes("[7,10]"), vec![7, 10]);
        assert!(parse_cp_penalty_minutes("[0,100]").is_empty());
    }

    #[test]
    fn stamp_clock_keeps_midnight_and_leaves_broken_on_same_day() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
        let t = |h, m, s| NaiveTime::from_hms_opt(h, m, s).unwrap();
        let stamped = stamp_clock_times(date, &[t(23, 59, 29), t(0, 0, 14)]);
        assert_eq!(stamped[1] - stamped[0], Duration::seconds(45));

        let broken = stamp_clock_times(date, &[t(10, 1, 0), t(6, 57, 0), t(10, 2, 0)]);
        assert_eq!(broken[1].date(), date);
        assert_eq!(broken[2] - broken[0], Duration::seconds(60));
    }

    #[test]
    fn midnight_finish_is_not_missing() {
        let date = "2026-12-18";
        let marks = vec![
            Mark {
                cp_number: 241,
                mark_time: parse_time(&format!("{date} 23:59:00")).unwrap(),
                seq: 1,
            },
            Mark {
                cp_number: 31,
                mark_time: parse_time(&format!("{date} 23:59:30")).unwrap(),
                seq: 2,
            },
            Mark {
                cp_number: 240,
                mark_time: parse_time(&format!("{date} 00:00:14")).unwrap(),
                seq: 3,
            },
        ];
        let mut courses = HashMap::new();
        courses.insert(
            "d1".to_string(),
            CourseDef {
                controls: vec![31],
                random_order: vec![0],
            },
        );
        let calc = calculate_orient_result(
            &marks,
            &orient_settings(120),
            "D1",
            None,
            &courses,
            &HashSet::new(),
            &[],
            &HashMap::new(),
        );
        assert_eq!(calc.status, STATUS_OK);
        assert_eq!(calc.elapsed_seconds, 74);
        let kept = normalize_mark_clocks(&marks);
        assert_eq!(kept.len(), 3);
    }

    #[test]
    fn phone_protocol_adds_walkups_and_fills_blanks() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        conn.execute(
            "INSERT INTO start_protocol(participant_id, name, format_name) VALUES('8', '', '4ч')",
            [],
        )
        .unwrap();
        let body = r#"{
            "people":[
                {"id":8,"name":"Иванов","format":"4ч","gender":"мужской","birthDate":"2009-01-01","teamId":1,"origin":"phone"},
                {"id":9,"name":"","format":"4ч","gender":"","birthDate":"","teamId":1,"origin":"phone"}
            ]
        }"#;
        let (added, updated) = import_phone_protocol(&mut conn, body).unwrap();
        assert_eq!(added, 1);
        assert!(updated >= 1);
        let eight: (String, String, Option<String>, Option<i64>) = conn
            .query_row(
                "SELECT name, format_name, gender, team_id FROM start_protocol WHERE participant_id = '8'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(eight.0, "Иванов");
        assert_eq!(eight.2.as_deref(), Some("мужской"));
        let nine: (String, Option<i64>) = conn
            .query_row(
                "SELECT name, team_id FROM start_protocol WHERE participant_id = '9'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(nine.0, "");
        assert_eq!(eight.3, nine.1);
        assert!(eight.3.unwrap_or(0) > 0);
    }

    #[test]
    fn phone_protocol_does_not_overwrite_desktop_name() {
        let mut conn = memory_db();
        conn.execute(
            "INSERT INTO start_protocol(participant_id, name) VALUES('8', 'Петров')",
            [],
        )
        .unwrap();
        let body = r#"{"people":[{"id":8,"name":"Иванов","format":"4ч"}]}"#;
        let (added, updated) = import_phone_protocol(&mut conn, body).unwrap();
        assert_eq!(added, 0);
        assert_eq!(updated, 1);
        let name: String = conn
            .query_row(
                "SELECT name FROM start_protocol WHERE participant_id = '8'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(name, "Петров");
        let format: String = conn
            .query_row(
                "SELECT format_name FROM start_protocol WHERE participant_id = '8'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(format, "4ч");
    }

    #[test]
    fn phone_protocol_clears_team_when_member_left() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        let joined = r#"{
            "people":[
                {"id":8,"name":"Иванов","format":"4ч","teamId":1},
                {"id":9,"name":"Петрова","format":"4ч","teamId":1}
            ]
        }"#;
        import_phone_protocol(&mut conn, joined).unwrap();
        let team_before: Option<i64> = conn
            .query_row(
                "SELECT team_id FROM start_protocol WHERE participant_id = '8'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(team_before.unwrap_or(0) > 0);
        let left = r#"{
            "people":[
                {"id":8,"name":"Иванов","format":"4ч","teamId":null},
                {"id":9,"name":"Петрова","format":"4ч","teamId":1}
            ]
        }"#;
        let (added, updated) = import_phone_protocol(&mut conn, left).unwrap();
        assert_eq!(added, 0);
        assert!(updated >= 1);
        let eight: Option<i64> = conn
            .query_row(
                "SELECT team_id FROM start_protocol WHERE participant_id = '8'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let nine: Option<i64> = conn
            .query_row(
                "SELECT team_id FROM start_protocol WHERE participant_id = '9'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(eight.unwrap_or(0) <= 0);
        assert_eq!(nine, team_before);
    }

    #[test]
    fn orient_start_protocol_csv_merges_second_course() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        let csv = "номер;фио;дистанция\n8;Иванов Иван;D1\n8;Иванов Иван;D2\n9;Петров;D1\n";
        import_start_protocol_content(&conn, csv, true).unwrap();
        let (rows, total) = query_start_protocol(&conn, 50, 0, None, None, false, false, None, None).unwrap();
        assert_eq!(total, 2);
        let ivan = rows.iter().find(|r| r.participant_id == "8").unwrap();
        assert_eq!(ivan.name, "Иванов Иван");
        assert_eq!(ivan.format_name, "D2");
        assert_eq!(ivan.courses.len(), 2);
        assert!(ivan.courses.iter().any(|c| c == "D1"));
        assert!(ivan.courses.iter().any(|c| c == "D2"));
        let courses = list_courses(&conn).unwrap();
        assert!(courses.iter().any(|c| c.name == "D1"));
        assert!(courses.iter().any(|c| c.name == "D2"));

        import_start_protocol_content(&conn, "номер;фио;дистанция\n8;Иванов Иван;D1\n", false)
            .unwrap();
        let (rows, _) = query_start_protocol(&conn, 50, 0, None, None, false, false, None, None).unwrap();
        let ivan = rows.iter().find(|r| r.participant_id == "8").unwrap();
        assert_eq!(ivan.format_name, "D2");
        assert!(ivan.courses.iter().any(|c| c == "D1"));
        assert!(ivan.courses.iter().any(|c| c == "D2"));
    }

    #[test]
    fn orient_start_protocol_allows_missing_course() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        let summary = import_start_protocol_content(
            &conn,
            "номер;фио\n8;Иванов Иван\n9;Петров;D1\n10;Сидоров;\n",
            true,
        )
        .unwrap();
        assert_eq!(summary.imported_rows, 3);
        assert_eq!(summary.missing_course_count, 2);
        let (rows, total) = query_start_protocol(&conn, 50, 0, None, None, false, false, None, None).unwrap();
        assert_eq!(total, 3);
        let ivan = rows.iter().find(|r| r.participant_id == "8").unwrap();
        assert_eq!(ivan.format_name, "");
        assert!(ivan.courses.is_empty());
        let petrov = rows.iter().find(|r| r.participant_id == "9").unwrap();
        assert_eq!(petrov.format_name, "D1");
        let sidorov = rows.iter().find(|r| r.participant_id == "10").unwrap();
        assert_eq!(sidorov.format_name, "");
    }

    #[test]
    fn start_protocol_sorts_chip_numbers_as_integers() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;формат;пол;дата_рождения\n10;Десять;4ч;мужской;1990-01-01\n2;Два;4ч;мужской;1990-01-01\n1;Один;4ч;мужской;1990-01-01\n11;Одиннадцать;4ч;мужской;1990-01-01\n",
            true,
        )
        .unwrap();
        let (rows, _) = query_start_protocol(&conn, 50, 0, None, None, false, false, None, None).unwrap();
        let bibs: Vec<_> = rows.iter().map(|r| r.participant_id.as_str()).collect();
        assert_eq!(bibs, vec!["1", "2", "10", "11"]);
    }

    #[test]
    fn start_protocol_keeps_team_at_lowest_chip() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;формат;пол;дата_рождения\n10;Десять;4ч;мужской;1990-01-01\n2;Два;4ч;мужской;1990-01-01\n11;Одиннадцать;4ч;мужской;1990-01-01\n",
            true,
        )
        .unwrap();
        let ids: Vec<i64> = {
            let mut stmt = conn
                .prepare("SELECT id FROM start_protocol WHERE participant_id IN ('10', '11') ORDER BY id")
                .unwrap();
            stmt.query_map([], |r| r.get(0))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        };
        merge_start_protocol_team(&conn, ids).unwrap();
        let (rows, _) = query_start_protocol(&conn, 50, 0, None, None, false, false, None, None).unwrap();
        let bibs: Vec<_> = rows.iter().map(|r| r.participant_id.as_str()).collect();
        assert_eq!(bibs, vec!["2", "10", "11"]);
    }

    #[test]
    fn results_sort_chip_numbers_as_integers() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        for (bib, name) in [("10", "Десять"), ("2", "Два"), ("1", "Один")] {
            conn.execute(
                "INSERT INTO results(participant_id, name, status, points_raw, penalty_points, points_final, elapsed_seconds, delay_seconds, penalty_minutes, diagnostics_json)
                 VALUES(?, ?, 'OK', 0, 0, 0, 0, 0, 0, '{}')",
                rusqlite::params![bib, name],
            )
            .unwrap();
        }
        let (rows, _) = query_results(
            &conn,
            50,
            0,
            None,
            None,
            None,
            false,
            None,
            None,
            Some("participant_id".into()),
            Some("asc".into()),
        )
        .unwrap();
        let bibs: Vec<_> = rows.iter().map(|r| r.participant_id.as_str()).collect();
        assert_eq!(bibs, vec!["1", "2", "10"]);
    }

    #[test]
    fn results_sort_dnf_after_disqualified() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        for (bib, name, status, points) in [
            ("3", "Не финишировал", STATUS_DNF, 90_i32),
            ("1", "Ок", STATUS_OK, 100),
            ("2", "Дискв", STATUS_DQ, 80),
            ("4", "Не стартовал", STATUS_DNS, 0),
        ] {
            conn.execute(
                "INSERT INTO results(participant_id, name, status, points_raw, penalty_points, points_final, elapsed_seconds, delay_seconds, penalty_minutes, diagnostics_json)
                 VALUES(?, ?, ?, ?, 0, ?, 0, 0, 0, '{}')",
                rusqlite::params![bib, name, status, points, points],
            )
            .unwrap();
        }
        let (rows, _) = query_results(
            &conn,
            50,
            0,
            None,
            None,
            None,
            false,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let statuses: Vec<_> = rows.iter().map(|r| r.status.as_str()).collect();
        assert_eq!(
            statuses,
            vec![STATUS_OK, STATUS_DQ, STATUS_DNF, STATUS_DNS]
        );
    }

    #[test]
    fn start_protocol_sorts_by_name_and_format() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;формат;пол;дата_рождения\n10;Carl;8ч;мужской;1990-01-01\n2;Ann;4ч;женский;1991-01-01\n1;Boris;8ч;мужской;1992-01-01\n",
            true,
        )
        .unwrap();
        let names = |sort_by: &str, sort_dir: &str| {
            let (rows, _) = query_start_protocol(
                &conn,
                50,
                0,
                None,
                None,
                false,
                false,
                Some(sort_by.into()),
                Some(sort_dir.into()),
            )
            .unwrap();
            rows.into_iter().map(|r| r.name).collect::<Vec<_>>()
        };
        assert_eq!(names("name", "asc"), vec!["Ann", "Boris", "Carl"]);
        assert_eq!(names("name", "desc"), vec!["Carl", "Boris", "Ann"]);
        let formats = {
            let (rows, _) = query_start_protocol(
                &conn,
                50,
                0,
                None,
                None,
                false,
                false,
                Some("format_name".into()),
                Some("asc".into()),
            )
            .unwrap();
            rows.into_iter()
                .map(|r| (r.format_name, r.participant_id))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            formats,
            vec![
                ("4ч".to_string(), "2".to_string()),
                ("8ч".to_string(), "1".to_string()),
                ("8ч".to_string(), "10".to_string())
            ]
        );
    }

    #[test]
    fn import_courses_csv_fills_cp_order_and_accepts_spaces() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция\n8;Иванов Иван;D1\n",
            true,
        )
        .unwrap();
        let before = list_courses(&conn).unwrap();
        assert!(before.iter().any(|c| c.name == "D1" && c.controls.is_empty()));

        import_courses_content(&conn, "D1;31;32;33\nD2;41 42,43\n", false).unwrap();
        let courses = list_courses(&conn).unwrap();
        let d1 = courses.iter().find(|c| c.name == "D1").unwrap();
        let d2 = courses.iter().find(|c| c.name == "D2").unwrap();
        assert_eq!(d1.controls, vec![31, 32, 33]);
        assert_eq!(d2.controls, vec![41, 42, 43]);
    }

    #[test]
    fn import_winorient_courses_txt() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        let text = "D1\t3,8\t30\tS1-36-31-33-32-34-59-58-57-56-39-55-54-42-46-50-51-52-53-49-48-44-60-45-43-41-40-47-37-38-35-F1\nD2\t2,3\t17\tS1-56-57-58-33-31-36-38-40-41-43-45-44-50-46-42-54-55-F1\n";
        import_courses_content(&conn, text, true).unwrap();
        let courses = list_courses(&conn).unwrap();
        let d1 = courses.iter().find(|c| c.name == "D1").unwrap();
        let d2 = courses.iter().find(|c| c.name == "D2").unwrap();
        assert_eq!(d1.controls.len(), 30);
        assert_eq!(&d1.controls[..3], &[36, 31, 33]);
        assert_eq!(*d1.controls.last().unwrap(), 35);
        assert_eq!(
            d2.controls,
            vec![56, 57, 58, 33, 31, 36, 38, 40, 41, 43, 45, 44, 50, 46, 42, 54, 55]
        );
    }

    #[test]
    fn import_iof_xml_courses_reads_length_and_legs() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        let text = include_str!("fixtures/iof-courses.xml");
        import_courses_content(&conn, text, true).unwrap();
        let courses = list_courses(&conn).unwrap();
        let d1 = courses.iter().find(|c| c.name == "D1").unwrap();
        let d2 = courses.iter().find(|c| c.name == "D2").unwrap();
        assert_eq!(d1.length_meters, Some(4820));
        assert_eq!(d1.controls.len(), 28);
        assert_eq!(&d1.controls[..3], &[32, 43, 36]);
        assert_eq!(d1.leg_meters.first().copied().flatten(), Some(133));
        assert_eq!(d1.leg_meters.last().copied().flatten(), Some(274));
        assert_eq!(d2.length_meters, Some(2310));
        assert_eq!(d2.controls.len(), 14);
        let pack = build_start_pack(&conn).unwrap();
        let event = build_event_pack(&conn, "Старт").unwrap();
        let sent = event.formats.iter().find(|row| row.name == "D1").unwrap();
        assert_eq!(sent.length_meters, Some(4820));
        assert_eq!(sent.leg_meters.first().copied().flatten(), Some(133));
        assert_eq!(sent.leg_meters.last().copied().flatten(), Some(274));
        assert_eq!(pack.map_scale_denominator, Some(4000));
        assert!(
            pack.control_positions_mm.contains_key(&31),
            "IOF MapPosition must travel in start-pack for cluster pace"
        );
    }

    #[test]
    fn orient_exclusions_travel_in_start_and_event_pack() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        import_courses_content(&conn, "D2;65;46;35\n", true).unwrap();
        let course_id = list_courses(&conn)
            .unwrap()
            .into_iter()
            .find(|c| c.name == "D2")
            .unwrap()
            .id;
        add_exclusion_rule(
            &conn,
            "all".into(),
            None,
            None,
            Some(course_id),
            65,
            46,
            "forward".into(),
            "remove_legs".into(),
            Some(90),
        )
        .unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция\n8;Тест;D2\n",
            true,
        )
        .unwrap();
        let start = build_start_pack(&conn).unwrap();
        assert_eq!(start.exclusions.len(), 1);
        assert_eq!(start.exclusions[0].course, "D2");
        assert_eq!(start.exclusions[0].from_cp, 65);
        assert_eq!(start.exclusions[0].to_cp, 46);
        let event = build_event_pack(&conn, "Тест").unwrap();
        assert_eq!(event.exclusions.len(), 1);
        assert_eq!(event.exclusions[0].course, "D2");
        assert_eq!(event.exclusions[0].from_cp, 65);
    }

    #[test]
    fn import_iof_xml_merges_geometry_when_controls_match() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        let xml = include_str!("fixtures/iof-courses.xml");
        let parsed = crate::iof_course::parse_iof_course_xml(xml).unwrap();
        let d1_cps = parsed[0]
            .controls
            .iter()
            .map(|cp| cp.to_string())
            .collect::<Vec<_>>()
            .join(";");
        import_courses_content(&conn, &format!("D1;{d1_cps}\n"), true).unwrap();
        import_courses_content(&conn, xml, false).unwrap();
        let d1 = list_courses(&conn)
            .unwrap()
            .into_iter()
            .find(|c| c.name == "D1")
            .unwrap();
        assert_eq!(d1.length_meters, Some(4820));
        assert_eq!(d1.controls, parsed[0].controls);
        assert_eq!(d1.leg_meters.first().copied().flatten(), Some(133));
    }

    #[test]
    fn import_iof_xml_rejects_mismatched_controls_until_replace() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        import_courses_content(&conn, "D1;31;32;33\n", true).unwrap();
        let xml = include_str!("fixtures/iof-courses.xml");
        let err = import_courses_content(&conn, xml, false).unwrap_err();
        assert!(err.contains(crate::iof_course::IOF_COURSE_MISMATCH));
        import_courses_content(&conn, xml, true).unwrap();
        let d1 = list_courses(&conn)
            .unwrap()
            .into_iter()
            .find(|c| c.name == "D1")
            .unwrap();
        assert_eq!(d1.controls.first().copied(), Some(32));
        assert_eq!(d1.length_meters, Some(4820));
    }

    #[test]
    fn start_pack_revision_is_stable_for_same_protocol() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция\n8;Иванов Иван;D1\n",
            true,
        )
        .unwrap();
        let a = build_start_pack(&conn).unwrap();
        let b = build_start_pack(&conn).unwrap();
        assert_eq!(a.revision, b.revision);
        assert_eq!(a.people.len(), 1);
        assert_eq!(a.people[0].chip_number, 8);
    }

    #[test]
    fn start_protocol_keeps_chip_number_when_it_differs_from_bib() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "punching_system", "sportiduino").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция;номер чипа\n12;Иванов Иван;D1;18428\n",
            true,
        )
        .unwrap();
        let pack = build_start_pack(&conn).unwrap();
        assert_eq!(pack.people[0].id, 12);
        assert_eq!(pack.people[0].chip_number, 18428);
        let err = import_start_protocol_content(
            &conn,
            "номер;фио;дистанция;номер чипа\n12;Иванов Иван;D1;100\n13;Петров;D1;100\n",
            true,
        )
        .unwrap_err();
        assert!(err.contains("100"));
    }

    #[test]
    fn new_db_defaults_start_cp_to_241() {
        let conn = memory_db();
        let settings = get_settings(&conn).unwrap();
        assert_eq!(settings.start_cp, Some(241));
        assert_eq!(settings.finish_cp, 240);
        assert_eq!(settings.punching_system, "sfr");
    }

    #[test]
    fn switching_to_sportiduino_replaces_factory_stations() {
        let conn = memory_db();
        let settings = set_settings(
            &conn,
            None,
            None,
            None,
            Some(240),
            Some("station".to_string()),
            Some(241),
            None,
            None,
            None,
            Some("sportiduino".to_string()),
        )
        .unwrap();
        assert_eq!(settings.punching_system, "sportiduino");
        assert_eq!(settings.start_cp, Some(240));
        assert_eq!(settings.finish_cp, 245);
        let pack = build_start_pack(&conn).unwrap();
        assert_eq!(pack.punching_system, "sportiduino");
        assert_eq!(pack.start_cp, Some(240));
        assert_eq!(pack.finish_cp, 245);
        let event = build_event_pack(&conn, "Тест").unwrap();
        assert_eq!(event.settings.punching_system, "sportiduino");
        assert_eq!(event.settings.start_cp, Some(240));
        assert_eq!(event.settings.finish_cp, 245);
    }

    #[test]
    fn switching_keeps_custom_stations() {
        let conn = memory_db();
        set_setting_value(&conn, "start_cp", "31").unwrap();
        set_setting_value(&conn, "finish_cp", "32").unwrap();
        let settings = set_settings(
            &conn,
            None,
            None,
            None,
            Some(32),
            Some("station".to_string()),
            Some(31),
            None,
            None,
            None,
            Some("sportiduino".to_string()),
        )
        .unwrap();
        assert_eq!(settings.start_cp, Some(31));
        assert_eq!(settings.finish_cp, 32);
    }

    #[test]
    fn sfr_import_copies_chip_from_bib() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция;номер чипа\n12;Иванов Иван;D1;18428\n",
            true,
        )
        .unwrap();
        let pack = build_start_pack(&conn).unwrap();
        assert_eq!(pack.people[0].chip_number, 12);
    }

    #[test]
    fn old_event_config_without_punching_system_stays_sfr() {
        let conn = memory_db();
        apply_field_event_config(
            &conn,
            &serde_json::json!({"start_cp": 241, "finish_cp": 240}),
        )
        .unwrap();
        let settings = get_settings(&conn).unwrap();
        assert_eq!(settings.punching_system, "sfr");
        assert_eq!(settings.start_cp, Some(241));
        assert_eq!(settings.finish_cp, 240);
    }

    #[test]
    fn field_chip_read_applies_and_is_idempotent_by_queue() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "time").unwrap();
        set_setting_value(&conn, "competition_start_time", "10:00:00").unwrap();
        set_setting_value(&conn, "start_cp", "241").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;формат;пол;дата\n8;Иванов Иван;4ч;;\n",
            true,
        )
        .unwrap();
        let first = apply_field_chip_read(
            &mut conn,
            &FieldChipReadInput {
                queue_id: "q-field-1".to_string(),
                uid: "AA11".to_string(),
                logical_id: Some(8),
                punches: vec![(31, 10 * 3600 + 120), (240, 10 * 3600 + 600)],
                course_hint: String::new(),
                replace: false,
                name: None,
                chip_number: None,
                punching_system: String::new(),
            },
        )
        .unwrap();
        assert_eq!(first, FieldApplyChange::Applied);
        recalculate(&mut conn).unwrap();
        let points: i64 = conn
            .query_row(
                "SELECT points_raw FROM results WHERE CAST(TRIM(participant_id) AS INTEGER) = 8",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(points, 3);
        let second = apply_field_chip_read(
            &mut conn,
            &FieldChipReadInput {
                queue_id: "q-field-1".to_string(),
                uid: "AA11".to_string(),
                logical_id: Some(8),
                punches: vec![(31, 10 * 3600 + 120), (240, 10 * 3600 + 600)],
                course_hint: String::new(),
                replace: false,
                name: None,
                chip_number: None,
                punching_system: String::new(),
            },
        )
        .unwrap();
        assert_eq!(second, FieldApplyChange::Skipped);
        store_field_op(
            &conn,
            "op-1",
            "phone-a",
            1,
            "chip_read",
            1,
            "Финиш",
            "{}",
        )
        .unwrap();
        assert!(field_op_known(&conn, "op-1").unwrap());
        store_field_op(
            &conn,
            "op-1",
            "phone-a",
            1,
            "chip_read",
            1,
            "Финиш",
            "{}",
        )
        .unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM field_ops WHERE op_id = 'op-1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn field_chip_read_keep_both_same_chip_inserts_second_finish() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "station").unwrap();
        set_setting_value(&conn, "start_cp", "241").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция;пол;дата\n8;Иванов Иван;спринт;;\n",
            true,
        )
        .unwrap();
        let first = apply_field_chip_read(
            &mut conn,
            &FieldChipReadInput {
                queue_id: "q-a".to_string(),
                uid: "AA11".to_string(),
                logical_id: Some(8),
                punches: vec![(241, 10 * 3600), (240, 10 * 3600 + 600)],
                course_hint: "спринт".to_string(),
                replace: false,
                name: None,
                chip_number: None,
                punching_system: String::new(),
            },
        )
        .unwrap();
        assert_eq!(first, FieldApplyChange::Applied);
        let second = apply_field_chip_read(
            &mut conn,
            &FieldChipReadInput {
                queue_id: "q-b".to_string(),
                uid: "AA11".to_string(),
                logical_id: Some(8),
                punches: vec![(241, 11 * 3600), (240, 11 * 3600 + 600)],
                course_hint: "спринт".to_string(),
                replace: false,
                name: None,
                chip_number: None,
                punching_system: String::new(),
            },
        )
        .unwrap();
        assert_eq!(second, FieldApplyChange::Applied);
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM participants WHERE CAST(TRIM(participant_id) AS INTEGER) = 8",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn field_person_course_team_config_exclusion_apply() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        import_courses_content(&conn, "D1;31;32;33\nD2;41;42\n", true).unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция\n8;Иванов Иван;D1\n9;Петров Пётр;D1\n",
            true,
        )
        .unwrap();

        assert_eq!(
            apply_field_person_course(&mut conn, 8, "D2", &["D2".to_string()]).unwrap(),
            FieldApplyChange::Applied
        );
        let course: String = conn
            .query_row(
                "SELECT format_name FROM start_protocol WHERE CAST(TRIM(participant_id) AS INTEGER) = 8",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(course, "D2");

        assert_eq!(
            apply_field_team_join(&conn, 8, 9, 77, 0).unwrap(),
            FieldApplyChange::Applied
        );
        let team8: i64 = conn
            .query_row(
                "SELECT team_id FROM start_protocol WHERE CAST(TRIM(participant_id) AS INTEGER) = 8",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let team9: i64 = conn
            .query_row(
                "SELECT team_id FROM start_protocol WHERE CAST(TRIM(participant_id) AS INTEGER) = 9",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(team8, 77);
        assert_eq!(team9, 77);

        assert_eq!(
            apply_field_event_config(
                &conn,
                &serde_json::json!({"control_minutes": 90, "penalty_per_minute": 2}),
            )
            .unwrap(),
            FieldApplyChange::Applied
        );
        assert_eq!(get_settings(&conn).unwrap().control_minutes, 90);

        assert_eq!(
            apply_field_course_upsert(
                &conn,
                "D3",
                "",
                &[51, 52],
                &[],
                Some(1000),
                Some(50),
                "[]",
            )
            .unwrap(),
            FieldApplyChange::Applied
        );
        assert!(list_courses(&conn)
            .unwrap()
            .iter()
            .any(|c| c.name == "D3" && c.controls == vec![51, 52]));

        assert_eq!(
            apply_field_exclusion_upsert(&conn, "ex-1", "D3", 51, 52, Some(120)).unwrap(),
            FieldApplyChange::Applied
        );
        assert_eq!(
            apply_field_exclusion_delete(&conn, "ex-1", "D3", 51, 52).unwrap(),
            FieldApplyChange::Applied
        );
        assert_eq!(
            apply_field_person_delete(&conn, 9).unwrap(),
            FieldApplyChange::Applied
        );
        let left: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM start_protocol WHERE CAST(TRIM(participant_id) AS INTEGER) = 9",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn field_correction_add_cp_maps_uuid() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "time").unwrap();
        set_setting_value(&conn, "competition_start_time", "10:00:00").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;формат;пол;дата\n8;Иванов Иван;4ч;;\n",
            true,
        )
        .unwrap();
        apply_field_chip_read(
            &mut conn,
            &FieldChipReadInput {
                queue_id: "q-corr".to_string(),
                uid: "BB22".to_string(),
                logical_id: Some(8),
                punches: vec![(31, 36000), (240, 36600)],
                course_hint: String::new(),
                replace: false,
                name: None,
                chip_number: None,
                punching_system: String::new(),
            },
        )
        .unwrap();
        let finish_id = finish_id_for_logical(&conn, 8).unwrap().unwrap();
        add_cp_correction(&conn, &finish_id.to_string(), 51, "").unwrap();
        let local = last_manual_correction_id(&conn).unwrap().unwrap();
        remember_field_correction(&conn, "corr-uuid-1", local).unwrap();
        assert_eq!(
            lookup_field_correction(&conn, "corr-uuid-1").unwrap(),
            Some(local)
        );
        delete_correction_entry(&conn, "manual_corrections".to_string(), local).unwrap();
        forget_field_correction(&conn, "corr-uuid-1").unwrap();
        assert!(lookup_field_correction(&conn, "corr-uuid-1")
            .unwrap()
            .is_none());
    }

    #[test]
    fn rogaine_time_mode_ignores_start_station_number() {
        let participant = Participant {
            id: 1,
            participant_id: "1".to_string(),
            chip_raw_id: None,
            name: "Test".to_string(),
            course_name: String::new(),
            start_station_id: 0,
            start_time: String::new(),
        };
        let marks = vec![
            Mark {
                cp_number: 31,
                mark_time: parse_time("2026-08-02 10:02:00").unwrap(),
                seq: 0,
            },
            Mark {
                cp_number: 240,
                mark_time: parse_time("2026-08-02 10:10:00").unwrap(),
                seq: 1,
            },
        ];
        let settings = Settings {
            control_minutes: 240,
            penalty_per_minute: 1,
            dq_minutes: 15,
            finish_cp: 240,
            start_mode: "time".to_string(),
            start_cp: Some(241),
            competition_date: "2026-08-02".to_string(),
            competition_start_time: "10:00:00".to_string(),
            sport_kind: "rogaine".to_string(),
            cp_penalty_minutes: Vec::new(),
            punching_system: "sfr".to_string(),
        };
        let result = calculate_result(
            &participant,
            &marks,
            &[],
            &[],
            &settings,
            &HashMap::new(),
            None,
        )
        .unwrap();
        assert_eq!(result.status, STATUS_OK);
        assert_eq!(result.elapsed_seconds, 600);
        assert_eq!(result.points_raw, 3);
        assert!(!result.diagnostics.iter().any(|d| d == "start_missing"));
    }

    #[test]
    fn gate_phone_usb_pack_push_requires_desktop_slug_and_match() {
        let conn = memory_db();
        match gate_phone_usb_pack_push(&conn, "").unwrap() {
            PhoneImportGate::Block(msg) => assert!(msg.contains("не задан slug")),
            other => panic!("expected Block for empty desktop slug, got {other:?}"),
        }
        set_setting_value(&conn, "publish_slug", "event-a").unwrap();
        assert_eq!(
            gate_phone_usb_pack_push(&conn, "").unwrap(),
            PhoneImportGate::Allow
        );
        assert_eq!(
            gate_phone_usb_pack_push(&conn, "event-a").unwrap(),
            PhoneImportGate::Allow
        );
        match gate_phone_usb_pack_push(&conn, "event-b").unwrap() {
            PhoneImportGate::Block(msg) => {
                assert!(msg.contains("event-a"));
                assert!(msg.contains("event-b"));
                assert!(msg.contains("не отправлен"));
            }
            other => panic!("expected Block for mismatched phone slug, got {other:?}"),
        }
    }

    #[test]
    fn build_start_pack_includes_publish_slug() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "publish_slug", "forest-2026").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция\n8;Иванов Иван;D1\n",
            true,
        )
        .unwrap();
        let pack = build_start_pack(&conn).unwrap();
        assert_eq!(pack.slug, "forest-2026");
        let json = serde_json::to_string(&pack).unwrap();
        assert!(json.contains("\"slug\":\"forest-2026\""));
    }

    fn finish_csv_duplicate_bib() -> &'static str {
        "system,chip raw id,id,team name,course,result,brief,start st id,Start time,st1,time1\n\
         sfr,AA 11,4,Ермаченков Филипп,1,OK,ok,241,2026-08-02 12:00:00,241,2026-08-02 12:00:00\n\
         sfr,BB 22,4,Гапунич Ксения,1,OK,ok,241,2026-08-02 12:00:01,241,2026-08-02 12:00:01\n"
    }

    fn mark(cp: i64, time: &str) -> Mark {
        Mark {
            cp_number: cp,
            mark_time: parse_time(time).unwrap(),
            seq: 0,
        }
    }

    #[test]
    fn orient_start_after_finish_and_missing() {
        let after = vec![
            mark(32, "2026-07-25 12:15:23"),
            mark(240, "2026-07-25 13:19:26"),
            mark(241, "2026-07-25 13:21:12"),
        ];
        assert_eq!(orient_start_punch_kind(&after, 241, 240), Some("start_punch_after_finish"));
        assert_eq!(first_course_mark(&after, 241, 240).map(|m| m.cp_number), Some(32));

        let missing = vec![
            mark(32, "2026-07-25 11:59:43"),
            mark(240, "2026-07-25 13:06:06"),
        ];
        assert_eq!(orient_start_punch_kind(&missing, 241, 240), Some("start_punch_missing"));
        assert_eq!(
            suggested_start_time(parse_time("2026-07-25 11:59:43").unwrap(), 57)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string(),
            "2026-07-25 11:58:46"
        );
    }

    #[test]
    fn filter_course_cps_drops_removed() {
        let removed = HashSet::from([32]);
        assert_eq!(filter_course_cps(&[31, 32, 33], &removed), vec![31, 33]);
        assert_eq!(filter_course_cps(&[32, 32], &removed), Vec::<i64>::new());
    }

    #[test]
    fn subsequence_allows_repeats_and_extra_punches() {
        let required = [1, 2, 3, 4, 5];
        assert_eq!(course_subsequence_taken(&[1, 1, 2, 4, 3, 4, 5], &required), 5);
        assert_eq!(course_subsequence_taken(&[2, 3, 1, 5, 2, 3, 4, 5], &required), 5);
    }

    #[test]
    fn subsequence_rejects_wrong_order_and_missing() {
        let required = [1, 2, 3, 4, 5];
        assert_eq!(course_subsequence_taken(&[1, 3, 2, 4, 5], &required), 2);
        assert_eq!(course_subsequence_taken(&[1, 3, 4, 5], &required), 1);
    }

    fn orient_rule(from_cp: i64, max_leg_seconds: Option<i64>) -> ExclusionRule {
        ExclusionRule {
            from_cp,
            to_cp: 0,
            direction: "forward".to_string(),
            apply_mode: "always".to_string(),
            max_leg_seconds,
            course_id: None,
            source: "test".to_string(),
        }
    }

    fn orient_course_rule(from_cp: i64, course_id: i64) -> ExclusionRule {
        let mut rule = orient_rule(from_cp, None);
        rule.course_id = Some(course_id);
        rule
    }

    fn orient_settings(control_minutes: i64) -> Settings {
        Settings {
            control_minutes,
            penalty_per_minute: 0,
            dq_minutes: 0,
            finish_cp: 240,
            start_mode: "station".to_string(),
            start_cp: Some(241),
            competition_date: String::new(),
            competition_start_time: String::new(),
            sport_kind: "orient".to_string(),
            cp_penalty_minutes: Vec::new(),
            punching_system: "sfr".to_string(),
        }
    }

    #[test]
    fn orient_exclusion_next_cp_from_course() {
        let required = [32, 45, 48];
        assert_eq!(resolve_orient_leg_to(241, &required, 241, 240), Some(32));
        assert_eq!(resolve_orient_leg_to(32, &required, 241, 240), Some(45));
        assert_eq!(resolve_orient_leg_to(48, &required, 241, 240), Some(240));
        assert_eq!(resolve_orient_leg_to(99, &required, 241, 240), None);
    }

    #[test]
    fn orient_course_legs_keeps_repeated_from_cp() {
        let legs = orient_course_legs(&[58, 68, 58], Some(241), 250, &HashSet::new(), &[]);
        assert!(legs.contains(&(58, 68)));
        assert!(legs.contains(&(58, 250)));
        assert_eq!(legs, vec![(241, 58), (58, 68), (68, 58), (58, 250)]);
    }

    #[test]
    fn orient_course_legs_keeps_cluster_entry_and_exit() {
        let controls = [31, 32, 33, 34, 35, 36];
        let random = [0, 0, 1, 1, 1, 0];
        let legs = orient_course_legs(&controls, Some(241), 240, &HashSet::new(), &random);
        assert_eq!(
            legs,
            vec![(241, 31), (31, 32), (32, 33), (35, 36), (36, 240)]
        );
    }

    #[test]
    fn orient_course_legs_adjacent_clusters() {
        let controls = [71, 72, 73, 74, 75, 76, 77, 78, 79];
        let groups = [0, 0, 0, 1, 1, 1, 2, 2, 0];
        let legs = orient_course_legs(&controls, Some(241), 240, &HashSet::new(), &groups);
        assert_eq!(
            legs,
            vec![
                (241, 71),
                (71, 72),
                (72, 73),
                (73, 74),
                (76, 77),
                (78, 79),
                (79, 240),
            ]
        );
    }

    #[test]
    fn orient_exclusion_includes_extras_and_repeats() {
        let window = vec![
            mark(241, "2026-07-25 10:00:00"),
            mark(32, "2026-07-25 10:10:00"),
            mark(99, "2026-07-25 10:12:00"),
            mark(45, "2026-07-25 10:20:00"),
            mark(32, "2026-07-25 10:25:00"),
            mark(45, "2026-07-25 10:40:00"),
            mark(240, "2026-07-25 11:00:00"),
        ];
        let required = [32, 45];
        let elapsed = 3600;
        let rules = [orient_rule(32, None)];
        // First 32→45 is 10:10→10:20 (600s). Repeat 32 and 45 are already taken.
        assert_eq!(
            apply_orient_exclusion_rules(&window, &required, 241, 240, None, &rules, elapsed, &[]),
            3000
        );
        let capped = [orient_rule(32, Some(300))];
        assert_eq!(
            apply_orient_exclusion_rules(&window, &required, 241, 240, None, &capped, elapsed, &[]),
            3300
        );
    }

    #[test]
    fn orient_exclusion_is_scoped_to_course() {
        let window = vec![
            mark(241, "2026-07-25 10:00:00"),
            mark(32, "2026-07-25 10:10:00"),
            mark(240, "2026-07-25 11:00:00"),
        ];
        let required = [32];
        let elapsed = 3600;
        let rules = [orient_course_rule(241, 1)];
        assert_eq!(
            apply_orient_exclusion_rules(&window, &required, 241, 240, Some(1), &rules, elapsed, &[]),
            3000
        );
        assert_eq!(
            apply_orient_exclusion_rules(&window, &required, 241, 240, Some(2), &rules, elapsed, &[]),
            3600
        );
    }

    #[test]
    fn orient_exclusion_can_avoid_overtime() {
        let marks = vec![
            mark(241, "2026-07-25 10:00:00"),
            mark(32, "2026-07-25 10:15:00"),
            mark(45, "2026-07-25 10:30:00"),
            mark(240, "2026-07-25 11:10:00"),
        ];
        let mut courses = HashMap::new();
        courses.insert(
            "d1".to_string(),
            CourseDef {
                controls: vec![32, 45],
                random_order: Vec::new(),
            },
        );
        let settings = orient_settings(60);
        let without = calculate_orient_result(
            &marks,
            &settings,
            "D1",
            Some(1),
            &courses,
            &HashSet::new(),
            &[],
            &HashMap::new(),
        );
        assert!(without.diagnostics.iter().any(|d| d == "overtime"));
        assert_eq!(without.elapsed_seconds, 70 * 60);

        let with = calculate_orient_result(
            &marks,
            &settings,
            "D1",
            Some(1),
            &courses,
            &HashSet::new(),
            &[orient_rule(241, None)],
            &HashMap::new(),
        );
        assert!(!with.diagnostics.iter().any(|d| d == "overtime"));
        assert_eq!(with.elapsed_seconds, 55 * 60);
        assert_eq!(with.status, "OK");
    }

    #[test]
    fn rogaine_import_keeps_duplicate_bib_as_anomaly() {
        let mut conn = memory_db();
        let summary = import_csv_content(&mut conn, finish_csv_duplicate_bib(), true)
            .expect("rogaine import must accept duplicate bib");
        assert_eq!(summary.participants_count, 2);
        let statuses: Vec<(String, String, String)> = conn
            .prepare(
                "SELECT name, status, diagnostics_json FROM results WHERE participant_id = '4' ORDER BY name",
            )
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(statuses.len(), 2);
        assert!(statuses.iter().all(|(_, status, diag)| {
            status == "Ошибка" && diag.contains("duplicate_bib_in_finish")
        }));
    }

    #[test]
    fn phone_snapshot_links_protocol_and_skips_repeat() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "station").unwrap();
        set_setting_value(&conn, "start_cp", "241").unwrap();
        conn.execute(
            "INSERT INTO start_protocol(participant_id, name) VALUES('012', 'Иванов')",
            [],
        )
        .unwrap();
        let body = r#"{
            "items":[{
                "id":"q1",
                "uid":"AA11",
                "logicalId":12,
                "punches":[
                    {"cp":243,"time":"09:00:00"},
                    {"cp":241,"time":"10:00:00"},
                    {"cp":31,"time":"10:30:00"},
                    {"cp":240,"time":"00:10:00"}
                ]
            }]
        }"#;
        let first = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(first.imported, 1);
        assert_eq!(first.already_imported, 0);
        assert_eq!(first.unmatched, 0);
        let row: (String, String, String) = conn
            .query_row(
                "SELECT participant_id, name, start_time FROM participants",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(row.0, "012");
        assert_eq!(row.1, "Иванов");
        assert_eq!(row.2, "2026-08-02 10:00:00");
        let times: Vec<(i64, String)> = conn
            .prepare("SELECT cp_number, mark_time FROM marks_raw ORDER BY seq")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(
            times,
            vec![
                (241, "2026-08-02 10:00:00".to_string()),
                (31, "2026-08-02 10:30:00".to_string()),
                (240, "2026-08-02 00:10:00".to_string()),
            ]
        );
        let status: String = conn
            .query_row("SELECT status FROM results WHERE name = 'Иванов'", [], |r| r.get(0))
            .unwrap();
        assert_ne!(status, "Нет в протоколе");

        let second = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(second.imported, 0);
        assert_eq!(second.already_imported, 1);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn phone_snapshot_keeps_both_same_logical_and_physical() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "station").unwrap();
        conn.execute(
            "INSERT INTO start_protocol(participant_id, name) VALUES('8', 'Иванов')",
            [],
        )
        .unwrap();
        let first = r#"{
            "items":[{
                "id":"q1",
                "uid":"AA11",
                "logicalId":8,
                "punches":[
                    {"cp":241,"time":"10:00:00"},
                    {"cp":31,"time":"10:20:00"},
                    {"cp":240,"time":"12:00:00"}
                ]
            }]
        }"#;
        let first_summary = import_phone_snapshot(&mut conn, first).unwrap();
        assert_eq!(first_summary.imported, 1);
        assert_eq!(first_summary.updated, 0);
        let second = r#"{
            "items":[{
                "id":"q2",
                "uid":"aa11",
                "logicalId":8,
                "punches":[
                    {"cp":241,"time":"10:00:00"},
                    {"cp":32,"time":"10:40:00"},
                    {"cp":240,"time":"12:10:00"}
                ]
            }]
        }"#;
        let second_summary = import_phone_snapshot(&mut conn, second).unwrap();
        assert_eq!(second_summary.imported, 1);
        assert_eq!(second_summary.updated, 0);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn phone_snapshot_keeps_same_logical_different_physical() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        let body = r#"{
            "items":[
                {"id":"q1","uid":"AA","logicalId":8,"punches":[{"cp":241,"time":"10:00:00"}]},
                {"id":"q2","uid":"BB","logicalId":8,"punches":[{"cp":241,"time":"10:05:00"}]}
            ]
        }"#;
        let summary = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(summary.imported, 2);
        assert_eq!(summary.updated, 0);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn phone_snapshot_keeps_same_chip_keep_both_in_one_file() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        let body = r#"{
            "items":[
                {"id":"q1","uid":"AA","logicalId":8,"punches":[{"cp":241,"time":"10:00:00"},{"cp":31,"time":"10:10:00"}]},
                {"id":"q2","uid":"AA","logicalId":8,"punches":[{"cp":241,"time":"10:00:00"},{"cp":32,"time":"10:20:00"}]}
            ]
        }"#;
        let summary = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(summary.imported, 2);
        assert_eq!(summary.updated, 0);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
        let again = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(again.imported, 0);
        assert_eq!(again.updated, 0);
        assert_eq!(again.already_imported, 2);
    }

    #[test]
    fn phone_snapshot_keeps_same_chip_two_courses() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        let body = r#"{
            "items":[
                {"id":"q1","uid":"AA","logicalId":8,"courseName":"спринт","punches":[{"cp":241,"time":"10:00:00"},{"cp":240,"time":"10:20:00"}]},
                {"id":"q2","uid":"AA","logicalId":8,"courseName":"лес","punches":[{"cp":241,"time":"11:00:00"},{"cp":240,"time":"12:00:00"}]}
            ]
        }"#;
        let summary = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(summary.imported, 2);
        assert_eq!(summary.updated, 0);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
        let courses: Vec<String> = conn
            .prepare("SELECT course_name FROM participants ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(courses, vec!["спринт".to_string(), "лес".to_string()]);

        // New queue_id on an already-imported course → keep-both second finish, not silent overwrite.
        let again = r#"{
            "items":[
                {"id":"q3","uid":"AA","logicalId":8,"courseName":"лес","punches":[{"cp":241,"time":"11:00:00"},{"cp":31,"time":"11:30:00"},{"cp":240,"time":"12:00:00"}]}
            ]
        }"#;
        let updated = import_phone_snapshot(&mut conn, again).unwrap();
        assert_eq!(updated.imported, 1);
        assert_eq!(updated.updated, 0);
        let count_after: i64 = conn
            .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count_after, 3);
        let forest_rows: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM participants WHERE course_name = 'лес'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(forest_rows, 2);
    }

    #[test]
    fn delete_finish_participant_removes_dump_and_recalculates() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "station").unwrap();
        conn.execute(
            "INSERT INTO start_protocol(participant_id, name) VALUES('8', 'Иванов')",
            [],
        )
        .unwrap();
        import_phone_snapshot(
            &mut conn,
            r#"{
                "items":[{
                    "id":"q1",
                    "uid":"AA11",
                    "logicalId":8,
                    "punches":[
                        {"cp":241,"time":"10:00:00"},
                        {"cp":240,"time":"12:00:00"}
                    ]
                }]
            }"#,
        )
        .unwrap();
        let finish_id: i64 = conn
            .query_row("SELECT id FROM participants", [], |r| r.get(0))
            .unwrap();
        let status_before: String = conn
            .query_row(
                "SELECT status FROM results WHERE finish_participant_id = ?",
                [finish_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_ne!(status_before, "Не стартовал");

        delete_finish_participant(&mut conn, finish_id).unwrap();

        let participants: i64 = conn
            .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(participants, 0);
        let marks: i64 = conn
            .query_row("SELECT COUNT(*) FROM marks_raw", [], |r| r.get(0))
            .unwrap();
        assert_eq!(marks, 0);
        let (status, finish): (String, Option<i64>) = conn
            .query_row(
                "SELECT status, finish_participant_id FROM results WHERE participant_id = '8'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(status, "Не стартовал");
        assert_eq!(finish, None);

        let err = delete_finish_participant(&mut conn, finish_id).unwrap_err();
        assert!(err.contains("не найдена"));
    }

    #[test]
    fn copy_team_punches_creates_teammate_finish() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        set_setting_value(&conn, "start_mode", "station").unwrap();
        conn.execute(
            "INSERT INTO start_protocol(participant_id, name, format_name, team_id) VALUES('8', 'Иванов', '4ч', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO start_protocol(participant_id, name, format_name, team_id) VALUES('9', 'Петров', '4ч', 1)",
            [],
        )
        .unwrap();
        import_phone_snapshot(
            &mut conn,
            r#"{
                "items":[{
                    "id":"q1",
                    "uid":"AA11",
                    "logicalId":8,
                    "punches":[
                        {"cp":241,"time":"10:00:00"},
                        {"cp":32,"time":"10:20:00"},
                        {"cp":240,"time":"12:00:00"}
                    ]
                }]
            }"#,
        )
        .unwrap();
        let source_id: i64 = conn
            .query_row("SELECT id FROM participants WHERE participant_id = '8'", [], |r| r.get(0))
            .unwrap();
        let result_id: i64 = conn
            .query_row("SELECT id FROM results WHERE participant_id = '8'", [], |r| r.get(0))
            .unwrap();
        let options = team_punch_copy_options(&conn, result_id).unwrap();
        assert_eq!(options.teammates.len(), 1);
        assert_eq!(options.teammates[0].bib, "9");
        assert!(!options.teammates[0].has_finish);

        let message = copy_team_punches(&mut conn, source_id, "9").unwrap();
        assert!(message.contains("добавлен"));
        let marks: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM marks_raw WHERE finish_participant_id = (SELECT id FROM participants WHERE participant_id = '9')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(marks, 3);
        let status: String = conn
            .query_row(
                "SELECT status FROM results WHERE participant_id = '9'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_ne!(status, "Не стартовал");
        let note: String = conn
            .query_row(
                "SELECT payload_json FROM manual_corrections WHERE correction_type = 'copy_punches'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(note.contains("8"));

        copy_team_punches(&mut conn, source_id, "9").unwrap();
        let finishes: i64 = conn
            .query_row("SELECT COUNT(*) FROM participants WHERE participant_id = '9'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(finishes, 1);
    }

    #[test]
    fn copy_team_punches_rejects_orient() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        conn.execute(
            "INSERT INTO participants(participant_id, name, start_station_id, start_time, source_row, course_name)
             VALUES('1', 'A', 241, '2026-08-02 10:00:00', 0, 'D1')",
            [],
        )
        .unwrap();
        let err = copy_team_punches(&mut conn, 1, "2").unwrap_err();
        assert!(err.contains("рогейн"));
    }

    #[test]
    fn mark_did_not_finish_adds_empty_finish() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        conn.execute(
            "INSERT INTO start_protocol(participant_id, name, format_name) VALUES('9', 'Петров', '4ч')",
            [],
        )
        .unwrap();
        recalculate(&mut conn).unwrap();
        let status_before: String = conn
            .query_row("SELECT status FROM results WHERE participant_id = '9'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(status_before, "Не стартовал");
        mark_did_not_finish(&mut conn, "9").unwrap();
        let (status, finish): (String, Option<i64>) = conn
            .query_row(
                "SELECT status, finish_participant_id FROM results WHERE participant_id = '9'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(status, "DNF");
        assert!(finish.is_some());
        let marks: i64 = conn
            .query_row("SELECT COUNT(*) FROM marks_raw", [], |r| r.get(0))
            .unwrap();
        assert_eq!(marks, 0);
    }

    #[test]
    fn phone_snapshot_without_protocol_keeps_chip_only() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        let body = r#"{"items":[{"id":"q2","uid":"BB","logicalId":7,"punches":[{"cp":241,"time":"11:00:00"}]}]}"#;
        let summary = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.unmatched, 1);
        let name: String = conn
            .query_row("SELECT name FROM participants WHERE participant_id = '7'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "чип 7");
        assert_eq!(summary.skipped_empty, 0);
    }

    #[test]
    fn start_protocol_fills_generated_phone_finish_name() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        let body = r#"{"items":[{"id":"q2","uid":"BB","logicalId":7,"punches":[{"cp":241,"time":"11:00:00"},{"cp":240,"time":"11:20:00"}]}]}"#;
        import_phone_snapshot(&mut conn, body).unwrap();
        let before: String = conn
            .query_row("SELECT name FROM participants WHERE participant_id = '7'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(before, "чип 7");

        let summary = import_start_protocol_content(
            &conn,
            "номер;фио;дистанция\n7;Иванов Иван;D1\n",
            true,
        )
        .unwrap();
        assert_eq!(summary.linked_finish_names, 1);
        let after: String = conn
            .query_row("SELECT name FROM participants WHERE participant_id = '7'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(after, "Иванов Иван");
        let course: String = conn
            .query_row("SELECT course_name FROM participants WHERE participant_id = '7'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(course, "D1");
        let result_name: String = conn
            .query_row("SELECT name FROM results WHERE participant_id = '7'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(result_name, "Иванов Иван");
    }

    #[test]
    fn start_protocol_links_padded_bib_into_finish_and_results() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        let body = r#"{"items":[{"id":"q2","uid":"BB","logicalId":7,"punches":[{"cp":241,"time":"11:00:00"},{"cp":240,"time":"11:20:00"}]}]}"#;
        import_phone_snapshot(&mut conn, body).unwrap();

        let summary = import_start_protocol_content(
            &conn,
            "номер;фио;дистанция\n07;Иванов Иван;D1\n",
            true,
        )
        .unwrap();
        assert_eq!(summary.linked_finish_names, 1);
        let after: String = conn
            .query_row(
                "SELECT name FROM participants WHERE CAST(TRIM(participant_id) AS INTEGER) = 7",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(after, "Иванов Иван");
        let course: String = conn
            .query_row(
                "SELECT course_name FROM participants WHERE CAST(TRIM(participant_id) AS INTEGER) = 7",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(course, "D1");
        let (rows, _) = query_results(
            &conn, 50, 0, None, None, None, false, None, None, None, None,
        )
        .unwrap();
        let row = rows
            .iter()
            .find(|r| parse_logical_bib(&r.participant_id) == Some(7))
            .expect("finish result for bib 7");
        assert_eq!(row.name, "Иванов Иван");
        assert_eq!(row.format_name, "D1");
    }

    #[test]
    fn phone_snapshot_skips_chip_without_punches() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        let body = r#"{
            "items":[
                {"id":"empty","uid":"CC","logicalId":26,"punches":[]},
                {"id":"ok","uid":"DD","logicalId":7,"punches":[{"cp":241,"time":"11:00:00"}]}
            ]
        }"#;
        let summary = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.skipped_empty, 1);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
        let only: String = conn
            .query_row("SELECT participant_id FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(only, "7");
    }

    #[test]
    fn phone_snapshot_only_empty_chip_is_error() {
        let mut conn = memory_db();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        let body = r#"{"items":[{"id":"empty","uid":"CC","logicalId":26,"punches":[]}]}"#;
        let err = import_phone_snapshot(&mut conn, body).expect_err("empty-only snapshot");
        assert!(err.contains("чип 26"), "unexpected error: {err}");
        assert!(err.contains("нет отметок"), "unexpected error: {err}");
    }

    #[test]
    fn orient_import_rejects_duplicate_bib_on_same_course() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        let err = import_csv_content(&mut conn, finish_csv_duplicate_bib(), true)
            .expect_err("orient import must reject duplicate bib");
        assert!(
            err.contains("повторяется id '4'"),
            "unexpected import error: {err}"
        );
    }

    fn seed_two_orient_courses(conn: &Connection) {
        conn.execute("INSERT INTO courses(name) VALUES ('D1')", [])
            .unwrap();
        let d1 = conn.last_insert_rowid();
        conn.execute("INSERT INTO courses(name) VALUES ('D2')", [])
            .unwrap();
        let d2 = conn.last_insert_rowid();
        for (cid, cps) in [(d1, [241_i64, 31, 240]), (d2, [241, 45, 240])] {
            for (i, cp) in cps.iter().enumerate() {
                conn.execute(
                    "INSERT INTO course_controls(course_id, seq, cp_number) VALUES (?, ?, ?)",
                    rusqlite::params![cid, (i as i64) + 1, *cp],
                )
                .unwrap();
            }
        }
        set_setting_value(conn, "sport_kind", "orient").unwrap();
        set_setting_value(conn, "start_cp", "241").unwrap();
        set_setting_value(conn, "finish_cp", "240").unwrap();
        set_setting_value(conn, "start_mode", "station").unwrap();
    }

    #[test]
    fn assign_course_scores_against_new_course_and_keeps_csv() {
        let mut conn = memory_db();
        seed_two_orient_courses(&conn);
        import_csv_content(
            &mut conn,
            "system,chip raw id,id,team name,course,result,brief,start st id,Start time,st1,time1,st2,time2,st3,time3\n\
             sfr,,3,Андреева Софья,D1,OK,ok,241,2026-08-02 12:00:00,241,2026-08-02 12:00:00,45,2026-08-02 12:10:00,240,2026-08-02 12:20:00\n",
            true,
        )
        .unwrap();
        let finish_id: i64 = conn
            .query_row("SELECT id FROM participants WHERE participant_id = '3'", [], |r| r.get(0))
            .unwrap();
        assign_course_correction(&conn, &finish_id.to_string(), "D2").unwrap();
        recalculate(&mut conn).unwrap();
        let result_id: i64 = conn
            .query_row(
                "SELECT id FROM results WHERE finish_participant_id = ?",
                rusqlite::params![finish_id],
                |r| r.get(0),
            )
            .unwrap();
        let details = query_participant_details(&mut conn, result_id).unwrap();
        assert_eq!(details.participant.course_name, "D1");
        assert_eq!(details.result.as_ref().unwrap().format_name, "D2");
        let stored: String = conn
            .query_row(
                "SELECT course_name FROM participants WHERE id = ?",
                rusqlite::params![finish_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored, "D1");
        assign_course_correction(&conn, &finish_id.to_string(), "D1").unwrap();
        recalculate(&mut conn).unwrap();
        let result_id: i64 = conn
            .query_row(
                "SELECT id FROM results WHERE finish_participant_id = ?",
                rusqlite::params![finish_id],
                |r| r.get(0),
            )
            .unwrap();
        let details = query_participant_details(&mut conn, result_id).unwrap();
        assert_eq!(details.result.as_ref().unwrap().format_name, "D1");
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM manual_corrections WHERE correction_type = 'assign_course'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn assign_course_rejects_when_same_bib_already_on_target() {
        let mut conn = memory_db();
        seed_two_orient_courses(&conn);
        import_csv_content(
            &mut conn,
            "system,chip raw id,id,team name,course,result,brief,start st id,Start time,st1,time1,st2,time2\n\
             sfr,,3,Андреева Софья,D1,OK,ok,241,2026-08-02 12:00:00,241,2026-08-02 12:00:00,240,2026-08-02 12:20:00\n\
             sfr,,3,Андреева Софья,D2,OK,ok,241,2026-08-02 13:00:00,241,2026-08-02 13:00:00,240,2026-08-02 13:20:00\n",
            true,
        )
        .unwrap();
        let finish_d1: i64 = conn
            .query_row(
                "SELECT id FROM participants WHERE participant_id = '3' AND course_name = 'D1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let err = assign_course_correction(&conn, &finish_d1.to_string(), "D2").unwrap_err();
        assert!(
            err.contains("уже есть финиш"),
            "unexpected error: {err}"
        );
    }

    fn seed_repeat_cp_course(conn: &Connection) {
        conn.execute("INSERT INTO courses(name) VALUES ('D1')", [])
            .unwrap();
        let d1 = conn.last_insert_rowid();
        for (i, cp) in [241_i64, 250, 250, 240].iter().enumerate() {
            conn.execute(
                "INSERT INTO course_controls(course_id, seq, cp_number) VALUES (?, ?, ?)",
                rusqlite::params![d1, (i as i64) + 1, *cp],
            )
            .unwrap();
        }
        set_setting_value(conn, "sport_kind", "orient").unwrap();
        set_setting_value(conn, "start_cp", "241").unwrap();
        set_setting_value(conn, "finish_cp", "240").unwrap();
        set_setting_value(conn, "start_mode", "station").unwrap();
        set_setting_value(conn, "control_minutes", "120").unwrap();
    }

    #[test]
    fn apply_orient_add_cp_covers_repeated_control() {
        let marks = vec![
            mark(241, "2026-08-02 12:00:00"),
            mark(240, "2026-08-02 13:00:00"),
        ];
        let corrections = vec![
            ManualCorrection {
                finish_participant_id: Some(1),
                correction_type: "add_cp".into(),
                payload: serde_json::json!({"cp_number": 250}),
            },
            ManualCorrection {
                finish_participant_id: Some(1),
                correction_type: "add_cp".into(),
                payload: serde_json::json!({"cp_number": 250}),
            },
        ];
        let required = vec![241, 250, 250, 240];
        let add_counts = orient_add_cp_counts(&corrections, &required);
        let punches: Vec<i64> = marks.iter().map(|m| m.cp_number).collect();
        assert_eq!(
            course_subsequence_taken_with_adds(&punches, &required, &[], &add_counts),
            4
        );
        let mut courses = HashMap::new();
        courses.insert(
            "d1".to_string(),
            CourseDef {
                controls: required.clone(),
                random_order: Vec::new(),
            },
        );
        let result = calculate_orient_result(
            &marks,
            &orient_settings(120),
            "D1",
            Some(1),
            &courses,
            &HashSet::new(),
            &[],
            &add_counts,
        );
        assert_eq!(result.status, "OK");
        assert!(!result.diagnostics.iter().any(|d| d == "course_incomplete"));
        assert_eq!(result.elapsed_seconds, 3600);
        assert_eq!(marks.iter().filter(|m| m.cp_number == 250).count(), 0);
    }

    #[test]
    fn add_cp_fills_course_without_invented_times() {
        let marks = vec![
            mark(241, "2026-07-11 12:19:59"),
            mark(70, "2026-07-11 13:21:06"),
            mark(240, "2026-07-11 13:21:31"),
        ];
        let corrections = [35, 42, 38, 32, 250, 34, 40, 31, 39, 33, 250, 49]
            .into_iter()
            .map(|cp| ManualCorrection {
                finish_participant_id: Some(1),
                correction_type: "add_cp".into(),
                payload: serde_json::json!({ "cp_number": cp }),
            })
            .collect::<Vec<_>>();
        let required = vec![35, 42, 38, 32, 250, 34, 40, 31, 39, 33, 250, 49, 70];
        let add_counts = orient_add_cp_counts(&corrections, &required);
        let punches: Vec<i64> = marks.iter().map(|m| m.cp_number).collect();
        assert_eq!(
            course_subsequence_taken_with_adds(&punches, &required, &[], &add_counts),
            required.len()
        );
        let mut courses = HashMap::new();
        courses.insert(
            "d1".to_string(),
            CourseDef {
                controls: required.clone(),
                random_order: Vec::new(),
            },
        );
        let result = calculate_orient_result(
            &marks,
            &orient_settings(120),
            "D1",
            Some(1),
            &courses,
            &HashSet::new(),
            &[orient_rule(32, None)],
            &add_counts,
        );
        assert_eq!(result.elapsed_seconds, 3692);
        assert_eq!(result.status, "OK");
    }

    #[test]
    fn orient_add_cp_allows_each_repeat_on_course() {
        let mut conn = memory_db();
        seed_repeat_cp_course(&conn);
        import_csv_content(
            &mut conn,
            "system,chip raw id,id,team name,course,result,brief,start st id,Start time,st1,time1,st2,time2\n\
             sfr,,7,Иванов Иван,D1,OK,ok,241,2026-08-02 12:00:00,241,2026-08-02 12:00:00,240,2026-08-02 13:00:00\n",
            true,
        )
        .unwrap();
        let finish_id: i64 = conn
            .query_row("SELECT id FROM participants WHERE participant_id = '7'", [], |r| {
                r.get(0)
            })
            .unwrap();
        add_cp_correction(&conn, &finish_id.to_string(), 250, "").unwrap();
        add_cp_correction(&conn, &finish_id.to_string(), 250, "").unwrap();
        let err = add_cp_correction(&conn, &finish_id.to_string(), 250, "").unwrap_err();
        assert!(
            err.contains("встречается 2 раз"),
            "unexpected third add_cp error: {err}"
        );
        recalculate(&mut conn).unwrap();
        let status: String = conn
            .query_row(
                "SELECT status FROM results WHERE finish_participant_id = ?",
                rusqlite::params![finish_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "OK");
        let added: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM manual_corrections WHERE finish_participant_id = ? AND correction_type = 'add_cp'",
                rusqlite::params![finish_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(added, 2);
    }

    #[test]
    fn orient_start_pack_fixture_deserializes() {
        let body = include_str!("../../../testdata/orient/start-pack.json");
        let pack: super::StartPack = serde_json::from_str(body).unwrap();
        assert_eq!(pack.sport, "orient");
        assert_eq!(pack.slug, "orient-demo");
        assert_eq!(pack.courses.len(), 2);
        assert_eq!(pack.people.len(), 2);
        assert_eq!(pack.people[0].id, 8);
        assert_eq!(pack.people[0].current_course, "D1");
        assert_eq!(pack.courses[0].controls, vec![31, 32, 33]);
        assert_eq!(pack.people[1].courses, vec!["D1".to_string(), "D2".to_string()]);
    }

    #[test]
    fn orient_phone_queue_fixture_imports_and_scores() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "station").unwrap();
        set_setting_value(&conn, "start_cp", "241").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция\n8;Иванов Иван;D1\n",
            true,
        )
        .unwrap();
        import_courses_content(&conn, "D1;31;32;33\n", false).unwrap();
        let body = include_str!("../../../testdata/orient/chip-queue.json");
        let summary = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.unmatched, 0);
        let status: String = conn
            .query_row(
                "SELECT status FROM results WHERE name = 'Иванов Иван'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "OK");
        let pack = build_start_pack(&conn).unwrap();
        assert_eq!(pack.sport, "orient");
        assert!(
            pack.people
                .iter()
                .any(|person| person.id == 8 && person.current_course == "D1")
        );
    }

    #[test]
    fn rogaine_event_pack_fixture_deserializes() {
        let body = include_str!("../../../testdata/rogaine/event-pack.json");
        let pack: super::EventPack = serde_json::from_str(body).unwrap();
        assert_eq!(pack.sport, "rogaine");
        assert_eq!(pack.slug, "rogaine-demo");
        assert_eq!(pack.title, "Тестовый рогейн");
        assert_eq!(pack.settings.control_minutes, 240);
        assert_eq!(pack.formats.len(), 1);
        assert_eq!(pack.formats[0].name, "4ч");
        assert_eq!(pack.people[0].id, 8);
        assert_eq!(pack.people[0].format, "4ч");
        assert_eq!(pack.people[0].gender, "мужской");
        assert_eq!(pack.legends[0].cp, 31);
        assert_eq!(pack.award_groups[0].name, "МО");
        assert_eq!(pack.map_points[0].kind, "start");
        assert_eq!(pack.map_width, Some(2000));
        assert_eq!(pack.map_height, Some(1500));
        assert_eq!(pack.meters_per_pixel, Some(1.5));
    }

    #[test]
    fn rogaine_event_pack_builds_from_protocol() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;формат;пол;дата_рождения\n8;Иванов Иван;4ч;мужской;1990-01-01\n",
            true,
        )
        .unwrap();
        let pack = build_event_pack(&conn, "Тестовый рогейн").unwrap();
        assert_eq!(pack.sport, "rogaine");
        assert_eq!(pack.title, "Тестовый рогейн");
        assert!(
            pack.people
                .iter()
                .any(|person| person.id == 8 && person.format == "4ч")
        );
        assert!(pack.formats.iter().any(|format| format.name == "4ч"));
        let orient = build_event_pack_after_switch_orient(&conn).expect("orient pack");
        assert_eq!(orient.sport, "orient");
    }

    #[test]
    fn rogaine_event_pack_includes_legends_and_award_groups() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;формат;пол;дата_рождения\n8;Иванов Иван;4ч;мужской;1990-01-01\n",
            true,
        )
        .unwrap();
        import_cp_legends_content(
            &conn,
            "номер;название;тип\n31;Камень;обычный\n32;Яма;обычный\n",
            true,
        )
        .unwrap();
        let format_id: i64 = conn
            .query_row(
                "SELECT id FROM start_protocol_formats WHERE format_name = '4ч'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        upsert_award_group(
            &conn,
            None,
            "МО".into(),
            "male".into(),
            vec![format_id],
            Some(18),
            None,
            None,
        )
        .unwrap();
        set_setting_value(&conn, "map_image_width", "2400").unwrap();
        set_setting_value(&conn, "map_image_height", "1800").unwrap();
        let pack = build_event_pack(&conn, "Тестовый рогейн").unwrap();
        assert_eq!(pack.legends.len(), 2);
        assert_eq!(pack.legends[0].cp, 31);
        assert_eq!(pack.award_groups.len(), 1);
        assert_eq!(pack.award_groups[0].name, "МО");
        assert_eq!(pack.award_groups[0].format_names, vec!["4ч".to_string()]);
        assert_eq!(pack.formats[0].controls, vec![31, 32]);
        assert_eq!(pack.map_width, Some(2400));
        assert_eq!(pack.map_height, Some(1800));
        let json = serde_json::to_string(&pack).unwrap();
        assert!(json.contains("\"awardGroups\""));
        assert!(json.contains("\"legends\""));
        assert!(json.contains("\"controls\""));
        assert!(json.contains("\"mapWidth\""));
    }

    #[test]
    fn junior_award_group_matches_under_18_and_open() {
        let mut conn = memory_db();
        register_search_functions(&conn).unwrap();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "station").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;формат;пол;дата_рождения\n1;Юн;4ч;мужской;01.01.2009\n2;Взр;4ч;мужской;01.01.2008\n3;Вет;4ч;мужской;01.01.1970\n",
            true,
        )
        .unwrap();
        let format_id: i64 = conn
            .query_row(
                "SELECT id FROM start_protocol_formats WHERE format_name = '4ч'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let juniors = upsert_award_group(
            &conn,
            None,
            "Юниоры".into(),
            "male".into(),
            vec![format_id],
            None,
            Some(18),
            None,
        )
        .unwrap();
        let open = upsert_award_group(
            &conn,
            None,
            "МО".into(),
            "male".into(),
            vec![format_id],
            None,
            None,
            None,
        )
        .unwrap();
        let vet = upsert_award_group(
            &conn,
            None,
            "М45".into(),
            "male".into(),
            vec![format_id],
            Some(45),
            None,
            None,
        )
        .unwrap();
        import_phone_snapshot(
            &mut conn,
            r#"{
                "items":[
                    {"id":"q1","uid":"A1","logicalId":1,"punches":[{"cp":241,"time":"10:00:00"},{"cp":240,"time":"12:00:00"}]},
                    {"id":"q2","uid":"A2","logicalId":2,"punches":[{"cp":241,"time":"10:00:00"},{"cp":240,"time":"12:00:00"}]},
                    {"id":"q3","uid":"A3","logicalId":3,"punches":[{"cp":241,"time":"10:00:00"},{"cp":240,"time":"12:00:00"}]}
                ]
            }"#,
        )
        .unwrap();
        fn bibs(conn: &Connection, group: i64) -> Vec<String> {
            let (rows, _) = query_results(
                conn,
                50,
                0,
                None,
                None,
                None,
                false,
                Some(group),
                None,
                None,
                None,
            )
            .unwrap();
            let mut out: Vec<String> = rows.into_iter().map(|r| r.participant_id).collect();
            out.sort();
            out
        }
        assert_eq!(bibs(&conn, juniors.id), vec!["1".to_string()]);
        assert_eq!(
            bibs(&conn, open.id),
            vec!["1".to_string(), "2".to_string(), "3".to_string()]
        );
        assert_eq!(bibs(&conn, vet.id), vec!["3".to_string()]);
    }

    #[test]
    fn rogaine_event_pack_includes_team_id() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;формат;пол;дата_рождения\n8;Иванов;4ч;мужской;1990-01-01\n9;Петрова;4ч;женский;1992-02-02\n",
            true,
        )
        .unwrap();
        let entry_ids: Vec<i64> = {
            let mut stmt = conn
                .prepare("SELECT id FROM start_protocol ORDER BY id")
                .unwrap();
            let ids = stmt
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<Result<Vec<i64>, _>>()
                .unwrap();
            ids
        };
        let team_id = merge_start_protocol_team(&conn, entry_ids).unwrap();
        let pack = build_event_pack(&conn, "Командный рогейн").unwrap();
        assert_eq!(pack.people.len(), 2);
        assert!(pack.people.iter().all(|person| person.team_id == Some(team_id)));
        assert!(pack.people.iter().any(|person| person.team.contains("Петрова") || person.team.contains("Иванов")));
        let json = serde_json::to_string(&pack).unwrap();
        assert!(json.contains("\"teamId\""));
    }

    #[test]
    fn rogaine_event_pack_filters_format_cps_by_type_rules() {
        let conn = memory_db();
        set_setting_value(&conn, "sport_kind", "rogaine").unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;формат;пол;дата_рождения\n8;Иванов Иван;4ч;мужской;1990-01-01\n",
            true,
        )
        .unwrap();
        import_cp_legends_content(
            &conn,
            "номер;название;тип\n31;Камень;обычный\n32;Яма;обычный\n51;Башня;бонус\n",
            true,
        )
        .unwrap();
        let format_id: i64 = conn
            .query_row(
                "SELECT id FROM start_protocol_formats WHERE format_name = '4ч'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let type_id: i64 = conn
            .query_row(
                "SELECT id FROM cp_legend_types WHERE type_name = 'обычный'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        set_format_cp_type_rules(
            &conn,
            format_id,
            vec![FormatCpTypeRuleInput {
                cp_type_id: type_id,
                max_count: Some(1),
            }],
        )
        .unwrap();
        let pack = build_event_pack(&conn, "Тестовый рогейн").unwrap();
        assert_eq!(pack.formats[0].controls, vec![31, 32]);
        assert_eq!(pack.formats[0].cp_type_rules.len(), 1);
        assert_eq!(pack.formats[0].cp_type_rules[0].r#type, "обычный");
        assert_eq!(pack.formats[0].cp_type_rules[0].max_count, Some(1));
        assert_eq!(pack.legends.len(), 3);
    }

    #[test]
    fn sportiduino_phone_snapshot_scores_with_240_and_245() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "station").unwrap();
        set_setting_value(&conn, "punching_system", "sportiduino").unwrap();
        set_setting_value(&conn, "start_cp", "240").unwrap();
        set_setting_value(&conn, "finish_cp", "245").unwrap();
        import_courses_content(&conn, "спринт;31\n", true).unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция;номер чипа\n12;Иванов;спринт;18428\n",
            true,
        )
        .unwrap();
        let body = r#"{
            "items":[{
                "id":"q-sp",
                "uid":"NTAG1",
                "logicalId":12,
                "chipNumber":18428,
                "punchingSystem":"sportiduino",
                "courseName":"спринт",
                "punches":[
                    {"cp":240,"time":"10:00:00"},
                    {"cp":31,"time":"10:10:00"},
                    {"cp":245,"time":"10:21:33"}
                ]
            }]
        }"#;
        let summary = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.unmatched, 0);
        let start_time: String = conn
            .query_row(
                "SELECT start_time FROM participants WHERE CAST(TRIM(participant_id) AS INTEGER) = 12",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(start_time, "2026-08-02 10:00:00");
        let elapsed: i64 = conn
            .query_row(
                "SELECT elapsed_seconds FROM results WHERE CAST(TRIM(participant_id) AS INTEGER) = 12",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(elapsed, 21 * 60 + 33);
    }

    #[test]
    fn sportiduino_snapshot_finds_person_by_chip_number() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "station").unwrap();
        set_setting_value(&conn, "punching_system", "sportiduino").unwrap();
        set_setting_value(&conn, "start_cp", "240").unwrap();
        set_setting_value(&conn, "finish_cp", "245").unwrap();
        import_courses_content(&conn, "спринт;31\n", true).unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция;номер чипа\n12;Иванов;спринт;18428\n",
            true,
        )
        .unwrap();
        let body = r#"{
            "items":[{
                "id":"q-chip",
                "uid":"NTAG2",
                "logicalId":null,
                "chipNumber":18428,
                "punchingSystem":"sportiduino",
                "courseName":"спринт",
                "punches":[
                    {"cp":240,"time":"11:00:00"},
                    {"cp":245,"time":"11:05:00"}
                ]
            }]
        }"#;
        let summary = import_phone_snapshot(&mut conn, body).unwrap();
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.unmatched, 0);
        let bib: String = conn
            .query_row(
                "SELECT participant_id FROM participants WHERE name = 'Иванов'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(bib.trim(), "12");
        let elapsed: i64 = conn
            .query_row(
                "SELECT elapsed_seconds FROM results WHERE name = 'Иванов'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(elapsed, 5 * 60);
    }

    #[test]
    fn field_chip_read_sportiduino_scores_240_and_245() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "start_mode", "station").unwrap();
        set_setting_value(&conn, "punching_system", "sportiduino").unwrap();
        set_setting_value(&conn, "start_cp", "240").unwrap();
        set_setting_value(&conn, "finish_cp", "245").unwrap();
        import_courses_content(&conn, "спринт;31\n", true).unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция;номер чипа\n12;Иванов;спринт;18428\n",
            true,
        )
        .unwrap();
        apply_field_chip_read(
            &mut conn,
            &FieldChipReadInput {
                queue_id: "q-sp-field".to_string(),
                uid: "NTAG4".to_string(),
                logical_id: Some(12),
                punches: vec![(240, 10 * 3600), (31, 10 * 3600 + 600), (245, 10 * 3600 + 21 * 60 + 33)],
                course_hint: "спринт".to_string(),
                replace: false,
                name: None,
                chip_number: Some(18428),
                punching_system: "sportiduino".to_string(),
            },
        )
        .unwrap();
        recalculate(&mut conn).unwrap();
        let elapsed: i64 = conn
            .query_row(
                "SELECT elapsed_seconds FROM results WHERE CAST(TRIM(participant_id) AS INTEGER) = 12",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(elapsed, 21 * 60 + 33);
    }

    #[test]
    fn sportiduino_start_window_uses_settings_when_start_cp_missing() {
        let mut conn = memory_db();
        set_setting_value(&conn, "sport_kind", "orient").unwrap();
        set_setting_value(&conn, "competition_date", "2026-08-02").unwrap();
        set_setting_value(&conn, "punching_system", "sportiduino").unwrap();
        conn.execute("DELETE FROM settings WHERE key = 'start_cp'", [])
            .unwrap();
        import_start_protocol_content(
            &conn,
            "номер;фио;дистанция;номер чипа\n12;Иванов;спринт;18428\n",
            true,
        )
        .unwrap();
        let body = r#"{
            "items":[{
                "id":"q-fallback",
                "uid":"NTAG3",
                "logicalId":12,
                "chipNumber":18428,
                "punchingSystem":"sportiduino",
                "punches":[
                    {"cp":31,"time":"09:50:00"},
                    {"cp":240,"time":"10:00:00"},
                    {"cp":245,"time":"10:10:00"}
                ]
            }]
        }"#;
        import_phone_snapshot(&mut conn, body).unwrap();
        let start_time: String = conn
            .query_row("SELECT start_time FROM participants", [], |r| r.get(0))
            .unwrap();
        assert_eq!(start_time, "2026-08-02 10:00:00");
    }

    fn build_event_pack_after_switch_orient(conn: &Connection) -> Result<EventPack, String> {
        set_setting_value(conn, "sport_kind", "orient")?;
        build_event_pack(conn, "orient")
    }
}
