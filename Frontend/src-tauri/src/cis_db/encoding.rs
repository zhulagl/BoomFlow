use crate::error::{CommandError, CommandResult};

pub const SUPPORTED_CHARSETS: &[&str] = &["gbk", "utf8mb4", "utf8mb3"];

pub fn canonical_charset(raw: &str) -> CommandResult<String> {
    let normalized = raw.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "" | "gbk" => Ok("gbk".to_string()),
        "utf8mb4" => Ok("utf8mb4".to_string()),
        "utf8" | "utf8mb3" => Ok("utf8mb3".to_string()),
        other => Err(CommandError::new(
            "CIS_DB_CHARSET_UNSUPPORTED",
            format!("不支持的字符集：{other}"),
            format!("仅支持：{}", SUPPORTED_CHARSETS.join("、")),
        )),
    }
}

pub fn charset_from_collation(collation: &str) -> String {
    let lower = collation.trim().to_ascii_lowercase();
    if lower.starts_with("gbk") {
        "gbk".to_string()
    } else if lower.starts_with("utf8mb4") {
        "utf8mb4".to_string()
    } else if lower.starts_with("utf8") {
        "utf8mb3".to_string()
    } else {
        lower
            .split('_')
            .next()
            .unwrap_or("unknown")
            .to_string()
    }
}

/// Strict pre-validation for values written into the 24 GBK classification tables.
/// The mysql driver sends UTF-8 SQL text, so we reject non-GBK characters in the
/// application layer before the database sees them.
pub fn validate_gbk_text(text: &str) -> CommandResult<()> {
    let (_, _, had_errors) = encoding_rs::GBK.encode(text);
    if had_errors {
        let bad: Vec<char> = text
            .chars()
            .filter(|ch| {
                let mut buf = [0u8; 4];
                encoding_rs::GBK.encode(ch.encode_utf8(&mut buf)).2
            })
            .collect();
        let detail = if bad.is_empty() {
            text.to_string()
        } else {
            format!(
                "无法编码的字符：{}",
                bad.iter()
                    .map(|ch| format!("{ch} (U+{:04X})", *ch as u32))
                    .collect::<Vec<_>>()
                    .join("、")
            )
        };
        return Err(CommandError::new(
            "CIS_DB_GBK_ENCODE_FAILED",
            "文本包含无法使用 GBK 编码的字符，请修改后再保存。",
            detail,
        ));
    }
    Ok(())
}

pub fn mysql_value_to_text(value: &mysql::Value) -> Option<String> {
    match value {
        mysql::Value::NULL => None,
        mysql::Value::Bytes(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        mysql::Value::Int(v) => Some(v.to_string()),
        mysql::Value::UInt(v) => Some(v.to_string()),
        mysql::Value::Float(v) => Some(v.to_string()),
        mysql::Value::Double(v) => Some(v.to_string()),
        mysql::Value::Date(y, m, d, h, mi, s, us) => Some(format!(
            "{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}.{us:06}"
        )),
        mysql::Value::Time(neg, days, h, m, s, us) => Some(format!(
            "{}{days} {h:02}:{m:02}:{s:02}.{us:06}",
            if *neg { "-" } else { "" }
        )),
    }
}

pub fn mysql_value_to_i64(value: &mysql::Value) -> Option<i64> {
    match value {
        mysql::Value::Int(v) => Some(*v),
        mysql::Value::UInt(v) => i64::try_from(*v).ok(),
        mysql::Value::Bytes(bytes) => String::from_utf8_lossy(bytes).trim().parse().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_charset_accepts_supported_names() {
        assert_eq!(canonical_charset("").unwrap(), "gbk");
        assert_eq!(canonical_charset("GBK").unwrap(), "gbk");
        assert_eq!(canonical_charset("utf8mb4").unwrap(), "utf8mb4");
        assert_eq!(canonical_charset("utf8").unwrap(), "utf8mb3");
        assert!(canonical_charset("latin1").is_err());
    }

    #[test]
    fn charset_from_collation_maps_common_collations() {
        assert_eq!(charset_from_collation("gbk_chinese_ci"), "gbk");
        assert_eq!(charset_from_collation("utf8mb4_general_ci"), "utf8mb4");
        assert_eq!(charset_from_collation("utf8_general_ci"), "utf8mb3");
    }

    #[test]
    fn validate_gbk_rejects_unencodable_characters() {
        assert!(validate_gbk_text("10kΩ 1% 0603 电阻").is_ok());
        let err = validate_gbk_text("bad 😀 char").unwrap_err();
        assert_eq!(err.code, "CIS_DB_GBK_ENCODE_FAILED");
    }
}
