mod admin;
mod auth;
mod bulletin;
mod field;
mod help;
mod mail;
mod map_image;
mod models;
mod password;
mod publish;
mod rbac;
mod seo;
mod start_photos;
mod userctl;
mod users;

use std::convert::Infallible;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path as FsPath, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context as TaskContext, Poll};
use std::time::Duration;

use anyhow::Context;
use clap::{Parser, Subcommand};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_core::Stream;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tokio::sync::broadcast;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;

use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;
use crate::models::{
    AwardGroupPublic, EventDetail, EventListItem, EventListPage, EventRow, ParticipantPublic,
    ResultPublic, UpcomingListItem, sort_results_keeping_teams,
};
use crate::map_image::{prepare_web_map, scale_meters_per_pixel, sync_pack_map_geometry};
use crate::publish::{publish_event, publish_live_event, publish_map, PublishPayload};

#[derive(Clone)]
struct LiveTick {
    slug: String,
    revision: i64,
    published: bool,
}

#[derive(Clone)]
pub struct AppState {
    pool: PgPool,
    media_dir: PathBuf,
    /// Каталог с version.json и rogein-chip.apk (только через /api/admin/app/*).
    android_app_dir: PathBuf,
    publish_token: String,
    live_tx: broadcast::Sender<LiveTick>,
    cookie_secure: bool,
    allowed_origins: Vec<String>,
    mail: mail::MailConfig,
}

#[derive(Parser)]
#[command(name = "rogein-site-api", about = "Сайт СК Малахит: API и userctl")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// HTTP API (это же действие, если подкоманду не указать)
    Serve,
    /// Пользователи с терминала сервера, не через сайт
    Userctl {
        #[command(subcommand)]
        command: userctl::UserctlCommand,
    },
}

fn load_env() {
    let _ = dotenvy::dotenv();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let _ = dotenvy::from_path(dir.join(".env"));
        }
    }
}

fn redact_db_url(url: &str) -> String {
    let Some(scheme_at) = url.find("://") else {
        return url.to_string();
    };
    let Some(at) = url[scheme_at + 3..].find('@') else {
        return url.to_string();
    };
    let start = scheme_at + 3;
    let userinfo = &url[start..start + at];
    let user = userinfo.split(':').next().unwrap_or("?");
    format!("{}{user}:***{}", &url[..start], &url[start + at..])
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    load_env();
    match Cli::parse().command {
        Some(Command::Userctl { command }) => {
            let pool = connect_pool().await?;
            userctl::run(command, pool).await
        }
        None | Some(Command::Serve) => serve().await,
    }
}

async fn connect_pool() -> anyhow::Result<PgPool> {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://rogain:rogain@127.0.0.1:5432/rogain".into());
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .with_context(|| {
            format!(
                "connect postgres ({}); на проде запускайте бинарник из каталога с .env сервиса, не cargo run с паролем из .env.example",
                redact_db_url(&database_url)
            )
        })?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("run migrations")?;
    Ok(pool)
}

