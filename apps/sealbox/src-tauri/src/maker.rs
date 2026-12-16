//! 制作模式：设置、扫描、生成交付包、历史记录。仅在 `maker` 特性下编译。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use seal_format::{pack, scan_source, IssuerSecret, PackOptions, Package, Stage, DEFAULT_EXCLUDES};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::{protect_window, source_view, AppState, Source, SourceView};

#[derive(Default)]
pub struct MakerState {
    cancel: Arc<AtomicBool>,
    busy: AtomicBool,
}

// ---------------- 设置 ----------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// 授权工具公钥（64 位十六进制）。
    pub issuer_pub: String,
    pub watermark: String,
    pub excludes: Vec<String>,
    pub last_output_dir: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            issuer_pub: String::new(),
            watermark: "{recipient} · {device} · {time}".into(),
            excludes: DEFAULT_EXCLUDES.iter().map(|s| s.to_string()).collect(),
            last_output_dir: None,
        }
    }
}

fn config_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(name))
}

/// 原子写入：同目录临时文件 + rename，并保留一份 .bak。
fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = fs::copy(path, path.with_extension("json.bak"));
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> Result<T, String> {
    match fs::read(path) {
        Ok(b) => {
            serde_json::from_slice(&b).map_err(|e| format!("{} 无法解析：{e}", path.display()))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.to_string()),
    }
}

fn load_settings(app: &AppHandle) -> Result<Settings, String> {
    read_json(&config_file(app, "settings.json")?)
}

fn parse_pub(s: &str) -> Result<[u8; 32], String> {
    hex::decode(s.trim())
        .ok()
        .and_then(|v| v.try_into().ok())
        .ok_or_else(|| "授权工具公钥格式不正确（应为 64 位十六进制）".to_string())
}

#[tauri::command]
pub fn maker_settings(app: AppHandle) -> Result<Settings, String> {
    load_settings(&app)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    let mut s = settings;
    s.issuer_pub = s.issuer_pub.trim().to_lowercase();
    if !s.issuer_pub.is_empty() {
        parse_pub(&s.issuer_pub)?;
    }
    s.excludes = s
        .excludes
        .iter()
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect();
    s.excludes.dedup();
    write_json(&config_file(&app, "settings.json")?, &s)?;
    Ok(s)
}

const ISSUER_HEADER: &str = "YTSEALBOX-ISSUER-V1";

/// 生成一对授权密钥：私钥保存到用户选择的位置（之后导入授权工具），公钥写入设置。
#[tauri::command]
pub async fn generate_issuer(app: AppHandle) -> Result<Option<Settings>, String> {
    let Some(f) = rfd::AsyncFileDialog::new()
        .set_title("保存授权私钥（请妥善保管，之后导入授权工具）")
        .set_file_name("云图SealBox-授权私钥.sealkey")
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let path = f.path().to_path_buf();
    if path.exists() {
        return Err("目标文件已存在，请换一个文件名，避免覆盖已有私钥".into());
    }
    let secret = IssuerSecret::generate().map_err(|e| e.to_string())?;
    fs::write(
        &path,
        format!("{ISSUER_HEADER}\n{}\n", hex::encode(secret.to_bytes())),
    )
    .map_err(|e| e.to_string())?;
    let mut s = load_settings(&app)?;
    s.issuer_pub = hex::encode(secret.public());
    save_settings(app, s).map(Some)
}

// ---------------- 打开交付包 ----------------

fn set_source(app: &AppHandle, state: &AppState, path: PathBuf) -> Result<SourceView, String> {
    let probe = Package::probe(&path).map_err(|e| e.to_string())?;
    let src = Source { path, probe };
    let view = source_view(&src);
    *state.source.lock().unwrap_or_else(|p| p.into_inner()) = Some(src);
    *state.package.write().unwrap_or_else(|p| p.into_inner()) = None;
    protect_window(app, false);
    Ok(view)
}

