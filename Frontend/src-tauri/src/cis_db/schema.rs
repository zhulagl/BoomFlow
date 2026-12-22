use mysql::prelude::Queryable;
use mysql::{Conn, Params, Row, Value};

use crate::error::{CommandError, CommandResult};

use super::db;
use super::encoding;
use super::models::{CisColumnMeta, CisTableInfo};

pub const CLASSIFICATION_TABLE: &str = "物料编码分类";
pub const TMP_TABLE: &str = "tmpprts";

pub const CATEGORY_TABLES: [&str; 24] = [
    "ic",
    "三极管",
    "二极管",
    "五金",
    "光电器件",
    "光耦",
    "发光器件",
    "变压器",
    "场效应管",
    "开关",
    "显示屏",
    "机电",
    "模块",
    "滤波器",
    "电压保护",
    "电声",
    "电容",
    "电感",
    "电流保护",
    "电阻",
    "线材",
    "连接器",
    "配件",
    "频率控制",
];

pub fn is_category_table(name: &str) -> bool {
    CATEGORY_TABLES
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(name.trim()))
}

fn row_text(row: &Row, index: usize) -> Option<String> {
    row.as_ref(index).and_then(encoding::mysql_value_to_text)
}

pub fn list_category_tables(conn: &mut Conn) -> CommandResult<Vec<CisTableInfo>> {
    let rows: Vec<Row> = conn
        .query(
            "SELECT `TABLE_NAME`, `TABLE_COLLATION` \
             FROM `information_schema`.`TABLES` \
             WHERE `TABLE_SCHEMA` = DATABASE() AND `TABLE_TYPE` = 'BASE TABLE' \
             ORDER BY `TABLE_NAME` ASC",
        )
        .map_err(db::map_mysql_error)?;
    let mut tables = Vec::new();
    for row in &rows {
        let Some(name) = row_text(row, 0) else { continue };
        if !is_category_table(&name) {
            continue;
        }
        let collation = row_text(row, 1).unwrap_or_default();
        let charset = encoding::charset_from_collation(&collation);
        tables.push(CisTableInfo {
            name,
            charset,
            collation,
        });
    }
    Ok(tables)
}

pub fn resolve_category_table(conn: &mut Conn, requested: &str) -> CommandResult<CisTableInfo> {
    let trimmed = requested.trim();
    if trimmed.is_empty() {
        return Err(CommandError::new(
            "CIS_DB_TABLE_REQUIRED",
            "请选择器件分类表。",
            "",
        ));
    }
    let tables = list_category_tables(conn)?;
    tables
        .into_iter()
        .find(|table| table.name.eq_ignore_ascii_case(trimmed))
        .ok_or_else(|| {
            CommandError::new(
                "CIS_DB_TABLE_NOT_ALLOWED",
                format!("表 `{trimmed}` 不在 CIS 可访问的分类表白名单中。"),
                format!(
                    "仅允许访问 {} 张器件分类表；{} 只读，{} 不可访问。",
                    CATEGORY_TABLES.len(),
                    CLASSIFICATION_TABLE,
                    TMP_TABLE
                ),
            )
        })
}

pub fn table_charset(conn: &mut Conn, table: &str) -> CommandResult<String> {
    let row: Option<Row> = conn
        .exec_first(
            "SELECT `TABLE_COLLATION` FROM `information_schema`.`TABLES` \
             WHERE `TABLE_SCHEMA` = DATABASE() AND `TABLE_NAME` = ?",
            Params::Positional(vec![Value::Bytes(table.as_bytes().to_vec())]),
        )
        .map_err(db::map_mysql_error)?;
    let collation = row
        .as_ref()
        .and_then(|row| row_text(row, 0))
        .unwrap_or_default();
    if collation.is_empty() {
        return Err(CommandError::new(
            "CIS_DB_TABLE_NOT_FOUND",
            format!("数据表 `{table}` 不存在。"),
            "",
        ));
    }
    Ok(encoding::charset_from_collation(&collation))
}

