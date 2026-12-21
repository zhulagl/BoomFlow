use mysql::prelude::Queryable;
use mysql::{Params, Row, Value};

use crate::error::{CommandError, CommandResult};

use super::db;
use super::encoding;
use super::models::{
    CisProfile, CisQueryTablePayload, CisTableColumnsResponse, CisTableQueryResponse,
};
use super::schema;

const DEFAULT_PAGE_SIZE: u32 = 50;
const MAX_PAGE_SIZE: u32 = 100;
const MAX_PAGE_INDEX: u32 = 100_000;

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

    if let Some(sort_by) = payload.sort_by.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        if !columns
            .iter()
            .any(|column| column.name.eq_ignore_ascii_case(sort_by))
        {
            return Err(CommandError::new(
                "CIS_DB_SORT_COLUMN_INVALID",
                format!("排序列 `{sort_by}` 不存在于表 `{}`。", resolved.name),
                "",
            ));
        }
    }
    let sort_by = match payload
        .sort_by
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(requested) => columns
            .iter()
            .find(|column| column.name.eq_ignore_ascii_case(requested))
            .map(|column| column.name.clone())
            .unwrap_or_default(),
        None => {
            if columns.iter().any(|column| column.name == "ID") {
                "ID".to_string()
            } else {
                columns
                    .first()
                    .map(|column| column.name.clone())
                    .ok_or_else(|| {
                        CommandError::new(
                            "CIS_DB_TABLE_EMPTY",
                            format!("表 `{}` 没有任何列。", resolved.name),
                            "",
                        )
                    })?
            }
        }
    };

    let sort_dir = match payload
        .sort_dir
        .as_deref()
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .as_deref()
        .unwrap_or("asc")
    {
        "asc" => "ASC",
        "desc" => "DESC",
        other => {
            return Err(CommandError::new(
                "CIS_DB_SORT_DIRECTION_INVALID",
                format!("不支持的排序方向：{other}"),
                "仅支持 asc / desc。",
            ))
        }
    };

    let page = payload
        .page
        .unwrap_or(1)
        .clamp(1, MAX_PAGE_INDEX);
    let page_size = payload
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);

    let mut where_sql = String::new();
    let mut where_params: Vec<Value> = Vec::new();
    if let Some(search) = payload
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if charset == "gbk" {
            encoding::validate_gbk_text(search)?;
        }
        let pattern = format!("%{}%", escape_like(search));
        let mut clauses = Vec::new();
        for column in &columns {
            clauses.push(format!(
                "CAST({} AS CHAR) LIKE ? ESCAPE '\\\\'",
                quote_ident(&column.name)
            ));
            where_params.push(Value::Bytes(pattern.as_bytes().to_vec()));
        }
        if !clauses.is_empty() {
            where_sql = format!(" WHERE ({})", clauses.join(" OR "));
        }
    }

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

    let mut rows = Vec::with_capacity(raw_rows.len());
    for row in &raw_rows {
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

    Ok(CisTableQueryResponse {
        table: resolved.name,
        charset,
        columns,
        rows,
        total,
        page,
        page_size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_ident_escapes_backticks() {
        assert_eq!(quote_ident("ID"), "`ID`");
        assert_eq!(quote_ident("a`b"), "`a``b`");
    }

    #[test]
    fn escape_like_escapes_wildcards() {
        assert_eq!(escape_like("10%_a\\b"), "10\\%\\_a\\\\b");
    }
}
