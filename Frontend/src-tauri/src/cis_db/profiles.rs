use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use uuid::Uuid;

use crate::error::{CommandError, CommandResult};
use crate::portable;

use super::dpapi;
use super::encoding;
use super::models::{CisProfile, CisProfileInfo, CisSaveProfilePayload};

const PROFILES_FILE: &str = "profiles.json";
const SECRETS_DIR: &str = "secrets";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProfilesFile {
    #[serde(default = "default_schema_version")]
    schema_version: u32,
    #[serde(default)]
    profiles: Vec<CisProfile>,
}

fn default_schema_version() -> u32 {
    1
}

impl Default for ProfilesFile {
    fn default() -> Self {
        Self {
            schema_version: default_schema_version(),
            profiles: Vec::new(),
        }
    }
}

pub fn cis_db_dir(app: &AppHandle) -> CommandResult<PathBuf> {
    Ok(portable::app_data_dir(app)?.join("cis_db"))
}

fn profiles_path(base: &Path) -> PathBuf {
    base.join(PROFILES_FILE)
}

fn secrets_dir(base: &Path) -> PathBuf {
    base.join(SECRETS_DIR)
}

fn secret_path(base: &Path, id: &str) -> PathBuf {
    secrets_dir(base).join(format!("{id}.dpapi"))
}

fn valid_profile_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

fn read_profiles_file(base: &Path) -> CommandResult<ProfilesFile> {
    let path = profiles_path(base);
    if !path.is_file() {
        return Ok(ProfilesFile::default());
    }
    let bytes = fs::read(&path).map_err(|err| {
        CommandError::new(
            "CIS_DB_PROFILES_READ_FAILED",
            "读取 CIS 数据库连接配置失败。",
            err.to_string(),
        )
    })?;
    serde_json::from_slice::<ProfilesFile>(&bytes).map_err(|err| {
        CommandError::new(
            "CIS_DB_PROFILES_CORRUPT",
            "CIS 数据库连接配置文件损坏，无法解析。",
            err.to_string(),
        )
    })
}

fn write_profiles_file(base: &Path, file: &ProfilesFile) -> CommandResult<()> {
    fs::create_dir_all(base).map_err(|err| {
        CommandError::new(
            "CIS_DB_PROFILES_DIR_FAILED",
            "创建 CIS 数据库配置目录失败。",
            err.to_string(),
        )
    })?;
    let path = profiles_path(base);
    let bytes = serde_json::to_vec_pretty(file).map_err(|err| {
        CommandError::new(
            "CIS_DB_PROFILES_SERIALIZE_FAILED",
            "序列化 CIS 数据库连接配置失败。",
            err.to_string(),
        )
    })?;
    let tmp_path = base.join(format!(".profiles-{}.tmp", Uuid::new_v4()));
    fs::write(&tmp_path, &bytes).map_err(|err| {
        CommandError::new(
            "CIS_DB_PROFILES_WRITE_FAILED",
            "写入 CIS 数据库连接配置失败。",
            err.to_string(),
        )
    })?;

    let backup_path = base.join("profiles.json.bak");
    if path.is_file() {
        let _ = fs::remove_file(&backup_path);
        if let Err(err) = fs::rename(&path, &backup_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(CommandError::new(
                "CIS_DB_PROFILES_WRITE_FAILED",
                "替换 CIS 数据库连接配置失败。",
                err.to_string(),
            ));
        }
    }
    if let Err(err) = fs::rename(&tmp_path, &path) {
        let _ = fs::remove_file(&tmp_path);
        if backup_path.is_file() {
            let _ = fs::rename(&backup_path, &path);
        }
        return Err(CommandError::new(
            "CIS_DB_PROFILES_WRITE_FAILED",
            "保存 CIS 数据库连接配置失败。",
            err.to_string(),
        ));
    }
    let _ = fs::remove_file(&backup_path);
    Ok(())
}

