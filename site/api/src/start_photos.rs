use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{Datelike, NaiveDate, Utc};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ExtendedColorType, GenericImageView, ImageReader};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::auth::{check_origin, AuthUser};
use crate::rbac::require_organizer_perm;
use crate::models::StartPhotoPublic;
use crate::{internal, parse_date_param, sport_kind_filter, AppState};

const EDGES: [u32; 3] = [640, 1280, 1920];
const JPEG_QUALITY: u8 = 82;
const MAX_BYTES: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct CalendarItem {
    pub slug: String,
    pub title: String,
    pub competition_date: Option<NaiveDate>,
    pub sport_kind: String,
    pub summary: String,
    pub has_protocol: bool,
    pub href: String,
    pub cover_url: Option<String>,
    pub participant_count: Option<i64>,
    pub registration_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CalendarQuery {
    pub period: Option<String>,
    pub kind: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct PhotoRow {
    id: i64,
    upcoming_id: i64,
    is_cover: bool,
}

#[derive(Debug, sqlx::FromRow)]
struct UpcomingCalRow {
    id: i64,
    slug: String,
    title: String,
    competition_date: Option<NaiveDate>,
    sport_kind: String,
    summary: String,
    event_slug: Option<String>,
    participant_count: Option<i64>,
    cover_id: Option<i64>,
    registration_url: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct EventCalRow {
    slug: String,
    title: String,
    competition_date: Option<NaiveDate>,
    sport_kind: String,
    participant_count: i64,
}

fn photo_public(row: &PhotoRow) -> StartPhotoPublic {
    StartPhotoPublic {
        id: row.id,
        cover: row.is_cover,
        w640: photo_url(row.upcoming_id, row.id, 640),
        w1280: photo_url(row.upcoming_id, row.id, 1280),
        w1920: photo_url(row.upcoming_id, row.id, 1920),
    }
}

pub fn photo_url(upcoming_id: i64, photo_id: i64, edge: u32) -> String {
    format!("/media/starts/{upcoming_id}/{photo_id}-{edge}.jpg")
}

fn variant_path(dir: &std::path::Path, photo_id: i64, edge: u32, ext: &str) -> PathBuf {
    dir.join(format!("{photo_id}-{edge}.{ext}"))
}

/// Старые загрузки лежат как lossless WebP и весят как оригинал.
/// Один раз пишем JPEG-копии, которые отдаёт сайт.
pub fn recompress_existing_photos(media_dir: &std::path::Path) -> usize {
    let root = media_dir.join("starts");
    let Ok(dirs) = std::fs::read_dir(&root) else {
        return 0;
    };
    let mut converted = 0usize;
    for entry in dirs.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Ok(files) = std::fs::read_dir(&path) else {
            continue;
        };
        let mut ids = std::collections::BTreeSet::new();
        for file in files.flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let Some((id, rest)) = name.split_once('-') else {
                continue;
            };
            if !rest.ends_with(".webp") && !rest.ends_with(".jpg") {
                continue;
            }
            if let Ok(id) = id.parse::<i64>() {
                ids.insert(id);
            }
        }
        for id in ids {
            if ensure_jpeg_variants(&path, id) {
                converted += 1;
            }
        }
    }
    converted
}

fn ensure_jpeg_variants(dir: &std::path::Path, photo_id: i64) -> bool {
    if EDGES
        .iter()
        .all(|edge| variant_path(dir, photo_id, *edge, "jpg").is_file())
    {
        return false;
    }
    let source = EDGES.iter().rev().find_map(|edge| {
        let webp = variant_path(dir, photo_id, *edge, "webp");
        if webp.is_file() {
            return Some(webp);
        }
        let jpg = variant_path(dir, photo_id, *edge, "jpg");
        jpg.is_file().then_some(jpg)
    });
    let Some(source) = source else {
        return false;
    };
    let Ok(img) = image::open(&source) else {
        return false;
    };
    write_variants_in(dir, photo_id, &img).is_ok()
}

fn photo_dir(media_dir: &std::path::Path, upcoming_id: i64) -> PathBuf {
    media_dir.join("starts").join(upcoming_id.to_string())
}

pub async fn list_photos(pool: &PgPool, upcoming_id: i64) -> Result<Vec<StartPhotoPublic>, (StatusCode, String)> {
    let rows = sqlx::query_as::<_, PhotoRow>(
        r#"
        SELECT id, upcoming_id, is_cover
        FROM start_photos
        WHERE upcoming_id = $1
        ORDER BY is_cover DESC, id ASC
        "#,
    )
    .bind(upcoming_id)
    .fetch_all(pool)
    .await
    .map_err(internal)?;
    Ok(rows.iter().map(photo_public).collect())
}

pub async fn photos_for_event_slug(
    pool: &PgPool,
    event_slug: &str,
) -> Result<Vec<StartPhotoPublic>, sqlx::Error> {
    let upcoming_id: Option<i64> = sqlx::query_scalar(
        r#"
        SELECT u.id
        FROM upcoming_events u
        JOIN events e ON e.id = u.published_event_id
        WHERE e.slug = $1
        ORDER BY u.id DESC
        LIMIT 1
        "#,
    )
    .bind(event_slug)
    .fetch_optional(pool)
    .await?;
    let Some(upcoming_id) = upcoming_id else {
        return Ok(Vec::new());
    };
    let rows = sqlx::query_as::<_, PhotoRow>(
        r#"
        SELECT id, upcoming_id, is_cover
        FROM start_photos
        WHERE upcoming_id = $1
        ORDER BY is_cover DESC, id ASC
        "#,
    )
    .bind(upcoming_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(photo_public).collect())
}

pub async fn list_calendar(
    State(state): State<Arc<AppState>>,
    Query(query): Query<CalendarQuery>,
) -> Result<Json<Vec<CalendarItem>>, (StatusCode, String)> {
    let period = query.period.as_deref().unwrap_or("upcoming");
    if !matches!(period, "upcoming" | "month" | "past" | "all") {
        return Err((
            StatusCode::BAD_REQUEST,
            "period: upcoming, month, past или all".into(),
        ));
    }
    let kind = sport_kind_filter(query.kind.as_deref());
    let from = parse_date_param(query.from.as_deref(), "from")?;
    let to = parse_date_param(query.to.as_deref(), "to")?;
    let today = Utc::now().date_naive();

    let upcoming = sqlx::query_as::<_, UpcomingCalRow>(
        r#"
        SELECT
            u.id,
            u.slug,
            u.title,
            u.competition_date,
            u.sport_kind,
            u.summary,
            e.slug AS event_slug,
            CASE
                WHEN e.id IS NULL THEN NULL
                ELSE (SELECT COUNT(*) FROM participants p WHERE p.event_id = e.id)
            END AS participant_count,
            (
                SELECT sp.id
                FROM start_photos sp
                WHERE sp.upcoming_id = u.id AND sp.is_cover
                LIMIT 1
            ) AS cover_id,
            NULLIF(btrim(u.bulletin->>'registration_url'), '') AS registration_url
        FROM upcoming_events u
        LEFT JOIN events e ON e.id = u.published_event_id AND e.status = 'published'
        WHERE (
                u.status = 'announced'
                OR (u.status = 'completed' AND e.id IS NOT NULL)
              )
          AND ($1::text IS NULL OR u.sport_kind = $1)
        "#,
    )
    .bind(&kind)
    .fetch_all(&state.pool)
    .await
    .map_err(internal)?;

    let orphans = sqlx::query_as::<_, EventCalRow>(
        r#"
        SELECT
            e.slug,
            e.title,
            e.competition_date,
            e.sport_kind,
            (SELECT COUNT(*) FROM participants p WHERE p.event_id = e.id) AS participant_count
        FROM events e
        WHERE e.status = 'published'
          AND ($1::text IS NULL OR e.sport_kind = $1)
          AND NOT EXISTS (
              SELECT 1 FROM upcoming_events u WHERE u.published_event_id = e.id
          )
        "#,
    )
    .bind(&kind)
    .fetch_all(&state.pool)
    .await
    .map_err(internal)?;

    let mut items = Vec::new();
    for row in upcoming {
        let has_protocol = row.event_slug.is_some();
        if !visible(period, row.competition_date, has_protocol, today, from, to) {
            continue;
        }
        let href = match row.event_slug.as_deref() {
            Some(slug) => format!("/events/{slug}"),
            None => format!("/calendar/{}", row.slug),
        };
        items.push(CalendarItem {
            slug: row.slug,
            title: row.title,
            competition_date: row.competition_date,
            sport_kind: row.sport_kind,
            summary: row.summary,
            has_protocol,
            href,
            cover_url: row.cover_id.map(|id| photo_url(row.id, id, 640)),
            participant_count: row.participant_count,
            registration_url: public_registration_url(row.registration_url),
        });
    }
    for row in orphans {
        if !visible(period, row.competition_date, true, today, from, to) {
            continue;
        }
        items.push(CalendarItem {
            slug: row.slug.clone(),
            title: row.title,
            competition_date: row.competition_date,
            sport_kind: row.sport_kind,
            summary: String::new(),
            has_protocol: true,
            href: format!("/events/{}", row.slug),
            cover_url: None,
            participant_count: Some(row.participant_count),
            registration_url: None,
        });
    }
    items.sort_by(|a, b| {
        let ad = a.competition_date;
        let bd = b.competition_date;
        match (ad, bd) {
            (Some(a), Some(b)) => {
                if period == "past" {
                    b.cmp(&a)
                } else {
                    a.cmp(&b)
                }
            }
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.title.cmp(&b.title),
        }
    });
    Ok(Json(items))
}

fn public_registration_url(raw: Option<String>) -> Option<String> {
    let url = raw.unwrap_or_default();
    let url = url.trim();
    if url.starts_with("https://") || url.starts_with("http://") {
        Some(url.to_string())
    } else {
        None
    }
}

fn visible(
    period: &str,
    date: Option<NaiveDate>,
    has_protocol: bool,
    today: NaiveDate,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
) -> bool {
    let in_period = match period {
        "upcoming" => !has_protocol && date.map(|d| d >= today).unwrap_or(true),
        "past" => date.map(|d| d < today).unwrap_or(false),
        "month" => date.map(|d| d.year() == today.year() && d.month() == today.month()).unwrap_or(false),
        _ => true,
    };
    if !in_period {
        return false;
    }
    if let Some(from) = from {
        if date.map(|d| d < from).unwrap_or(true) {
            return false;
        }
    }
    if let Some(to) = to {
        if date.map(|d| d > to).unwrap_or(true) {
            return false;
        }
    }
    true
}

pub async fn upload_photo(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<i64>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<Vec<StartPhotoPublic>>, (StatusCode, String)> {
    check_origin(&headers, &state.allowed_origins)?;
    let organizer_id = require_organizer_perm(&state.pool, user.id, "events.announce").await?;
    ensure_upcoming(&state.pool, organizer_id, id).await?;

    let mut data: Option<Bytes> = None;
    while let Some(field) = multipart.next_field().await.map_err(|err| {
        (
            StatusCode::BAD_REQUEST,
            format!("Не удалось прочитать файл: {err}"),
        )
    })? {
        if field.name() != Some("file") {
            continue;
        }
        data = Some(field.bytes().await.map_err(|err| {
            (
                StatusCode::BAD_REQUEST,
                format!("Не удалось прочитать файл: {err}"),
            )
        })?);
        break;
    }
    let data = data.ok_or((StatusCode::BAD_REQUEST, "Нужен файл file".into()))?;
    if data.len() > MAX_BYTES {
        return Err((StatusCode::BAD_REQUEST, "Файл больше 20 МБ".into()));
    }
    let img = ImageReader::new(Cursor::new(data.as_ref()))
        .with_guessed_format()
        .map_err(|_| (StatusCode::BAD_REQUEST, "Нужно изображение JPEG, PNG или WebP".into()))?
        .decode()
        .map_err(|_| (StatusCode::BAD_REQUEST, "Нужно изображение JPEG, PNG или WebP".into()))?;
    if img.width() == 0 || img.height() == 0 {
        return Err((StatusCode::BAD_REQUEST, "Пустое изображение".into()));
    }

    let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM start_photos WHERE upcoming_id = $1")
        .bind(id)
        .fetch_one(&state.pool)
        .await
        .map_err(internal)?;
    let photo_id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO start_photos (upcoming_id, is_cover)
        VALUES ($1, $2)
        RETURNING id
        "#,
    )
    .bind(id)
    .bind(existing == 0)
    .fetch_one(&state.pool)
    .await
    .map_err(internal)?;

    if let Err(err) = write_variants(&state.media_dir, id, photo_id, &img) {
        let _ = sqlx::query("DELETE FROM start_photos WHERE id = $1")
            .bind(photo_id)
            .execute(&state.pool)
            .await;
        return Err(err);
    }
    list_photos(&state.pool, id).await.map(Json)
}

pub async fn list_admin_photos(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<Vec<StartPhotoPublic>>, (StatusCode, String)> {
    let organizer_id = require_organizer_perm(&state.pool, user.id, "events.announce").await?;
    ensure_upcoming(&state.pool, organizer_id, id).await?;
    list_photos(&state.pool, id).await.map(Json)
}

pub async fn set_cover(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path((id, photo_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Json<Vec<StartPhotoPublic>>, (StatusCode, String)> {
    check_origin(&headers, &state.allowed_origins)?;
    let organizer_id = require_organizer_perm(&state.pool, user.id, "events.announce").await?;
    ensure_upcoming(&state.pool, organizer_id, id).await?;
    let mut tx = state.pool.begin().await.map_err(internal)?;
    sqlx::query("UPDATE start_photos SET is_cover = FALSE WHERE upcoming_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    let updated = sqlx::query("UPDATE start_photos SET is_cover = TRUE WHERE id = $1 AND upcoming_id = $2")
        .bind(photo_id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
    if updated == 0 {
        return Err((StatusCode::NOT_FOUND, "Фотография не найдена".into()));
    }
    tx.commit().await.map_err(internal)?;
    list_photos(&state.pool, id).await.map(Json)
}

pub async fn delete_photo(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path((id, photo_id)): Path<(i64, i64)>,
    headers: HeaderMap,
) -> Result<Json<Vec<StartPhotoPublic>>, (StatusCode, String)> {
    check_origin(&headers, &state.allowed_origins)?;
    let organizer_id = require_organizer_perm(&state.pool, user.id, "events.announce").await?;
    ensure_upcoming(&state.pool, organizer_id, id).await?;
    let was_cover: Option<bool> = sqlx::query_scalar(
        "DELETE FROM start_photos WHERE id = $1 AND upcoming_id = $2 RETURNING is_cover",
    )
    .bind(photo_id)
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?;
    if was_cover.is_none() {
        return Err((StatusCode::NOT_FOUND, "Фотография не найдена".into()));
    }
    let dir = photo_dir(&state.media_dir, id);
    for edge in EDGES {
        let _ = std::fs::remove_file(variant_path(&dir, photo_id, edge, "jpg"));
        let _ = std::fs::remove_file(variant_path(&dir, photo_id, edge, "webp"));
    }
    if was_cover == Some(true) {
        let _ = sqlx::query(
            r#"
            UPDATE start_photos SET is_cover = TRUE
            WHERE id = (
                SELECT id FROM start_photos WHERE upcoming_id = $1 ORDER BY id ASC LIMIT 1
            )
            "#,
        )
        .bind(id)
        .execute(&state.pool)
        .await;
    }
    list_photos(&state.pool, id).await.map(Json)
}

async fn ensure_upcoming(pool: &PgPool, organizer_id: i64, id: i64) -> Result<(), (StatusCode, String)> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM upcoming_events WHERE id = $1 AND organizer_id = $2",
    )
    .bind(id)
    .bind(organizer_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;
    found
        .map(|_| ())
        .ok_or((StatusCode::NOT_FOUND, "Старт не найден".into()))
}

fn write_variants(
    media_dir: &std::path::Path,
    upcoming_id: i64,
    photo_id: i64,
    img: &DynamicImage,
) -> Result<(), (StatusCode, String)> {
    let dir = photo_dir(media_dir, upcoming_id);
    std::fs::create_dir_all(&dir).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Не удалось сохранить файл".into(),
        )
    })?;
    write_variants_in(&dir, photo_id, img)
}

fn write_variants_in(
    dir: &std::path::Path,
    photo_id: i64,
    img: &DynamicImage,
) -> Result<(), (StatusCode, String)> {
    for edge in EDGES {
        let (width, height) = img.dimensions();
        let scaled = if width.max(height) > edge {
            img.resize(edge, edge, image::imageops::FilterType::Lanczos3)
        } else {
            img.clone()
        };
        let rgb = scaled.to_rgb8();
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
            .encode(rgb.as_raw(), rgb.width(), rgb.height(), ExtendedColorType::Rgb8)
            .map_err(|_| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Не удалось сохранить файл".into(),
                )
            })?;
        std::fs::write(variant_path(dir, photo_id, edge, "jpg"), bytes).map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Не удалось сохранить файл".into(),
            )
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::visible;
    use chrono::NaiveDate;

    fn d(value: &str) -> NaiveDate {
        NaiveDate::parse_from_str(value, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn past_includes_protocol_and_skips_future() {
        let today = d("2026-12-04");
        assert!(visible("past", Some(d("2026-11-01")), true, today, None, None));
        assert!(visible("past", Some(d("2026-11-01")), false, today, None, None));
        assert!(!visible("past", Some(d("2026-12-20")), true, today, None, None));
        assert!(!visible("past", None, false, today, None, None));
    }

    #[test]
    fn upcoming_hides_protocol() {
        let today = d("2026-12-04");
        assert!(visible("upcoming", Some(d("2026-12-07")), false, today, None, None));
        assert!(!visible("upcoming", Some(d("2026-12-07")), true, today, None, None));
        assert!(!visible("upcoming", Some(d("2026-11-01")), false, today, None, None));
        assert!(visible("upcoming", None, false, today, None, None));
    }
}
