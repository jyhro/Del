//! Exportacion e importacion del historial en CSV y JSON.

use crate::domain::{Error, HistoryEntry};

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn csv_parse_line(line: &str) -> Result<Vec<String>, Error> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    let mut quoted = false;

    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted => {
                if chars.peek() == Some(&'"') {
                    current.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            }
            '"' if !quoted && current.is_empty() => quoted = true,
            ',' if !quoted => {
                fields.push(current.clone());
                current.clear();
            }
            other => current.push(other),
        }
    }
    if quoted {
        return Err(Error::InvalidFormat("comilla sin cerrar".to_string()));
    }
    fields.push(current);
    Ok(fields)
}

pub fn export_csv(entries: &[HistoryEntry]) -> String {
    let mut output = String::from("original_path,file_name,trash_path,timestamp,size\n");
    for entry in entries {
        output.push_str(&format!(
            "{},{},{},{},{}\n",
            csv_escape(&entry.original_path),
            csv_escape(&entry.file_name),
            csv_escape(&entry.trash_path),
            csv_escape(&entry.timestamp),
            entry.size
        ));
    }
    output
}

pub fn parse_csv(content: &str) -> Result<Vec<HistoryEntry>, Error> {
    let mut lines = content.lines().filter(|line| !line.trim().is_empty());
    let header = lines
        .next()
        .ok_or_else(|| Error::InvalidFormat("CSV vacío".to_string()))?;
    let header_fields = csv_parse_line(header)?;
    let expected = [
        "original_path",
        "file_name",
        "trash_path",
        "timestamp",
        "size",
    ];
    if header_fields != expected {
        return Err(Error::InvalidFormat(
            "encabezado CSV inesperado".to_string(),
        ));
    }
    let mut entries = Vec::new();
    for (idx, line) in lines.enumerate() {
        let fields = csv_parse_line(line)?;
        if fields.len() != 5 {
            return Err(Error::InvalidFormat(format!(
                "fila {} con {} columnas",
                idx + 2,
                fields.len()
            )));
        }
        let size = fields[4]
            .parse::<u64>()
            .map_err(|_| Error::InvalidFormat(format!("tamaño inválido en fila {}", idx + 2)))?;
        entries.push(HistoryEntry {
            original_path: fields[0].clone(),
            file_name: fields[1].clone(),
            trash_path: fields[2].clone(),
            timestamp: fields[3].clone(),
            size,
        });
    }
    Ok(entries)
}

fn json_escape(value: &str) -> String {
    let mut output = String::new();
    for ch in value.chars() {
        match ch {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            c if c.is_control() => output.push_str(&format!("\\u{:04x}", c as u32)),
            c => output.push(c),
        }
    }
    output
}

pub fn export_json(entries: &[HistoryEntry]) -> String {
    let mut output = String::from("[\n");
    for (idx, entry) in entries.iter().enumerate() {
        if idx > 0 {
            output.push_str(",\n");
        }
        output.push_str(&format!(
            "  {{\"original_path\":\"{}\",\"file_name\":\"{}\",\"trash_path\":\"{}\",\"timestamp\":\"{}\",\"size\":{}}}",
            json_escape(&entry.original_path),
            json_escape(&entry.file_name),
            json_escape(&entry.trash_path),
            json_escape(&entry.timestamp),
            entry.size
        ));
    }
    output.push_str("\n]\n");
    output
}

fn parse_json_string(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> Result<String, Error> {
    if chars.next() != Some('"') {
        return Err(Error::InvalidFormat("se esperaba string JSON".to_string()));
    }
    let mut value = String::new();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Ok(value),
            '\\' => match chars.next() {
                Some('"') => value.push('"'),
                Some('\\') => value.push('\\'),
                Some('/') => value.push('/'),
                Some('n') => value.push('\n'),
                Some('r') => value.push('\r'),
                Some('t') => value.push('\t'),
                Some('u') => {
                    let mut hex = String::new();
                    for _ in 0..4 {
                        hex.push(chars.next().ok_or_else(|| {
                            Error::InvalidFormat("escape unicode incompleto".to_string())
                        })?);
                    }
                    let code = u32::from_str_radix(&hex, 16)
                        .map_err(|_| Error::InvalidFormat("escape unicode inválido".to_string()))?;
                    value.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                }
                _ => return Err(Error::InvalidFormat("escape JSON inválido".to_string())),
            },
            other => value.push(other),
        }
    }
    Err(Error::InvalidFormat("string JSON sin cerrar".to_string()))
}

fn skip_ws(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    while chars.peek().is_some_and(|c| c.is_whitespace()) {
        chars.next();
    }
}