fn normalize_profile(mut profile: CisProfile) -> CommandResult<CisProfile> {
    profile.id = profile.id.trim().to_string();
    profile.name = profile.name.trim().to_string();
    profile.host = profile.host.trim().to_string();
    profile.user = profile.user.trim().to_string();
    profile.database = profile.database.trim().to_string();

    if profile.host.is_empty() {
        return Err(CommandError::new(
            "CIS_DB_HOST_REQUIRED",
            "数据库主机不能为空。",
            "",
        ));
    }
    if profile.port == 0 {
        return Err(CommandError::new(
            "CIS_DB_PORT_INVALID",
            "数据库端口必须大于 0。",
            "",
        ));
    }
    if profile.user.is_empty() {
        return Err(CommandError::new(
            "CIS_DB_USER_REQUIRED",
            "数据库用户名不能为空。",
            "",
        ));
    }
    if profile.database.is_empty() {
        return Err(CommandError::new(
            "CIS_DB_DATABASE_REQUIRED",
            "数据库名不能为空。",
            "",
        ));
    }
    if !profile.id.is_empty() && !valid_profile_id(&profile.id) {
        return Err(CommandError::new(
            "CIS_DB_PROFILE_ID_INVALID",
            "连接配置 ID 不合法。",
            profile.id,
        ));
    }
    profile.charset = encoding::canonical_charset(&profile.charset)?;
    if profile.name.is_empty() {
        profile.name = format!("{}@{}", profile.user, profile.host);
    }
    Ok(profile)
}

fn has_secret(base: &Path, id: &str) -> bool {
    secret_path(base, id).is_file()
}

fn save_secret(base: &Path, id: &str, password: &str) -> CommandResult<()> {
    let dir = secrets_dir(base);
    fs::create_dir_all(&dir).map_err(|err| {
        CommandError::new(
            "CIS_DB_SECRET_DIR_FAILED",
            "创建数据库密码存储目录失败。",
            err.to_string(),
        )
    })?;
    let protected = dpapi::protect(password.as_bytes()).ok_or_else(|| {
        CommandError::new(
            "CIS_DB_DPAPI_FAILED",
            "使用 Windows DPAPI 加密数据库密码失败。",
            "",
        )
    })?;
    fs::write(secret_path(base, id), protected).map_err(|err| {
        CommandError::new(
            "CIS_DB_SECRET_WRITE_FAILED",
            "保存加密数据库密码失败。",
            err.to_string(),
        )
    })
}

fn load_secret(base: &Path, id: &str) -> Option<String> {
    let bytes = fs::read(secret_path(base, id)).ok()?;
    let plain = dpapi::unprotect(&bytes)?;
    String::from_utf8(plain).ok().filter(|value| !value.is_empty())
}

fn delete_secret(base: &Path, id: &str) {
    let path = secret_path(base, id);
    if path.is_file() {
        let _ = fs::remove_file(path);
    }
}

fn profile_info(base: &Path, profile: &CisProfile) -> CisProfileInfo {
    CisProfileInfo {
        profile: profile.clone(),
        has_password: has_secret(base, &profile.id),
    }
}

pub fn list_profiles(base: &Path) -> CommandResult<Vec<CisProfileInfo>> {
    let file = read_profiles_file(base)?;
    Ok(file
        .profiles
        .iter()
        .map(|profile| profile_info(base, profile))
        .collect())
}

pub fn save_profile(base: &Path, payload: CisSaveProfilePayload) -> CommandResult<CisProfileInfo> {
    let profile = normalize_profile(payload.profile)?;
    let mut file = read_profiles_file(base)?;

    let saved = if profile.id.is_empty() {
        let mut next = profile;
        next.id = Uuid::new_v4().to_string();
        if file.profiles.iter().any(|existing| existing.id == next.id) {
            return Err(CommandError::new(
                "CIS_DB_PROFILE_ID_CONFLICT",
                "生成连接配置 ID 冲突，请重试。",
                next.id,
            ));
        }
        file.profiles.push(next.clone());
        next
    } else {
        let Some(index) = file
            .profiles
            .iter()
            .position(|existing| existing.id == profile.id)
        else {
            return Err(CommandError::new(
                "CIS_DB_PROFILE_NOT_FOUND",
                "连接配置不存在，可能已被删除。",
                profile.id,
            ));
        };
        file.profiles[index] = profile.clone();
        profile
    };

    write_profiles_file(base, &file)?;

    if let Some(password) = payload.password {
        if password.is_empty() {
            delete_secret(base, &saved.id);
        } else {
            save_secret(base, &saved.id, &password)?;
        }
    }

    Ok(profile_info(base, &saved))
}

