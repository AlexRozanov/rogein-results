use std::io::{Cursor, Read};

use zip::ZipArchive;

/// Стартовый протокол ориентирования и маркировки из xlsx.
/// Номер только из колонки «№». ФИО и дистанция — по заголовкам.
pub fn to_protocol_csv(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() < 4 || &bytes[..2] != b"PK" {
        return Err("Это не файл Excel".into());
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Это не файл Excel".to_string())?;
    let shared = read_zip(&mut archive, "xl/sharedStrings.xml")
        .ok()
        .map(|xml| shared_strings(&xml))
        .unwrap_or_default();
    let sheet_path = first_sheet_path(&mut archive)?;
    let sheet = read_zip(&mut archive, &sheet_path)?;
    let rows = sheet_rows(&sheet, &shared);
    if rows.is_empty() {
        return Err("Файл стартового протокола пуст".into());
    }
    let header = &rows[0];
    let number_col = header
        .iter()
        .position(|h| {
            let n = normalize_header(h);
            n == "№" || n == "n"
        })
        .ok_or_else(|| "В файле нет колонки «№»".to_string())?;
    let name_col = header
        .iter()
        .position(|h| {
            let n = normalize_header(h);
            n == "фамилия имя" || n == "фио"
        })
        .ok_or_else(|| "В файле нет колонки «Фамилия имя»".to_string())?;
    let course_col = header
        .iter()
        .position(|h| normalize_header(h) == "дистанция")
        .ok_or_else(|| "В файле нет колонки «Дистанция»".to_string())?;
    let mut out = String::from("номер;ФИО;дистанция\n");
    let mut count = 0;
    for (index, row) in rows.iter().enumerate().skip(1) {
        let number = row.get(number_col).map(|s| s.trim()).unwrap_or("");
        let name = row.get(name_col).map(|s| s.trim()).unwrap_or("");
        let course = row.get(course_col).map(|s| s.trim()).unwrap_or("");
        if number.is_empty() && name.is_empty() && course.is_empty() {
            continue;
        }
        let id = whole_number(number).ok_or_else(|| {
            format!("Строка {}: некорректный номер «{number}»", index + 1)
        })?;
        if id <= 0 {
            return Err(format!("Строка {}: номер должен быть > 0", index + 1));
        }
        if name.is_empty() {
            return Err(format!("Строка {}: не указано ФИО", index + 1));
        }
        out.push_str(&format!(
            "{id};{};{}\n",
            name.replace(';', " "),
            course.replace(';', " ")
        ));
        count += 1;
    }
    if count == 0 {
        return Err("В файле нет участников".into());
    }
    Ok(out)
}

pub fn looks_like_xlsx(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && &bytes[..2] == b"PK"
}

fn normalize_header(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .replace('ё', "е")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn whole_number(raw: &str) -> Option<i64> {
    let text = raw.trim().replace(',', ".");
    if let Ok(n) = text.parse::<i64>() {
        return Some(n);
    }
    let value = text.parse::<f64>().ok()?;
    if !value.is_finite() {
        return None;
    }
    let as_int = value as i64;
    if as_int as f64 == value {
        Some(as_int)
    } else {
        None
    }
}

fn read_zip(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<String, String> {
    let mut file = archive
        .by_name(name)
        .map_err(|_| format!("В файле нет {name}"))?;
    let mut text = String::new();
    file.read_to_string(&mut text)
        .map_err(|e| format!("Не удалось прочитать {name}: {e}"))?;
    Ok(text)
}

fn first_sheet_path(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Result<String, String> {
    let workbook = read_zip(archive, "xl/workbook.xml")?;
    let rels = read_zip(archive, "xl/_rels/workbook.xml.rels")?;
    let rel_id = attr_after(&workbook, "<sheet ", "r:id")
        .ok_or_else(|| "В файле нет листа".to_string())?;
    let needle = format!("Id=\"{rel_id}\"");
    let rel_at = rels
        .find(&needle)
        .ok_or_else(|| "В файле нет листа".to_string())?;
    let target = attr_after(&rels[rel_at..], "", "Target")
        .or_else(|| attr_before_id(&rels, &rel_id))
        .ok_or_else(|| "В файле нет листа".to_string())?;
    let target = target.trim_start_matches('/');
    if target.starts_with("xl/") {
        Ok(target.to_string())
    } else {
        Ok(format!("xl/{target}"))
    }
}

fn attr_before_id(rels: &str, rel_id: &str) -> Option<String> {
    let id_at = rels.find(&format!("Id=\"{rel_id}\""))?;
    let start = rels[..id_at].rfind("<Relationship")?;
    attr_after(&rels[start..], "<Relationship", "Target")
}

fn attr_after(xml: &str, tag: &str, attr: &str) -> Option<String> {
    let from = if tag.is_empty() {
        0
    } else {
        xml.find(tag)?
    };
    let key = format!("{attr}=\"");
    let at = xml[from..].find(&key)? + from + key.len();
    let end = xml[at..].find('"')? + at;
    Some(xml[at..end].to_string())
}

fn shared_strings(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<si") {
        let after = &rest[start..];
        let Some(end) = after.find("</si>") else { break };
        out.push(collect_t(&after[..end]));
        rest = &after[end + 5..];
    }
    out
}

fn sheet_rows(xml: &str, shared: &[String]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<row") {
        let after = &rest[start..];
        let Some(end) = after.find("</row>") else { break };
        rows.push(row_cells(&after[..end], shared));
        rest = &after[end + 6..];
    }
    rows
}

fn row_cells(row: &str, shared: &[String]) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = row;
    while let Some(start) = rest.find("<c ") {
        let after = &rest[start..];
        let end = after.find("</c>").unwrap_or(after.len());
        let cell = &after[..end];
        let col = cell_col(cell);
        if col >= 0 {
            let col = col as usize;
            if values.len() <= col {
                values.resize(col + 1, String::new());
            }
            values[col] = cell_value(cell, shared);
        }
        rest = if end < after.len() { &after[end + 4..] } else { "" };
    }
    values
}

fn cell_col(cell: &str) -> i32 {
    let Some(r) = attr_after(cell, "<c", "r") else {
        return -1;
    };
    let mut index = 0;
    let mut seen = false;
    for ch in r.chars() {
        if !ch.is_ascii_alphabetic() {
            break;
        }
        seen = true;
        index = index * 26 + (ch.to_ascii_uppercase() as i32 - 'A' as i32 + 1);
    }
    if seen { index - 1 } else { -1 }
}

fn cell_value(cell: &str, shared: &[String]) -> String {
    let kind = attr_after(cell, "<c", "t").unwrap_or_default();
    if kind == "inlineStr" {
        return collect_t(cell);
    }
    let raw = tag_text(cell, "v").unwrap_or_default();
    if kind == "s" {
        let index = raw.parse::<usize>().unwrap_or(usize::MAX);
        return shared.get(index).cloned().unwrap_or_default();
    }
    raw
}

fn collect_t(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<t") {
        let after = &rest[start..];
        let Some(gt) = after.find('>') else { break };
        let body = &after[gt + 1..];
        let Some(end) = body.find("</t>") else { break };
        out.push_str(&decode_xml(&body[..end]));
        rest = &body[end + 4..];
    }
    out
}