async fn serve() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "rogein_site_api=info,tower_http=info".into()),
        )
        .init();

    let media_dir = PathBuf::from(
        std::env::var("MEDIA_DIR").unwrap_or_else(|_| "../media".into()),
    );
    let android_app_dir = PathBuf::from(
        std::env::var("ANDROID_APP_DIR").unwrap_or_else(|_| "../android-app".into()),
    );
    let publish_token =
        std::env::var("PUBLISH_TOKEN").unwrap_or_else(|_| "dev-token".into());
    let bind = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:18790".into());

    std::fs::create_dir_all(&media_dir).context("create media dir")?;
    std::fs::create_dir_all(&android_app_dir).context("create android-app dir")?;
    let converted = start_photos::recompress_existing_photos(&media_dir);
    if converted > 0 {
        tracing::info!("start photos recompressed to jpeg: {converted}");
    }

    let pool = connect_pool().await?;
    help::ensure_seed(&pool)
        .await
        .context("seed help articles")?;

    let media_service = ServeDir::new(&media_dir);
    let (live_tx, _) = broadcast::channel(64);
    let state = Arc::new(AppState {
        pool,
        media_dir,
        android_app_dir,
        publish_token,
        live_tx,
        cookie_secure: auth::cookie_secure_from_env(),
        allowed_origins: auth::parse_allowed_origins(),
        mail: mail::MailConfig::from_env(),
    });
    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/change-password", post(auth::change_password))
        .route("/api/auth/forgot-password", post(auth::forgot_password))
        .route("/api/auth/reset/{token}", get(auth::reset_info))
        .route(
            "/api/auth/reset/{token}/accept",
            post(auth::accept_reset),
        )
        .route("/api/auth/invite/{token}", get(users::invite_info))
        .route(
            "/api/auth/invite/{token}/accept",
            post(users::accept_invite),
        )
        .route(
            "/api/admin/users",
            get(users::list_users).post(users::invite_user),
        )
        .route(
            "/api/admin/users/{id}/resend-invite",
            post(users::resend_invite),
        )
        .route(
            "/api/admin/users/{id}/disable",
            post(users::disable_user),
        )
        .route(
            "/api/admin/upcoming",
            get(admin::list_upcoming).post(admin::create_upcoming),
        )
        .route(
            "/api/admin/upcoming/{id}",
            get(admin::get_upcoming)
                .patch(admin::update_upcoming)
                .delete(admin::delete_upcoming),
        )
        .route(
            "/api/admin/upcoming/{id}/bulletin",
            post(admin::init_bulletin),
        )
        .route(
            "/api/admin/upcoming/{id}/bulletin/copy",
            post(admin::copy_bulletin),
        )
        .route(
            "/api/admin/upcoming/{id}/bulletin-image",
            post(admin::upload_bulletin_image),
        )
        .route(
            "/api/admin/upcoming/{id}/photos",
            get(start_photos::list_admin_photos).post(start_photos::upload_photo),
        )
        .route(
            "/api/admin/upcoming/{id}/photos/{photo_id}/cover",
            post(start_photos::set_cover),
        )
        .route(
            "/api/admin/upcoming/{id}/photos/{photo_id}",
            axum::routing::delete(start_photos::delete_photo),
        )
        .route("/api/calendar", get(start_photos::list_calendar))
        .route("/api/sitemap.xml", get(sitemap))
        .route("/api/preview", get(preview_home))
        .route("/api/preview/", get(preview_home))
        .route("/api/preview/{*path}", get(preview_path))
        .route("/api/admin/app/version", get(admin::android_app_version))
        .route("/api/admin/app/download", get(admin::android_app_download))
        .route("/api/admin/publish-setup", get(admin::publish_setup))
        .route("/api/admin/help", get(help::list_articles))
        .route("/api/admin/help/{slug}", get(help::get_article))
        .route("/api/events", get(list_events))
        .route("/api/upcoming", get(list_upcoming))
        .route("/api/upcoming/{slug}", get(bulletin::get_public_upcoming))
        .route("/api/events/{slug}", get(get_event).put(put_event))
        .route("/api/events/{slug}/map", put(put_event_map))
        .route(
            "/api/events/{slug}/participants/{source_id}",
            get(get_participant),
        )
        .route("/api/live/{slug}", get(get_live_event).put(put_live_event))
        .route(
            "/api/live/{slug}/participants/{source_id}",
            get(get_live_participant),
        )
        .route("/api/live/{slug}/stream", get(live_stream))
        .route("/api/field/{slug}/hello", get(field::field_hello))
        .route(
            "/api/field/{slug}/ops",
            get(field::get_field_ops).post(field::post_field_ops),
        )
        .route(
            "/api/field/{slug}/publisher",
            axum::routing::post(field::claim_field_publisher)
                .delete(field::release_field_publisher),
        )
        .route("/api/packs/{slug}", get(get_event_pack).put(put_event_pack))
        .route(
            "/api/packs/{slug}/map",
            get(get_event_pack_map).put(put_event_pack_map),
        )
        .nest_service("/media", media_service)
        .layer(DefaultBodyLimit::max(80 * 1024 * 1024))
        .layer(TraceLayer::new_for_http())
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(state);

    let addr: SocketAddr = bind.parse().context("parse BIND_ADDR")?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("listening on http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "ok": true }))
}

async fn sitemap(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let base = seo::base_url(&headers, &state.mail.public_base_url);
    let entries = seo::load_entries(&state.pool).await.map_err(internal)?;
    let xml = seo::render_sitemap(&base, &entries);
    Ok((
        [
            (header::CONTENT_TYPE, "application/xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        xml,
    )
        .into_response())
}

async fn preview_home(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    render_preview(state, headers, "/").await
}

async fn preview_path(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(path): Path<String>,
) -> Result<Response, (StatusCode, String)> {
    render_preview(state, headers, &format!("/{path}")).await
}

async fn render_preview(
    state: Arc<AppState>,
    headers: HeaderMap,
    path: &str,
) -> Result<Response, (StatusCode, String)> {
    let base = seo::base_url(&headers, &state.mail.public_base_url);
    let card = seo::load_preview(&state.pool, path).await.map_err(internal)?;
    let html = seo::render_preview_html(&base, &card);
    Ok((
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        html,
    )
        .into_response())
}

fn unauthorized() -> (StatusCode, String) {
    (StatusCode::UNAUTHORIZED, "Invalid publish token".into())
}

pub(crate) fn check_token(state: &AppState, headers: &HeaderMap) -> Result<(), (StatusCode, String)> {
    let expected = format!("Bearer {}", state.publish_token);
    let got = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if got == expected {
        Ok(())
    } else {
        Err(unauthorized())
    }
}

#[derive(Debug, Deserialize)]
struct EventListQuery {
    kind: Option<String>,
    from: Option<String>,
    to: Option<String>,
    page: Option<i64>,
    per_page: Option<i64>,
}

pub(crate) fn sport_kind_filter(raw: Option<&str>) -> Option<String> {
    match raw.map(str::trim) {
        Some("orient") => Some("orient".into()),
        Some("rogaine") => Some("rogaine".into()),
        Some("marking") => Some("marking".into()),
        _ => None,
    }
}

pub(crate) fn parse_date_param(
    raw: Option<&str>,
    name: &str,
) -> Result<Option<NaiveDate>, (StatusCode, String)> {
    let Some(value) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map(Some).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            format!("Invalid {name}, expected YYYY-MM-DD"),
        )
    })
}

