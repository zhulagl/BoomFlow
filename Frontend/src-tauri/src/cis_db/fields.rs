use crate::error::CommandError;

use super::encoding;
use super::models::CisColumnMeta;

pub const INSTALL_METHOD_SMT: &str = "SMT";
pub const INSTALL_METHOD_THROUGH_HOLE: &str = "插件";

pub fn is_required_placeholder(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed == "必填"
        || trimmed == "新选器件"
        || trimmed.eq_ignore_ascii_case("NULL")
        || trimmed.eq_ignore_ascii_case("NC")
}

pub fn is_placeholder_warning(value: &str) -> bool {
    value.trim() == "必填"
}

pub fn is_empty_nullable_unset(column: &CisColumnMeta, value: &str) -> bool {
    if !column.nullable || !value.trim().is_empty() {
        return false;
    }
    if column.name.eq_ignore_ascii_case("安装方式") {
        return true;
    }
    !matches!(
        column.data_type.to_ascii_lowercase().as_str(),
        "char" | "varchar" | "tinytext" | "text" | "mediumtext" | "longtext"
    )
}

pub fn normalize_install_method(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "smt" | "smd" | "贴片" | "表面贴装" | "表面安装" | "smt贴片" | "贴片smt" | "smd贴片"
        | "贴片smd" | "贴片封装" | "表面贴片" => Some(INSTALL_METHOD_SMT),
        "插件" | "dip" | "直插" | "通孔" | "tht" | "th" | "pth" | "through-hole" | "through hole"
        | "dip插件" | "插件dip" | "直插封装" | "插件封装" | "通孔插件" | "直插插件" => {
            Some(INSTALL_METHOD_THROUGH_HOLE)
        }
        _ => None,
    }
}

/// Best-effort inference from a footprint/package description. Returns `None`
/// when the package form cannot be determined so callers leave it for a human.
pub fn infer_install_method(text: &str) -> Option<&'static str> {
    let lower = text.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    const THROUGH_HOLE_MARKERS: &[&str] = &[
        "dip",
        "through-hole",
        "through hole",
        "thru-hole",
        "thru hole",
        "通孔",
        "直插",
        "插件",
        "排针",
        "pth",
        "to-220",
        "to220",
        "to-92",
        "to92",
        "to-247",
        "to247",
        "do-35",
        "do35",
        "do-41",
        "do41",
        "do-201",
        "do201",
    ];
    if THROUGH_HOLE_MARKERS.iter().any(|marker| lower.contains(marker)) {
        return Some(INSTALL_METHOD_THROUGH_HOLE);
    }
    const SMD_MARKERS: &[&str] = &[
        "0402", "0603", "0805", "1206", "1210", "2010", "2512", "sot", "qfn", "dfn", "soic",
        "sop", "tssop", "msop", "ssop", "lqfp", "tqfp", "bga", "sod", "sma", "smb", "smc",
        "smd", "chip", "贴片", "表面贴装", "表面安装", "smt", "立贴", "卧贴",
    ];
    if SMD_MARKERS.iter().any(|marker| lower.contains(marker)) {
        return Some(INSTALL_METHOD_SMT);
    }
    None
}

/// Default library path prefix for `Schematic_Part` (`<prefix>\<symbol>`).
/// The table names follow the 24 whitelisted category tables.
pub fn default_schematic_prefix(
    table: &str,
    material_name: &str,
    part_type: Option<&str>,
) -> Option<&'static str> {
    if table.eq_ignore_ascii_case("ic") {
        return Some("IC");
    }
    match table {
        "三极管" => Some("BJT"),
        "二极管" => Some("DIODE"),
        "五金" => Some("Other"),
        "光电器件" => Some("OPTO"),
        "光耦" => Some("SW"),
        "发光器件" => Some("LED"),
        "变压器" => Some("TRA"),
        "场效应管" => Some("MOS"),
        "开关" => Some("SW"),
        "显示屏" => Some("LCD"),
        "机电" => Some("MECH"),
        "模块" => Some("Module"),
        "滤波器" => Some("FILTER"),
        "电压保护" => {
            let material = material_name.trim();
            let part = part_type.unwrap_or("").trim();
            if part.eq_ignore_ascii_case("ESD") || part.eq_ignore_ascii_case("TVS") {
                if part.eq_ignore_ascii_case("ESD") {
                    Some("ESD")
                } else {
                    Some("TVS")
                }
            } else if material.eq_ignore_ascii_case("ESD") {
                Some("ESD")
            } else if material.eq_ignore_ascii_case("TVS") {
                Some("TVS")
            } else {
                None
            }
        }
        "电声" => Some("piezo_buzzer"),
        "电容" => Some("CAP"),
        "电感" => Some("IND"),
        "电流保护" => Some("FUSE"),
        "电阻" => Some("res"),
        "线材" => Some("MISC"),
        "连接器" => Some("CONN"),
        "配件" => Some("MISC"),
        "频率控制" => Some("XTAL"),
        _ => None,
    }
}

