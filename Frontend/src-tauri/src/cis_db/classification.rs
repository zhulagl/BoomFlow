use mysql::prelude::Queryable;
use mysql::Row;

use crate::error::CommandResult;

use super::db;
use super::encoding;
use super::models::{CisClassificationResponse, CisClassificationRow, CisProfile};
use super::schema;

fn row_text(row: &Row, index: usize) -> Option<String> {
    row.as_ref(index).and_then(encoding::mysql_value_to_text)
}

pub fn load_classification_tree(
    profile: &CisProfile,
    password: &str,
) -> CommandResult<CisClassificationResponse> {
    let mut conn = db::connect(profile, password)?;
    let tables = schema::list_category_tables(&mut conn)?;

    // Connection uses utf8mb4 so MariaDB converts both utf8mb4 and future GBK
    // classification tables to UTF-8 transparently.
    let rows: Vec<Row> = conn
        .query(
            "SELECT `id`, `编码前缀`, `大类名称`, `小类名称`, `物料名称`, \
                    `数据库表名`, `NAS目录`, `备注` \
             FROM `物料编码分类` \
             ORDER BY `大类名称` ASC, `小类名称` ASC, `物料名称` ASC, `id` ASC",
        )
        .map_err(db::map_mysql_error)?;

    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        let database_table = row_text(row, 5).unwrap_or_default();
        let actual_table = tables
            .iter()
            .find(|table| table.name.eq_ignore_ascii_case(database_table.trim()))
            .map(|table| table.name.clone());
        out.push(CisClassificationRow {
            id: row
                .as_ref(0)
                .and_then(encoding::mysql_value_to_i64)
                .unwrap_or(0),
            code_prefix: row_text(row, 1).unwrap_or_default(),
            major_category: row_text(row, 2).unwrap_or_default(),
            minor_category: row_text(row, 3).unwrap_or_default(),
            material_name: row_text(row, 4).unwrap_or_default(),
            database_table,
            actual_table,
            nas_dir: row_text(row, 6),
            remark: row_text(row, 7),
        });
    }

    Ok(CisClassificationResponse { rows: out, tables })
}