#[tauri::command]
pub async fn open_package(
    app: AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<Option<SourceView>, String> {
    let path = match path {
        Some(p) => PathBuf::from(p),
        None => match rfd::AsyncFileDialog::new()
            .set_title("打开交付包")
            .pick_file()
            .await
        {
            Some(f) => f.path().to_path_buf(),
            None => return Ok(None),
        },
    };
    set_source(&app, &state, path).map(Some)
}

#[tauri::command]
pub fn close_package(app: AppHandle, state: State<'_, AppState>) {
    *state.source.lock().unwrap_or_else(|p| p.into_inner()) = None;
    *state.package.write().unwrap_or_else(|p| p.into_inner()) = None;
    protect_window(&app, false);
}

// ---------------- 扫描 ----------------

#[tauri::command]
pub async fn pick_source(folder: bool) -> Option<String> {
    let d = rfd::AsyncFileDialog::new();
    let f = if folder {
        d.set_title("选择交付目录").pick_folder().await
    } else {
        d.set_title("选择文件").pick_file().await
    };
    f.map(|f| f.path().display().to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanEntryView {
    path: String,
    dir: bool,
    size: u64,
    export_only: bool,
}

#[derive(Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum ScanView {
    /// 拖入的是交付包本身。
    Package,
    Source {
        path: String,
        name: String,
        files: usize,
        dirs: usize,
        total: u64,
        export_only: usize,
        entries: Vec<ScanEntryView>,
        excluded: Vec<String>,
        skipped: Vec<String>,
    },
}

#[tauri::command]
pub async fn scan(app: AppHandle, path: String) -> Result<ScanView, String> {
    let p = PathBuf::from(&path);
    if p.is_file() && Package::probe(&p).is_ok() {
        return Ok(ScanView::Package);
    }
    let excludes = load_settings(&app)?.excludes;
    let r = tauri::async_runtime::spawn_blocking(move || scan_source(&p, &excludes))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let name = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let files = r.entries.iter().filter(|e| !e.dir).count();
    Ok(ScanView::Source {
        name,
        files,
        dirs: r.entries.len() - files,
        total: r.entries.iter().map(|e| e.size).sum(),
        export_only: r
            .entries
            .iter()
            .filter(|e| !e.dir && !e.previewable)
            .count(),
        entries: r
            .entries
            .into_iter()
            .map(|e| ScanEntryView {
                export_only: !e.dir && !e.previewable,
                path: e.path,
                dir: e.dir,
                size: e.size,
            })
            .collect(),
        excluded: r.excluded,
        skipped: r.skipped,
        path,
    })
}

// ---------------- 查看器模板 ----------------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TargetView {
    id: &'static str,
    label: &'static str,
    ext: &'static str,
    available: bool,
}

const TARGETS: &[(&str, &str, &str, &str)] = &[
    (
        "windows",
        "Windows",
        "sealbox-viewer-windows-x64.exe",
        ".exe",
    ),
    ("linux", "Linux", "sealbox-viewer-linux-x64", ""),
    // macOS：模板是已 ad-hoc 签名的 .app 目录，输出 zip（见 DECISIONS D13）。
    ("macos", "macOS", "sealbox-viewer-macos.app", ".zip"),
];

fn template_ok(id: &str, p: &Path) -> bool {
    if id == "macos" {
        p.is_dir() && seal_macapp::check_template(p).is_ok()
    } else {
        p.is_file()
    }
}

fn template_path(app: &AppHandle, id: &str) -> Option<PathBuf> {
    let (_, _, file, _) = TARGETS.iter().find(|t| t.0 == id)?;
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("SEALBOX_TEMPLATES") {
        dirs.push(d.into());
    }
    if let Ok(d) = app.path().resource_dir() {
        dirs.push(d.join("templates"));
    }
    if let Some(d) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.join("templates")))
    {
        dirs.push(d);
    }
    if let Some(p) = dirs
        .iter()
        .map(|d| d.join(file))
        .find(|p| template_ok(id, p))
    {
        return Some(p);
    }
    // 安装包里的 macOS 模板是 zip（.app 目录放进另一个应用包会干扰签名），首次使用时解压到缓存目录。
    if id == "macos" {
        let zip = dirs
            .iter()
            .map(|d| d.join(format!("{file}.zip")))
            .find(|p| p.is_file())?;
        let cache = app
            .path()
            .app_cache_dir()
            .ok()?
            .join("templates")
            .join(app.package_info().version.to_string());
        std::fs::create_dir_all(&cache).ok()?;
        return seal_macapp::extract_template(&zip, &cache).ok();
    }
    // 开发环境：同平台直接用 target/release 下的「仅查看」构建。
    if cfg!(debug_assertions) {
        let native = if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "linux") {
            "linux"
        } else {
            ""
        };
        if native == id {
            let p = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../target/release")
                .join(if cfg!(windows) {
                    "sealbox.exe"
                } else {
                    "sealbox"
                });
            if p.is_file() && seal_format::Package::probe(&p).is_err() {
                return Some(p);
            }
        }
    }
    None
}