fn tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let after = &xml[start..];
    let gt = after.find('>')?;
    let body = &after[gt + 1..];
    let close = format!("</{tag}>");
    let end = body.find(&close)?;
    Some(decode_xml(&body[..end]))
}

fn decode_xml(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    fn sample_workbook(number_header: &str) -> Vec<u8> {
        let strings = [
            number_header,
            "Фамилия имя",
            "Дистанция",
            "чип",
            "Телефон",
            "Email",
            "Иванов Иван",
            "D1",
            "Петрова Анна",
            "D2",
            "a@example.com",
        ];
        let mut shared = String::from(r#"<?xml version="1.0" encoding="UTF-8"?><sst>"#);
        for text in strings {
            shared.push_str(&format!("<si><t>{text}</t></si>"));
        }
        shared.push_str("</sst>");
        let sheet = r#"<?xml version="1.0" encoding="UTF-8"?>
            <worksheet><sheetData>
              <row r="1">
                <c r="A1" t="s"><v>0</v></c>
                <c r="B1" t="s"><v>1</v></c>
                <c r="C1" t="s"><v>2</v></c>
                <c r="D1" t="s"><v>3</v></c>
                <c r="E1" t="s"><v>4</v></c>
                <c r="F1" t="s"><v>5</v></c>
              </row>
              <row r="2">
                <c r="A2"><v>1</v></c>
                <c r="B2" t="s"><v>6</v></c>
                <c r="C2" t="s"><v>7</v></c>
                <c r="E2"><v>9000000000</v></c>
                <c r="F2" t="s"><v>10</v></c>
              </row>
              <row r="3">
                <c r="A3"><v>2.0</v></c>
                <c r="B3" t="s"><v>8</v></c>
                <c r="C3" t="s"><v>9</v></c>
              </row>
            </sheetData></worksheet>"#;
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut cursor);
            let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            let files = [
                (
                    "xl/workbook.xml",
                    r#"<?xml version="1.0"?><workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Слоты" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
                ),
                (
                    "xl/_rels/workbook.xml.rels",
                    r#"<?xml version="1.0"?><Relationships><Relationship Id="rId1" Type="worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
                ),
                ("xl/sharedStrings.xml", shared.as_str()),
                ("xl/worksheets/sheet1.xml", sheet),
            ];
            for (name, text) in files {
                zip.start_file(name, options).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        }
        cursor.into_inner()
    }

    #[test]
    fn reads_number_name_and_course_and_ignores_other_columns() {
        let csv = to_protocol_csv(&sample_workbook("№")).unwrap();
        assert!(csv.starts_with("номер;ФИО;дистанция\n"));
        assert!(csv.contains("1;Иванов Иван;D1\n"));
        assert!(csv.contains("2;Петрова Анна;D2\n"));
        assert!(!csv.contains("чип"));
        assert!(!csv.contains("9000000000"));
        assert!(!csv.contains("a@example.com"));
    }

    #[test]
    fn missing_number_column_fails() {
        let err = to_protocol_csv(&sample_workbook("чип")).unwrap_err();
        assert_eq!(err, "В файле нет колонки «№»");
    }

    #[test]
    fn reads_golovinsky_when_path_set() {
        let Ok(path) = std::env::var("START_PROTOCOL_XLSX") else {
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        let csv = to_protocol_csv(&bytes).unwrap();
        let lines: Vec<&str> = csv.lines().filter(|line| !line.is_empty()).collect();
        assert_eq!(lines.len(), 33);
        assert_eq!(lines[1], "1;Авдеенко Александр;D1");
        assert_eq!(lines[32], "32;Хижняк Тамара;D1");
        assert!(!csv.contains('@'));
    }
}
