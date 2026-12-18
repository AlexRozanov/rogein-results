use axum::http::{header, HeaderMap};
use chrono::{Datelike, NaiveDate};
use sqlx::PgPool;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SitemapEntry {
    pub path: String,
    pub lastmod: Option<NaiveDate>,
}

pub fn base_url(headers: &HeaderMap, fallback: &str) -> String {
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    let host_name = host.split(':').next().unwrap_or("");
    if host_name.eq_ignore_ascii_case("malahit-sprint.ru") {
        return "https://malahit-sprint.ru".to_string();
    }
    fallback.trim().trim_end_matches('/').to_string()
}

pub async fn load_entries(pool: &PgPool) -> Result<Vec<SitemapEntry>, sqlx::Error> {
    let mut entries = vec![
        SitemapEntry { path: "/".into(), lastmod: None },
        SitemapEntry { path: "/calendar".into(), lastmod: None },
        SitemapEntry { path: "/results".into(), lastmod: None },
        SitemapEntry { path: "/privacy".into(), lastmod: None },
        SitemapEntry { path: "/terms".into(), lastmod: None },
    ];

    let starts = sqlx::query_as::<_, (String, Option<NaiveDate>)>(
        r#"
        SELECT slug, competition_date
        FROM upcoming_events
        WHERE status = 'announced'
          AND published_event_id IS NULL
        ORDER BY competition_date NULLS LAST, slug
        "#,
    )
    .fetch_all(pool)
    .await?;
    for (slug, lastmod) in starts {
        let Some(segment) = encode_segment(&slug) else {
            continue;
        };
        entries.push(SitemapEntry {
            path: format!("/calendar/{segment}"),
            lastmod,
        });
    }

    let events = sqlx::query_as::<_, (String, Option<NaiveDate>)>(
        r#"
        SELECT slug, COALESCE(competition_date, published_at::date)
        FROM events
        WHERE status = 'published'
        ORDER BY competition_date DESC NULLS LAST, slug
        "#,
    )
    .fetch_all(pool)
    .await?;
    for (slug, lastmod) in events {
        let Some(segment) = encode_segment(&slug) else {
            continue;
        };
        entries.push(SitemapEntry {
            path: format!("/events/{segment}"),
            lastmod,
        });
    }
    Ok(entries)
}

pub fn render_sitemap(base: &str, entries: &[SitemapEntry]) -> String {
    let base = base.trim().trim_end_matches('/');
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for entry in entries {
        if !entry.path.starts_with('/') || entry.path.starts_with("//") {
            continue;
        }
        out.push_str("  <url><loc>");
        out.push_str(&xml_escape(&format!("{base}{}", entry.path)));
        out.push_str("</loc>");
        if let Some(date) = entry.lastmod {
            out.push_str("<lastmod>");
            out.push_str(&date.format("%Y-%m-%d").to_string());
            out.push_str("</lastmod>");
        }
        out.push_str("</url>\n");
    }
    out.push_str("</urlset>\n");
    out
}