async fn list_events(
    State(state): State<Arc<AppState>>,
    Query(query): Query<EventListQuery>,
) -> Result<Json<EventListPage>, (StatusCode, String)> {
    let kind = sport_kind_filter(query.kind.as_deref());
    let from = parse_date_param(query.from.as_deref(), "from")?;
    let to = parse_date_param(query.to.as_deref(), "to")?;
    let per_page = query.per_page.unwrap_or(20).clamp(1, 50);
    let page = query.page.unwrap_or(1).max(1);
    let offset = (page - 1) * per_page;

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM events e
        WHERE status = 'published'
          AND ($1::text IS NULL OR sport_kind = $1)
          AND ($2::date IS NULL OR competition_date >= $2)
          AND ($3::date IS NULL OR competition_date <= $3)
        "#,
    )
    .bind(&kind)
    .bind(from)
    .bind(to)
    .fetch_one(&state.pool)
    .await
    .map_err(internal)?;

    let items = sqlx::query_as::<_, EventListItem>(
        r#"
        SELECT
            slug,
            title,
            competition_date,
            status,
            published_at,
            sport_kind,
            (SELECT COUNT(*) FROM participants p WHERE p.event_id = e.id) AS participant_count,
            (
                SELECT '/media/starts/' || u.id || '/' || sp.id || '-640.jpg'
                FROM upcoming_events u
                JOIN start_photos sp ON sp.upcoming_id = u.id AND sp.is_cover
                WHERE u.published_event_id = e.id
                ORDER BY u.id DESC
                LIMIT 1
            ) AS cover_url
        FROM events e
        WHERE status = 'published'
          AND ($1::text IS NULL OR sport_kind = $1)
          AND ($2::date IS NULL OR competition_date >= $2)
          AND ($3::date IS NULL OR competition_date <= $3)
        ORDER BY competition_date DESC NULLS LAST, published_at DESC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(&kind)
    .bind(from)
    .bind(to)
    .bind(per_page)
    .bind(offset)
    .fetch_all(&state.pool)
    .await
    .map_err(internal)?;

    Ok(Json(EventListPage {
        items,
        total,
        page,
        per_page,
    }))
}

async fn list_upcoming(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<UpcomingListItem>>, (StatusCode, String)> {
    let rows = sqlx::query_as::<_, UpcomingListItem>(
        r#"
        SELECT slug, title, competition_date, sport_kind, status, summary
        FROM upcoming_events
        WHERE status = 'announced'
          AND published_event_id IS NULL
        ORDER BY competition_date ASC NULLS LAST, created_at ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal)?;
    Ok(Json(rows))
}

async fn get_event(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> Result<Json<EventDetail>, (StatusCode, String)> {
    let mut event = load_event_detail(&state.pool, &slug, Some("published"))
        .await
        .map_err(internal)?
        .ok_or((StatusCode::NOT_FOUND, "Event not found".into()))?;
    fill_live_map_from_pack(&state.pool, &slug, &mut event)
        .await
        .map_err(internal)?;
    event.photos = start_photos::photos_for_event_slug(&state.pool, &slug)
        .await
        .map_err(internal)?;
    Ok(Json(event))
}

pub(crate) fn normalize_slug(raw: &str) -> Result<String, (StatusCode, String)> {
    let slug = raw.trim().to_lowercase();
    if slug.is_empty() || !slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err((StatusCode::BAD_REQUEST, "Invalid slug".into()));
    }
    Ok(slug)
}

fn live_no_store() -> (header::HeaderName, HeaderValue) {
    (
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, no-cache, must-revalidate"),
    )
}

fn live_published_response(slug: &str, extra_path: &str) -> Response {
    (
        StatusCode::GONE,
        [live_no_store()],
        Json(serde_json::json!({
            "status": "published",
            "redirect": format!("/events/{slug}{extra_path}"),
        })),
    )
        .into_response()
}

async fn event_is_published(pool: &PgPool, slug: &str) -> Result<bool, (StatusCode, String)> {
    let status: Option<String> = sqlx::query_scalar("SELECT status FROM events WHERE slug = $1")
        .bind(slug)
        .fetch_optional(pool)
        .await
        .map_err(internal)?;
    Ok(matches!(status.as_deref(), Some("published")))
}

async fn get_live_event(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> Result<Response, (StatusCode, String)> {
    let slug = normalize_slug(&slug)?;
    if event_is_published(&state.pool, &slug).await? {
        return Ok(live_published_response(&slug, ""));
    }
    let mut event = match load_event_detail(&state.pool, &slug, Some("live"))
        .await
        .map_err(internal)?
    {
        Some(event) => event,
        None => match load_pack_live_placeholder(&state.pool, &slug)
            .await
            .map_err(internal)?
        {
            Some(event) => event,
            None => load_upcoming_live_placeholder(&state.pool, &slug)
                .await
                .map_err(internal)?
                .ok_or((StatusCode::NOT_FOUND, "Live event not found".into()))?,
        },
    };
    fill_live_map_from_pack(&state.pool, &slug, &mut event)
        .await
        .map_err(internal)?;
    Ok((
        [live_no_store()],
        Json(event),
    )
        .into_response())
}

async fn put_live_event(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(mut payload): Json<PublishPayload>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    check_token(&state, &headers)?;
    let slug = normalize_slug(&slug)?;
    align_payload_to_pack_map(&state.pool, &slug, &mut payload)
        .await
        .map_err(internal)?;
    let revision = publish_live_event(&state.pool, &slug, payload)
        .await
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("ALREADY_PUBLISHED") {
                (
                    StatusCode::CONFLICT,
                    "Этот старт уже опубликован, online его не заменит".into(),
                )
            } else {
                (StatusCode::BAD_REQUEST, msg)
            }
        })?;
    let _ = state.live_tx.send(LiveTick {
        slug: slug.clone(),
        revision,
        published: false,
    });
    Ok(Json(serde_json::json!({ "ok": true, "slug": slug, "revision": revision })))
}

