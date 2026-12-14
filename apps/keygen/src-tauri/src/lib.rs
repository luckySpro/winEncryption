//! 云图SealBox 授权工具。
//!
//! 授权私钥用口令（Argon2id）加密后保存在本机配置目录；解锁后只在内存中保留，15 分钟无操作自动锁定。
//! 签发记录只追加，可导出 CSV。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use seal_crypto::{Argon2Params, IssuerSecret, Key, ViewSlot};
use seal_license::{License, Request};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

const AUTO_LOCK: Duration = Duration::from_secs(15 * 60);
const ISSUER_HEADER: &str = "YTSEALBOX-ISSUER-V1";
/// 口令包裹私钥时使用的固定 AAD（与交付包无关）。
const STORE_ID: [u8; 16] = *b"ytsb-issuer-v1\0\0";

#[derive(Default)]
struct Keygen {
    secret: Mutex<Option<(IssuerSecret, Instant)>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredKey {
    public_key: String,
    salt: String,
    m_kib: u32,
    t: u32,
    p: u32,
    wrapped: String,
    created: i64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct IssuedItem {
    time: i64,
    package_id: String,
    device: String,
    expires: u32,
    note: String,
    license: String,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(name))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = fs::copy(path, path.with_extension("bak"));
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn load_stored(app: &AppHandle) -> Result<Option<StoredKey>, String> {
    match fs::read(file(app, "issuer.json")?) {
        Ok(b) => serde_json::from_slice(&b)
            .map(Some)
            .map_err(|e| format!("授权密钥文件损坏：{e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn store_secret(
    app: &AppHandle,
    secret: &IssuerSecret,
    passphrase: &str,
) -> Result<StoredKey, String> {
    if passphrase.chars().count() < 8 {
        return Err("保护口令至少 8 位".into());
    }
    let params = Argon2Params::default();
    let slot = ViewSlot::with_password(&Key(secret.to_bytes()), &STORE_ID, passphrase, params)
        .map_err(|e| e.to_string())?;
    let ViewSlot::Password {
        salt,
        params,
        wrapped,
    } = slot
    else {
        unreachable!()
    };
    let s = StoredKey {
        public_key: hex::encode(secret.public()),
        salt: hex::encode(salt),
        m_kib: params.m_kib,
        t: params.t,
        p: params.p,
        wrapped: hex::encode(wrapped),
        created: now(),
    };
    write_atomic(
        &file(app, "issuer.json")?,
        &serde_json::to_vec_pretty(&s).unwrap(),
    )?;
    Ok(s)
}

fn unwrap_stored(s: &StoredKey, passphrase: &str) -> Result<IssuerSecret, String> {
    let bad = || "授权密钥文件损坏".to_string();
    let slot = ViewSlot::Password {
        salt: hex::decode(&s.salt)
            .ok()
            .and_then(|v| v.try_into().ok())
            .ok_or_else(bad)?,
        params: Argon2Params {
            m_kib: s.m_kib,
            t: s.t,
            p: s.p,
        },
        wrapped: hex::decode(&s.wrapped).map_err(|_| bad())?,
    };
    let k = slot
        .unlock(&STORE_ID, Some(passphrase))
        .map_err(|_| "口令不正确".to_string())?;
    let secret = IssuerSecret::from_bytes(k.0);
    if hex::encode(secret.public()) != s.public_key {
        return Err(bad());
    }
    Ok(secret)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    mode: &'static str,
    maker: bool,
    version: &'static str,
    device: String,
    source: Option<()>,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        mode: "issuer",
        maker: false,
        version: env!("CARGO_PKG_VERSION"),
        device: String::new(),
        source: None,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    configured: bool,
    unlocked: bool,
    public_key: String,
    created: i64,
    /// 距离自动锁定的秒数。
    lock_in: u64,
}

fn status_of(app: &AppHandle, kg: &Keygen) -> Result<Status, String> {
    let stored = load_stored(app)?;
    let mut g = kg.secret.lock().unwrap_or_else(|p| p.into_inner());
    if g.as_ref().is_some_and(|(_, t)| t.elapsed() > AUTO_LOCK) {
        *g = None;
    }
    Ok(Status {
        configured: stored.is_some(),
        unlocked: g.is_some(),
        public_key: stored
            .as_ref()
            .map(|s| s.public_key.clone())
            .unwrap_or_default(),
        created: stored.map(|s| s.created).unwrap_or(0),
        lock_in: g
            .as_ref()
            .map(|(_, t)| AUTO_LOCK.saturating_sub(t.elapsed()).as_secs())
            .unwrap_or(0),
    })
}

#[tauri::command]
fn status(app: AppHandle, kg: State<'_, Keygen>) -> Result<Status, String> {
    status_of(&app, &kg)
}

/// 新建授权密钥，或导入制作端生成的 .sealkey 私钥文件。
#[tauri::command]
async fn setup(
    app: AppHandle,
    kg: State<'_, Keygen>,
    passphrase: String,
    import: bool,
) -> Result<Option<Status>, String> {
    if load_stored(&app)?.is_some() {
        return Err("已经有授权密钥。为避免误覆盖，请先备份并手动删除旧密钥文件".into());
    }
    let secret = if import {
        let Some(f) = rfd::AsyncFileDialog::new()
            .set_title("导入授权私钥")
            .add_filter("授权私钥", &["sealkey"])
            .pick_file()
            .await
        else {
            return Ok(None);
        };
        let text = fs::read_to_string(f.path()).map_err(|e| e.to_string())?;
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        if lines.next() != Some(ISSUER_HEADER) {
            return Err("不是云图SealBox 授权私钥文件".into());
        }
        let b: [u8; 32] = lines
            .next()
            .and_then(|l| hex::decode(l).ok())
            .and_then(|v| v.try_into().ok())
            .ok_or("私钥文件内容无效")?;
        IssuerSecret::from_bytes(b)
    } else {
        IssuerSecret::generate().map_err(|e| e.to_string())?
    };
    let pass = passphrase.clone();
    let app2 = app.clone();
    let secret = tauri::async_runtime::spawn_blocking(move || {
        store_secret(&app2, &secret, &pass).map(|_| secret)
    })
    .await
    .map_err(|e| e.to_string())??;
    *kg.secret.lock().unwrap_or_else(|p| p.into_inner()) = Some((secret, Instant::now()));
    status_of(&app, &kg).map(Some)
}

#[tauri::command]
async fn unlock(
    app: AppHandle,
    kg: State<'_, Keygen>,
    passphrase: String,
) -> Result<Status, String> {
    let stored = load_stored(&app)?.ok_or("还没有授权密钥")?;
    let secret = tauri::async_runtime::spawn_blocking(move || unwrap_stored(&stored, &passphrase))
        .await
        .map_err(|e| e.to_string())??;
    *kg.secret.lock().unwrap_or_else(|p| p.into_inner()) = Some((secret, Instant::now()));
    status_of(&app, &kg)
}

#[tauri::command]
fn lock(app: AppHandle, kg: State<'_, Keygen>) -> Result<Status, String> {
    *kg.secret.lock().unwrap_or_else(|p| p.into_inner()) = None;
    status_of(&app, &kg)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RequestInfo {
    package_id: String,
    device: String,
    time: u32,
}

#[tauri::command]
fn parse_request(code: String) -> Result<RequestInfo, String> {
    let r = Request::decode(&code).map_err(|e| e.to_string())?;
    Ok(RequestInfo {
        package_id: hex::encode(r.package_id()),
        device: r.device_code(),
        time: r.time,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Issued {
    license: String,
    device: String,
    expires: u32,
}

fn read_log(app: &AppHandle) -> Result<Vec<IssuedItem>, String> {
    match fs::read(file(app, "issued.json")?) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("签发记录损坏：{e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}

/// 签发授权码。`days` 为 0 表示不过期。
#[tauri::command]
fn issue(
    app: AppHandle,
    kg: State<'_, Keygen>,
    code: String,
    days: u32,
    note: String,
) -> Result<Issued, String> {
    let req = Request::decode(&code).map_err(|e| e.to_string())?;
    let mut g = kg.secret.lock().unwrap_or_else(|p| p.into_inner());
    let Some((secret, t)) = g.as_mut() else {
        return Err("请先解锁授权密钥".into());
    };
    if t.elapsed() > AUTO_LOCK {
        *g = None;
        return Err("授权密钥已自动锁定，请重新解锁".into());
    }
    *t = Instant::now();
    let n = now() as u32;
    let expires = if days == 0 {
        0
    } else {
        n.saturating_add(days.saturating_mul(86_400))
    };
    let lic = License::issue(secret, &req, n, expires).map_err(|e| e.to_string())?;
    drop(g);
    let code = lic.encode();
    let mut log = read_log(&app)?;
    log.insert(
        0,
        IssuedItem {
            time: now(),
            package_id: hex::encode(req.package_id()),
            device: req.device_code(),
            expires,
            note: note.trim().to_string(),
            license: code.clone(),
        },
    );
    write_atomic(
        &file(&app, "issued.json")?,
        &serde_json::to_vec_pretty(&log).unwrap(),
    )?;
    Ok(Issued {
        license: code,
        device: req.device_code(),
        expires,
    })
}

#[tauri::command]
fn issued_log(app: AppHandle) -> Result<Vec<IssuedItem>, String> {
    read_log(&app)
}

/// 导出签发记录为 CSV（UTF-8 带 BOM，Excel 可直接打开）。
#[tauri::command]
async fn export_log(app: AppHandle) -> Result<Option<String>, String> {
    let log = read_log(&app)?;
    let Some(f) = rfd::AsyncFileDialog::new()
        .set_title("导出签发记录")
        .set_file_name("签发记录.csv")
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("\u{feff}时间,包 ID,设备码,过期时间,备注\n");
    for i in &log {
        out += &format!(
            "{},{},{},{},{}\n",
            i.time,
            i.package_id,
            i.device,
            if i.expires == 0 {
                "不过期".into()
            } else {
                i.expires.to_string()
            },
            esc(&i.note)
        );
    }
    fs::write(f.path(), out).map_err(|e| e.to_string())?;
    Ok(Some(f.path().display().to_string()))
}

/// 备份加密后的授权密钥文件（仍需口令才能使用）。
#[tauri::command]
async fn backup(app: AppHandle) -> Result<Option<String>, String> {
    let src = file(&app, "issuer.json")?;
    if !src.exists() {
        return Err("还没有授权密钥".into());
    }
    let Some(f) = rfd::AsyncFileDialog::new()
        .set_title("备份授权密钥（已用口令加密）")
        .set_file_name("云图SealBox-授权密钥备份.json")
        .save_file()
        .await
    else {
        return Ok(None);
    };
    fs::copy(&src, f.path()).map_err(|e| e.to_string())?;
    Ok(Some(f.path().display().to_string()))
}

pub fn run() {
    tauri::Builder::default()
        .manage(Keygen::default())
        .plugin(seal_update::app::plugin())
        .invoke_handler(tauri::generate_handler![
            seal_update::app::update_check,
            seal_update::app::update_open_page,
            update_install,
            app_info,
            status,
            setup,
            unlock,
            lock,
            parse_request,
            issue,
            issued_log,
            export_log,
            backup
        ])
        .run(tauri::generate_context!())
        .expect("启动授权工具失败");
}

/// 下载并安装授权工具的新版本后重启。
#[tauri::command]
async fn update_install(
    app: tauri::AppHandle,
    on_progress: tauri::ipc::Channel<seal_update::app::InstallProgress>,
) -> Result<(), String> {
    seal_update::app::install(app, &seal_update::app::KEYGEN, on_progress).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_key_roundtrip() {
        let secret = IssuerSecret::generate().unwrap();
        let params = Argon2Params {
            m_kib: 256,
            t: 1,
            p: 1,
        };
        let ViewSlot::Password {
            salt,
            params,
            wrapped,
        } = ViewSlot::with_password(&Key(secret.to_bytes()), &STORE_ID, "correct horse", params)
            .unwrap()
        else {
            panic!()
        };
        let s = StoredKey {
            public_key: hex::encode(secret.public()),
            salt: hex::encode(salt),
            m_kib: params.m_kib,
            t: params.t,
            p: params.p,
            wrapped: hex::encode(wrapped),
            created: 0,
        };
        assert_eq!(
            unwrap_stored(&s, "correct horse").unwrap().public(),
            secret.public()
        );
        assert!(unwrap_stored(&s, "wrong").is_err());
    }
}