fn encode_segment(slug: &str) -> Option<String> {
    if slug.is_empty() || slug.contains('/') || slug.contains('\\') || slug.contains("..") {
        return None;
    }
    let mut out = String::new();
    for byte in slug.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    Some(out)
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const MONTHS_RU: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

const DESCRIPTION_LIMIT: usize = 180;
const LOGO_PATH: &str = "/logo-malachit.png";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewCard {
    pub path: String,
    pub title: String,
    pub description: String,
    pub image_path: String,
}

pub fn normalize_preview_path(raw: &str) -> String {
    let no_query = raw.split(['?', '#']).next().unwrap_or("/");
    let decoded = percent_decode(no_query);
    let with_slash = if decoded.starts_with('/') {
        decoded
    } else {
        format!("/{decoded}")
    };
    let path = if with_slash.len() > 1 {
        with_slash.trim_end_matches('/').to_string()
    } else {
        "/".to_string()
    };
    if path.contains('\\') || path.split('/').any(|part| part == "..") {
        return "/".to_string();
    }
    path
}

pub async fn load_preview(pool: &PgPool, path: &str) -> Result<PreviewCard, sqlx::Error> {
    let path = normalize_preview_path(path);
    if let Some(card) = static_preview(&path) {
        return Ok(card);
    }
    if let Some(slug) = path.strip_prefix("/calendar/") {
        if !slug.contains('/') {
            if let Some(card) = load_start(pool, slug).await? {
                return Ok(card);
            }
        }
    }
    if let Some(slug) = path.strip_prefix("/events/") {
        if !slug.contains('/') {
            if let Some(card) = load_event(pool, slug, &format!("/events/{slug}"), false).await? {
                return Ok(card);
            }
        }
    }
    if let Some(slug) = path.strip_prefix("/live/") {
        if !slug.contains('/') {
            if let Some(card) = load_event(pool, slug, &format!("/live/{slug}"), true).await? {
                return Ok(card);
            }
        }
    }
    Ok(missing_preview(&path))
}

pub fn render_preview_html(base: &str, card: &PreviewCard) -> String {
    let base = base.trim().trim_end_matches('/');
    let page = format!("{base}{}", card.path);
    let image = if card.image_path.starts_with("http://") || card.image_path.starts_with("https://")
    {
        card.image_path.clone()
    } else {
        format!("{base}{}", card.image_path)
    };
    format!(
        r#"<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8">
<title>{title}</title>
<meta name="description" content="{description}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="СК Малахит">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{description}">
<meta property="og:url" content="{page}">
<meta property="og:image" content="{image}">
</head>
<body>
<p>{title}</p>
<p>{description}</p>
<img src="{image}" alt="">
</body>
</html>
"#,
        title = xml_escape(&card.title),
        description = xml_escape(&card.description),
        page = xml_escape(&page),
        image = xml_escape(&image),
    )
}

fn static_preview(path: &str) -> Option<PreviewCard> {
    let (title, description) = match path {
        "/" => (
            "СК Малахит — рогейны и ориентирование",
            "Календарь рогейнов и тренировочных стартов по спортивному ориентированию клуба «Малахит». Ближайший старт, запись и протоколы результатов.",
        ),
        "/calendar" => (
            "Календарь — СК Малахит",
            "Календарь стартов СК Малахит: предстоящие и прошедшие рогейны и тренировки по ориентированию, запись и ссылки на протоколы.",
        ),
        "/results" | "/events" => (
            "Результаты — СК Малахит",
            "Протоколы результатов рогейнов и стартов по ориентированию клуба «Малахит».",
        ),
        "/privacy" => (
            "Политика обработки персональных данных — СК Малахит",
            "Политика обработки персональных данных сайта спортивного клуба «Малахит».",
        ),
        "/terms" => (
            "Пользовательское соглашение — СК Малахит",
            "Пользовательское соглашение сайта спортивного клуба «Малахит».",
        ),
        "/soon/rogaine" => (
            "Рогейн — СК Малахит",
            "Раздел «Рогейн» сайта СК Малахит ещё готовится.",
        ),
        "/soon/orient" => (
            "Ориентирование — СК Малахит",
            "Раздел «Ориентирование» сайта СК Малахит ещё готовится.",
        ),
        "/soon/club" => (
            "Клуб — СК Малахит",
            "Раздел «Клуб» сайта СК Малахит ещё готовится.",
        ),
        _ => return None,
    };
    Some(card(path, title, description, LOGO_PATH))
}

fn missing_preview(path: &str) -> PreviewCard {
    card(
        path,
        "СК Малахит",
        "Страница спортивного клуба «Малахит».",
        LOGO_PATH,
    )
}

async fn load_start(pool: &PgPool, slug: &str) -> Result<Option<PreviewCard>, sqlx::Error> {
    let row = sqlx::query_as::<
        _,
        (
            i64,
            String,
            Option<NaiveDate>,
            String,
            String,
            String,
            String,
            Option<i64>,
        ),
    >(
        r#"
        SELECT
            u.id,
            u.title,
            u.competition_date,
            u.sport_kind,
            u.summary,
            COALESCE(u.bulletin->>'district', ''),
            COALESCE(u.bulletin->>'venue', ''),
            (
                SELECT sp.id
                FROM start_photos sp
                WHERE sp.upcoming_id = u.id AND sp.is_cover
                LIMIT 1
            )
        FROM upcoming_events u
        WHERE u.slug = $1
          AND u.status = 'announced'
          AND u.published_event_id IS NULL
        "#,
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    let Some((id, title, date, kind, summary, district, venue, cover_id)) = row else {
        return Ok(None);
    };
    let path = format!("/calendar/{slug}");
    let image = match cover_id {
        Some(photo_id) => format!("/media/starts/{id}/{photo_id}-1280.jpg"),
        None => LOGO_PATH.to_string(),
    };
    Ok(Some(card(
        &path,
        &branded(&event_head(&title, date, Some(&kind))),
        &start_description(&title, &summary, date, &district, &venue, Some(&kind)),
        &image,
    )))
}

async fn load_event(
    pool: &PgPool,
    slug: &str,
    path: &str,
    include_live: bool,
) -> Result<Option<PreviewCard>, sqlx::Error> {
    let row = sqlx::query_as::<_, (String, Option<NaiveDate>, String, i64, Option<String>)>(
        r#"
        SELECT
            e.title,
            e.competition_date,
            e.sport_kind,
            (SELECT COUNT(*) FROM participants p WHERE p.event_id = e.id),
            (
                SELECT '/media/starts/' || u.id || '/' || sp.id || '-1280.jpg'
                FROM upcoming_events u
                JOIN start_photos sp ON sp.upcoming_id = u.id AND sp.is_cover
                WHERE u.published_event_id = e.id
                ORDER BY u.id DESC
                LIMIT 1
            )
        FROM events e
        WHERE e.slug = $1
          AND (e.status = 'published' OR ($2 AND e.status = 'live'))
        "#,
    )
    .bind(slug)
    .bind(include_live)
    .fetch_optional(pool)
    .await?;
    let Some((title, date, kind, count, image)) = row else {
        return Ok(None);
    };
    Ok(Some(card(
        path,
        &branded(&event_head(&title, date, Some(&kind))),
        &protocol_description(&title, date, count, Some(&kind)),
        image.as_deref().unwrap_or(LOGO_PATH),
    )))
}

fn card(path: &str, title: &str, description: &str, image_path: &str) -> PreviewCard {
    PreviewCard {
        path: path.to_string(),
        title: title.to_string(),
        description: description.to_string(),
        image_path: image_path.to_string(),
    }
}

fn branded(name: &str) -> String {
    let clean = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        return "СК Малахит".to_string();
    }
    format!("{clean} — СК Малахит")
}

fn event_head(title: &str, date: Option<NaiveDate>, sport_kind: Option<&str>) -> String {
    let name = title.trim();
    let mut parts = vec![name.to_string()];
    if let Some(date) = date.map(format_date_ru) {
        if !contains_text(name, &date) {
            parts.push(date);
        }
    }
    if let Some(kind) = sport_word(sport_kind) {
        if !contains_text(name, kind) {
            parts.push(kind.to_string());
        }
    }
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn start_description(
    title: &str,
    summary: &str,
    date: Option<NaiveDate>,
    district: &str,
    venue: &str,
    sport_kind: Option<&str>,
) -> String {
    let summary = plain_text(summary);
    let summary_empty = summary.is_empty();
    let head = if summary_empty {
        title.trim().to_string()
    } else {
        summary
    };
    let date_text = date.map(format_date_ru).unwrap_or_default();
    let place = [district.trim(), venue.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let mut extra = Vec::new();
    if !date_text.is_empty() && !contains_text(&head, &date_text) {
        extra.push(date_text);
    }
    if !place.is_empty() && !contains_text(&format!("{head} {}", extra.join(" ")), &place) {
        extra.push(place);
    }
    if summary_empty {
        if let Some(kind) = sport_word(sport_kind) {
            if !contains_text(&format!("{head} {}", extra.join(" ")), kind) {
                extra.push(kind.to_string());
            }
        }
    }
    let tail = extra.join(", ");
    let tail_text = if tail.is_empty() {
        String::new()
    } else {
        format!(" {tail}.")
    };
    let room = DESCRIPTION_LIMIT
        .saturating_sub(tail_text.chars().count())
        .max(40);
    let clipped_head = clip_to(&head, room)
        .trim_end_matches(['.', ' ', '…'])
        .to_string();
    clip_to(
        &format!("{clipped_head}{tail_text}").trim(),
        DESCRIPTION_LIMIT,
    )
}

fn protocol_description(
    title: &str,
    date: Option<NaiveDate>,
    participant_count: i64,
    sport_kind: Option<&str>,
) -> String {
    let head = event_head(title, date, sport_kind);
    if participant_count > 0 {
        clip_to(
            &format!("{head}. {}.", participants_phrase(participant_count)),
            DESCRIPTION_LIMIT,
        )
    } else {
        clip_to(&format!("{head}."), DESCRIPTION_LIMIT)
    }
}

fn participants_phrase(count: i64) -> String {
    let value = count.unsigned_abs();
    let mod100 = value % 100;
    let mod10 = value % 10;
    let word = if (11..20).contains(&mod100) {
        "участников"
    } else if mod10 == 1 {
        "участник"
    } else if (2..=4).contains(&mod10) {
        "участника"
    } else {
        "участников"
    };
    format!("{count} {word}")
}

fn sport_word(kind: Option<&str>) -> Option<&'static str> {
    match kind {
        Some("orient") => Some("ориентирование"),
        Some("marking") => Some("маркировка"),
        Some("rogaine") => Some("рогейн"),
        _ => None,
    }
}

fn contains_text(haystack: &str, needle: &str) -> bool {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    haystack.to_lowercase().contains(&needle)
}

fn format_date_ru(date: NaiveDate) -> String {
    let month = MONTHS_RU.get(date.month0() as usize).copied().unwrap_or("");
    format!("{} {month} {}", date.day(), date.year())
}

fn plain_text(value: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in value.chars() {
        if ch == '<' {
            in_tag = true;
            continue;
        }
        if ch == '>' {
            in_tag = false;
            out.push(' ');
            continue;
        }
        if !in_tag {
            out.push(ch);
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn clip_to(text: &str, max: usize) -> String {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= max {
        return clean;
    }
    let cut: String = clean.chars().take(max.saturating_sub(1)).collect();
    let shortened = cut
        .rfind(' ')
        .filter(|index| *index > 40)
        .map(|index| cut[..index].to_string())
        .unwrap_or(cut);
    let shortened = shortened.trim_end_matches(['.', ',', ';', ':', ' ']);
    format!("{shortened}…")
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(
                std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or(""),
                16,
            ) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_host_is_https() {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, "malahit-sprint.ru".parse().unwrap());
        assert_eq!(
            base_url(&headers, "http://127.0.0.1:5174"),
            "https://malahit-sprint.ru"
        );
    }

    #[test]
    fn local_request_uses_configured_address() {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, "127.0.0.1:18790".parse().unwrap());
        assert_eq!(
            base_url(&headers, "http://127.0.0.1:5174/"),
            "http://127.0.0.1:5174"
        );
    }

    #[test]
    fn sitemap_lists_start_and_protocol() {
        let date = NaiveDate::from_ymd_opt(2026, 8, 2).unwrap();
        let xml = render_sitemap(
            "https://malahit-sprint.ru",
            &[
                SitemapEntry {
                    path: "/".into(),
                    lastmod: None,
                },
                SitemapEntry {
                    path: "/calendar/nochnoj-sprint".into(),
                    lastmod: Some(date),
                },
                SitemapEntry {
                    path: "/events/malahitovyj-rogejn".into(),
                    lastmod: Some(date),
                },
            ],
        );
        assert!(xml.contains("<loc>https://malahit-sprint.ru/</loc>"));
        assert!(xml.contains("<loc>https://malahit-sprint.ru/calendar/nochnoj-sprint</loc>"));
        assert!(xml.contains("<lastmod>2026-08-02</lastmod>"));
        assert!(xml.contains("<loc>https://malahit-sprint.ru/events/malahitovyj-rogejn</loc>"));
        assert!(!xml.contains("/admin"));
    }

    #[test]
    fn start_card_matches_the_search_description() {
        let date = NaiveDate::from_ymd_opt(2026, 10, 3).unwrap();
        let description = start_description(
            "Березовая роща",
            "Парковый спринт, старт с 12:00",
            Some(date),
            "САО",
            "парк Березовая роща",
            Some("orient"),
        );
        assert_eq!(
            description,
            "Парковый спринт, старт с 12:00 3 октября 2026, САО, парк Березовая роща."
        );
        assert_eq!(
            branded(&event_head("Березовая роща", Some(date), Some("orient"))),
            "Березовая роща, 3 октября 2026, ориентирование — СК Малахит"
        );
    }

    #[test]
    fn protocol_card_does_not_repeat_the_title() {
        let date = NaiveDate::from_ymd_opt(2026, 8, 2).unwrap();
        assert_eq!(
            protocol_description(
                "Малахитовый рогейн (2 августа 2026 года)",
                Some(date),
                234,
                Some("rogaine"),
            ),
            "Малахитовый рогейн (2 августа 2026 года). 234 участника."
        );
        assert_eq!(participants_phrase(1), "1 участник");
        assert_eq!(participants_phrase(11), "11 участников");
        assert_eq!(participants_phrase(22), "22 участника");
    }

    #[test]
    fn preview_html_escapes_and_uses_an_absolute_image() {
        let html = render_preview_html(
            "https://malahit-sprint.ru",
            &card(
                "/calendar/a&b",
                "Старт <парк>",
                "Описание \"квоты\"",
                "/logo-malachit.png",
            ),
        );
        assert!(html.contains("<title>Старт &lt;парк&gt;</title>"));
        assert!(html.contains("content=\"Описание &quot;квоты&quot;\""));
        assert!(html.contains("https://malahit-sprint.ru/calendar/a&amp;b"));
        assert!(html.contains("https://malahit-sprint.ru/logo-malachit.png"));
        assert!(!html.contains("<script"));
    }
}