fn parse_varchar_length(column_type: &str) -> Option<u32> {
    let lower = column_type.trim().to_ascii_lowercase();
    if !(lower.starts_with("varchar(") || lower.starts_with("char(")) {
        return None;
    }
    let start = lower.find('(')? + 1;
    let end = lower.find(')')?;
    lower[start..end].trim().parse::<u32>().ok()
}

fn parse_enum_values(column_type: &str) -> Vec<String> {
    let trimmed = column_type.trim();
    if !trimmed.to_ascii_lowercase().starts_with("enum(") {
        return Vec::new();
    }
    let Some(start) = trimmed.find('(') else {
        return Vec::new();
    };
    let Some(end) = trimmed.rfind(')') else {
        return Vec::new();
    };
    if end <= start {
        return Vec::new();
    }
    let inner = &trimmed[start + 1..end];
    let mut values = Vec::new();
    let mut current = String::new();
    let mut chars = inner.chars().peekable();
    let mut in_quote = false;
    while let Some(ch) = chars.next() {
        if !in_quote {
            if ch == '\'' {
                in_quote = true;
                current.clear();
            }
            continue;
        }
        if ch == '\\' {
            if let Some(next) = chars.next() {
                current.push(next);
            }
        } else if ch == '\'' {
            if chars.peek() == Some(&'\'') {
                current.push('\'');
                chars.next();
            } else {
                in_quote = false;
                values.push(current.clone());
            }
        } else {
            current.push(ch);
        }
    }
    values
}

/// MariaDB 10.2.7+ returns string defaults as quoted SQL literals and DEFAULT NULL as `NULL`.
fn decode_column_default(value: &Value) -> Option<String> {
    match value {
        Value::NULL => None,
        _ => {
            let raw = encoding::mysql_value_to_text(value)?;
            let trimmed = raw.trim();
            if trimmed.eq_ignore_ascii_case("NULL") {
                return None;
            }
            if trimmed.len() >= 2 && trimmed.starts_with('\'') && trimmed.ends_with('\'') {
                return Some(unescape_mysql_string_literal(
                    &trimmed[1..trimmed.len() - 1],
                ));
            }
            Some(trimmed.to_string())
        }
    }
}

fn unescape_mysql_string_literal(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\'' if chars.peek() == Some(&'\'') => {
                out.push('\'');
                chars.next();
            }
            '\\' => match chars.next() {
                Some('0') => out.push('\0'),
                Some('b') => out.push('\u{0008}'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('Z') => out.push('\u{001A}'),
                Some('\\') => out.push('\\'),
                Some('\'') => out.push('\''),
                Some('"') => out.push('"'),
                Some('%') => out.push_str("\\%"),
                Some('_') => out.push_str("\\_"),
                Some(other) => out.push(other),
                None => out.push('\\'),
            },
            other => out.push(other),
        }
    }
    out
}

