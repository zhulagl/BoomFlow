use std::collections::HashSet;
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

fn split_scope(scope: &str) -> Option<(&str, &str)> {
    let bytes = scope.as_bytes();
    let mut in_backtick = false;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'`' => {
                if in_backtick && index + 1 < bytes.len() && bytes[index + 1] == b'`' {
                    index += 2;
                    continue;
                }
                in_backtick = !in_backtick;
            }
            b'.' if !in_backtick => return Some((&scope[..index], &scope[index + 1..])),
            _ => {}
        }
        index += 1;
    }
    None
}

fn parse_identifier(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('`') {
        let mut out = String::new();
        let mut chars = rest.chars().peekable();
        let mut closed = false;
        while let Some(ch) = chars.next() {
            if ch == '`' {
                if chars.peek() == Some(&'`') {
                    chars.next();
                    out.push('`');
                } else {
                    closed = true;
                    break;
                }
            } else {
                out.push(ch);
            }
        }
        if !closed {
            return None;
        }
        Some(out)
    } else {
        Some(trimmed.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedGrant {
    privileges: Vec<String>,
    /// `None` means global (`*.*`); `Some(db)` is scoped to a database (and optionally table).
    database: Option<String>,
}

fn parse_grant(grant: &str) -> Option<ParsedGrant> {
    let trimmed = grant.trim();
    let after_grant = trimmed.strip_prefix("GRANT ").or_else(|| {
        let uppercase = trimmed.get(..6)?;
        uppercase.eq_ignore_ascii_case("GRANT ").then(|| &trimmed[6..])
    })?;
    let upper_after = after_grant.to_ascii_uppercase();
    let on_index = upper_after.find(" ON ")?;
    let privilege_list = after_grant[..on_index].trim().to_ascii_uppercase();
    let rest = &after_grant[on_index + 4..];
    let rest_upper = rest.to_ascii_uppercase();
    let to_index = rest_upper.find(" TO ")?;
    let scope = rest[..to_index].trim();
    let (database_part, _table_part) = split_scope(scope)?;
    let database_identifier = parse_identifier(database_part)?;
    let database = if database_identifier == "*" {
        None
    } else {
        Some(database_identifier)
    };
    let privileges = if privilege_list == "ALL PRIVILEGES" || privilege_list == "ALL" {
        vec!["ALL PRIVILEGES".to_string()]
    } else {
        privilege_list
            .split(',')
            .filter_map(|part| part.split_whitespace().next())
            .filter(|token| !token.is_empty())
            .map(str::to_string)
            .collect()
    };
    Some(ParsedGrant {
        privileges,
        database,
    })
}

#[cfg(test)]
fn grant_privileges(grant: &str) -> Vec<String> {
    parse_grant(grant)
        .map(|parsed| parsed.privileges)
        .unwrap_or_default()
}

fn effective_privileges(grants: &[String], database: &str) -> HashSet<String> {
    let target = database.trim();
    grants
        .iter()
        .filter_map(|grant| parse_grant(grant))
        .filter(|parsed| match &parsed.database {
            None => true,
            Some(db) => !target.is_empty() && db.eq_ignore_ascii_case(target),
        })
        .flat_map(|parsed| parsed.privileges)
        .collect()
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
    let privileges = effective_privileges(&grants, &database);
    let can_all = privileges.contains("ALL PRIVILEGES") || privileges.contains("ALL");
    let can_insert = can_all || privileges.contains("INSERT");
    let can_update = can_all || privileges.contains("UPDATE");
    let can_delete = can_all || privileges.contains("DELETE");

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_privileges_without_matching_database_or_user_names() {
        let select_only = grant_privileges(
            "GRANT SELECT ON `insert_update_delete_db`.* TO `insert_user`@`%`",
        );
        assert_eq!(select_only, vec!["SELECT"]);
        let write = grant_privileges(
            "GRANT SELECT, INSERT, UPDATE, DELETE ON `cadencelib`.* TO `u`@`%`",
        );
        assert_eq!(write, vec!["SELECT", "INSERT", "UPDATE", "DELETE"]);
        let all = grant_privileges("GRANT ALL PRIVILEGES ON *.* TO `root`@`localhost`");
        assert_eq!(all, vec!["ALL PRIVILEGES"]);
        assert!(grant_privileges("GRANT `role`@`%` TO `u`@`%`").is_empty());
    }

    #[test]
    fn effective_privileges_only_count_matching_or_global_database_grants() {
        let grants: Vec<String> = vec![
            "GRANT SELECT ON `cadencelib`.* TO `u`@`%`".to_string(),
            "GRANT INSERT, UPDATE ON `other_db`.* TO `u`@`%`".to_string(),
            "GRANT DELETE ON `cadencelib`.`电阻` TO `u`@`%`".to_string(),
            "GRANT ALL PRIVILEGES ON *.* TO `admin`@`%`".to_string(),
            "GRANT `role`@`%` TO `u`@`%`".to_string(),
        ];
        let privileges = effective_privileges(&grants, "CadenceLib");
        assert!(privileges.contains("SELECT"));
        assert!(privileges.contains("DELETE"));
        assert!(privileges.contains("ALL PRIVILEGES"));
        assert!(!privileges.contains("INSERT"));
        assert!(!privileges.contains("UPDATE"));

        let scoped: Vec<String> = vec![
            "GRANT SELECT, INSERT ON `CadenceLib`.* TO `u`@`%`".to_string(),
            "GRANT UPDATE ON `other_db`.* TO `u`@`%`".to_string(),
        ];
        let privileges = effective_privileges(&scoped, "CadenceLib");
        assert!(privileges.contains("SELECT"));
        assert!(privileges.contains("INSERT"));
        assert!(!privileges.contains("UPDATE"));

        let global_only: Vec<String> = vec![
            "GRANT INSERT ON *.* TO `u`@`%`".to_string(),
            "GRANT DELETE ON `*`.* TO `u`@`%`".to_string(),
        ];
        let privileges = effective_privileges(&global_only, "cadencelib");
        assert!(privileges.contains("INSERT"));
        assert!(privileges.contains("DELETE"));

        let other_only = vec!["GRANT INSERT ON `other_db`.* TO `u`@`%`".to_string()];
        assert!(effective_privileges(&other_only, "cadencelib").is_empty());
        assert!(effective_privileges(&other_only, "").is_empty());
    }
}