struct LiveSse {
    rx: tokio::sync::mpsc::Receiver<Event>,
}

impl Stream for LiveSse {
    type Item = Result<Event, Infallible>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<Option<Self::Item>> {
        self.get_mut().rx.poll_recv(cx).map(|item| item.map(Ok))
    }
}

async fn live_stream(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let slug = normalize_slug(&slug)?;
    let row: Option<(String, i64)> = sqlx::query_as(
        "SELECT status, revision FROM events WHERE slug = $1",
    )
    .bind(&slug)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?;
    let (tx, rx) = tokio::sync::mpsc::channel::<Event>(16);
    match row {
        Some((status, _)) if status == "published" => {
            let _ = tx.try_send(Event::default().event("published").data(slug.clone()));
        }
        Some((_, revision)) => {
            let _ = tx.try_send(Event::default().event("revision").data(revision.to_string()));
        }
        None => {
            let _ = tx.try_send(Event::default().event("revision").data("0"));
        }
    }
    let mut bcast = state.live_tx.subscribe();
    tokio::spawn(async move {
        loop {
            match bcast.recv().await {
                Ok(tick) if tick.slug == slug => {
                    let event = if tick.published {
                        Event::default().event("published").data(tick.slug)
                    } else {
                        Event::default().event("revision").data(tick.revision.to_string())
                    };
                    if tx.send(event).await.is_err() {
                        break;
                    }
                }
                Ok(_) => {}
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
    let stream = LiveSse { rx };
    Ok((
        [
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache, no-store"),
            ),
            (
                HeaderName::from_static("x-accel-buffering"),
                HeaderValue::from_static("no"),
            ),
        ],
        Sse::new(stream).keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("ping"),
        ),
    ))
}

async fn get_participant(
    State(state): State<Arc<AppState>>,
    Path((slug, source_id)): Path<(String, i64)>,
) -> Result<Json<ParticipantPublic>, (StatusCode, String)> {
    let row = load_participant(&state.pool, &slug, source_id, None)
        .await
        .map_err(internal)?
        .ok_or((StatusCode::NOT_FOUND, "Participant not found".into()))?;
    Ok(Json(row))
}

async fn get_live_participant(
    State(state): State<Arc<AppState>>,
    Path((slug, source_id)): Path<(String, i64)>,
) -> Result<Response, (StatusCode, String)> {
    let slug = normalize_slug(&slug)?;
    if event_is_published(&state.pool, &slug).await? {
        return Ok(live_published_response(
            &slug,
            &format!("/p/{source_id}"),
        ));
    }
    let row = load_participant(&state.pool, &slug, source_id, Some("live"))
        .await
        .map_err(internal)?
        .ok_or((StatusCode::NOT_FOUND, "Participant not found".into()))?;
    Ok((
        [live_no_store()],
        Json(row),
    )
        .into_response())
}

async fn put_event(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(payload): Json<PublishPayload>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    check_token(&state, &headers)?;
    let slug = normalize_slug(&slug)?;
    publish_event(&state.pool, &state.media_dir, &slug, payload)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let _ = state.live_tx.send(LiveTick {
        slug: slug.clone(),
        revision: 0,
        published: true,
    });
    Ok(Json(serde_json::json!({ "ok": true, "slug": slug })))
}

fn header_text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok()).map(str::trim)
}

fn parse_optional_i32(raw: Option<&str>) -> Option<i32> {
    raw.filter(|v| !v.is_empty())?.parse().ok()
}

async fn put_event_map(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    check_token(&state, &headers)?;
    let slug = normalize_slug(&slug)?;
    if body.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Map body is empty".into()));
    }
    let file_name = header_text(&headers, "x-map-file-name").unwrap_or("map.bin");
    let mime = header_text(&headers, "content-type")
        .map(|v| v.split(';').next().unwrap_or(v).trim())
        .filter(|v| !v.is_empty() && *v != "application/octet-stream");
    let width = parse_optional_i32(header_text(&headers, "x-map-width"));
    let height = parse_optional_i32(header_text(&headers, "x-map-height"));
    publish_map(
        &state.pool,
        &state.media_dir,
        &slug,
        &body,
        file_name,
        mime,
        width,
        height,
    )
    .await
    .map_err(|e| {
        let msg = e.to_string();
        if msg.contains("not found") {
            (StatusCode::NOT_FOUND, msg)
        } else {
            (StatusCode::BAD_REQUEST, msg)
        }
    })?;
    Ok(Json(serde_json::json!({ "ok": true, "slug": slug })))
}

