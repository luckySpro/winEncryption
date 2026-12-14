//! `seal`：云图SealBox 命令行。
//!
//! 授权码流程在 M5 由授权工具实现；这里的 `--issuer-key` 只用于开发与自动化测试。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use seal_format::{pack, EntryKind, IssuerSecret, KeyClass, PackOptions, Package, Stage};

#[derive(Parser)]
#[command(name = "seal", version, about = "云图SealBox 命令行")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// 生成授权工具密钥对（开发测试用），私钥写入文件，打印公钥
    IssuerInit {
        #[arg(short, long)]
        out: PathBuf,
    },
    /// 打包目录或文件
    Pack {
        src: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        /// 授权工具公钥（64 位十六进制）
        #[arg(long)]
        issuer_pub: String,
        /// 把数据追加到这个查看器程序末尾
        #[arg(long, conflicts_with = "mac_template")]
        host: Option<PathBuf>,
        /// 用这个已签名的 macOS 查看器模板（.app 目录）生成 Mac 交付包，输出 zip
        #[arg(long)]
        mac_template: Option<PathBuf>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long, default_value = "")]
        recipient: String,
        #[arg(long)]
        password: Option<String>,
        /// 额外排除的名称，可多次指定
        #[arg(long)]
        exclude: Vec<String>,
    },
    /// 查看交付包基本信息（不解锁）
    Info { pkg: PathBuf },
    /// 列出目录
    Ls {
        pkg: PathBuf,
        #[arg(long)]
        password: Option<String>,
    },
    /// 输出可预览文件的内容到标准输出
    Cat {
        pkg: PathBuf,
        path: String,
        #[arg(long)]
        password: Option<String>,
    },
    /// 完整性校验
    Verify {
        pkg: PathBuf,
        #[arg(long)]
        password: Option<String>,
        #[arg(long)]
        issuer_key: Option<PathBuf>,
    },
    /// 生成本机针对该交付包的申请码
    Request {
        pkg: PathBuf,
        #[arg(long)]
        password: Option<String>,
    },
    /// 用授权工具私钥为申请码签发授权码（days=0 不过期）
    License {
        #[arg(long)]
        issuer_key: PathBuf,
        #[arg(long)]
        request: String,
        #[arg(long, default_value_t = 7)]
        days: u32,
    },
    /// 用授权码在本机导出全部文件（与查看器「申请完整导出」相同的流程）
    ExportLicensed {
        pkg: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long)]
        license: String,
        #[arg(long)]
        password: Option<String>,
    },
    /// 用授权工具私钥导出全部文件（开发测试用）
    Export {
        pkg: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long)]
        issuer_key: PathBuf,
        #[arg(long)]
        password: Option<String>,
    },
}

fn hex32(s: &str) -> Result<[u8; 32], String> {
    hex::decode(s.trim())
        .ok()
        .and_then(|v| v.try_into().ok())
        .ok_or_else(|| "需要 64 位十六进制".to_string())
}

fn load_issuer(p: &Path) -> Result<IssuerSecret, String> {
    let s = std::fs::read_to_string(p).map_err(|e| format!("读取私钥失败：{e}"))?;
    Ok(IssuerSecret::from_bytes(hex32(&s)?))
}

fn now() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0)
}