pub fn delete_profile(base: &Path, id: &str) -> CommandResult<()> {
    let id = id.trim();
    if !valid_profile_id(id) {
        return Err(CommandError::new(
            "CIS_DB_PROFILE_ID_INVALID",
            "连接配置 ID 不合法。",
            id,
        ));
    }
    let mut file = read_profiles_file(base)?;
    let before = file.profiles.len();
    file.profiles.retain(|profile| profile.id != id);
    if file.profiles.len() == before {
        return Err(CommandError::new(
            "CIS_DB_PROFILE_NOT_FOUND",
            "连接配置不存在，可能已被删除。",
            id,
        ));
    }
    write_profiles_file(base, &file)?;
    delete_secret(base, id);
    Ok(())
}

pub fn load_credentials(
    base: &Path,
    profile_id: &str,
    password_override: Option<&str>,
) -> CommandResult<(CisProfile, String)> {
    let file = read_profiles_file(base)?;
    let profile = file
        .profiles
        .into_iter()
        .find(|profile| profile.id == profile_id.trim())
        .ok_or_else(|| {
            CommandError::new(
                "CIS_DB_PROFILE_NOT_FOUND",
                "连接配置不存在，请重新选择或新建连接配置。",
                profile_id,
            )
        })?;

    let password = match password_override {
        Some(value) if !value.is_empty() => value.to_string(),
        _ => load_secret(base, &profile.id).ok_or_else(|| {
            CommandError::new(
                "CIS_DB_PASSWORD_MISSING",
                "尚未保存数据库密码，请先输入密码或保存连接配置。",
                format!("profileId={}", profile.id),
            )
        })?,
    };
    Ok((profile, password))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base(name: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("boomflow-cis-db-{name}-{stamp}"))
    }

    fn sample_profile(name: &str) -> CisProfile {
        CisProfile {
            id: String::new(),
            name: name.to_string(),
            host: "127.0.0.1".to_string(),
            port: 3306,
            user: "boomflow_ro".to_string(),
            database: "cadencelib".to_string(),
            charset: "gbk".to_string(),
            read_only: true,
            ssl: false,
        }
    }

    #[test]
    fn saves_updates_and_lists_profiles_without_password() {
        let base = temp_base("profiles");
        let created = save_profile(
            &base,
            CisSaveProfilePayload {
                profile: sample_profile("local"),
                password: None,
            },
        )
        .unwrap();
        assert!(!created.profile.id.is_empty());
        assert!(!created.has_password);

        let updated = save_profile(
            &base,
            CisSaveProfilePayload {
                profile: CisProfile {
                    id: created.profile.id.clone(),
                    name: "local-renamed".to_string(),
                    ..sample_profile("local")
                },
                password: None,
            },
        )
        .unwrap();
        assert_eq!(updated.profile.name, "local-renamed");

        let listed = list_profiles(&base).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].profile.name, "local-renamed");

        delete_profile(&base, &created.profile.id).unwrap();
        assert!(list_profiles(&base).unwrap().is_empty());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn rejects_invalid_profile_fields() {
        let base = temp_base("invalid");
        let mut profile = sample_profile("bad");
        profile.host = "  ".to_string();
        let err = save_profile(
            &base,
            CisSaveProfilePayload {
                profile,
                password: None,
            },
        )
        .unwrap_err();
        assert_eq!(err.code, "CIS_DB_HOST_REQUIRED");

        let mut profile = sample_profile("bad-charset");
        profile.charset = "latin1".to_string();
        let err = save_profile(
            &base,
            CisSaveProfilePayload {
                profile,
                password: None,
            },
        )
        .unwrap_err();
        assert_eq!(err.code, "CIS_DB_CHARSET_UNSUPPORTED");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn reports_missing_password_when_no_secret_saved() {
        let base = temp_base("missing-password");
        let created = save_profile(
            &base,
            CisSaveProfilePayload {
                profile: sample_profile("no-secret"),
                password: None,
            },
        )
        .unwrap();
        let err = load_credentials(&base, &created.profile.id, None).unwrap_err();
        assert_eq!(err.code, "CIS_DB_PASSWORD_MISSING");
        let _ = fs::remove_dir_all(base);
    }
}