async fn load_participant(
    pool: &PgPool,
    slug: &str,
    source_id: i64,
    status: Option<&str>,
) -> Result<Option<ParticipantPublic>, sqlx::Error> {
    sqlx::query_as::<_, ParticipantPublic>(
        r#"
        SELECT
            p.id,
            p.source_id,
            p.bib,
            p.chip_physical,
            p.chip_logical,
            p.name,
            p.gender,
            p.birth_date,
            p.age,
            p.team_id,
            p.format_name,
            p.marks,
            p.path,
            p.distance_m,
            p.added_cps,
            p.cp_penalties,
            (
                SELECT r.points_final
                FROM results r
                WHERE r.participant_id = p.id
                ORDER BY r.id
                LIMIT 1
            ) AS points_final,
            (
                SELECT r.elapsed_seconds
                FROM results r
                WHERE r.participant_id = p.id
                ORDER BY r.id
                LIMIT 1
            ) AS elapsed_seconds,
            (
                SELECT r.penalty_minutes
                FROM results r
                WHERE r.participant_id = p.id
                ORDER BY r.id
                LIMIT 1
            ) AS penalty_minutes,
            (
                SELECT r.result_seconds
                FROM results r
                WHERE r.participant_id = p.id
                ORDER BY r.id
                LIMIT 1
            ) AS result_seconds
        FROM participants p
        JOIN events e ON e.id = p.event_id
        WHERE e.slug = $1
          AND p.source_id = $2
          AND ($3::text IS NULL OR e.status = $3)
        "#,
    )
    .bind(slug)
    .bind(source_id)
    .bind(status)
    .fetch_optional(pool)
    .await
}

#[derive(sqlx::FromRow)]
struct EventPackLiveRow {
    title: String,
    sport_kind: String,
    pack_json: serde_json::Value,
    map_file_name: Option<String>,
    map_mime: Option<String>,
    map_width: Option<i32>,
    map_height: Option<i32>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct EventPackMapRow {
    map_file_name: Option<String>,
    map_mime: Option<String>,
    map_width: Option<i32>,
    map_height: Option<i32>,
    pack_json: serde_json::Value,
}

fn pack_json_text<'a>(value: &'a serde_json::Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|key| value.get(*key))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn pack_json_i32(value: &serde_json::Value, keys: &[&str]) -> Option<i32> {
    keys.iter().find_map(|key| value.get(*key)).and_then(|v| {
        v.as_i64()
            .map(|n| n as i32)
            .or_else(|| v.as_str()?.trim().parse().ok())
    })
}

fn pack_positive_i32(value: &serde_json::Value, keys: &[&str]) -> Option<i32> {
    keys.iter().find_map(|key| value.get(*key)).and_then(|v| {
        let n = v
            .as_i64()
            .map(|n| n as f64)
            .or_else(|| v.as_f64())
            .or_else(|| v.as_str()?.trim().parse().ok())?;
        if n.is_finite() && n > 0.0 {
            Some(n.round() as i32)
        } else {
            None
        }
    })
}

fn pack_competition_date(pack: &serde_json::Value) -> Option<NaiveDate> {
    let settings = pack.get("settings")?;
    let raw = pack_json_text(settings, &["competitionDate", "competition_date"])?;
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok()
}