pub fn list_columns(conn: &mut Conn, table: &str) -> CommandResult<Vec<CisColumnMeta>> {
    let rows: Vec<Row> = conn
        .exec(
            "SELECT `COLUMN_NAME`, `COLUMN_TYPE`, `DATA_TYPE`, `IS_NULLABLE`, \
                    `COLUMN_DEFAULT`, `EXTRA`, `COLUMN_KEY`, `CHARACTER_SET_NAME`, \
                    `COLUMN_COMMENT` \
             FROM `information_schema`.`COLUMNS` \
             WHERE `TABLE_SCHEMA` = DATABASE() AND `TABLE_NAME` = ? \
             ORDER BY `ORDINAL_POSITION` ASC",
            Params::Positional(vec![Value::Bytes(table.as_bytes().to_vec())]),
        )
        .map_err(db::map_mysql_error)?;

    let mut columns = Vec::with_capacity(rows.len());
    for row in &rows {
        let name = row_text(row, 0).unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let column_type = row_text(row, 1).unwrap_or_default();
        let data_type = row_text(row, 2).unwrap_or_default().to_ascii_lowercase();
        let nullable = row_text(row, 3)
            .map(|value| value.eq_ignore_ascii_case("YES"))
            .unwrap_or(false);
        let default_value = row
            .as_ref(4)
            .and_then(decode_column_default);
        let extra = row_text(row, 5).unwrap_or_default();
        let column_key = row_text(row, 6).unwrap_or_default();
        let character_set = row_text(row, 7);
        let comment = row_text(row, 8)
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let max_length = parse_varchar_length(&column_type);
        let enum_values = if data_type == "enum" {
            parse_enum_values(&column_type)
        } else {
            Vec::new()
        };
        columns.push(CisColumnMeta {
            name,
            column_type,
            data_type,
            max_length,
            nullable,
            default_value,
            extra,
            column_key,
            enum_values,
            character_set,
            comment,
        });
    }
    Ok(columns)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_table_whitelist_covers_24_distinct_tables_and_excludes_metadata() {
        assert_eq!(CATEGORY_TABLES.len(), 24);
        let mut lower: Vec<String> = CATEGORY_TABLES
            .iter()
            .map(|name| name.to_ascii_lowercase())
            .collect();
        lower.sort();
        lower.dedup();
        assert_eq!(lower.len(), 24);
        assert!(is_category_table("IC"));
        assert!(is_category_table("二极管"));
        assert!(!is_category_table(CLASSIFICATION_TABLE));
        assert!(!is_category_table(TMP_TABLE));
        assert!(!is_category_table("future_table"));
    }

    #[test]
    fn parses_varchar_length() {
        assert_eq!(parse_varchar_length("varchar(255)"), Some(255));
        assert_eq!(parse_varchar_length("CHAR(4)"), Some(4));
        assert_eq!(parse_varchar_length("int(11)"), None);
        assert_eq!(parse_varchar_length("enum('TVS','ESD')"), None);
    }

    #[test]
    fn parses_enum_values_with_quotes() {
        assert_eq!(parse_enum_values("enum('TVS','ESD')"), vec!["TVS", "ESD"]);
        assert_eq!(
            parse_enum_values("enum('a''b','c')"),
            vec!["a'b", "c"]
        );
        assert!(parse_enum_values("varchar(20)").is_empty());
    }

    #[test]
    fn decodes_mariadb_column_default_literals() {
        let bytes = |text: &str| Value::Bytes(text.as_bytes().to_vec());
        assert_eq!(decode_column_default(&Value::NULL), None);
        assert_eq!(decode_column_default(&bytes("NULL")), None);
        assert_eq!(
            decode_column_default(&bytes("'NULL'")),
            Some("NULL".to_string())
        );
        assert_eq!(
            decode_column_default(&bytes("'必填'")),
            Some("必填".to_string())
        );
        assert_eq!(
            decode_column_default(&bytes("'SMD'")),
            Some("SMD".to_string())
        );
        assert_eq!(
            decode_column_default(&bytes(r"'res\\res'")),
            Some(r"res\res".to_string())
        );
        assert_eq!(
            decode_column_default(&bytes(r"'\\硬件\\器件资料库\\14-IC类'")),
            Some(r"\硬件\器件资料库\14-IC类".to_string())
        );
        assert_eq!(
            decode_column_default(&bytes("'It''s'")),
            Some("It's".to_string())
        );
        assert_eq!(
            decode_column_default(&bytes(r"'It\'s'")),
            Some("It's".to_string())
        );
        assert_eq!(
            decode_column_default(&bytes("''")),
            Some(String::new())
        );
        assert_eq!(
            decode_column_default(&bytes("'a\\nb'")),
            Some("a\nb".to_string())
        );
        assert_eq!(
            decode_column_default(&bytes("0")),
            Some("0".to_string())
        );
        assert_eq!(
            decode_column_default(&bytes("current_timestamp()")),
            Some("current_timestamp()".to_string())
        );
    }
}