#[tauri::command]
pub fn targets(app: AppHandle) -> Vec<TargetView> {
    TARGETS
        .iter()
        .map(|(id, label, _, ext)| TargetView {
            id,
            label,
            ext,
            available: template_path(&app, id).is_some(),
        })
        .collect()
}

// ---------------- 生成 ----------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildRequest {
    source: String,
    title: String,
    recipient: String,
    watermark: String,
    password: Option<String>,
    view_until: Option<i64>,
    target: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProgressMsg {
    stage: &'static str,
    done: u64,
    total: u64,
    current: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub time: i64,
    pub title: String,
    pub recipient: String,
    pub package_id: String,
    pub output: String,
    pub target: String,
    pub files: usize,
    pub plain_bytes: u64,
    pub output_bytes: u64,
    pub password: bool,
}

fn sanitize_file_name(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if r#"<>:"/\|?*"#.contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let t = t.trim().trim_end_matches('.').to_string();
    if t.is_empty() {
        "交付包".into()
    } else {
        t
    }
}

#[tauri::command]
pub async fn build(
    app: AppHandle,
    maker: State<'_, MakerState>,
    req: BuildRequest,
    on_progress: Channel<ProgressMsg>,
) -> Result<Option<HistoryItem>, String> {
    if maker.busy.swap(true, Ordering::SeqCst) {
        return Err("正在生成另一个交付包".into());
    }
    let res = build_inner(&app, &maker, req, on_progress).await;
    maker.busy.store(false, Ordering::SeqCst);
    res
}