fn json_array_empty(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => true,
        serde_json::Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

fn pack_point_xy(item: &serde_json::Value) -> Option<(f64, f64)> {
    let x = item
        .get("mapX")
        .or_else(|| item.get("map_x"))
        .and_then(|v| v.as_f64())?;
    let y = item
        .get("mapY")
        .or_else(|| item.get("map_y"))
        .and_then(|v| v.as_f64())?;
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

fn pack_map_points_public(pack: &serde_json::Value) -> serde_json::Value {
    let from_points = pack
        .get("mapPoints")
        .or_else(|| pack.get("map_points"))
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let (x, y) = pack_point_xy(item)?;
                    let kind = item
                        .get("kind")
                        .and_then(|v| v.as_str())
                        .unwrap_or("cp")
                        .trim();
                    let kind = if kind.is_empty() { "cp" } else { kind };
                    let cp = item
                        .get("cp")
                        .or_else(|| item.get("cp_number"))
                        .and_then(|v| v.as_i64());
                    let name = item
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    Some(serde_json::json!({
                        "kind": kind,
                        "cp_number": cp,
                        "name": name,
                        "map_x": x,
                        "map_y": y,
                    }))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if !from_points.is_empty() {
        return serde_json::Value::Array(from_points);
    }
    let from_legends = pack
        .get("legends")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let (x, y) = pack_point_xy(item)?;
                    let cp = item
                        .get("cp")
                        .or_else(|| item.get("cp_number"))
                        .and_then(|v| v.as_i64())
                        .filter(|n| *n > 0)?;
                    let name = item
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    Some(serde_json::json!({
                        "kind": "cp",
                        "cp_number": cp,
                        "name": name,
                        "map_x": x,
                        "map_y": y,
                    }))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    serde_json::Value::Array(from_legends)
}

fn apply_pack_map(
    detail: &mut EventDetail,
    slug: &str,
    map_file_name: Option<&str>,
    map_mime: Option<&str>,
    pack: &serde_json::Value,
    file_width: Option<i32>,
    file_height: Option<i32>,
) {
    let had_url = detail.map_url.is_some();
    if detail.map_url.is_none() {
        if let Some(name) = map_file_name.map(str::trim).filter(|s| !s.is_empty()) {
            detail.map_url = Some(format!("/media/packs/{}/{}", slug, safe_pack_map_name(name)));
            if detail.map_mime.as_ref().map(|s| s.trim().is_empty()).unwrap_or(true) {
                detail.map_mime = map_mime
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
            }
        }
    }
    if json_array_empty(&detail.map_points) {
        let points = pack_map_points_public(pack);
        if !json_array_empty(&points) {
            detail.map_points = points;
        }
    }
    let json_width = pack_positive_i32(pack, &["mapWidth", "map_width"]);
    let json_height = pack_positive_i32(pack, &["mapHeight", "map_height"]);
    let json_mpp = pack
        .get("metersPerPixel")
        .or_else(|| pack.get("meters_per_pixel"))
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v > 0.0);
    let file_width = file_width.filter(|v| *v > 0);
    let file_height = file_height.filter(|v| *v > 0);
    let using_pack_image = !had_url && detail.map_url.is_some();
    if using_pack_image {
        let target_width = file_width.or(json_width).or(detail.map_width);
        let target_height = file_height.or(json_height).or(detail.map_height);
        let from_width = detail.map_width.or(json_width);
        let from_mpp = detail.meters_per_pixel.or(json_mpp);
        detail.meters_per_pixel = match (from_mpp, from_width, target_width) {
            (Some(mpp), Some(from), Some(to)) => Some(scale_meters_per_pixel(mpp, from, to)),
            (mpp, _, _) => mpp,
        };
        detail.map_width = target_width;
        detail.map_height = target_height;
    } else {
        if detail.meters_per_pixel.is_none() {
            detail.meters_per_pixel = json_mpp;
        }
        if detail.map_width.is_none() {
            detail.map_width = file_width.or(json_width);
        }
        if detail.map_height.is_none() {
            detail.map_height = file_height.or(json_height);
        }
    }
}

async fn fill_live_map_from_pack(
    pool: &PgPool,
    slug: &str,
    detail: &mut EventDetail,
) -> Result<(), sqlx::Error> {
    if detail.map_url.is_some()
        && !json_array_empty(&detail.map_points)
        && detail.meters_per_pixel.is_some()
        && detail.map_width.is_some()
        && detail.map_height.is_some()
    {
        return Ok(());
    }
    let row = sqlx::query_as::<_, EventPackMapRow>(
        "SELECT map_file_name, map_mime, map_width, map_height, pack_json FROM event_packs WHERE slug = $1",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(());
    };
    apply_pack_map(
        detail,
        slug,
        row.map_file_name.as_deref(),
        row.map_mime.as_deref(),
        &row.pack_json,
        row.map_width,
        row.map_height,
    );
    Ok(())
}

async fn load_upcoming_live_placeholder(
    pool: &PgPool,
    slug: &str,
) -> Result<Option<EventDetail>, sqlx::Error> {
    let row = sqlx::query_as::<_, (String, Option<NaiveDate>, String)>(
        r#"
        SELECT title, competition_date, sport_kind
        FROM upcoming_events
        WHERE slug = $1
          AND status = 'announced'
          AND published_event_id IS NULL
        "#,
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    let Some((title, competition_date, sport_kind)) = row else {
        return Ok(None);
    };
    let title = title.trim().to_string();
    let kind = sport_kind.trim().to_ascii_lowercase();
    Ok(Some(EventDetail {
        slug: slug.to_string(),
        title: if title.is_empty() {
            slug.to_string()
        } else {
            title
        },
        competition_date,
        sport_kind: match kind.as_str() {
            "orient" => "orient".into(),
            "marking" => "marking".into(),
            _ => "rogaine".into(),
        },
        status: "pending".into(),
        published_at: Utc::now(),
        map_url: None,
        map_mime: None,
        map_width: None,
        map_height: None,
        meters_per_pixel: None,
        map_points: serde_json::json!([]),
        start_cp: None,
        finish_cp: None,
        revision: 0,
        award_groups: vec![],
        results: vec![],
        photos: vec![],
    }))
}

async fn load_pack_live_placeholder(
    pool: &PgPool,
    slug: &str,
) -> Result<Option<EventDetail>, sqlx::Error> {
    let row = sqlx::query_as::<_, EventPackLiveRow>(
        "SELECT title, sport_kind, pack_json, map_file_name, map_mime, map_width, map_height, updated_at FROM event_packs WHERE slug = $1",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let pack = &row.pack_json;
    let settings = pack.get("settings").unwrap_or(pack);
    let title = pack_json_text(pack, &["title"])
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let title = row.title.trim();
            if title.is_empty() {
                None
            } else {
                Some(title.to_string())
            }
        })
        .unwrap_or_else(|| slug.to_string());
    let sport_kind = pack_json_text(pack, &["sport"])
        .map(str::to_ascii_lowercase)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let kind = row.sport_kind.trim();
            if kind.is_empty() {
                None
            } else {
                Some(kind.to_ascii_lowercase())
            }
        })
        .unwrap_or_else(|| "rogaine".into());
    let mut detail = EventDetail {
        slug: slug.to_string(),
        title,
        competition_date: pack_competition_date(pack),
        sport_kind,
        status: "pending".into(),
        published_at: row.updated_at,
        map_url: None,
        map_mime: None,
        map_width: None,
        map_height: None,
        meters_per_pixel: None,
        map_points: serde_json::json!([]),
        start_cp: pack_json_i32(settings, &["startCp", "start_cp"]),
        finish_cp: pack_json_i32(settings, &["finishCp", "finish_cp"]),
        revision: 0,
        award_groups: vec![],
        results: vec![],
        photos: vec![],
    };
    apply_pack_map(
        &mut detail,
        slug,
        row.map_file_name.as_deref(),
        row.map_mime.as_deref(),
        pack,
        row.map_width,
        row.map_height,
    );
    Ok(Some(detail))
}

