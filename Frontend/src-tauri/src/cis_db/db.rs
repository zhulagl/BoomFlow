use std::time::Duration;

use mysql::prelude::Queryable;
use mysql::{Conn, OptsBuilder};

use crate::error::{CommandError, CommandResult};

use super::encoding;
use super::models::{CisConnectionInfo, CisProfile};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const IO_TIMEOUT: Duration = Duration::from_secs(30);

pub fn connect(profile: &CisProfile, password: &str) -> CommandResult<Conn> {
    if profile.ssl {
        return Err(CommandError::new(
            "CIS_DB_SSL_UNSUPPORTED",
            "当前版本暂未启用 SSL 连接支持。",
            "请先关闭 SSL 选项；SSL 支持将在后续阶段接入。",
        ));
    }
    if profile.host.trim().is_empty() {
        return Err(CommandError::new(
            "CIS_DB_HOST_REQUIRED",
            "数据库主机不能为空。",
            "",
        ));
    }
    if profile.user.trim().is_empty() {
        return Err(CommandError::new(
            "CIS_DB_USER_REQUIRED",
            "数据库用户名不能为空。",
            "",
        ));
    }
    if profile.database.trim().is_empty() {
        return Err(CommandError::new(
            "CIS_DB_DATABASE_REQUIRED",
            "数据库名不能为空。",
            "",
        ));
    }

    let opts = OptsBuilder::new()
        .ip_or_hostname(Some(profile.host.trim().to_string()))
        .tcp_port(profile.port)
        .user(Some(profile.user.trim().to_string()))
        .pass(Some(password.to_string()))
        .db_name(Some(profile.database.trim().to_string()))
        .prefer_socket(false)
        .tcp_connect_timeout(Some(CONNECT_TIMEOUT))
        .read_timeout(Some(IO_TIMEOUT))
        .write_timeout(Some(IO_TIMEOUT))
        // SQL text from the Rust driver is UTF-8; the server still stores values
        // in each table's GBK columns. Write paths pre-validate GBK in `encoding`.
        .init(vec!["SET NAMES utf8mb4"]);

    Conn::new(opts).map_err(|err| map_connect_error(profile, err))
}

pub fn map_mysql_error(err: mysql::Error) -> CommandError {
    match err {
        mysql::Error::MySqlError(server) => {
            let code = match server.code {
                1045 => "CIS_DB_AUTH_FAILED",
                1044 => "CIS_DB_ACCESS_DENIED",
                1049 => "CIS_DB_UNKNOWN_DATABASE",
                1062 => "CIS_DB_DUPLICATE_KEY",
                1142 | 1143 => "CIS_DB_WRITE_DENIED",
                1290 => "CIS_DB_WRITE_DENIED",
                1366 => "CIS_DB_CHARSET_OR_VALUE_ERROR",
                1406 => "CIS_DB_VALUE_TOO_LONG",
                _ => "CIS_DB_SERVER_ERROR",
            };
            let message = match code {
                "CIS_DB_WRITE_DENIED" => {
                    "当前数据库账号没有写入权限（需要 SELECT + INSERT 权限）。".to_string()
                }
                _ => format!("数据库错误 {}: {}", server.code, server.message),
            };
            CommandError::new(
                code,
                message,
                format!("SQLSTATE {} · {}", server.state, server.message),
            )
        }
        mysql::Error::IoError(io) => CommandError::new(
            "CIS_DB_IO_ERROR",
            "数据库连接或读取失败。",
            io.to_string(),
        ),
        other => CommandError::new("CIS_DB_ERROR", "数据库操作失败。", other.to_string()),
    }
}

fn map_connect_error(profile: &CisProfile, err: mysql::Error) -> CommandError {
    let mapped = map_mysql_error(err);
    if mapped.code == "CIS_DB_IO_ERROR" {
        CommandError::new(
            mapped.code,
            format!(
                "无法连接数据库 {}:{}（{}）",
                profile.host.trim(),
                profile.port,
                mapped.message
            ),
            mapped.detail,
        )
    } else {
        mapped
    }
}

pub fn test_connection(profile: &CisProfile, password: &str) -> CommandResult<CisConnectionInfo> {
    let mut conn = connect(profile, password)?;

    let server_version = conn
        .query_first::<String, _>("SELECT VERSION()")
        .map_err(map_mysql_error)?
        .unwrap_or_default();
    let current_user = conn
        .query_first::<String, _>("SELECT CURRENT_USER()")
        .map_err(map_mysql_error)?
        .unwrap_or_default();
    let database = conn
        .query_first::<Option<String>, _>("SELECT DATABASE()")
        .map_err(map_mysql_error)?
        .flatten()
        .unwrap_or_else(|| profile.database.trim().to_string());
    let database_charset = conn
        .query_first::<Option<String>, _>("SELECT @@character_set_database")
        .map_err(map_mysql_error)?
        .flatten()
        .map(|value| encoding::charset_from_collation(&format!("{value}_")))
        .unwrap_or_default();
    let sql_mode = conn
        .query_first::<Option<String>, _>("SELECT @@sql_mode")
        .map_err(map_mysql_error)?
        .flatten()
        .unwrap_or_default();

    let grant_rows: Vec<mysql::Row> = conn.query("SHOW GRANTS").map_err(map_mysql_error)?;
    let grants: Vec<String> = grant_rows
        .iter()
        .filter_map(|row| row.as_ref(0).and_then(encoding::mysql_value_to_text))
        .collect();
    let joined = grants.join(" ").to_uppercase();
    let can_all = joined.contains("ALL PRIVILEGES");
    let can_insert = can_all || joined.contains("INSERT");
    let can_update = can_all || joined.contains("UPDATE");
    let can_delete = can_all || joined.contains("DELETE");

    Ok(CisConnectionInfo {
        server_version,
        current_user,
        database,
        database_charset,
        sql_mode,
        grants,
        can_insert,
        can_update,
        can_delete,
        can_all,
    })
}
