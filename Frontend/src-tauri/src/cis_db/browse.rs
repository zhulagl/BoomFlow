use mysql::prelude::Queryable;
use mysql::{Params, Row, Value};

use crate::error::{CommandError, CommandResult};

use super::db;
use super::encoding;
use super::models::{
    CisColumnMeta, CisExportTablePayload, CisExportTableResponse, CisProfile, CisQueryTablePayload,
    CisTableColumnsResponse, CisTableQueryResponse,
};
use super::schema;

const DEFAULT_PAGE_SIZE: u32 = 50;
const MAX_PAGE_SIZE: u32 = 100;
const MAX_PAGE_INDEX: u32 = 100_000;
const MAX_EXPORT_ROWS: usize = 50_000;

fn quote_ident(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

fn escape_like(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '%' => escaped.push_str("\\%"),
            '_' => escaped.push_str("\\_"),
            other => escaped.push(other),
        }
    }
    escaped
}

fn params_or_empty(values: Vec<Value>) -> Params {
    if values.is_empty() {
        Params::Empty
    } else {
        Params::Positional(values)
    }
}

fn resolve_sort_column(
    columns: &[CisColumnMeta],
    table_name: &str,
    requested: Option<&str>,
) -> CommandResult<String> {
    match requested.map(str::trim).filter(|value| !value.is_empty()) {
        Some(requested) => columns
            .iter()
            .find(|column| column.name.eq_ignore_ascii_case(requested))
            .map(|column| column.name.clone())
            .ok_or_else(|| {
                CommandError::new(
                    "CIS_DB_SORT_COLUMN_INVALID",
                    format!("排序列 `{requested}` 不存在于表 `{table_name}`。"),
                    "",
                )
            }),
        None => {
            if let Some(id_column) = columns
                .iter()
                .find(|column| column.name.eq_ignore_ascii_case("ID"))
            {
                Ok(id_column.name.clone())
            } else {
                columns
                    .first()
                    .map(|column| column.name.clone())
                    .ok_or_else(|| {
                        CommandError::new(
                            "CIS_DB_TABLE_EMPTY",
                            format!("表 `{table_name}` 没有任何列。"),
                            "",
                        )
                    })
            }
        }
    }
}

fn resolve_sort_direction(sort_dir: Option<&str>) -> CommandResult<&'static str> {
    let normalized = sort_dir.unwrap_or("").trim().to_ascii_lowercase();
    match normalized.as_str() {
        "" | "asc" => Ok("ASC"),
        "desc" => Ok("DESC"),
        other => Err(CommandError::new(
            "CIS_DB_SORT_DIRECTION_INVALID",
            format!("不支持的排序方向：{other}"),
            "仅支持 asc / desc。",
        )),
    }
}

fn build_where_clause(
    columns: &[CisColumnMeta],
    charset: &str,
    search: Option<&str>,
) -> CommandResult<(String, Vec<Value>)> {
    let Some(search) = search.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok((String::new(), Vec::new()));
    };
    if charset == "gbk" {
        encoding::validate_gbk_text(search)?;
    }
    let pattern = format!("%{}%", escape_like(search));
    let mut clauses = Vec::with_capacity(columns.len());
    let mut params = Vec::with_capacity(columns.len());
    for column in columns {
        clauses.push(format!(
            "CAST({} AS CHAR) LIKE ? ESCAPE '\\\\'",
            quote_ident(&column.name)
        ));
        params.push(Value::Bytes(pattern.as_bytes().to_vec()));
    }
    if clauses.is_empty() {
        Ok((String::new(), params))
    } else {
        Ok((format!(" WHERE ({})", clauses.join(" OR ")), params))
    }
}

fn raw_rows_to_json(raw_rows: &[Row], columns: &[CisColumnMeta]) -> Vec<serde_json::Map<String, serde_json::Value>> {
    let mut rows = Vec::with_capacity(raw_rows.len());
    for row in raw_rows {
        let mut map = serde_json::Map::new();
        for (index, column) in columns.iter().enumerate() {
            let value = match row.as_ref(index).and_then(encoding::mysql_value_to_text) {
                Some(text) => serde_json::Value::String(text),
                None => serde_json::Value::Null,
            };
            map.insert(column.name.clone(), value);
        }
        rows.push(map);
    }
    rows
}

