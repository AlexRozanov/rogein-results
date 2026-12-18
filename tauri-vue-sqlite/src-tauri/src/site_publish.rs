use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::domain::{self, AwardGroupRow, ResultRow};
use crate::archive;

const CONFIG_FILE: &str = "site_publish.json";
const SLUG_KEY: &str = "publish_slug";
const TITLE_KEY: &str = "publish_title";
const PROTOCOL_SOURCE_OFFSET: i64 = 1_000_000_000;
const RESULT_SOURCE_OFFSET: i64 = 2_000_000_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteConnection {
    #[serde(default = "default_api_base_url")]
    pub api_base_url: String,
    #[serde(default)]
    pub publish_token: String,
}

fn default_api_base_url() -> String {
    "http://127.0.0.1:18790".to_string()
}

fn is_zero_i32(value: &i32) -> bool {
    *value == 0
}

impl Default for SiteConnection {
    fn default() -> Self {
        Self {
            api_base_url: default_api_base_url(),
            publish_token: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SitePublishSettings {
    pub api_base_url: String,
    pub publish_token: String,
    pub slug: String,
    pub title: String,
    pub suggested_slug: String,
    pub suggested_title: String,
    /// Дата соревнования после применения старта с сайта (для обновления формы).
    #[serde(default)]
    pub competition_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpcomingSiteStart {
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub competition_date: Option<String>,
    #[serde(default)]
    pub sport_kind: String,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Deserialize)]
struct UpcomingApiItem {
    slug: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    competition_date: Option<String>,
    #[serde(default)]
    sport_kind: String,
    #[serde(default)]
    summary: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SitePublishResult {
    pub slug: String,
    pub participant_count: usize,
    pub result_count: usize,
    pub has_map: bool,
    #[serde(default)]
    pub award_group_count: usize,
    #[serde(default)]
    pub legend_count: usize,
}

#[derive(Debug, Serialize)]
pub struct PublishPayload {
    pub title: String,
    pub competition_date: Option<NaiveDate>,
    pub award_groups: Vec<PublishAwardGroup>,
    pub participants: Vec<PublishParticipant>,
    pub results: Vec<PublishResultRow>,
    pub map_points: Vec<PublishMapPoint>,
    pub meters_per_pixel: Option<f64>,
    pub sport_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_cp: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_cp: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct PublishAwardGroup {
    pub source_id: i64,
    pub name: String,
    pub gender_mode: String,
    pub min_age: Option<i32>,
    pub max_age: Option<i32>,
    pub sort_order: i32,
    #[serde(default)]
    pub course_cps: Vec<i32>,
    /// Parallel to course_cps: 0=fixed, >0=cluster group id (adjacent clusters need distinct ids).
    #[serde(default)]
    pub course_random_order: Vec<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length_meters: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub climb_meters: Option<i32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub leg_meters: Vec<Option<i32>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublishPathPoint {
    x: f64,
    y: f64,
    cp_number: Option<i32>,
    kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublishMapPoint {
    pub kind: String,
    pub cp_number: Option<i32>,
    pub name: String,
    pub map_x: f64,
    pub map_y: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublishMark {
    pub seq: i32,
    pub cp_number: i32,
    pub mark_time: String,
}

#[derive(Debug, Serialize)]
pub struct PublishParticipant {
    pub source_id: i64,
    pub bib: String,
    pub chip_physical: Option<String>,
    pub chip_logical: Option<String>,
    pub name: String,
    pub gender: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub age: Option<i32>,
    pub team_id: Option<i64>,
    pub format_name: Option<String>,
    pub marks: Vec<PublishMark>,
    pub path: Vec<PublishPathPoint>,
    pub distance_m: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct PublishResultRow {
    pub participant_source_id: i64,
    pub award_group_source_id: i64,
    pub place: Option<i32>,
    pub points_raw: i32,
    pub penalty_points: i32,
    pub points_final: i32,
    pub elapsed_seconds: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub penalty_minutes: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_seconds: Option<i32>,
    pub status: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<String>,
}

struct MapUpload {
    file_name: String,
    mime_type: String,
    bytes: Vec<u8>,
    width: Option<i32>,
    height: Option<i32>,
}

pub fn config_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join(CONFIG_FILE)
}

pub fn load_connection(app_data_dir: &Path) -> SiteConnection {
    let path = config_path(app_data_dir);
    let Ok(bytes) = fs::read(&path) else {
        return SiteConnection::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

pub fn save_connection(app_data_dir: &Path, connection: &SiteConnection) -> Result<(), String> {
    let api_base_url = normalize_base_url(&connection.api_base_url)?;
    let payload = SiteConnection {
        api_base_url,
        publish_token: connection.publish_token.trim().to_string(),
    };
    if let Some(parent) = config_path(app_data_dir).parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create app data dir: {e}"))?;
    }
    let json = serde_json::to_vec_pretty(&payload)
        .map_err(|e| format!("serialize site publish config: {e}"))?;
    fs::write(config_path(app_data_dir), json)
        .map_err(|e| format!("write site publish config: {e}"))?;
    Ok(())
}

pub fn load_event_meta(conn: &Connection) -> Result<(String, String), String> {
    let slug = domain::get_setting_value(conn, SLUG_KEY)?
        .unwrap_or_default()
        .trim()
        .to_string();
    let title = domain::get_setting_value(conn, TITLE_KEY)?
        .unwrap_or_default()
        .trim()
        .to_string();
    Ok((slug, title))
}

pub fn save_event_meta(conn: &Connection, slug: &str, title: &str) -> Result<(), String> {
    let slug = normalize_slug(slug)?;
    let title = title.trim();
    if title.is_empty() {
        return Err("Укажите название старта для сайта.".into());
    }
    domain::set_setting_value(conn, SLUG_KEY, &slug)?;
    domain::set_setting_value(conn, TITLE_KEY, title)?;
    Ok(())
}

pub fn suggested_slug(competition_date: &str) -> String {
    let date = competition_date.trim();
    if date.is_empty() {
        String::new()
    } else {
        format!("start-{date}")
    }
}

pub fn suggested_title(competition_date: &str, active_title: Option<&str>) -> String {
    if let Some(title) = active_title.map(str::trim).filter(|v| !v.is_empty()) {
        return title.to_string();
    }
    archive::default_archive_title(competition_date)
}

pub fn get_settings(
    app_data_dir: &Path,
    conn: &Connection,
    active_title: Option<&str>,
) -> Result<SitePublishSettings, String> {
    let connection = load_connection(app_data_dir);
    let settings = domain::get_settings(conn)?;
    let (slug, title) = load_event_meta(conn)?;
    Ok(SitePublishSettings {
        api_base_url: connection.api_base_url,
        publish_token: connection.publish_token,
        slug,
        title,
        suggested_slug: suggested_slug(&settings.competition_date),
        suggested_title: suggested_title(&settings.competition_date, active_title),
        competition_date: settings.competition_date,
    })
}

pub fn test_connection(api_base_url: &str) -> Result<String, String> {
    let base = normalize_base_url(api_base_url)?;
    let url = format!("{base}/api/health");
    let response = agent()
        .get(&url)
        .call()
        .map_err(|e| map_http_error("проверки связи", e, 0))?;
    let status = response.status();
    if !(200..300).contains(&status) {
        return Err(format!("Сайт ответил кодом {status} на {url}"));
    }
    Ok(base)
}

pub fn event_exists(api_base_url: &str, slug: &str) -> Result<bool, String> {
    let slug = normalize_slug(slug)?;
    let base = normalize_base_url(api_base_url)?;
    let url = format!("{base}/api/events/{slug}");
    match agent().get(&url).call() {
        Ok(response) => {
            let status = response.status();
            if (200..300).contains(&status) {
                Ok(true)
            } else if status == 404 {
                Ok(false)
            } else {
                Err(format!(
                    "Не удалось проверить старт на сайте: сервер ответил {status}"
                ))
            }
        }
        Err(ureq::Error::Status(404, _)) => Ok(false),
        Err(e) => Err(map_http_error("проверки старта на сайте", e, 0)),
    }
}

/// Анонсы из публичного календаря сайта (`GET /api/upcoming`), с фильтром по виду.
pub fn fetch_upcoming(
    api_base_url: &str,
    sport_kind: Option<&str>,
) -> Result<Vec<UpcomingSiteStart>, String> {
    let base = normalize_base_url(api_base_url)?;
    let want = match sport_kind.map(str::trim).filter(|v| !v.is_empty()) {
        Some(raw) => Some(domain::normalize_sport_kind(raw)?),
        None => None,
    };
    let url = format!("{base}/api/upcoming");
    let response = agent()
        .get(&url)
        .call()
        .map_err(|e| map_http_error("загрузки календаря сайта", e, 0))?;
    let status = response.status();
    if !(200..300).contains(&status) {
        let body = response.into_string().unwrap_or_default();
        let body = body.trim();
        return Err(if body.is_empty() {
            format!("Календарь сайта ответил {status}")
        } else {
            format!("Календарь сайта ответил {status}: {body}")
        });
    }
    let body = response
        .into_string()
        .map_err(|e| format!("Не удалось прочитать календарь сайта: {e}"))?;
    let rows: Vec<UpcomingApiItem> = serde_json::from_str(&body)
        .map_err(|e| format!("Календарь сайта: неверный JSON ({e})"))?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let slug = row.slug.trim().to_string();
        if slug.is_empty() {
            continue;
        }
        // Как на телефоне: пустое / неизвестное → orient, явно rogaine → rogaine.
        let kind = match row.sport_kind.trim().to_ascii_lowercase().as_str() {
            "rogaine" => "rogaine".to_string(),
            _ => "orient".to_string(),
        };
        if let Some(want) = want.as_ref() {
            if &kind != want {
                continue;
            }
        }
        let date = row
            .competition_date
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string);
        out.push(UpcomingSiteStart {
            slug,
            title: row.title.trim().to_string(),
            competition_date: date,
            sport_kind: kind,
            summary: row.summary.trim().to_string(),
        });
    }
    Ok(out)
}

/// Подставляет slug, название и дату соревнования из анонса календаря.
pub fn apply_upcoming(
    app_data_dir: &Path,
    conn: &Connection,
    active_title: Option<&str>,
    slug: &str,
    title: &str,
    competition_date: Option<&str>,
) -> Result<SitePublishSettings, String> {
    let (cur_slug, cur_title) = load_event_meta(conn)?;
    let next_title = {
        let t = title.trim();
        if t.is_empty() {
            if !cur_title.is_empty() {
                cur_title
            } else {
                slug.trim().to_string()
            }
        } else {
            t.to_string()
        }
    };
    let next_slug = {
        let s = slug.trim();
        if s.is_empty() {
            cur_slug
        } else {
            s.to_string()
        }
    };
    if next_slug.is_empty() {
        return Err("У анонса нет slug.".into());
    }
    if next_title.is_empty() {
        return Err("Укажите название старта.".into());
    }
    // Только дату — через set_setting_value: set_settings гоняет validate_settings
    // (для orient нужен start_cp) и на пустом старте падает.
    if let Some(date) = competition_date.map(str::trim).filter(|v| !v.is_empty()) {
        NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|_| "Дата с сайта должна быть в формате ГГГГ-ММ-ДД.".to_string())?;
        domain::set_setting_value(conn, "competition_date", date)?;
    }
    save_event_meta(conn, &next_slug, &next_title)?;
    get_settings(app_data_dir, conn, active_title)
}

pub fn publish_current_start(
    app_data_dir: &Path,
    db_path: &Path,
    course_map_path: &Path,
    api_base_url: &str,
    publish_token: &str,
    slug: &str,
    title: &str,
) -> Result<SitePublishResult, String> {
    let connection = SiteConnection {
        api_base_url: api_base_url.to_string(),
        publish_token: publish_token.to_string(),
    };
    save_connection(app_data_dir, &connection)?;

    let mut conn = domain::open_and_init_db(db_path)?;
    save_event_meta(&conn, slug, title)?;
    let slug = normalize_slug(slug)?;
    let title = title.trim().to_string();
    let payload = build_payload(&mut conn, &title)?;
    let map = load_map_upload(&conn, course_map_path)?;
    let result = send_event_payload(&connection, &slug, &payload)?;

    let mut has_map = false;
    if let Some(map) = map {
        let base = normalize_base_url(&connection.api_base_url)?;
        let token = connection.publish_token.trim();
        let map_url = format!("{base}/api/events/{}/map", result.slug);
        let mut request = agent()
            .put(&map_url)
            .set("Authorization", &format!("Bearer {token}"))
            .set("Content-Type", &map.mime_type)
            .set("X-Map-File-Name", &map.file_name);
        if let Some(width) = map.width {
            request = request.set("X-Map-Width", &width.to_string());
        }
        if let Some(height) = map.height {
            request = request.set("X-Map-Height", &height.to_string());
        }
        let map_len = map.bytes.len();
        let response = request
            .send_bytes(&map.bytes)
            .map_err(|e| {
                format!(
                    "Результаты опубликованы, но карту отправить не удалось: {}. Повторите публикацию.",
                    map_http_error("публикации карты", e, map_len)
                )
            })?;
        expect_ok(response, "публикации карты").map_err(|e| {
            format!(
                "Результаты опубликованы, но карту отправить не удалось: {e} Повторите публикацию."
            )
        })?;
        has_map = true;
    }

    Ok(SitePublishResult {
        slug: result.slug,
        participant_count: result.participant_count,
        result_count: result.result_count,
        has_map,
        award_group_count: 0,
        legend_count: 0,
    })
}

pub fn upload_event_pack_to_site(
    app_data_dir: &Path,
    db_path: &Path,
    course_map_path: &Path,
    api_base_url: &str,
    publish_token: &str,
    slug: &str,
    title: &str,
) -> Result<SitePublishResult, String> {
    let connection = SiteConnection {
        api_base_url: api_base_url.to_string(),
        publish_token: publish_token.to_string(),
    };
    save_connection(app_data_dir, &connection)?;
    let conn = domain::open_and_init_db(db_path)?;
    save_event_meta(&conn, slug, title)?;
    let slug = normalize_slug(slug)?;
    let title = title.trim().to_string();
    let pack = domain::build_event_pack(&conn, &title)?;
    if pack.people.is_empty() && pack.formats.is_empty() {
        return Err(
            "Нет протокола и дистанций/форматов — нечего отправлять на сайт.".into(),
        );
    }
    let token = connection.publish_token.trim();
    if token.is_empty() {
        return Err("Укажите токен публикации.".into());
    }
    let base = normalize_base_url(&connection.api_base_url)?;
    let url = format!("{base}/api/packs/{slug}");
    let body = serde_json::to_vec(&pack)
        .map_err(|e| format!("Не удалось собрать JSON пакета: {e}"))?;
    let response = agent()
        .put(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("Content-Type", "application/json")
        .send_bytes(&body)
        .map_err(|e| map_http_error("отправки пакета старта", e, body.len()))?;
    expect_ok(response, "отправки пакета старта")?;
    let mut has_map = false;
    if let Some(map) = load_map_upload(&conn, course_map_path)? {
        let map_url = format!("{base}/api/packs/{slug}/map");
        let map_len = map.bytes.len();
        let response = agent()
            .put(&map_url)
            .set("Authorization", &format!("Bearer {token}"))
            .set("Content-Type", &map.mime_type)
            .set("X-Map-File-Name", &map.file_name)
            .send_bytes(&map.bytes)
            .map_err(|e| {
                format!(
                    "Пакет отправлен, но карту загрузить не удалось: {}. Повторите отправку.",
                    map_http_error("отправки карты пакета", e, map_len)
                )
            })?;
        expect_ok(response, "отправки карты пакета").map_err(|e| {
            format!("Пакет отправлен, но карту загрузить не удалось: {e} Повторите отправку.")
        })?;
        has_map = true;
    }
    Ok(SitePublishResult {
        slug,
        participant_count: pack.people.len(),
        result_count: pack.formats.len(),
        has_map,
        award_group_count: pack.award_groups.len(),
        legend_count: pack.legends.len(),
    })
}

pub fn verify_event_pack_on_site(
    api_base_url: &str,
    publish_token: &str,
    slug: &str,
) -> Result<SitePublishResult, String> {
    let slug = normalize_slug(slug)?;
    let token = publish_token.trim();
    if token.is_empty() {
        return Err("Укажите токен публикации.".into());
    }
    let base = normalize_base_url(api_base_url)?;
    let url = format!("{base}/api/packs/{slug}");
    let response = match agent()
        .get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .call()
    {
        Ok(response) => response,
        Err(ureq::Error::Status(404, _)) => {
            return Err("На сайте нет пакета для этого slug. Отправьте пакет ещё раз.".into());
        }
        Err(e) => return Err(map_http_error("проверки пакета на сайте", e, 0)),
    };
    let status = response.status();
    if status == 404 {
        return Err("На сайте нет пакета для этого slug. Отправьте пакет ещё раз.".into());
    }
    if !(200..300).contains(&status) {
        let body = response.into_string().unwrap_or_default();
        let body = body.trim();
        return Err(if body.is_empty() {
            format!("Ошибка проверки пакета на сайте: сервер ответил {status}")
        } else {
            format!("Ошибка проверки пакета на сайте: сервер ответил {status}: {body}")
        });
    }
    let body = response
        .into_string()
        .map_err(|e| format!("Не удалось прочитать пакет с сайта: {e}"))?;
    let pack: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| format!("Пакет на сайте есть, но JSON не читается: {e}"))?;
    Ok(SitePublishResult {
        slug: slug.clone(),
        participant_count: json_array_len(&pack, &["people"]),
        result_count: json_array_len(&pack, &["formats"]),
        has_map: pack_map_exists(&base, token, &slug)?,
        award_group_count: json_array_len(&pack, &["awardGroups", "award_groups"]),
        legend_count: json_array_len(&pack, &["legends"]),
    })
}

fn json_array_len(value: &serde_json::Value, keys: &[&str]) -> usize {
    keys.iter()
        .find_map(|key| value.get(*key))
        .and_then(|v| v.as_array())
        .map(|items| items.len())
        .unwrap_or(0)
}

fn pack_map_exists(base: &str, token: &str, slug: &str) -> Result<bool, String> {
    let url = format!("{base}/api/packs/{slug}/map");
    match agent()
        .get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .call()
    {
        Ok(response) => {
            let status = response.status();
            if (200..300).contains(&status) {
                Ok(true)
            } else if status == 404 {
                Ok(false)
            } else {
                Err(format!(
                    "Не удалось проверить карту пакета: сервер ответил {status}"
                ))
            }
        }
        Err(ureq::Error::Status(404, _)) => Ok(false),
        Err(e) => Err(map_http_error("проверки карты пакета", e, 0)),
    }
}

pub fn send_event_payload(
    connection: &SiteConnection,
    slug: &str,
    payload: &PublishPayload,
) -> Result<SitePublishResult, String> {
    let slug = normalize_slug(slug)?;
    let base = normalize_base_url(&connection.api_base_url)?;
    let token = connection.publish_token.trim();
    if token.is_empty() {
        return Err("Укажите токен публикации.".into());
    }
    let url = format!("{base}/api/events/{slug}");
    let body = serde_json::to_vec(payload)
        .map_err(|e| format!("Не удалось собрать JSON публикации: {e}"))?;
    let response = agent()
        .put(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("Content-Type", "application/json")
        .send_bytes(&body)
        .map_err(|e| map_http_error("публикации результатов", e, body.len()))?;
    expect_ok(response, "публикации результатов")?;
    Ok(SitePublishResult {
        slug,
        participant_count: payload.participants.len(),
        result_count: payload.results.len(),
        has_map: false,
        award_group_count: payload.award_groups.len(),
        legend_count: 0,
    })
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(120))
        .build()
}

pub fn normalize_base_url(raw: &str) -> Result<String, String> {
    let url = raw.trim().trim_end_matches('/').to_string();
    if url.is_empty() {
        return Err("Укажите адрес сайта (например http://127.0.0.1:18790).".into());
    }
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Адрес сайта должен начинаться с http:// или https://".into());
    }
    Ok(url)
}

fn normalize_slug(raw: &str) -> Result<String, String> {
    let slug = raw.trim().to_lowercase();
    if slug.is_empty() {
        return Err("Укажите slug старта (латиница, цифры, дефис).".into());
    }
    if !slug
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("Slug может содержать только латиницу, цифры, дефис и подчёркивание.".into());
    }
    Ok(slug)
}

fn expect_ok(response: ureq::Response, action: &str) -> Result<(), String> {
    let status = response.status();
    if (200..300).contains(&status) {
        return Ok(());
    }
    let body = response.into_string().unwrap_or_default();
    let body = body.trim();
    if body.is_empty() {
        Err(format!("Ошибка {action}: сервер ответил {status}"))
    } else {
        Err(format!("Ошибка {action}: сервер ответил {status}: {body}"))
    }
}

fn map_http_error(action: &str, err: ureq::Error, payload_bytes: usize) -> String {
    match err {
        ureq::Error::Status(code, response) => {
            let body = response.into_string().unwrap_or_default();
            let body = body.trim();
            if body.is_empty() {
                format!("Ошибка {action}: сервер ответил {code}")
            } else {
                format!("Ошибка {action}: сервер ответил {code}: {body}")
            }
        }
        other => {
            let size = if payload_bytes > 0 {
                format!(
                    " (тело запроса {:.1} МБ)",
                    payload_bytes as f64 / (1024.0 * 1024.0)
                )
            } else {
                String::new()
            };
            let hint = if other.to_string().contains("32")
                || other.to_string().to_lowercase().contains("обрыв")
            {
                " Обычно так бывает, если API отклонил слишком большое тело (карта) или процесс API перезапустился."
            } else {
                ""
            };
            format!("Ошибка {action}{size}: {other}.{hint}")
        }
    }
}

fn build_payload(
    conn: &mut Connection,
    title: &str,
) -> Result<PublishPayload, String> {
    let settings = domain::get_settings(conn)?;
    let competition_date = NaiveDate::parse_from_str(settings.competition_date.trim(), "%Y-%m-%d").ok();
    let special = domain::get_course_map_special_points(conn)?;
    let legend_positions = legend_positions(conn)?;
    let map_points = collect_map_points(conn, &special, &legend_positions)?;
    let map_metric = map_metric(conn);
    let orient = domain::is_course_order_kind(&settings.sport_kind);

    let (award_groups, results, participants) = if orient {
        collect_orient_publish(conn, &special, &legend_positions, map_metric.as_ref())?
    } else {
        collect_rogaine_publish(conn, &special, &legend_positions, map_metric.as_ref())?
    };

    if participants.is_empty() {
        return Err(if orient {
            "Нет результатов для публикации. Импортируйте финиш и задайте дистанции.".into()
        } else {
            "В группах награждения нет участников для публикации.".into()
        });
    }

    let mut participants: Vec<PublishParticipant> = participants.into_values().collect();
    participants.sort_by(|a, b| a.bib.cmp(&b.bib).then(a.name.cmp(&b.name)));

    Ok(PublishPayload {
        title: title.to_string(),
        competition_date,
        award_groups,
        participants,
        results,
        map_points,
        meters_per_pixel: map_metric.as_ref().map(|m| m.meters_per_pixel),
        sport_kind: settings.sport_kind,
        start_cp: settings.start_cp.map(|v| v as i32),
        finish_cp: Some(settings.finish_cp as i32),
    })
}

fn collect_rogaine_publish(
    conn: &mut Connection,
    special: &domain::CourseMapSpecialPoints,
    legend_positions: &HashMap<i64, (f64, f64, String)>,
    map_metric: Option<&MapMetric>,
) -> Result<
    (
        Vec<PublishAwardGroup>,
        Vec<PublishResultRow>,
        HashMap<i64, PublishParticipant>,
    ),
    String,
> {
    let groups = domain::query_award_groups(conn)?;
    if groups.is_empty() {
        return Err("Сначала создайте хотя бы одну группу награждения.".into());
    }

    let mut award_groups = Vec::new();
    let mut results = Vec::new();
    let mut participants: HashMap<i64, PublishParticipant> = HashMap::new();
    let mut marks_cache: HashMap<i64, Vec<PublishMark>> = HashMap::new();

    for group in &groups {
        award_groups.push(PublishAwardGroup {
            source_id: group.id,
            name: group.name.clone(),
            gender_mode: group.gender_mode.clone(),
            min_age: group.min_age.map(|v| v as i32),
            max_age: group.max_age.map(|v| v as i32),
            sort_order: group.sort_order as i32,
            course_cps: Vec::new(),
            course_random_order: Vec::new(),
            length_meters: None,
            climb_meters: None,
            leg_meters: Vec::new(),
        });
        let rows = load_group_rows(conn, group)?;
        let places = assign_places(&rows);
        append_publish_rows(
            conn,
            &mut participants,
            &mut marks_cache,
            &mut results,
            rows,
            group.id,
            &places,
            special,
            legend_positions,
            map_metric,
        )?;
    }

    Ok((award_groups, results, participants))
}

fn collect_orient_publish(
    conn: &mut Connection,
    special: &domain::CourseMapSpecialPoints,
    legend_positions: &HashMap<i64, (f64, f64, String)>,
    map_metric: Option<&MapMetric>,
) -> Result<
    (
        Vec<PublishAwardGroup>,
        Vec<PublishResultRow>,
        HashMap<i64, PublishParticipant>,
    ),
    String,
> {
    let courses = domain::list_courses(conn)?;
    if courses.is_empty() {
        return Err("Сначала создайте хотя бы одну дистанцию.".into());
    }

    let all_rows = load_result_rows(conn, None, None, Some("place".into()), Some("asc".into()))?;
    let mut by_course: HashMap<String, Vec<domain::ResultRow>> = HashMap::new();
    for row in all_rows {
        by_course
            .entry(publish_course_key(&row.format_name))
            .or_default()
            .push(row);
    }

    let removed_cps = load_removed_course_cps(conn)?;
    let mut award_groups = Vec::new();
    let mut results = Vec::new();
    let mut participants: HashMap<i64, PublishParticipant> = HashMap::new();
    let mut marks_cache: HashMap<i64, Vec<PublishMark>> = HashMap::new();
    let mut used_keys = HashSet::new();

    for (idx, course) in courses.iter().enumerate() {
        let key = publish_course_key(&course.name);
        used_keys.insert(key.clone());
        let rows = by_course.remove(&key).unwrap_or_default();
        if rows.is_empty() {
            continue;
        }
        let mut course_cps = Vec::new();
        let mut course_random_order = Vec::new();
        for (i, cp) in course.controls.iter().copied().enumerate() {
            if removed_cps.contains(&cp) {
                continue;
            }
            course_cps.push(cp as i32);
            course_random_order.push(course.random_order.get(i).copied().unwrap_or(0));
        }
        award_groups.push(PublishAwardGroup {
            source_id: course.id,
            name: course.name.clone(),
            gender_mode: "any".to_string(),
            min_age: None,
            max_age: None,
            sort_order: idx as i32,
            course_cps,
            course_random_order,
            length_meters: course.length_meters.map(|v| v as i32),
            climb_meters: course.climb_meters.map(|v| v as i32),
            leg_meters: course
                .leg_meters
                .iter()
                .map(|v| v.filter(|m| *m > 0).map(|m| m as i32))
                .collect(),
        });
        let places = orient_places(&rows);
        append_publish_rows(
            conn,
            &mut participants,
            &mut marks_cache,
            &mut results,
            rows,
            course.id,
            &places,
            special,
            legend_positions,
            map_metric,
        )?;
    }

    let leftovers: BTreeMap<String, Vec<domain::ResultRow>> = by_course
        .into_iter()
        .filter(|(key, rows)| !used_keys.contains(key) && !rows.is_empty())
        .collect();
    for (extra_idx, (_key, rows)) in leftovers.into_iter().enumerate() {
        let name = rows
            .iter()
            .map(|r| r.format_name.trim())
            .find(|s| !s.is_empty())
            .unwrap_or("Без дистанции")
            .to_string();
        let source_id = 1_000_000 + extra_idx as i64;
        award_groups.push(PublishAwardGroup {
            source_id,
            name,
            gender_mode: "any".to_string(),
            min_age: None,
            max_age: None,
            sort_order: 10_000 + extra_idx as i32,
            course_cps: Vec::new(),
            course_random_order: Vec::new(),
            length_meters: None,
            climb_meters: None,
            leg_meters: Vec::new(),
        });
        let places = orient_places(&rows);
        append_publish_rows(
            conn,
            &mut participants,
            &mut marks_cache,
            &mut results,
            rows,
            source_id,
            &places,
            special,
            legend_positions,
            map_metric,
        )?;
    }

    Ok((award_groups, results, participants))
}

fn publish_course_key(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn orient_places(rows: &[domain::ResultRow]) -> Vec<Option<i32>> {
    rows.iter()
        .map(|row| {
            if row.status != "OK" {
                None
            } else {
                row.place.map(|p| p as i32)
            }
        })
        .collect()
}

fn append_publish_rows(
    conn: &mut Connection,
    participants: &mut HashMap<i64, PublishParticipant>,
    marks_cache: &mut HashMap<i64, Vec<PublishMark>>,
    results: &mut Vec<PublishResultRow>,
    rows: Vec<domain::ResultRow>,
    group_source_id: i64,
    places: &[Option<i32>],
    special: &domain::CourseMapSpecialPoints,
    legend_positions: &HashMap<i64, (f64, f64, String)>,
    map_metric: Option<&MapMetric>,
) -> Result<(), String> {
    for (row, place) in rows.into_iter().zip(places.iter().copied()) {
        let source_id = upsert_participant(
            conn,
            participants,
            marks_cache,
            &row,
            special,
            legend_positions,
            map_metric,
        )?;
        results.push(PublishResultRow {
            participant_source_id: source_id,
            award_group_source_id: group_source_id,
            place,
            points_raw: row.points_raw as i32,
            penalty_points: row.penalty_points as i32,
            points_final: row.points_final as i32,
            elapsed_seconds: row.elapsed_seconds as i32,
            penalty_minutes: row.cp_penalty_minutes as i32,
            result_seconds: if row.cp_penalty_minutes > 0 {
                Some((row.elapsed_seconds + 60 * row.cp_penalty_minutes) as i32)
            } else {
                None
            },
            status: row.status,
            diagnostics: parse_diagnostics(&row.diagnostics_json),
        });
    }
    Ok(())
}

fn load_result_rows(
    conn: &Connection,
    award_group_id: Option<i64>,
    course_name: Option<String>,
    sort_by: Option<String>,
    sort_dir: Option<String>,
) -> Result<Vec<domain::ResultRow>, String> {
    let mut all = Vec::new();
    let mut offset = 0_i64;
    loop {
        let (rows, total) = domain::query_results(
            conn,
            500,
            offset,
            None,
            None,
            None,
            false,
            award_group_id,
            course_name.clone(),
            sort_by.clone(),
            sort_dir.clone(),
        )?;
        let n = rows.len() as i64;
        all.extend(rows);
        offset += n;
        if n == 0 || offset >= total {
            break;
        }
    }
    Ok(all)
}

fn parse_diagnostics(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

fn load_removed_course_cps(conn: &Connection) -> Result<HashSet<i64>, String> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT CAST(json_extract(payload_json, '$.cp_number') AS INTEGER)
            FROM manual_corrections
            WHERE finish_participant_id IS NULL
              AND correction_type = 'remove_cp'
            "#,
        )
        .map_err(|e| format!("prepare removed course CPs: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, Option<i64>>(0))
        .map_err(|e| format!("query removed course CPs: {e}"))?;
    let mut out = HashSet::new();
    for row in rows {
        if let Some(cp) = row.map_err(|e| format!("read removed course CP: {e}"))? {
            out.insert(cp);
        }
    }
    Ok(out)
}

fn load_group_rows(conn: &Connection, group: &AwardGroupRow) -> Result<Vec<ResultRow>, String> {
    let mut all = Vec::new();
    let mut offset = 0_i64;
    loop {
        let (rows, total) = domain::query_results(
            conn,
            500,
            offset,
            None,
            None,
            None,
            false,
            Some(group.id),
            None,
            Some("points_final".into()),
            Some("desc".into()),
        )?;
        let n = rows.len() as i64;
        all.extend(rows);
        offset += n;
        if n == 0 || offset >= total {
            break;
        }
    }
    Ok(all)
}

fn assign_places(rows: &[ResultRow]) -> Vec<Option<i32>> {
    let mut out = Vec::with_capacity(rows.len());
    let mut place = 0_i32;
    let mut last_unit: Option<String> = None;
    for row in rows {
        if row.status != "OK" {
            out.push(None);
            continue;
        }
        let unit = if let Some(team_id) = row.team_id.filter(|id| *id > 0) {
            format!("t{team_id}")
        } else {
            format!("p{}", public_source_id(row.finish_participant_id, None, row.id))
        };
        if last_unit.as_deref() != Some(unit.as_str()) {
            place += 1;
            last_unit = Some(unit);
        }
        out.push(Some(place));
    }
    out
}

fn public_source_id(
    finish_participant_id: Option<i64>,
    protocol_id: Option<i64>,
    result_id: i64,
) -> i64 {
    if let Some(id) = finish_participant_id {
        return id;
    }
    if let Some(id) = protocol_id {
        return PROTOCOL_SOURCE_OFFSET + id;
    }
    RESULT_SOURCE_OFFSET + result_id
}

fn upsert_participant(
    conn: &mut Connection,
    participants: &mut HashMap<i64, PublishParticipant>,
    marks_cache: &mut HashMap<i64, Vec<PublishMark>>,
    row: &ResultRow,
    special: &domain::CourseMapSpecialPoints,
    legend_positions: &HashMap<i64, (f64, f64, String)>,
    map_metric: Option<&MapMetric>,
) -> Result<i64, String> {
    let (protocol_id, birth_date) = protocol_extras(conn, &row.participant_id, &row.name)?;
    let source_id = public_source_id(row.finish_participant_id, protocol_id, row.id);
    if participants.contains_key(&source_id) {
        return Ok(source_id);
    }

    let marks = if let Some(finish_id) = row.finish_participant_id {
        if let Some(cached) = marks_cache.get(&finish_id) {
            cached.clone()
        } else {
            let loaded = load_corrected_marks(conn, row.id)?;
            marks_cache.insert(finish_id, loaded.clone());
            loaded
        }
    } else {
        Vec::new()
    };
    let path = build_path(&marks, special, legend_positions);
    let distance_m = domain::participant_path_distance_m(conn, row.id)
        .ok()
        .and_then(|info| info.distance_m)
        .filter(|v| v.is_finite() && *v > 0.0)
        .or_else(|| path_distance_m(&path, map_metric));
    let chip_physical = row
        .chip_raw_id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(ToString::to_string);
    let bib = row.participant_id.trim().to_string();
    participants.insert(
        source_id,
        PublishParticipant {
            source_id,
            bib: bib.clone(),
            chip_physical,
            chip_logical: Some(bib),
            name: row.name.clone(),
            gender: row.gender.clone(),
            birth_date,
            age: row.age.map(|v| v as i32),
            team_id: row.team_id,
            format_name: Some(row.format_name.clone()).filter(|v| !v.trim().is_empty()),
            marks,
            path,
            distance_m,
        },
    );
    Ok(source_id)
}

fn protocol_extras(
    conn: &Connection,
    bib: &str,
    name: &str,
) -> Result<(Option<i64>, Option<NaiveDate>), String> {
    conn.query_row(
        r#"
        SELECT id, birth_date_iso
        FROM start_protocol
        WHERE participant_id = ? AND name = ?
        LIMIT 1
        "#,
        params![bib, name],
        |r| {
            let id: i64 = r.get(0)?;
            let iso: Option<String> = r.get(1)?;
            Ok((id, iso))
        },
    )
    .optional()
    .map_err(|e| format!("load start protocol extras: {e}"))
    .map(|row| match row {
        Some((id, iso)) => {
            let date = iso
                .and_then(|v| NaiveDate::parse_from_str(v.trim(), "%Y-%m-%d").ok());
            (Some(id), date)
        }
        None => (None, None),
    })
}

fn load_corrected_marks(conn: &mut Connection, result_id: i64) -> Result<Vec<PublishMark>, String> {
    let details = domain::query_participant_details(conn, result_id)?;
    Ok(details
        .corrected_marks
        .into_iter()
        .map(|m| PublishMark {
            seq: m.seq as i32,
            cp_number: m.cp_number as i32,
            mark_time: m.mark_time.replace(' ', "T"),
        })
        .collect())
}

struct MapMetric {
    width: f64,
    height: f64,
    meters_per_pixel: f64,
}

fn map_metric(conn: &Connection) -> Option<MapMetric> {
    let info = domain::get_map_georef_info(conn).ok()?;
    let meters_per_pixel = info
        .transform
        .as_ref()
        .map(|t| t.meters_per_pixel)
        .filter(|v| *v > 1e-12)
        .or_else(|| {
            let denom = info.scale_denominator? as f64;
            if denom <= 0.0 {
                return None;
            }
            Some(denom / ((300.0 / 2.54) * 100.0))
        })?;
    Some(MapMetric {
        width: info.image_width?,
        height: info.image_height?,
        meters_per_pixel,
    })
}

fn path_distance_m(path: &[PublishPathPoint], metric: Option<&MapMetric>) -> Option<f64> {
    let metric = metric?;
    if path.len() < 2 || metric.width <= 0.0 || metric.height <= 0.0 || metric.meters_per_pixel <= 0.0 {
        return None;
    }
    let mut distance = 0.0;
    for pair in path.windows(2) {
        let dx = (pair[1].x - pair[0].x) * metric.width;
        let dy = (pair[1].y - pair[0].y) * metric.height;
        distance += (dx * dx + dy * dy).sqrt() * metric.meters_per_pixel;
    }
    (distance.is_finite() && distance > 0.0).then_some(distance)
}

fn legend_positions(conn: &Connection) -> Result<HashMap<i64, (f64, f64, String)>, String> {
    let mut out = HashMap::new();
    for row in domain::query_cp_legends(conn)? {
        if let (Some(x), Some(y)) = (row.map_x, row.map_y) {
            out.insert(row.cp_number, (x, y, row.name));
        }
    }
    Ok(out)
}

fn collect_map_points(
    _conn: &Connection,
    special: &domain::CourseMapSpecialPoints,
    legend_positions: &HashMap<i64, (f64, f64, String)>,
) -> Result<Vec<PublishMapPoint>, String> {
    let mut points = Vec::new();
    if let (Some(x), Some(y)) = (special.start_map_x, special.start_map_y) {
        points.push(PublishMapPoint {
            kind: "start".into(),
            cp_number: special.start_cp.map(|v| v as i32),
            name: "Старт".into(),
            map_x: x,
            map_y: y,
        });
    }
    if let (Some(x), Some(y)) = (special.finish_map_x, special.finish_map_y) {
        points.push(PublishMapPoint {
            kind: "finish".into(),
            cp_number: Some(special.finish_cp as i32),
            name: "Финиш".into(),
            map_x: x,
            map_y: y,
        });
    }
    for (cp, (x, y, name)) in legend_positions {
        points.push(PublishMapPoint {
            kind: "cp".into(),
            cp_number: Some(*cp as i32),
            name: name.clone(),
            map_x: *x,
            map_y: *y,
        });
    }
    points.sort_by(|a, b| {
        a.cp_number
            .unwrap_or(i32::MAX)
            .cmp(&b.cp_number.unwrap_or(i32::MAX))
            .then(a.kind.cmp(&b.kind))
    });
    Ok(points)
}

fn resolve_cp_position(
    cp_number: i64,
    special: &domain::CourseMapSpecialPoints,
    legend_positions: &HashMap<i64, (f64, f64, String)>,
) -> Option<(f64, f64, &'static str)> {
    if special.start_cp == Some(cp_number) {
        if let (Some(x), Some(y)) = (special.start_map_x, special.start_map_y) {
            return Some((x, y, "start"));
        }
    }
    if cp_number == special.finish_cp {
        if let (Some(x), Some(y)) = (special.finish_map_x, special.finish_map_y) {
            return Some((x, y, "finish"));
        }
    }
    let (x, y, _) = legend_positions.get(&cp_number)?;
    Some((*x, *y, "cp"))
}

fn build_path(
    marks: &[PublishMark],
    special: &domain::CourseMapSpecialPoints,
    legend_positions: &HashMap<i64, (f64, f64, String)>,
) -> Vec<PublishPathPoint> {
    let mut points = Vec::new();
    if let (Some(x), Some(y)) = (special.start_map_x, special.start_map_y) {
        points.push(PublishPathPoint {
            x,
            y,
            cp_number: special.start_cp.map(|v| v as i32),
            kind: "start".into(),
        });
    }
    for mark in marks {
        let Some((x, y, kind)) =
            resolve_cp_position(mark.cp_number as i64, special, legend_positions)
        else {
            continue;
        };
        if let Some(last) = points.last() {
            if (last.x - x).abs() < 1e-9 && (last.y - y).abs() < 1e-9 {
                continue;
            }
        }
        points.push(PublishPathPoint {
            x,
            y,
            cp_number: Some(mark.cp_number),
            kind: kind.into(),
        });
    }
    points
}

fn load_map_upload(
    conn: &Connection,
    course_map_path: &Path,
) -> Result<Option<MapUpload>, String> {
    if !course_map_path.is_file() {
        return Ok(None);
    }
    let file_name = domain::get_setting_value(conn, "course_map_file_name")?
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "map.bin".into());
    let mime_type = domain::get_setting_value(conn, "course_map_mime")?
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "application/octet-stream".into());
    let bytes = fs::read(course_map_path).map_err(|e| format!("read course map: {e}"))?;
    if bytes.is_empty() {
        return Ok(None);
    }
    let georef = domain::get_map_georef_info(conn)?;
    Ok(Some(MapUpload {
        file_name,
        mime_type,
        bytes,
        width: georef.image_width.map(|v| v.round() as i32),
        height: georef.image_height.map(|v| v.round() as i32),
    }))
}