pub fn parse_json(content: &str) -> Result<Vec<HistoryEntry>, Error> {
    let mut chars = content.chars().peekable();
    skip_ws(&mut chars);
    if chars.next() != Some('[') {
        return Err(Error::InvalidFormat("se esperaba array JSON".to_string()));
    }
    let mut entries = Vec::new();
    loop {
        skip_ws(&mut chars);
        match chars.peek() {
            Some(']') => {
                chars.next();
                break;
            }
            Some(',') => {
                chars.next();
                continue;
            }
            Some('{') => {}
            _ => return Err(Error::InvalidFormat("objeto JSON esperado".to_string())),
        }
        chars.next();
        let mut original_path = None;
        let mut file_name = None;
        let mut trash_path = None;
        let mut timestamp = None;
        let mut size = None;
        loop {
            skip_ws(&mut chars);
            if chars.peek() == Some(&'}') {
                chars.next();
                break;
            }
            let key = parse_json_string(&mut chars)?;
            skip_ws(&mut chars);
            if chars.next() != Some(':') {
                return Err(Error::InvalidFormat("se esperaba ':' en JSON".to_string()));
            }
            skip_ws(&mut chars);
            match key.as_str() {
                "size" => {
                    let mut digits = String::new();
                    while let Some(c) = chars.peek().copied() {
                        if c.is_ascii_digit() {
                            digits.push(c);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    size = Some(digits.parse::<u64>().map_err(|_| {
                        Error::InvalidFormat("tamaño inválido en JSON".to_string())
                    })?);
                }
                "original_path" | "file_name" | "trash_path" | "timestamp" => {
                    let value = parse_json_string(&mut chars)?;
                    match key.as_str() {
                        "original_path" => original_path = Some(value),
                        "file_name" => file_name = Some(value),
                        "trash_path" => trash_path = Some(value),
                        _ => timestamp = Some(value),
                    }
                }
                _ => return Err(Error::InvalidFormat(format!("campo desconocido '{}'", key))),
            }
            skip_ws(&mut chars);
            match chars.peek() {
                Some(',') => {
                    chars.next();
                }
                Some('}') => {
                    chars.next();
                    break;
                }
                _ => return Err(Error::InvalidFormat("JSON malformado".to_string())),
            }
        }
        entries.push(HistoryEntry {
            original_path: original_path
                .ok_or_else(|| Error::InvalidFormat("falta original_path".to_string()))?,
            file_name: file_name
                .ok_or_else(|| Error::InvalidFormat("falta file_name".to_string()))?,
            trash_path: trash_path
                .ok_or_else(|| Error::InvalidFormat("falta trash_path".to_string()))?,
            timestamp: timestamp
                .ok_or_else(|| Error::InvalidFormat("falta timestamp".to_string()))?,
            size: size.ok_or_else(|| Error::InvalidFormat("falta size".to_string()))?,
        });
    }
    Ok(entries)
}

pub fn parse_auto(content: &str) -> Result<Vec<HistoryEntry>, Error> {
    let trimmed = content.trim_start();
    if trimmed.starts_with('[') {
        parse_json(content)
    } else {
        parse_csv(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<HistoryEntry> {
        vec![HistoryEntry {
            original_path: "/tmp/a,b\"c.txt".to_string(),
            file_name: "a,b\"c.txt".to_string(),
            trash_path: "/tmp/trash/a_20260101_120000".to_string(),
            timestamp: "20260101_120000".to_string(),
            size: 42,
        }]
    }

    #[test]
    fn test_csv_roundtrip() {
        let entries = sample();
        let csv = export_csv(&entries);
        let parsed = parse_csv(&csv).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].original_path, entries[0].original_path);
        assert_eq!(parsed[0].size, 42);
    }

    #[test]
    fn test_json_roundtrip() {
        let entries = vec![HistoryEntry {
            original_path: "/tmp/a\"b\\c\n.txt".to_string(),
            file_name: "a\"b\\c\n.txt".to_string(),
            trash_path: "/tmp/trash/x_20260101_120000".to_string(),
            timestamp: "20260101_120000".to_string(),
            size: 7,
        }];
        let json = export_json(&entries);
        let parsed = parse_json(&json).unwrap();
        assert_eq!(parsed[0].original_path, entries[0].original_path);
        assert_eq!(parsed[0].file_name, entries[0].file_name);
        assert_eq!(parsed[0].size, 7);
    }

    #[test]
    fn test_invalid_imports_are_rejected() {
        assert!(parse_json("no es json").is_err());
        assert!(parse_csv("mal,encabezado\n").is_err());
        assert!(parse_csv("original_path,file_name,trash_path,timestamp,size\na,b,c\n").is_err());
    }
}