async fn load_event_detail(
    pool: &PgPool,
    slug: &str,
    status: Option<&str>,
) -> Result<Option<EventDetail>, sqlx::Error> {
    let event = sqlx::query_as::<_, EventRow>(
        r#"
        SELECT id, slug, title, competition_date, sport_kind, status, published_at,
               map_file_name, map_mime, map_width, map_height, map_points, meters_per_pixel,
               start_cp, finish_cp, revision
        FROM events
        WHERE slug = $1
          AND ($2::text IS NULL OR status = $2)
        "#,
    )
    .bind(slug)
    .bind(status)
    .fetch_optional(pool)
    .await?;
    let Some(event) = event else {
        return Ok(None);
    };

    let groups = sqlx::query_as::<_, AwardGroupPublic>(
        r#"
        SELECT id, source_id, name, gender_mode, min_age, max_age, sort_order, course_cps,
               COALESCE(course_random_order, '[]'::jsonb) AS course_random_order,
               length_meters, climb_meters, leg_meters
        FROM award_groups
        WHERE event_id = $1
        ORDER BY sort_order ASC, name ASC
        "#,
    )
    .bind(event.id)
    .fetch_all(pool)
    .await?;

    let mut results = sqlx::query_as::<_, ResultPublic>(
        r#"
        SELECT
            r.id,
            r.award_group_id,
            p.id AS participant_id,
            p.source_id AS participant_source_id,
            p.bib,
            p.name,
            p.gender,
            p.age,
            p.team_id,
            p.format_name,
            r.place,
            r.points_raw,
            r.penalty_points,
            r.points_final,
            r.elapsed_seconds,
            r.penalty_minutes,
            r.result_seconds,
            r.status,
            r.diagnostics,
            p.marks
        FROM results r
        JOIN participants p ON p.id = r.participant_id
        WHERE r.event_id = $1
        ORDER BY r.award_group_id, r.place NULLS LAST, r.points_final DESC, r.elapsed_seconds ASC
        "#,
    )
    .bind(event.id)
    .fetch_all(pool)
    .await?;
    sort_results_keeping_teams(&mut results);

    let map_url = event
        .map_file_name
        .as_ref()
        .map(|name| format!("/media/events/{}/{}", event.slug, name));

    Ok(Some(EventDetail {
        slug: event.slug,
        title: event.title,
        competition_date: event.competition_date,
        sport_kind: event.sport_kind,
        status: event.status,
        published_at: event.published_at,
        map_url,
        map_mime: event.map_mime,
        map_width: event.map_width,
        map_height: event.map_height,
        meters_per_pixel: event.meters_per_pixel,
        map_points: event.map_points,
        start_cp: event.start_cp,
        finish_cp: event.finish_cp,
        revision: event.revision,
        award_groups: groups,
        results,
        photos: vec![],
    }))
}

async fn put_event_pack(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(payload): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    check_token(&state, &headers)?;
    let slug = normalize_slug(&slug)?;
    let sport = payload
        .get("sport")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let sport_kind = match sport.as_str() {
        "" | "rogaine" => "rogaine",
        "orient" | "orienteering" => "orient",
        "marking" | "маркировка" | "markirovka" => "marking",
        other => {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("Неизвестный sport пакета: {other}. Ожидается rogaine, orient или marking."),
            ));
        }
    };
    if !payload.is_object() {
        return Err((StatusCode::BAD_REQUEST, "Ожидается JSON-объект пакета".into()));
    }
    let title = payload
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let size: Option<(Option<i32>, Option<i32>)> = sqlx::query_as(
        "SELECT map_width, map_height FROM event_packs WHERE slug = $1",
    )
    .bind(&slug)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?;
    let mut pack = payload;
    if let Some((Some(width), Some(height))) = size {
        if width > 0 && height > 0 {
            sync_pack_map_geometry(&mut pack, width, height);
        }
    }
    sqlx::query(
        r#"
        INSERT INTO event_packs (slug, sport_kind, title, pack_json, updated_at)
        VALUES ($1, $2, $3, $4, now())
        ON CONFLICT (slug) DO UPDATE
        SET sport_kind = EXCLUDED.sport_kind,
            title = EXCLUDED.title,
            pack_json = EXCLUDED.pack_json,
            updated_at = now()
        "#,
    )
    .bind(&slug)
    .bind(sport_kind)
    .bind(title)
    .bind(&pack)
    .execute(&state.pool)
    .await
    .map_err(internal)?;
    Ok(Json(serde_json::json!({ "ok": true, "slug": slug, "sport_kind": sport_kind })))
}

async fn get_event_pack(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    check_token(&state, &headers)?;
    let slug = normalize_slug(&slug)?;
    let pack: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT pack_json FROM event_packs WHERE slug = $1",
    )
    .bind(&slug)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?;
    let pack = pack.ok_or((StatusCode::NOT_FOUND, "Pack not found".into()))?;
    Ok(Json(pack))
}

