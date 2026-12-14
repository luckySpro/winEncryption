//! 云图SealBox 桌面应用。
//!
//! 启动时检查自身可执行文件末尾是否带有交付包数据：
//! - 带数据：锁定的查看模式，只能浏览、预览、申请导出。
//! - 不带数据：制作模式（需要 `maker` 特性）；交付包里的「仅查看」版本没有这个模式。

mod protocol;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use seal_format::{EntryKind, KeyClass, Package, Probe};
use serde::Serialize;
use tauri::{Manager, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// 双击交付包启动，锁定只读。
    Viewer,
    /// 安装的应用，可制作也可打开交付包。
    Maker,
    /// 仅查看版本但没有找到数据（文件不完整）。
    Broken,
}

struct Source {
    path: PathBuf,
    probe: Probe,
}

pub struct AppState {
    mode: Mode,
    source: Mutex<Option<Source>>,
    package: RwLock<Option<Arc<Package>>>,
    device: String,
}

impl AppState {
    pub(crate) fn package(&self) -> Option<Arc<Package>> {
        self.package
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SourceView {
    path: String,
    package_id: String,
    needs_password: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    mode: Mode,
    maker: bool,
    version: &'static str,
    device: String,
    source: Option<SourceView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EntryView {
    path: String,
    dir: bool,
    size: u64,
    mtime: i64,
    export_only: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PackageView {
    package_id: String,
    title: String,
    recipient: String,
    watermark: String,
    created: i64,
    view_until: Option<i64>,
    file_count: usize,
    total_size: u64,
    entries: Vec<EntryView>,
}

fn source_view(s: &Source) -> SourceView {
    SourceView {
        path: s.path.display().to_string(),
        package_id: s.probe.package_id.clone(),
        needs_password: s.probe.needs_password,
    }
}

/// 临时设备短码（M5 换成正式设备指纹）。
fn device_code() -> String {
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    let h = seal_crypto::sha256(format!("yuntu-sealbox/{host}/{user}").as_bytes());
    let s = hex::encode_upper(&h[..3]);
    format!("{}-{}", &s[..4], &s[4..])
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[tauri::command]
fn app_info(state: State<'_, AppState>) -> AppInfo {
    let src = state.source.lock().unwrap_or_else(|p| p.into_inner());
    AppInfo {
        mode: state.mode,
        maker: cfg!(feature = "maker"),
        version: env!("CARGO_PKG_VERSION"),
        device: state.device.clone(),
        source: src.as_ref().map(source_view),
    }
}

#[tauri::command]
async fn unlock(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    password: Option<String>,
) -> Result<PackageView, String> {
    let path = {
        let src = state.source.lock().unwrap_or_else(|p| p.into_inner());
        src.as_ref()
            .map(|s| s.path.clone())
            .ok_or("没有打开的交付包")?
    };
    // Argon2 与清单解密放到阻塞线程，避免卡住界面。
    let pkg =
        tauri::async_runtime::spawn_blocking(move || Package::open(&path, password.as_deref()))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
    let m = pkg.manifest();
    if let Some(until) = m.view_until {
        if now() > until {
            return Err("交付包已超过查看有效期，请联系交付方".into());
        }
    }
    let view = PackageView {
        package_id: hex::encode(pkg.package_id()),
        title: m.title.clone(),
        recipient: m.recipient.clone(),
        watermark: m.watermark.clone(),
        created: m.created,
        view_until: m.view_until,
        file_count: m.file_count(),
        total_size: m.total_size(),
        entries: m
            .entries
            .iter()
            .map(|e| EntryView {
                path: e.path.clone(),
                dir: e.kind == EntryKind::Dir,
                size: e.size,
                mtime: e.mtime,
                export_only: e.class == KeyClass::Export,
            })
            .collect(),
    };
    *state.package.write().unwrap_or_else(|p| p.into_inner()) = Some(Arc::new(pkg));
    protect_window(&app, true);
    Ok(view)
}

/// 查看包内容时阻止截屏与录屏（Windows 10 2004+ 有效；macOS 视系统版本部分有效）。
fn protect_window(app: &tauri::AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_content_protected(on);
    }
}

#[cfg(feature = "maker")]
mod maker {
    use super::*;

    fn set_source(
        app: &tauri::AppHandle,
        state: &AppState,
        path: PathBuf,
    ) -> Result<SourceView, String> {
        let probe = Package::probe(&path).map_err(|e| e.to_string())?;
        let src = Source { path, probe };
        let view = source_view(&src);
        *state.source.lock().unwrap_or_else(|p| p.into_inner()) = Some(src);
        *state.package.write().unwrap_or_else(|p| p.into_inner()) = None;
        protect_window(app, false);
        Ok(view)
    }

    /// 打开一个交付包文件（拖入或从对话框选择）。
    #[tauri::command]
    pub async fn open_package(
        app: tauri::AppHandle,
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

    /// 关闭当前打开的交付包，回到制作首页。
    #[tauri::command]
    pub fn close_package(app: tauri::AppHandle, state: State<'_, AppState>) {
        *state.source.lock().unwrap_or_else(|p| p.into_inner()) = None;
        *state.package.write().unwrap_or_else(|p| p.into_inner()) = None;
        protect_window(&app, false);
    }
}

fn initial_state() -> AppState {
    let device = device_code();
    let exe = std::env::current_exe().ok();
    if let Some(probe) = exe.as_deref().and_then(|p| Package::probe(p).ok()) {
        let path = exe.unwrap();
        return AppState {
            mode: Mode::Viewer,
            source: Mutex::new(Some(Source { path, probe })),
            package: RwLock::new(None),
            device,
        };
    }
    let mode = if cfg!(feature = "maker") {
        Mode::Maker
    } else {
        Mode::Broken
    };
    // 制作模式：命令行参数或环境变量 SEALBOX_OPEN 指向的交付包直接打开（双击关联、开发调试）。
    let arg = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("SEALBOX_OPEN").map(PathBuf::from));
    let source = match (mode, arg) {
        (Mode::Maker, Some(p)) => Package::probe(&p)
            .ok()
            .map(|probe| Source { path: p, probe }),
        _ => None,
    };
    AppState {
        mode,
        source: Mutex::new(source),
        package: RwLock::new(None),
        device,
    }
}

/// 无界面自检：`sealbox --sealbox-self-check`，供 CI 和安装验证使用。
/// 检查自身是否带有交付包数据，能否解锁清单并校验所有可预览文件。退出码 0 表示通过。
fn self_check() -> i32 {
    let Ok(exe) = std::env::current_exe() else {
        return 2;
    };
    let pkg = match Package::open(&exe, None) {
        Ok(p) => p,
        Err(e) => {
            println!("{{\"ok\":false,\"error\":{:?}}}", e.to_string());
            return 1;
        }
    };
    let r = pkg.verify();
    let m = pkg.manifest();
    println!(
        "{{\"ok\":{},\"title\":{:?},\"files\":{},\"checked\":{},\"exportOnly\":{},\"failures\":{}}}",
        r.failures.is_empty(),
        m.title,
        m.file_count(),
        r.checked,
        r.skipped_export_only,
        r.failures.len()
    );
    i32::from(!r.failures.is_empty())
}

pub fn run() {
    if std::env::args().any(|a| a == "--sealbox-self-check") {
        std::process::exit(self_check());
    }
    let state = initial_state();
    let viewer = state.mode == Mode::Viewer;
    let builder = tauri::Builder::default()
        .manage(state)
        .register_asynchronous_uri_scheme_protocol("seal", protocol::handle)
        .setup(move |app| {
            if viewer {
                protect_window(app.handle(), true);
            }
            Ok(())
        });
    #[cfg(feature = "maker")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        app_info,
        unlock,
        maker::open_package,
        maker::close_package
    ]);
    #[cfg(not(feature = "maker"))]
    let builder = builder.invoke_handler(tauri::generate_handler![app_info, unlock]);
    builder
        .run(tauri::generate_context!())
        .expect("启动云图SealBox 失败");
}
