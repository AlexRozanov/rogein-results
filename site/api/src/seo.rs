use axum::http::{header, HeaderMap};
use chrono::NaiveDate;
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
                SitemapEntry { path: "/".into(), lastmod: None },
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
}