async fn put_event_pack_map(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    check_token(&state, &headers)?;
    let slug = normalize_slug(&slug)?;
    if body.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Map body is empty".into()));
    }
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM event_packs WHERE slug = $1)")
        .bind(&slug)
        .fetch_one(&state.pool)
        .await
        .map_err(internal)?;
    if !exists {
        return Err((StatusCode::NOT_FOUND, "Pack not found".into()));
    }
    let file_name = header_text(&headers, "x-map-file-name").unwrap_or("map.bin");
    let mime = header_text(&headers, "content-type")
        .map(|v| v.split(';').next().unwrap_or(v).trim())
        .filter(|v| !v.is_empty());
    let prepared = prepare_web_map(&body, file_name, mime);
    let file_name = safe_pack_map_name(&prepared.file_name);
    let dir = pack_map_dir(&state.media_dir, &slug);
    fs::create_dir_all(&dir).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("create pack map dir: {e}"),
        )
    })?;
    let current: Option<(Option<String>, serde_json::Value)> = sqlx::query_as(
        "SELECT map_file_name, pack_json FROM event_packs WHERE slug = $1",
    )
    .bind(&slug)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?;
    let Some((old_name, mut pack_json)) = current else {
        return Err((StatusCode::NOT_FOUND, "Pack not found".into()));
    };
    if prepared.width > 0 && prepared.height > 0 {
        let source_width = pack_positive_i32(&pack_json, &["mapWidth", "map_width"]);
        scale_live_event_map_geometry(
            &state.pool,
            &slug,
            prepared.width,
            prepared.height,
            source_width,
        )
        .await
        .map_err(internal)?;
        sync_pack_map_geometry(&mut pack_json, prepared.width, prepared.height);
    }
    if let Some(old_name) = old_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if old_name != file_name {
            let _ = fs::remove_file(dir.join(safe_pack_map_name(old_name)));
        }
    }
    fs::write(dir.join(&file_name), &prepared.bytes).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("write pack map: {e}"),
        )
    })?;
    sqlx::query(
        r#"
        UPDATE event_packs
        SET map_file_name = $2,
            map_mime = $3,
            map_width = $4,
            map_height = $5,
            pack_json = $6,
            updated_at = now()
        WHERE slug = $1
        "#,
    )
    .bind(&slug)
    .bind(&file_name)
    .bind(&prepared.mime)
    .bind((prepared.width > 0).then_some(prepared.width))
    .bind((prepared.height > 0).then_some(prepared.height))
    .bind(&pack_json)
    .execute(&state.pool)
    .await
    .map_err(internal)?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "slug": slug,
        "map_width": prepared.width,
        "map_height": prepared.height
    })))
}

async fn scale_live_event_map_geometry(
    pool: &PgPool,
    slug: &str,
    published_width: i32,
    published_height: i32,
    source_width: Option<i32>,
) -> Result<(), sqlx::Error> {
    if published_width <= 0 || published_height <= 0 {
        return Ok(());
    }
    sqlx::query(
        r#"
        UPDATE events
        SET meters_per_pixel = CASE
                WHEN meters_per_pixel IS NOT NULL
                     AND COALESCE(NULLIF(map_width, 0), $4) IS NOT NULL
                     AND COALESCE(NULLIF(map_width, 0), $4) > 0
                THEN meters_per_pixel * (
                    COALESCE(NULLIF(map_width, 0), $4)::double precision
                    / $2::double precision
                )
                ELSE meters_per_pixel
            END,
            map_width = $2,
            map_height = $3
        WHERE slug = $1
          AND status = 'live'
          AND COALESCE(NULLIF(map_width, 0), $4) > 0
        "#,
    )
    .bind(slug)
    .bind(published_width)
    .bind(published_height)
    .bind(source_width)
    .execute(pool)
    .await?;
    Ok(())
}

async fn get_event_pack_map(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    check_token(&state, &headers)?;
    let slug = normalize_slug(&slug)?;
    let row: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT map_file_name, map_mime FROM event_packs WHERE slug = $1",
    )
    .bind(&slug)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?;
    let Some((file_name, mime)) = row else {
        return Err((StatusCode::NOT_FOUND, "Pack not found".into()));
    };
    let file_name = file_name.filter(|v| !v.trim().is_empty()).ok_or((
        StatusCode::NOT_FOUND,
        "Pack map not found".into(),
    ))?;
    let path = pack_map_dir(&state.media_dir, &slug).join(safe_pack_map_name(&file_name));
    let bytes = fs::read(&path).map_err(|_| (StatusCode::NOT_FOUND, "Pack map not found".into()))?;
    let mime = mime
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "application/octet-stream".into());
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_str(&mime)
                    .unwrap_or(HeaderValue::from_static("application/octet-stream")),
            ),
            (
                HeaderName::from_static("x-map-file-name"),
                HeaderValue::from_str(&file_name)
                    .unwrap_or(HeaderValue::from_static("map.bin")),
            ),
        ],
        bytes,
    ))
}

async fn align_payload_to_pack_map(
    pool: &PgPool,
    slug: &str,
    payload: &mut PublishPayload,
) -> Result<(), sqlx::Error> {
    let size: Option<(Option<i32>, Option<i32>)> = sqlx::query_as(
        "SELECT map_width, map_height FROM event_packs WHERE slug = $1",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    let Some((Some(width), Some(height))) = size else {
        return Ok(());
    };
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    if let Some(from_width) = payload.map_width.filter(|v| *v > 0) {
        if let Some(mpp) = payload.meters_per_pixel {
            payload.meters_per_pixel = Some(scale_meters_per_pixel(mpp, from_width, width));
        }
    }
    payload.map_width = Some(width);
    payload.map_height = Some(height);
    Ok(())
}

fn pack_map_dir(media_dir: &FsPath, slug: &str) -> PathBuf {
    media_dir.join("packs").join(slug)
}

fn safe_pack_map_name(raw: &str) -> String {
    let name = FsPath::new(raw)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("map.bin");
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .collect();
    if cleaned.is_empty() {
        "map.bin".into()
    } else {
        cleaned
    }
}

pub(crate) fn internal(err: sqlx::Error) -> (StatusCode, String) {
    tracing::error!(?err, "database error");
    (StatusCode::INTERNAL_SERVER_ERROR, "Database error".into())
}