pub fn list_table_columns(
    profile: &CisProfile,
    password: &str,
    table: &str,
) -> CommandResult<CisTableColumnsResponse> {
    let mut conn = db::connect(profile, password)?;
    let resolved = schema::resolve_category_table(&mut conn, table)?;
    let columns = schema::list_columns(&mut conn, &resolved.name)?;
    let charset = schema::table_charset(&mut conn, &resolved.name)?;
    Ok(CisTableColumnsResponse {
        table: resolved.name,
        charset,
        columns,
    })
}

pub fn query_table(
    profile: &CisProfile,
    password: &str,
    payload: CisQueryTablePayload,
) -> CommandResult<CisTableQueryResponse> {
    let mut conn = db::connect(profile, password)?;
    let resolved = schema::resolve_category_table(&mut conn, &payload.table)?;
    let columns = schema::list_columns(&mut conn, &resolved.name)?;
    let charset = schema::table_charset(&mut conn, &resolved.name)?;

    let sort_by = resolve_sort_column(&columns, &resolved.name, payload.sort_by.as_deref())?;
    let sort_dir = resolve_sort_direction(payload.sort_dir.as_deref())?;

    let page = payload
        .page
        .unwrap_or(1)
        .clamp(1, MAX_PAGE_INDEX);
    let page_size = payload
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);

    let (where_sql, where_params) =
        build_where_clause(&columns, &charset, payload.search.as_deref())?;

    let count_sql = format!(
        "SELECT COUNT(*) FROM {}{}",
        quote_ident(&resolved.name),
        where_sql
    );
    let total: i64 = conn
        .exec_first::<i64, _, _>(&count_sql, params_or_empty(where_params.clone()))
        .map_err(db::map_mysql_error)?
        .unwrap_or(0)
        .max(0);

    let offset = i64::from(page.saturating_sub(1))
        .saturating_mul(i64::from(page_size))
        .min(total);
    let data_sql = format!(
        "SELECT * FROM {}{} ORDER BY {} {} LIMIT ? OFFSET ?",
        quote_ident(&resolved.name),
        where_sql,
        quote_ident(&sort_by),
        sort_dir
    );
    let mut data_params = where_params;
    data_params.push(Value::Int(i64::from(page_size)));
    data_params.push(Value::Int(offset));

    let raw_rows: Vec<Row> = conn
        .exec(&data_sql, Params::Positional(data_params))
        .map_err(db::map_mysql_error)?;

    Ok(CisTableQueryResponse {
        table: resolved.name,
        charset,
        columns: columns.clone(),
        rows: raw_rows_to_json(&raw_rows, &columns),
        total,
        page,
        page_size,
    })
}

