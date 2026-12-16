//! 云图SealBox 桌面应用。
//!
//! 启动时检查自身可执行文件末尾是否带有交付包数据：
//! - 带数据：锁定的查看模式，只能浏览、预览、申请导出。
//! - 不带数据：制作模式（需要 `maker` 特性）；交付包里的「仅查看」版本没有这个模式。

mod export;
mod protocol;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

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

pub(crate) struct Source {
    pub(crate) path: PathBuf,
    pub(crate) probe: Probe,
}

pub struct AppState {
    mode: Mode,
    pub(crate) source: Mutex<Option<Source>>,
    pub(crate) package: RwLock<Option<Arc<Package>>>,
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
pub(crate) struct SourceView {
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
    /// 本机针对这个交付包的设备短码（与申请码、授权工具中显示的一致）。
    device: String,
    export_unlocked: bool,
    title: String,
    recipient: String,
    watermark: String,
    created: i64,
    view_until: Option<i64>,
    file_count: usize,
    total_size: u64,
    entries: Vec<EntryView>,
}

pub(crate) fn source_view(s: &Source) -> SourceView {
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
        if seal_device::monotonic_now(&pkg.package_id(), m.created) > until {
            return Err("交付包已超过查看有效期，请联系交付方".into());
        }
    }
    let device = seal_device::fingerprint(&pkg.package_id())
        .map(|fp| seal_license::device_code(&fp))
        .unwrap_or_else(|_| state.device.clone());
    let view = PackageView {
        package_id: hex::encode(pkg.package_id()),
        device,
        export_unlocked: false,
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
pub(crate) fn protect_window(app: &tauri::AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_content_protected(on);
    }
}

#[cfg(feature = "maker")]
mod maker;

/// 交付包数据的位置：Windows/Linux 追加在程序末尾；macOS 应用放在 `Contents/Resources/payload.seal`。
fn own_payload() -> Option<(PathBuf, seal_format::Probe)> {
    let exe = std::env::current_exe().ok()?;
    if let Ok(p) = Package::probe(&exe) {
        return Some((exe, p));
    }
    if cfg!(target_os = "macos") {
        let res = exe.parent()?.parent()?.join("Resources/payload.seal");
        if let Ok(p) = Package::probe(&res) {
            return Some((res, p));
        }
    }
    None
}

fn initial_state() -> AppState {
    let device = device_code();
    if let Some((path, probe)) = own_payload() {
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
    let path = own_payload()
        .map(|(p, _)| p)
        .or_else(|| std::env::current_exe().ok());
    let Some(path) = path else {
        return 2;
    };
    let pkg = match Package::open(&path, None) {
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
        // 发布版是 GUI 程序，没有控制台：挂到启动它的命令行窗口上，自检结果才能直接看到。
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::System::Console::AttachConsole(
                windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
            );
        }
        std::process::exit(self_check());
    }
    install_panic_hook();
    let state = initial_state();
    let viewer = state.mode == Mode::Viewer;
    let builder = tauri::Builder::default()
        .manage(state)
        .manage(export::ExportState::default())
        .register_asynchronous_uri_scheme_protocol("seal", protocol::handle)
        .setup(move |app| {
            create_main_window(app, viewer)?;
            if viewer {
                protect_window(app.handle(), true);
            }
            Ok(())
        });
    // 制作端只运行一个：再次启动时把已打开的窗口带到前面（两个制作端会争用同一份 WebView 数据目录）。
    // 交付包各自使用独立的数据目录（见 create_main_window），可以和制作端、其他交付包同时打开。
    #[cfg(feature = "maker")]
    let builder = if viewer {
        builder
    } else {
        builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            // 第二次启动带着交付包路径（双击关联、命令行）：交给已打开的制作端去打开。
            if let Some(a) = args.get(1) {
                let p = std::path::Path::new(&cwd).join(a);
                if Package::probe(&p).is_ok() {
                    use tauri::Emitter;
                    let _ = app.emit("open-package", p.display().to_string());
                }
            }
        }))
    };
    #[cfg(feature = "maker")]
    let builder = builder
        .manage(maker::MakerState::default())
        .plugin(seal_update::app::plugin())
        .invoke_handler(tauri::generate_handler![
            seal_update::app::update_check,
            seal_update::app::update_open_page,
            maker::update_install,
            app_info,
            unlock,
            export::export_request,
            export::export_unlock,
            export::export_all,
            export::export_cancel,
            export::reveal_dir,
            maker::open_package,
            maker::close_package,
            maker::maker_settings,
            maker::save_settings,
            maker::generate_issuer,
            maker::pick_source,
            maker::scan,
            maker::targets,
            maker::build,
            maker::cancel_build,
            maker::history,
            maker::reveal,
        ]);
    #[cfg(not(feature = "maker"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        app_info,
        unlock,
        export::export_request,
        export::export_unlock,
        export::export_all,
        export::export_cancel,
        export::reveal_dir,
    ]);
    if let Err(e) = builder.run(tauri::generate_context!()) {
        fatal(&format!("云图SealBox 启动失败：{e}"));
    }
}

/// 主窗口按配置创建；交付包使用按进程隔离的 WebView 数据目录。
/// Windows 上 WebView2 的数据目录被另一个进程（制作端或另一个交付包）占用时会直接启动失败（0x800700AA）。
/// 窗口先隐藏，页面加载完成后再显示，避免首次启动时的白屏。
fn create_main_window(app: &tauri::App, viewer: bool) -> tauri::Result<()> {
    let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "main") else {
        return Ok(());
    };
    let mut b =
        tauri::WebviewWindowBuilder::from_config(app.handle(), cfg)?.on_page_load(|w, p| {
            if matches!(p.event(), tauri::webview::PageLoadEvent::Finished) {
                let _ = w.show();
            }
        });
    if viewer {
        b = b.data_directory(viewer_data_dir());
    }
    let w = b.build()?;
    // 万一没收到加载完成事件，3 秒后也显示窗口，不能让程序「看不见」。
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let _ = w.show();
    });
    Ok(())
}

/// `临时目录/YuntuSealBox-webview/<进程号>`，并清理已经退出的交付包留下的目录。
/// 每个交付包在运行期间持有 `<进程号>.lock` 的独占锁；能拿到锁的目录说明主人已退出，才删除。
fn viewer_data_dir() -> PathBuf {
    let root = std::env::temp_dir().join("YuntuSealBox-webview");
    let _ = std::fs::create_dir_all(&root);
    if let Ok(rd) = std::fs::read_dir(&root) {
        for e in rd.flatten() {
            let path = e.path();
            if !path.is_dir() {
                continue;
            }
            let lock = path.with_extension("lock");
            let free = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&lock)
                .ok()
                .is_some_and(|f| f.try_lock().is_ok());
            if free {
                let _ = std::fs::remove_dir_all(&path);
                let _ = std::fs::remove_file(&lock);
            }
        }
    }
    let dir = root.join(std::process::id().to_string());
    // 锁文件一直打开到进程结束（系统随进程释放锁）。
    if let Ok(f) = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.with_extension("lock"))
    {
        if f.lock().is_ok() {
            std::mem::forget(f);
        }
    }
    dir
}

/// 致命错误：Windows 发布版没有控制台，必须弹窗告知，不能静默退出。
pub(crate) fn fatal(msg: &str) -> ! {
    eprintln!("{msg}");
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("云图SealBox")
        .set_description(msg)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
    std::process::exit(1);
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let at = info
            .location()
            .map(|l| format!(" ({l})"))
            .unwrap_or_default();
        fatal(&format!("云图SealBox 意外退出：{what}{at}"));
    }));
}