async fn build_inner(
    app: &AppHandle,
    maker: &MakerState,
    req: BuildRequest,
    on_progress: Channel<ProgressMsg>,
) -> Result<Option<HistoryItem>, String> {
    let mut settings = load_settings(app)?;
    if settings.issuer_pub.is_empty() {
        return Err("还没有配置授权工具公钥，请先到「设置」中配置".into());
    }
    let issuer_pub = parse_pub(&settings.issuer_pub)?;
    let (_, _, _, ext) = TARGETS
        .iter()
        .find(|t| t.0 == req.target)
        .ok_or("不支持的目标平台")?;
    let template =
        template_path(app, &req.target).ok_or("缺少该平台的查看器模板，请重新安装云图SealBox")?;
    let title = if req.title.trim().is_empty() {
        "交付包".to_string()
    } else {
        req.title.trim().to_string()
    };

    let mut dialog = rfd::AsyncFileDialog::new()
        .set_title("保存交付包")
        .set_file_name(format!(
            "{}{}{ext}",
            sanitize_file_name(&title),
            if req.target == "macos" { "-macOS" } else { "" }
        ));
    if let Some(d) = &settings.last_output_dir {
        dialog = dialog.set_directory(d);
    }
    let Some(out) = dialog.save_file().await else {
        return Ok(None);
    };
    let out = out.path().to_path_buf();
    let src = PathBuf::from(&req.source);
    if out.starts_with(&src) {
        return Err("不能把交付包保存到被打包的目录里面".into());
    }

    let mut opts = PackOptions::new(title.clone(), issuer_pub);
    opts.recipient = req.recipient.trim().to_string();
    opts.watermark = if req.watermark.trim().is_empty() {
        settings.watermark.clone()
    } else {
        req.watermark.clone()
    };
    opts.password = req.password.clone().filter(|p| !p.is_empty());
    opts.view_until = req.view_until;
    opts.excludes = settings.excludes.clone();

    maker.cancel.store(false, Ordering::SeqCst);
    let cancel = maker.cancel.clone();
    let out2 = out.clone();
    let is_mac = req.target == "macos";
    let summary = tauri::async_runtime::spawn_blocking(move || {
        let mut last = Instant::now() - std::time::Duration::from_secs(1);
        let mut cb = |p: &seal_format::Progress| {
            if last.elapsed().as_millis() >= 100 || p.stage != Stage::Encrypt {
                last = Instant::now();
                let stage = match p.stage {
                    Stage::Scan => "scan",
                    Stage::Encrypt => "encrypt",
                    Stage::Finish => "finish",
                };
                let _ = on_progress.send(ProgressMsg {
                    stage,
                    done: p.done_bytes,
                    total: p.total_bytes,
                    current: p.current.clone(),
                });
            }
            !cancel.load(Ordering::SeqCst)
        };
        if is_mac {
            seal_macapp::pack_app_zip(&src, &out2, &template, &opts, &mut cb)
                .map_err(|e| e.to_string())
        } else {
            pack(&src, &out2, Some(&template), &opts, &mut cb).map_err(|e| e.to_string())
        }
    })
    .await
    .map_err(|e| e.to_string())??;

    let item = HistoryItem {
        time: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0),
        title,
        recipient: req.recipient,
        package_id: summary.package_id,
        output: out.display().to_string(),
        target: req.target,
        files: summary.files,
        plain_bytes: summary.plain_bytes,
        output_bytes: summary.output_bytes,
        password: req.password.is_some_and(|p| !p.is_empty()),
    };
    let hf = config_file(app, "history.json")?;
    let mut hist: Vec<HistoryItem> = read_json(&hf).unwrap_or_default();
    hist.insert(0, item.clone());
    hist.truncate(500);
    write_json(&hf, &hist)?;
    settings.last_output_dir = out.parent().map(|p| p.display().to_string());
    let _ = write_json(&config_file(app, "settings.json")?, &settings);
    Ok(Some(item))
}

#[tauri::command]
pub fn cancel_build(maker: State<'_, MakerState>) {
    maker.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub fn history(app: AppHandle) -> Result<Vec<HistoryItem>, String> {
    read_json(&config_file(&app, "history.json")?)
}

/// 在文件管理器中显示生成的交付包。
#[tauri::command]
pub fn reveal(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err("文件已不存在".into());
    }
    // explorer 自己解析命令行：「/select,」和路径必须写成一个参数，路径加引号（含逗号、空格时才能定位）。
    #[cfg(windows)]
    let r = {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", p.display()))
            .spawn()
    };
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg("-R").arg(&p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open")
        .arg(p.parent().unwrap_or(&p))
        .spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn file_names() {
        assert_eq!(
            super::sanitize_file_name("二期:交付/华东?"),
            "二期_交付_华东_"
        );
        assert_eq!(super::sanitize_file_name("  ..."), "交付包");
    }
}

/// 下载并安装新版本后重启（强制升级与可选升级共用）。
#[tauri::command]
pub async fn update_install(
    app: AppHandle,
    on_progress: Channel<seal_update::app::InstallProgress>,
) -> Result<(), String> {
    seal_update::app::install(app, &seal_update::app::MAKER, on_progress).await
}