pub fn validate_schematic_part(value: &str) -> Result<(), &'static str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("Schematic_Part 不能为空。");
    }
    let Some((prefix, symbol)) = trimmed.split_once('\\') else {
        return Err("Schematic_Part 必须包含库路径前缀与 symbol 名称，例如 IC\\nRF54L15。");
    };
    if prefix.trim().is_empty() || symbol.trim().is_empty() {
        return Err("Schematic_Part 的库路径前缀与 symbol 名称都不能为空。");
    }
    if symbol.starts_with('\\') || symbol.ends_with('\\') {
        return Err("Schematic_Part 的 symbol 名称不能以反斜杠开头或结尾。");
    }
    Ok(())
}

pub fn validate_column_value(
    column: &CisColumnMeta,
    value: &str,
    table_charset: &str,
) -> Result<(), CommandError> {
    if table_charset.eq_ignore_ascii_case("gbk") {
        if let Err(err) = encoding::validate_gbk_text(value) {
            return Err(CommandError::new(
                err.code,
                format!("字段 `{}`：{}", column.name, err.message),
                err.detail,
            ));
        }
    }

    if let Some(max_length) = column.max_length {
        if value.chars().count() > max_length as usize {
            if column.name == "规格书" {
                return Err(CommandError::new(
                    "CIS_DB_DATASHEET_PATH_TOO_LONG",
                    format!("规格书路径超过 {max_length} 字符，请人工简化规格书路径。"),
                    format!("当前长度：{} 字符", value.chars().count()),
                ));
            }
            return Err(CommandError::new(
                "CIS_DB_VALUE_TOO_LONG",
                format!("字段 `{}` 超过最大长度 {max_length} 字符。", column.name),
                format!("当前长度：{} 字符", value.chars().count()),
            ));
        }
    }

    if !column.enum_values.is_empty() && !column.enum_values.iter().any(|option| option == value) {
        return Err(CommandError::new(
            "CIS_DB_ENUM_INVALID",
            format!(
                "字段 `{}` 只能填写以下值之一：{}。",
                column.name,
                column.enum_values.join(" / ")
            ),
            value.to_string(),
        ));
    }

    match column.data_type.as_str() {
        "tinyint" | "smallint" | "mediumint" | "int" | "integer" | "bigint" => {
            let trimmed = value.trim();
            if trimmed.parse::<i64>().is_err() {
                return Err(CommandError::new(
                    "CIS_DB_TYPE_INVALID",
                    format!("字段 `{}` 必须为整数。", column.name),
                    format!("当前值：{value}"),
                ));
            }
        }
        "decimal" | "numeric" | "float" | "double" | "real" => {
            let trimmed = value.trim();
            match trimmed.parse::<f64>() {
                Ok(parsed) if parsed.is_finite() => {}
                _ => {
                    return Err(CommandError::new(
                        "CIS_DB_TYPE_INVALID",
                        format!("字段 `{}` 必须为有效数字。", column.name),
                        format!("当前值：{value}"),
                    ));
                }
            }
        }
        "year" => {
            let trimmed = value.trim();
            if trimmed.len() != 4 || trimmed.parse::<u32>().is_err() {
                return Err(CommandError::new(
                    "CIS_DB_TYPE_INVALID",
                    format!("字段 `{}` 必须为 4 位年份。", column.name),
                    format!("当前值：{value}"),
                ));
            }
        }
        _ => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(name: &str, column_type: &str, data_type: &str) -> CisColumnMeta {
        CisColumnMeta {
            name: name.to_string(),
            column_type: column_type.to_string(),
            data_type: data_type.to_string(),
            max_length: if data_type == "varchar" {
                column_type
                    .strip_prefix("varchar(")
                    .and_then(|rest| rest.strip_suffix(')'))
                    .and_then(|value| value.parse().ok())
            } else {
                None
            },
            nullable: true,
            default_value: None,
            extra: String::new(),
            column_key: String::new(),
            enum_values: if data_type == "enum" {
                vec!["TVS".to_string(), "ESD".to_string()]
            } else {
                Vec::new()
            },
            character_set: Some("gbk".to_string()),
            comment: None,
        }
    }

    #[test]
    fn maps_all_24_classification_tables_to_schematic_prefixes() {
        let tables = [
            ("ic", "IC"),
            ("三极管", "BJT"),
            ("二极管", "DIODE"),
            ("五金", "Other"),
            ("光电器件", "OPTO"),
            ("光耦", "SW"),
            ("发光器件", "LED"),
            ("变压器", "TRA"),
            ("场效应管", "MOS"),
            ("开关", "SW"),
            ("显示屏", "LCD"),
            ("机电", "MECH"),
            ("模块", "Module"),
            ("滤波器", "FILTER"),
            ("电声", "piezo_buzzer"),
            ("电容", "CAP"),
            ("电感", "IND"),
            ("电流保护", "FUSE"),
            ("电阻", "res"),
            ("线材", "MISC"),
            ("连接器", "CONN"),
            ("配件", "MISC"),
            ("频率控制", "XTAL"),
        ];
        for (table, prefix) in tables {
            assert_eq!(
                default_schematic_prefix(table, "", None),
                Some(prefix),
                "table {table}"
            );
        }
        assert_eq!(
            default_schematic_prefix("电压保护", "TVS", None),
            Some("TVS")
        );
        assert_eq!(
            default_schematic_prefix("电压保护", "ESD", None),
            Some("ESD")
        );
        assert_eq!(
            default_schematic_prefix("电压保护", "其他", Some("ESD")),
            Some("ESD")
        );
        assert_eq!(
            default_schematic_prefix("电压保护", "TVS", Some("ESD")),
            Some("ESD")
        );
        assert_eq!(default_schematic_prefix("未知表", "", None), None);
    }

    #[test]
    fn normalizes_and_infers_install_method() {
        assert_eq!(normalize_install_method("SMD"), Some("SMT"));
        assert_eq!(normalize_install_method("直插"), Some("插件"));
        assert_eq!(normalize_install_method("插件"), Some("插件"));
        assert_eq!(normalize_install_method("手工焊接"), None);
        assert_eq!(infer_install_method("SOT-23"), Some("SMT"));
        assert_eq!(infer_install_method("DIP-8"), Some("插件"));
        assert_eq!(infer_install_method("Through Hole, 2.54mm"), Some("插件"));
        assert_eq!(infer_install_method("Unknown"), None);
    }

    #[test]
    fn validates_schematic_part_shape() {
        assert!(validate_schematic_part("IC\\nRF54L15").is_ok());
        assert!(validate_schematic_part("DIODE\\ZENER").is_ok());
        assert!(validate_schematic_part("IC").is_err());
        assert!(validate_schematic_part("\\symbol").is_err());
        assert!(validate_schematic_part("IC\\").is_err());
        assert!(validate_schematic_part("IC\\\\symbol").is_err());
    }

    #[test]
    fn recognizes_required_placeholders() {
        assert!(is_required_placeholder("必填"));
        assert!(is_required_placeholder(" NULL "));
        assert!(is_required_placeholder("NC"));
        assert!(is_required_placeholder("nc"));
        assert!(is_required_placeholder("新选器件"));
        assert!(!is_required_placeholder("STM32G030F6P6TR"));
        assert!(!is_required_placeholder("NC1"));
    }

    #[test]
    fn treats_empty_nullable_scalars_as_unset_but_keeps_text_empty_strings() {
        let int_col = column("库存", "int(11)", "int");
        assert!(is_empty_nullable_unset(&int_col, ""));
        assert!(is_empty_nullable_unset(&int_col, "  "));
        assert!(!is_empty_nullable_unset(&int_col, "0"));
        let mut required_int = int_col;
        required_int.nullable = false;
        assert!(!is_empty_nullable_unset(&required_int, ""));
        let text_col = column("描述", "varchar(50)", "varchar");
        assert!(!is_empty_nullable_unset(&text_col, ""));
        let enum_col = column("Part_Type", "enum('TVS','ESD')", "enum");
        assert!(is_empty_nullable_unset(&enum_col, ""));
        let install_col = column("安装方式", "varchar(50)", "varchar");
        assert!(is_empty_nullable_unset(&install_col, ""));
    }

    #[test]
    fn validates_length_enum_numeric_and_gbk() {
        let text_col = column("描述", "varchar(5)", "varchar");
        assert!(validate_column_value(&text_col, "12345", "gbk").is_ok());
        let err = validate_column_value(&text_col, "123456", "gbk").unwrap_err();
        assert_eq!(err.code, "CIS_DB_VALUE_TOO_LONG");

        let datasheet_col = column("规格书", "varchar(5)", "varchar");
        let err = validate_column_value(&datasheet_col, "123456", "gbk").unwrap_err();
        assert_eq!(err.code, "CIS_DB_DATASHEET_PATH_TOO_LONG");

        let enum_col = column("Part_Type", "enum('TVS','ESD')", "enum");
        assert!(validate_column_value(&enum_col, "TVS", "gbk").is_ok());
        let err = validate_column_value(&enum_col, "其他", "gbk").unwrap_err();
        assert_eq!(err.code, "CIS_DB_ENUM_INVALID");

        let int_col = column("库存", "int(11)", "int");
        assert!(validate_column_value(&int_col, "1200", "gbk").is_ok());
        let err = validate_column_value(&int_col, "12a", "gbk").unwrap_err();
        assert_eq!(err.code, "CIS_DB_TYPE_INVALID");

        let char_col = column("描述", "varchar(50)", "varchar");
        let err = validate_column_value(&char_col, "bad 😀", "gbk").unwrap_err();
        assert_eq!(err.code, "CIS_DB_GBK_ENCODE_FAILED");
        assert!(validate_column_value(&char_col, "bad 😀", "utf8mb4").is_ok());
    }
}
