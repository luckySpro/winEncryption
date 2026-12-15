use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use seal_crypto::{
    new_export_key, package_id_from, seal, sha256, Argon2Params, Key, Sha256State, ViewSlot,
};

use crate::classify::{is_previewable, worth_compressing};
use crate::layout::{chunk_aad, manifest_aad, Footer, Header, FLAG_PASSWORD, FORMAT_VERSION};
use crate::manifest::{ChunkRef, Entry, EntryKind, KeyClass, Manifest};
use crate::FormatError;

pub const DEFAULT_CHUNK: u32 = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct PackOptions {
    pub title: String,
    pub recipient: String,
    pub watermark: String,
    pub view_until: Option<i64>,
    pub password: Option<String>,
    pub argon: Argon2Params,
    /// 授权工具公钥（X25519）。
    pub issuer_pub: [u8; 32],
    /// 排除的文件/目录名（按名称精确匹配，不区分大小写）。
    pub excludes: Vec<String>,
    pub chunk_size: u32,
}

impl PackOptions {
    pub fn new(title: impl Into<String>, issuer_pub: [u8; 32]) -> Self {
        PackOptions {
            title: title.into(),
            recipient: String::new(),
            watermark: "{recipient} · {device} · {time}".into(),
            view_until: None,
            password: None,
            argon: Argon2Params::default(),
            issuer_pub,
            excludes: crate::DEFAULT_EXCLUDES
                .iter()
                .map(|s| s.to_string())
                .collect(),
            chunk_size: DEFAULT_CHUNK,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Scan,
    Encrypt,
    Finish,
}

#[derive(Debug, Clone)]
pub struct Progress {
    pub stage: Stage,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub current: String,
}

#[derive(Debug, Clone)]
pub struct PackSummary {
    pub package_id: String,
    pub files: usize,
    pub dirs: usize,
    pub view_files: usize,
    pub export_files: usize,
    pub plain_bytes: u64,
    pub output_bytes: u64,
    /// 跳过的符号链接或特殊文件。
    pub skipped: Vec<String>,
}

struct Item {
    rel: String,
    abs: PathBuf,
    kind: EntryKind,
    size: u64,
    mtime: i64,
}

fn unix_secs(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

fn scan(
    src: &Path,
    excludes: &[String],
    skipped: &mut Vec<String>,
    excluded: &mut Vec<String>,
) -> Result<Vec<Item>, FormatError> {
    let ex: Vec<String> = excludes.iter().map(|s| s.to_lowercase()).collect();
    let mut items = Vec::new();
    let meta = fs::symlink_metadata(src)?;
    if meta.is_file() {
        let name = src
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| FormatError::BadPath(src.display().to_string()))?;
        crate::validate_rel_path(name)?;
        items.push(Item {
            rel: name.into(),
            abs: src.into(),
            kind: EntryKind::File,
            size: meta.len(),
            mtime: meta.modified().map(unix_secs).unwrap_or(0),
        });
        return Ok(items);
    }
    let walker = walkdir::WalkDir::new(src)
        .follow_links(false)
        .sort_by_file_name()
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| {
            let hit = ex.contains(&e.file_name().to_string_lossy().to_lowercase());
            if hit {
                if let Ok(rel) = e.path().strip_prefix(src) {
                    excluded.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
            !hit
        });
    for e in walker {
        let e = e.map_err(|err| FormatError::Io(err.into()))?;
        let rel_os = e.path().strip_prefix(src).expect("walkdir 在根目录内");
        let rel = match rel_os.to_str() {
            Some(s) => s.replace('\\', "/"),
            None => {
                skipped.push(rel_os.to_string_lossy().into_owned());
                continue;
            }
        };
        let ft = e.file_type();
        if crate::validate_rel_path(&rel).is_err() || !(ft.is_file() || ft.is_dir()) {
            skipped.push(rel);
            continue;
        }
        let m = e.metadata().map_err(|err| FormatError::Io(err.into()))?;
        let mtime = m.modified().map(unix_secs).unwrap_or(0);
        if ft.is_dir() {
            items.push(Item {
                rel,
                abs: e.into_path(),
                kind: EntryKind::Dir,
                size: 0,
                mtime,
            });
        } else {
            items.push(Item {
                rel,
                abs: e.into_path(),
                kind: EntryKind::File,
                size: m.len(),
                mtime,
            });
        }
    }
    Ok(items)
}

/// 打包前预览：列出会被打包的条目、被排除的条目和被跳过的条目，不读取文件内容。
#[derive(Debug, Clone)]
pub struct ScanEntry {
    pub path: String,
    pub dir: bool,
    pub size: u64,
    pub previewable: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    pub entries: Vec<ScanEntry>,
    pub excluded: Vec<String>,
    pub skipped: Vec<String>,
}

pub fn scan_source(src: &Path, excludes: &[String]) -> Result<ScanResult, FormatError> {
    let mut r = ScanResult::default();
    let items = scan(src, excludes, &mut r.skipped, &mut r.excluded)?;
    r.entries = items
        .into_iter()
        .map(|i| ScanEntry {
            previewable: i.kind == EntryKind::File && is_previewable(&i.rel),
            dir: i.kind == EntryKind::Dir,
            size: i.size,
            path: i.rel,
        })
        .collect();
    Ok(r)
}

/// 打包 `src`（目录或单个文件）到 `out`。`host` 为查看器程序时，数据追加在其末尾。
/// `progress` 返回 `false` 表示取消。写入临时文件，成功后再改名，失败或取消时删除临时文件。
pub fn pack(
    src: &Path,
    out: &Path,
    host: Option<&Path>,
    opts: &PackOptions,
    progress: &mut dyn FnMut(&Progress) -> bool,
) -> Result<PackSummary, FormatError> {
    let tmp = out.with_extension(format!(
        "{}.sealtmp",
        out.extension().and_then(|e| e.to_str()).unwrap_or("")
    ));
    let res = pack_inner(src, &tmp, host, opts, progress);
    match res {
        Ok(mut s) => {
            // 输出沿用宿主程序的权限（Unix 上保留可执行位），但始终可写：
            // 安装目录里的模板可能是只读的，继承下来会让交付包无法覆盖或删除。
            if let Some(h) = host {
                let mut perm = fs::metadata(h)?.permissions();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    perm.set_mode(perm.mode() | 0o200);
                }
                #[cfg(not(unix))]
                #[allow(clippy::permissions_set_readonly_false)]
                perm.set_readonly(false);
                fs::set_permissions(&tmp, perm)?;
            }
            fs::rename(&tmp, out)?;
            s.output_bytes = fs::metadata(out)?.len();
            Ok(s)
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

fn pack_inner(
    src: &Path,
    tmp: &Path,
    host: Option<&Path>,
    opts: &PackOptions,
    progress: &mut dyn FnMut(&Progress) -> bool,
) -> Result<PackSummary, FormatError> {
    let mut skipped = Vec::new();
    if !progress(&Progress {
        stage: Stage::Scan,
        done_bytes: 0,
        total_bytes: 0,
        current: src.display().to_string(),
    }) {
        return Err(FormatError::Cancelled);
    }
    let items = scan(src, &opts.excludes, &mut skipped, &mut Vec::new())?;
    let total: u64 = items.iter().map(|i| i.size).sum();

    let view_key = Key::random()?;
    let (export_key, export_epk) = new_export_key(&opts.issuer_pub)?;
    let package_id = package_id_from(&export_epk);
    let (slot, flags) = match &opts.password {
        Some(pw) if !pw.is_empty() => (
            ViewSlot::with_password(&view_key, &package_id, pw, opts.argon)?,
            FLAG_PASSWORD,
        ),
        _ => (ViewSlot::embed(&view_key, &package_id), 0),
    };
    let header = Header {
        version: FORMAT_VERSION,
        flags,
        chunk_size: opts.chunk_size,
        package_id,
        export_epk,
        slot,
    };
    let header_bytes = header.encode();

    let file = File::options().write(true).create_new(true).open(tmp)?;
    let mut w = BufWriter::with_capacity(4 * 1024 * 1024, file);
    if let Some(h) = host {
        std::io::copy(&mut File::open(h)?, &mut w)?;
    }
    w.write_all(&header_bytes)?;
    let mut pos = header_bytes.len() as u64; // 相对数据区起点

    let cs = opts.chunk_size as usize;
    let mut buf = vec![0u8; cs];
    let mut done = 0u64;
    let mut entries = Vec::with_capacity(items.len());
    let (mut nview, mut nexp, mut ndir) = (0, 0, 0);

    for (idx, it) in items.iter().enumerate() {
        let class = if it.kind == EntryKind::File && !is_previewable(&it.rel) {
            KeyClass::Export
        } else {
            KeyClass::View
        };
        if it.kind == EntryKind::Dir {
            ndir += 1;
            entries.push(Entry {
                path: it.rel.clone(),
                kind: EntryKind::Dir,
                size: 0,
                mtime: it.mtime,
                sha256: String::new(),
                class,
                chunks: vec![],
            });
            continue;
        }
        match class {
            KeyClass::View => nview += 1,
            KeyClass::Export => nexp += 1,
        }
        let key = if class == KeyClass::View {
            &view_key
        } else {
            &export_key
        };
        let count = it.size.div_ceil(cs as u64);
        let count32 = u32::try_from(count).map_err(|_| FormatError::Corrupt("文件过大"))?;
        let compress = worth_compressing(&it.rel);
        let mut f = File::open(&it.abs)?;
        let mut hasher = Sha256State::new();
        let mut chunks = Vec::with_capacity(count as usize);
        for ci in 0..count32 {
            let want = if ci + 1 == count32 {
                (it.size - ci as u64 * cs as u64) as usize
            } else {
                cs
            };
            f.read_exact(&mut buf[..want]).map_err(|_| {
                FormatError::Io(std::io::Error::other(format!(
                    "文件在打包过程中被修改：{}",
                    it.rel
                )))
            })?;
            let plain = &buf[..want];
            hasher.update(plain);
            let packed = if compress {
                zstd::bulk::compress(plain, 3)
                    .ok()
                    .filter(|c| c.len() < plain.len())
            } else {
                None
            };
            let z = packed.is_some();
            let body = packed.as_deref().unwrap_or(plain);
            let sealed = seal(
                key,
                &chunk_aad(&package_id, idx as u32, ci, count32, z),
                body,
            )?;
            w.write_all(&sealed)?;
            chunks.push(ChunkRef {
                off: pos,
                len: sealed.len() as u32,
                plain: want as u32,
                z,
            });
            pos += sealed.len() as u64;
            done += want as u64;
            if !progress(&Progress {
                stage: Stage::Encrypt,
                done_bytes: done,
                total_bytes: total,
                current: it.rel.clone(),
            }) {
                return Err(FormatError::Cancelled);
            }
        }
        let mut probe = [0u8; 1];
        if f.read(&mut probe)? != 0 {
            return Err(FormatError::Io(std::io::Error::other(format!(
                "文件在打包过程中被修改：{}",
                it.rel
            ))));
        }
        entries.push(Entry {
            path: it.rel.clone(),
            kind: EntryKind::File,
            size: it.size,
            mtime: it.mtime,
            sha256: hex::encode(hasher.finish()),
            class,
            chunks,
        });
    }

    let _ = progress(&Progress {
        stage: Stage::Finish,
        done_bytes: done,
        total_bytes: total,
        current: String::new(),
    });
    let manifest = Manifest {
        title: opts.title.clone(),
        recipient: opts.recipient.clone(),
        watermark: opts.watermark.clone(),
        created: unix_secs(SystemTime::now()),
        view_until: opts.view_until,
        export_check: hex::encode(seal_crypto::export_check(&export_key)),
        entries,
    };
    let json =
        serde_json::to_vec(&manifest).map_err(|e| FormatError::Io(std::io::Error::other(e)))?;
    let packed = zstd::bulk::compress(&json, 9)?;
    let sealed = seal(&view_key, &manifest_aad(&header_bytes), &packed)?;
    w.write_all(&sealed)?;
    let footer = Footer {
        header_len: header_bytes.len() as u32,
        manifest_off: pos,
        manifest_len: sealed.len() as u64,
        payload_len: pos + sealed.len() as u64 + crate::FOOTER_LEN as u64,
        header_hash: sha256(&header_bytes),
    };
    w.write_all(&footer.encode())?;
    let file = w
        .into_inner()
        .map_err(|e| FormatError::Io(e.into_error()))?;
    file.sync_all()?;

    Ok(PackSummary {
        package_id: hex::encode(package_id),
        files: nview + nexp,
        dirs: ndir,
        view_files: nview,
        export_files: nexp,
        plain_bytes: total,
        output_bytes: 0,
        skipped,
    })
}