fn human(n: u64) -> String {
    let u = ["B", "KB", "MB", "GB", "TB"];
    let mut f = n as f64;
    let mut i = 0;
    while f >= 1024.0 && i < u.len() - 1 {
        f /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{f:.1} {}", u[i])
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let e = |x: seal_format::FormatError| x.to_string();
    match cli.cmd {
        Cmd::IssuerInit { out } => {
            if out.exists() {
                return Err(format!("{} 已存在，不覆盖", out.display()));
            }
            let s = IssuerSecret::generate().map_err(|x| x.to_string())?;
            std::fs::write(&out, hex::encode(s.to_bytes())).map_err(|x| x.to_string())?;
            println!("{}", hex::encode(s.public()));
        }
        Cmd::Pack {
            src,
            out,
            issuer_pub,
            host,
            mac_template,
            title,
            recipient,
            password,
            exclude,
        } => {
            let title = title.unwrap_or_else(|| {
                src.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
            let mut o = PackOptions::new(title, hex32(&issuer_pub)?);
            o.recipient = recipient;
            o.password = password;
            o.excludes.extend(exclude);
            let mut last = 0u64;
            let mut cb = |p: &seal_format::Progress| {
                if p.stage == Stage::Encrypt && p.done_bytes - last > 64 * 1024 * 1024 {
                    last = p.done_bytes;
                    eprintln!("  {} / {}", human(p.done_bytes), human(p.total_bytes));
                }
                true
            };
            let s = match mac_template {
                Some(t) => seal_macapp::pack_app_zip(&src, &out, &t, &o, &mut cb)
                    .map_err(|x| x.to_string())?,
                None => pack(&src, &out, host.as_deref(), &o, &mut cb).map_err(e)?,
            };
            println!("包 ID      {}", s.package_id);
            println!(
                "文件       {}（可预览 {}，仅导出 {}），目录 {}",
                s.files, s.view_files, s.export_files, s.dirs
            );
            println!("原始大小   {}", human(s.plain_bytes));
            println!("输出大小   {}", human(s.output_bytes));
            for k in &s.skipped {
                println!("已跳过     {k}");
            }
        }
        Cmd::Info { pkg } => {
            let p = Package::probe(&pkg).map_err(e)?;
            println!("包 ID      {}", p.package_id);
            println!(
                "查看密码   {}",
                if p.needs_password { "需要" } else { "无" }
            );
            println!("数据区     偏移 {}，长度 {}", p.base, human(p.payload_len));
        }
        Cmd::Ls { pkg, password } => {
            let p = Package::open(&pkg, password.as_deref()).map_err(e)?;
            let m = p.manifest();
            println!(
                "{} · 接收方 {} · {} 个文件 · {}",
                m.title,
                if m.recipient.is_empty() {
                    "-"
                } else {
                    &m.recipient
                },
                m.file_count(),
                human(m.total_size())
            );
            for en in &m.entries {
                let tag = match (en.kind, en.class) {
                    (EntryKind::Dir, _) => "目录",
                    (_, KeyClass::View) => "预览",
                    (_, KeyClass::Export) => "仅导出",
                };
                println!(
                    "{tag:<6} {:>10}  {}",
                    if en.kind == EntryKind::Dir {
                        String::new()
                    } else {
                        human(en.size)
                    },
                    en.path
                );
            }
        }
        Cmd::Cat {
            pkg,
            path,
            password,
        } => {
            let p = Package::open(&pkg, password.as_deref()).map_err(e)?;
            let idx = p.find(&path).ok_or_else(|| format!("找不到 {path}"))?;
            let size = p.manifest().entries[idx].size;
            let mut out = std::io::stdout().lock();
            let mut off = 0u64;
            while off < size {
                let b = p.read_range(idx, off, 4 * 1024 * 1024).map_err(e)?;
                match out.write_all(&b) {
                    Err(x) if x.kind() == std::io::ErrorKind::BrokenPipe => return Ok(()),
                    r => r.map_err(|x| x.to_string())?,
                }
                off += b.len() as u64;
            }
        }
        Cmd::Verify {
            pkg,
            password,
            issuer_key,
        } => {
            let p = Package::open(&pkg, password.as_deref()).map_err(e)?;
            if let Some(k) = issuer_key {
                p.unlock_export_with_issuer(&load_issuer(&k)?).map_err(e)?;
            }
            let r = p.verify();
            println!(
                "已校验 {} 个文件，仅结构检查 {} 个（缺少导出密钥）",
                r.checked, r.skipped_export_only
            );
            if !r.failures.is_empty() {
                for (f, why) in &r.failures {
                    println!("失败  {f}：{why}");
                }
                return Err(format!("{} 个文件校验失败", r.failures.len()));
            }
            println!("全部通过");
        }
        Cmd::Request { pkg, password } => {
            let p = Package::open(&pkg, password.as_deref()).map_err(e)?;
            let fp = seal_device::fingerprint(&p.package_id()).map_err(|x| x.to_string())?;
            let req = seal_license::Request {
                epk: p.export_epk(),
                fingerprint: fp,
                device_pub: seal_device::device_public().map_err(|x| x.to_string())?,
                time: now(),
            };
            eprintln!("设备码 {}", req.device_code());
            println!("{}", req.encode());
        }
        Cmd::License {
            issuer_key,
            request,
            days,
        } => {
            let req = seal_license::Request::decode(&request).map_err(|x| x.to_string())?;
            let n = now();
            let lic = seal_license::License::issue(
                &load_issuer(&issuer_key)?,
                &req,
                n,
                if days == 0 { 0 } else { n + days * 86_400 },
            )
            .map_err(|x| x.to_string())?;
            eprintln!(
                "包 ID {} · 设备码 {}",
                hex::encode(req.package_id()),
                req.device_code()
            );
            println!("{}", lic.encode());
        }
        Cmd::ExportLicensed {
            pkg,
            out,
            license,
            password,
        } => {
            let p = Package::open(&pkg, password.as_deref()).map_err(e)?;
            let lic = seal_license::License::decode(&license).map_err(|x| x.to_string())?;
            let fp = seal_device::fingerprint(&p.package_id()).map_err(|x| x.to_string())?;
            let key = lic
                .accept(
                    &p.package_id(),
                    &fp,
                    &seal_device::device_secret().map_err(|x| x.to_string())?,
                    now(),
                )
                .map_err(|x| x.to_string())?;
            p.set_export_key(key)
                .map_err(|_| "授权码与交付包不匹配".to_string())?;
            let r = p.export_all(&out, &mut |_, _| true).map_err(e)?;
            println!(
                "已导出 {} 个文件、{} 个目录，共 {}，全部通过 SHA-256 校验",
                r.files,
                r.dirs,
                human(r.bytes)
            );
        }
        Cmd::Export {
            pkg,
            out,
            issuer_key,
            password,
        } => {
            let p = Package::open(&pkg, password.as_deref()).map_err(e)?;
            p.unlock_export_with_issuer(&load_issuer(&issuer_key)?)
                .map_err(e)?;
            let r = p.export_all(&out, &mut |_, _| true).map_err(e)?;
            println!(
                "已导出 {} 个文件、{} 个目录，共 {}，全部通过 SHA-256 校验",
                r.files,
                r.dirs,
                human(r.bytes)
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(m) => {
            eprintln!("错误：{m}");
            ExitCode::FAILURE
        }
    }
}
