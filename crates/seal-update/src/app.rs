//! 应用端：Tauri 命令（检查升级、下载安装并重启、打开下载页）。制作端与授权工具共用。
//!
//! - 先取官方地址，失败再取镜像；单次 10 秒超时，策略文件不超过 64 KB。
//! - `SEALBOX_UPDATE_BASE` 可指向本地目录或测试服务器，方便验证整个升级过程。
//! - 交付给接收方的「仅查看」程序不包含本模块：交付包是一次性产物，不在接收方电脑上升级。

use crate::{evaluate, merge, verify_policy, Policy, Status};
use serde::Serialize;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::UpdaterExt;

const REPO: &str = "luckySpro/winEncryption";
const MAX_POLICY: usize = 64 * 1024;

/// 各应用的更新清单文件名（同一个 Release 中并存）。
pub struct Product {
    pub latest_json: &'static str,
}
pub const MAKER: Product = Product {
    latest_json: "latest.json",
};
pub const KEYGEN: Product = Product {
    latest_json: "latest-keygen.json",
};

fn bases() -> Vec<String> {
    if let Ok(b) = std::env::var("SEALBOX_UPDATE_BASE") {
        return vec![b.trim_end_matches('/').to_string()];
    }
    let official = format!("https://github.com/{REPO}/releases/latest/download");
    vec![official.clone(), format!("https://gh-proxy.com/{official}")]
}

pub fn download_page() -> String {
    format!("https://github.com/{REPO}/releases/latest")
}

async fn fetch(client: &reqwest::Client, base: &str, name: &str) -> Option<Vec<u8>> {
    if !base.contains("://") {
        let b = std::fs::read(std::path::Path::new(base).join(name)).ok()?;
        return (b.len() <= MAX_POLICY).then_some(b);
    }
    let r = client.get(format!("{base}/{name}")).send().await.ok()?;
    if !r.status().is_success() || r.content_length().is_some_and(|l| l as usize > MAX_POLICY) {
        return None;
    }
    let b = r.bytes().await.ok()?;
    (b.len() <= MAX_POLICY).then(|| b.to_vec())
}

fn pubkey<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    app.config()
        .plugins
        .0
        .get("updater")?
        .get("pubkey")?
        .as_str()
        .map(str::to_string)
}

fn cache_file<R: Runtime>(app: &AppHandle<R>) -> Option<std::path::PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("update-policy.json"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateView {
    status: Status,
    current: String,
    latest: Option<String>,
    minimum: Option<String>,
    notes: String,
    /// 本次是否成功取得并验证了新的策略（失败时沿用缓存，状态可能仍为 required）。
    fresh: bool,
    download_page: String,
}

/// 检查升级。网络或签名失败时只用此前验证过的缓存，绝不因失败而强制。
#[tauri::command]
pub async fn update_check<R: Runtime>(app: AppHandle<R>) -> Result<UpdateView, String> {
    let current = app.package_info().version.to_string();
    let key = pubkey(&app);
    let cache = cache_file(&app);
    let cached: Option<Policy> = cache
        .as_ref()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok());
    let mut fresh = None;
    if let Some(key) = key.filter(|k| !k.is_empty()) {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| e.to_string())?;
        for base in bases() {
            let (Some(json), Some(sig)) = (
                fetch(&client, &base, "policy.json").await,
                fetch(&client, &base, "policy.json.sig").await,
            ) else {
                continue;
            };
            if let Ok(p) = verify_policy(&json, &String::from_utf8_lossy(&sig), &key) {
                fresh = Some(p);
                break;
            }
        }
    }
    let got = fresh.is_some();
    let merged = merge(cached.clone(), fresh);
    if got && merged != cached {
        if let (Some(path), Some(p)) = (&cache, &merged) {
            if let Some(d) = path.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let tmp = path.with_extension("tmp");
            if std::fs::write(&tmp, serde_json::to_vec(p).unwrap_or_default()).is_ok() {
                let _ = std::fs::rename(&tmp, path);
            }
        }
    }
    Ok(UpdateView {
        status: evaluate(&current, merged.as_ref()),
        current,
        latest: merged.as_ref().map(|p| p.version.clone()),
        minimum: merged.as_ref().map(|p| p.minimum.clone()),
        notes: merged.map(|p| p.notes).unwrap_or_default(),
        fresh: got,
        download_page: download_page(),
    })
}

#[derive(Clone, Serialize)]
pub struct InstallProgress {
    done: u64,
    total: Option<u64>,
}

/// 下载、验签（Tauri updater 用同一把公钥）、安装并重启。
pub async fn install<R: Runtime>(
    app: AppHandle<R>,
    product: &Product,
    on_progress: Channel<InstallProgress>,
) -> Result<(), String> {
    let mut last = String::from("没有可用的升级");
    for base in bases() {
        let Ok(url) = format!("{base}/{}", product.latest_json).parse() else {
            continue;
        };
        let updater = app
            .updater_builder()
            .endpoints(vec![url])
            .and_then(|b| b.timeout(Duration::from_secs(600)).build());
        let updater = match updater {
            Ok(u) => u,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        match updater.check().await {
            Ok(Some(update)) => {
                let mut done = 0u64;
                update
                    .download_and_install(
                        |n, total| {
                            done += n as u64;
                            let _ = on_progress.send(InstallProgress { done, total });
                        },
                        || {},
                    )
                    .await
                    .map_err(describe)?;
                // Windows：插件启动 NSIS 安装器后已用 process::exit 退出，由安装器（passive）负责重启，
                // 走不到这里；macOS / Linux 替换完成后由我们重启。
                #[cfg(not(windows))]
                app.restart();
                #[cfg(windows)]
                app.exit(0);
                #[cfg(windows)]
                return Ok(());
            }
            Ok(None) => last = "已是最新版本".into(),
            Err(e) => last = describe(e),
        }
    }
    Err(last)
}

/// 把升级插件的错误转成界面能翻译的中文原文（其余保留原文，便于诊断）。
fn describe(e: tauri_plugin_updater::Error) -> String {
    use tauri_plugin_updater::Error as E;
    match e {
        E::Minisign(_) | E::SignatureUtf8(_) | E::Base64(_) => {
            "升级包签名校验失败，已停止安装".into()
        }
        E::Reqwest(_) | E::Network(_) => "下载升级包失败，请检查网络后重试".into(),
        other => other.to_string(),
    }
}

/// 用系统浏览器打开下载页（升级失败时的退路）。
#[tauri::command]
pub fn update_open_page() -> Result<(), String> {
    let url = download_page();
    #[cfg(windows)]
    let r = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &url])
        .spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// Tauri updater 插件（公钥从 tauri.conf.json 的 plugins.updater.pubkey 读取）。
pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R, tauri_plugin_updater::Config> {
    tauri_plugin_updater::Builder::new().build()
}