pub fn export_table(
    profile: &CisProfile,
    password: &str,
    payload: CisExportTablePayload,
) -> CommandResult<CisExportTableResponse> {
    let mut conn = db::connect(profile, password)?;
    let resolved = schema::resolve_category_table(&mut conn, &payload.table)?;
    let columns = schema::list_columns(&mut conn, &resolved.name)?;
    let charset = schema::table_charset(&mut conn, &resolved.name)?;

    let sort_by = resolve_sort_column(&columns, &resolved.name, payload.sort_by.as_deref())?;
    let sort_dir = resolve_sort_direction(payload.sort_dir.as_deref())?;
    let (where_sql, mut data_params) =
        build_where_clause(&columns, &charset, payload.search.as_deref())?;
    data_params.push(Value::Int((MAX_EXPORT_ROWS + 1) as i64));

    let data_sql = format!(
        "SELECT * FROM {}{} ORDER BY {} {} LIMIT ?",
        quote_ident(&resolved.name),
        where_sql,
        quote_ident(&sort_by),
        sort_dir
    );
    let raw_rows: Vec<Row> = conn
        .exec(&data_sql, Params::Positional(data_params))
        .map_err(db::map_mysql_error)?;
    if raw_rows.len() > MAX_EXPORT_ROWS {
        return Err(CommandError::new(
            "CIS_DB_EXPORT_TOO_LARGE",
            format!("当前筛选结果超过 {MAX_EXPORT_ROWS} 条，无法一次性导出；请缩小搜索条件后再试。"),
            format!("单次导出上限为 {MAX_EXPORT_ROWS} 条，未生成文件。"),
        ));
    }

    let rows = raw_rows_to_json(&raw_rows, &columns);
    let total = rows.len() as i64;
    Ok(CisExportTableResponse {
        table: resolved.name,
        charset,
        columns,
        rows,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_column(name: &str) -> CisColumnMeta {
        CisColumnMeta {
            name: name.to_string(),
            column_type: "varchar(255)".to_string(),
            data_type: "varchar".to_string(),
            max_length: Some(255),
            nullable: true,
            default_value: None,
            extra: String::new(),
            column_key: String::new(),
            enum_values: Vec::new(),
            character_set: Some("gbk".to_string()),
            comment: None,
        }
    }

    #[test]
    fn quote_ident_escapes_backticks() {
        assert_eq!(quote_ident("ID"), "`ID`");
        assert_eq!(quote_ident("a`b"), "`a``b`");
    }

    #[test]
    fn escape_like_escapes_wildcards() {
        assert_eq!(escape_like("10%_a\\b"), "10\\%\\_a\\\\b");
    }

    #[test]
    fn resolve_sort_column_defaults_to_id_or_first_column() {
        let columns = vec![test_column("原厂料号"), test_column("ID")];
        assert_eq!(
            resolve_sort_column(&columns, "二极管", None).unwrap(),
            "ID"
        );
        let no_id = vec![test_column("原厂料号"), test_column("厂家")];
        assert_eq!(
            resolve_sort_column(&no_id, "二极管", None).unwrap(),
            "原厂料号"
        );
        let empty: Vec<CisColumnMeta> = Vec::new();
        let error = resolve_sort_column(&empty, "二极管", None).unwrap_err();
        assert_eq!(error.code, "CIS_DB_TABLE_EMPTY");
    }

    #[test]
    fn resolve_sort_column_matches_case_insensitively_and_rejects_missing() {
        let columns = vec![test_column("ID"), test_column("Part_Type")];
        assert_eq!(
            resolve_sort_column(&columns, "二极管", Some(" part_type ")).unwrap(),
            "Part_Type"
        );
        let error = resolve_sort_column(&columns, "二极管", Some("不存在")).unwrap_err();
        assert_eq!(error.code, "CIS_DB_SORT_COLUMN_INVALID");
        assert!(error.message.contains("不存在"));
    }

    #[test]
    fn resolve_sort_direction_accepts_asc_desc_and_rejects_unknown() {
        assert_eq!(resolve_sort_direction(None).unwrap(), "ASC");
        assert_eq!(resolve_sort_direction(Some(" ")).unwrap(), "ASC");
        assert_eq!(resolve_sort_direction(Some("DeSc")).unwrap(), "DESC");
        let error = resolve_sort_direction(Some("sideways")).unwrap_err();
        assert_eq!(error.code, "CIS_DB_SORT_DIRECTION_INVALID");
    }

    #[test]
    fn build_where_clause_escapes_wildcards_and_validates_gbk() {
        let columns = vec![test_column("原厂料号"), test_column("厂家")];
        let (sql, params) =
            build_where_clause(&columns, "utf8mb4", Some(" 10%_a ")).unwrap();
        assert_eq!(
            sql,
            " WHERE (CAST(`原厂料号` AS CHAR) LIKE ? ESCAPE '\\\\' OR CAST(`厂家` AS CHAR) LIKE ? ESCAPE '\\\\')"
        );
        assert_eq!(params.len(), 2);
        assert!(matches!(
            &params[0],
            Value::Bytes(bytes) if bytes == b"%10\\%\\_a%"
        ));
        let (empty_sql, empty_params) =
            build_where_clause(&columns, "utf8mb4", Some("   ")).unwrap();
        assert!(empty_sql.is_empty());
        assert!(empty_params.is_empty());
        let error = build_where_clause(&columns, "gbk", Some("😀")).unwrap_err();
        assert_eq!(error.code, "CIS_DB_GBK_ENCODE_FAILED");
    }
}
