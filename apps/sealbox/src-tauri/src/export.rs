//! 完整导出：生成申请码、验证授权码、按原目录结构导出。查看模式与制作模式都可用。

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use seal_license::{License, Request};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::State;

use crate::AppState;

#[derive(Default)]
pub struct ExportState {
    cancel: Arc<AtomicBool>,
    /// 本次运行中已验证的授权（到期时间，0 = 不过期）。
    licensed: std::sync::Mutex<Option<u32>>,
}

fn now() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0)
}

/// 判断授权是否过期用的时间：不会因调回系统时钟而倒退（见 DECISIONS D14）。
fn trusted_now(p: &seal_format::Package) -> u32 {
    seal_device::monotonic_now(&p.package_id(), p.manifest().created).clamp(0, u32::MAX as i64)
        as u32
}

fn pkg(state: &AppState) -> Result<Arc<seal_format::Package>, String> {
    state.package().ok_or_else(|| "交付包尚未打开".to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestView {
    code: String,
    device: String,
}

/// 生成本机申请码。首次调用会在系统保护的位置创建设备密钥。
#[tauri::command]
pub async fn export_request(state: State<'_, AppState>) -> Result<RequestView, String> {
    let p = pkg(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let fp = seal_device::fingerprint(&p.package_id()).map_err(|e| e.to_string())?;
        let device_pub = seal_device::device_public().map_err(|e| e.to_string())?;
        let req = Request {
            epk: p.export_epk(),
            fingerprint: fp,
            device_pub,
            time: now(),
        };
        Ok(RequestView {
            code: req.encode(),
            device: req.device_code(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LicenseView {
    issued: u32,
    expires: u32,
}

/// 验证授权码：必须属于这个交付包、这台设备，并且未过期。
#[tauri::command]
pub async fn export_unlock(
    state: State<'_, AppState>,
    export: State<'_, ExportState>,
    code: String,
) -> Result<LicenseView, String> {
    let p = pkg(&state)?;
    let lic = License::decode(&code).map_err(|e| e.to_string())?;
    let (lic, p) = tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        let fp = seal_device::fingerprint(&p.package_id()).map_err(|e| e.to_string())?;
        let secret = seal_device::device_secret().map_err(|e| e.to_string())?;
        let key = lic
            .accept(&p.package_id(), &fp, &secret, trusted_now(&p))
            .map_err(|e| e.to_string())?;
        p.set_export_key(key)
            .map_err(|_| "授权码与交付包不匹配（可能使用了错误的授权密钥签发）".to_string())?;
        Ok((lic, p))
    })
    .await
    .map_err(|e| e.to_string())??;
    drop(p);
    *export.licensed.lock().unwrap_or_else(|e| e.into_inner()) = Some(lic.expires);
    Ok(LicenseView {
        issued: lic.issued,
        expires: lic.expires,
    })
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ExportProgress {
    done: u64,
    total: u64,
    current: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    dir: String,
    files: usize,
    bytes: u64,
    renamed: usize,
}

/// 导出文件夹名：替换各系统不允许的字符，去掉首尾空格和末尾的点（Windows 会悄悄去掉，
/// 导致返回的路径与实际不符），避开 CON、NUL 等保留名；为空时用「交付包导出」。
pub(crate) fn export_dir_name(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| {
            if r#"<>:"/\|?*"#.contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let s = s.trim().trim_end_matches(['.', ' ']).trim_start();
    if s.is_empty() {
        return "交付包导出".into();
    }
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        format!("{s}_导出")
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::export_dir_name as n;
    #[test]
    fn dir_names() {
        assert_eq!(n("项目v1.0."), "项目v1.0");
        assert_eq!(n("..."), "交付包导出");
        assert_eq!(n("   "), "交付包导出");
        assert_eq!(n("a/b:c?"), "a_b_c_");
        assert_eq!(n("con"), "con_导出");
        assert_eq!(n("COM1.txt"), "COM1.txt_导出");
        assert_eq!(n(" 二期交付 . "), "二期交付");
        assert_eq!(n("Console"), "Console");
    }
}

/// 选择位置后，在其中新建以交付包名称命名的文件夹并导出全部文件（逐个校验 SHA-256）。
#[tauri::command]
pub async fn export_all(
    state: State<'_, AppState>,
    export: State<'_, ExportState>,
    on_progress: Channel<ExportProgress>,
) -> Result<Option<ExportResult>, String> {
    let p = pkg(&state)?;
    let licensed = *export.licensed.lock().unwrap_or_else(|e| e.into_inner());
    match licensed {
        Some(exp) if exp == 0 || trusted_now(&p) <= exp => {}
        Some(_) => return Err("授权码已过期，请重新申请".into()),
        None => return Err("需要先验证授权码".into()),
    }
    if !p.has_export_key() {
        return Err("需要先验证授权码".into());
    }
    let Some(dir) = rfd::AsyncFileDialog::new()
        .set_title("选择导出位置")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let base = export_dir_name(&p.manifest().title);
    let mut dest: PathBuf = dir.path().join(&base);
    let mut n = 2;
    while dest.exists() {
        dest = dir.path().join(format!("{base} ({n})"));
        n += 1;
    }
    export.cancel.store(false, Ordering::SeqCst);
    let cancel = export.cancel.clone();
    let total = p.manifest().total_size();
    let dest2 = dest.clone();
    let rep = tauri::async_runtime::spawn_blocking(move || {
        let mut last = Instant::now();
        p.export_all(&dest2, &mut |path, done| {
            if last.elapsed().as_millis() >= 100 {
                last = Instant::now();
                let _ = on_progress.send(ExportProgress {
                    done,
                    total,
                    current: path.to_string(),
                });
            }
            !cancel.load(Ordering::SeqCst)
        })
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    Ok(Some(ExportResult {
        dir: dest.display().to_string(),
        files: rep.files,
        bytes: rep.bytes,
        renamed: rep.renamed,
    }))
}

#[tauri::command]
pub fn export_cancel(export: State<'_, ExportState>) {
    export.cancel.store(true, Ordering::SeqCst);
}

/// 打开导出后的文件夹。
#[tauri::command]
pub fn reveal_dir(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.is_dir() {
        return Err("文件夹已不存在".into());
    }
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(&p).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(&p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(&p).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}
