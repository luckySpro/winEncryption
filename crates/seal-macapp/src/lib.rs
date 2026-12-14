//! 把交付包组装成 macOS 应用（`<标题>.app`，打成 zip 交付）。
//!
//! macOS 的可执行文件带代码签名，不能像 Windows/Linux 那样把数据直接追加到程序末尾。
//! 做法（见 DECISIONS D13）：
//!
//! 1. CI 在 macOS 上把「仅查看」程序放进模板 `.app`，`Contents/Resources/payload.seal`
//!    放一个空占位文件，用 `codesign -s -`（ad-hoc）签整个应用。
//! 2. 制作时（任何系统上）把真实数据写成 `Resources/payload.seal`，按标题改写 Info.plist，
//!    更新 `_CodeSignature/CodeResources` 里这个文件的哈希，再把程序签名里
//!    Info.plist（特殊槽 1）和 CodeResources（特殊槽 3）两个哈希改成新值。
//!
//! 程序代码本身一个字节不变，代码页哈希仍然有效；ad-hoc 签名没有证书链，
//! 只要这些哈希一致，`codesign --verify --deep --strict` 就能通过。

use seal_format::{pack, FormatError, PackOptions, PackSummary, Progress, Stage};
use sha1::Digest as _;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub const PAYLOAD_REL: &str = "Contents/Resources/payload.seal";
pub const TITLE_PLACEHOLDER: &str = "__SEALBOX_TITLE__";
const RES_KEY: &str = "Resources/payload.seal";

#[derive(Debug, thiserror::Error)]
pub enum MacError {
    #[error(transparent)]
    Format(#[from] FormatError),
    #[error("读写失败：{0}")]
    Io(#[from] io::Error),
    #[error("压缩失败：{0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("macOS 查看器模板无效：{0}")]
    BadTemplate(String),
    #[error("已取消")]
    Cancelled,
}

fn bad(s: impl Into<String>) -> MacError {
    MacError::BadTemplate(s.into())
}

// ---------------------------------------------------------------------------
// Mach-O 代码签名补丁
// ---------------------------------------------------------------------------

const FAT_MAGIC: u32 = 0xcafe_babe;
const FAT_MAGIC_64: u32 = 0xcafe_babf;
const MH_MAGIC_64: u32 = 0xfeed_facf;
const LC_CODE_SIGNATURE: u32 = 0x1d;
const CSMAGIC_EMBEDDED_SIGNATURE: u32 = 0xfade_0cc0;
const CSMAGIC_CODEDIRECTORY: u32 = 0xfade_0c02;

fn be32(b: &[u8], o: usize) -> Result<u32, MacError> {
    b.get(o..o + 4)
        .map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| bad("签名数据越界"))
}
fn le32(b: &[u8], o: usize) -> Result<u32, MacError> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| bad("程序头越界"))
}
fn be64(b: &[u8], o: usize) -> Result<u64, MacError> {
    Ok((u64::from(be32(b, o)?) << 32) | u64::from(be32(b, o + 4)?))
}

/// 找出所有架构切片（偏移，长度）。
fn slices(bin: &[u8]) -> Result<Vec<(usize, usize)>, MacError> {
    let magic = be32(bin, 0)?;
    if magic == FAT_MAGIC || magic == FAT_MAGIC_64 {
        let n = be32(bin, 4)? as usize;
        if n == 0 || n > 16 {
            return Err(bad("通用程序的架构数量异常"));
        }
        let mut v = Vec::with_capacity(n);
        for i in 0..n {
            let (off, size) = if magic == FAT_MAGIC {
                let e = 8 + i * 20;
                (be32(bin, e + 8)? as usize, be32(bin, e + 12)? as usize)
            } else {
                let e = 8 + i * 32;
                (be64(bin, e + 8)? as usize, be64(bin, e + 16)? as usize)
            };
            if off.checked_add(size).is_none_or(|end| end > bin.len()) {
                return Err(bad("架构切片越界"));
            }
            v.push((off, size));
        }
        Ok(v)
    } else if le32(bin, 0)? == MH_MAGIC_64 {
        Ok(vec![(0, bin.len())])
    } else {
        Err(bad("不是 macOS 程序"))
    }
}

/// 在一个 64 位 Mach-O 切片里找到签名区（相对切片的偏移，长度）。
fn signature_range(slice: &[u8]) -> Result<(usize, usize), MacError> {
    if le32(slice, 0)? != MH_MAGIC_64 {
        return Err(bad("只支持 64 位程序"));
    }
    let ncmds = le32(slice, 16)? as usize;
    let mut p = 32usize;
    for _ in 0..ncmds {
        let cmd = le32(slice, p)?;
        let size = le32(slice, p + 4)? as usize;
        if size < 8 {
            return Err(bad("加载命令损坏"));
        }
        if cmd == LC_CODE_SIGNATURE {
            let off = le32(slice, p + 8)? as usize;
            let len = le32(slice, p + 12)? as usize;
            if off.checked_add(len).is_none_or(|e| e > slice.len()) {
                return Err(bad("签名区越界"));
            }
            return Ok((off, len));
        }
        p += size;
    }
    Err(bad("程序没有签名，请用 codesign -s - 签名模板"))
}

fn digest(hash_type: u8, data: &[u8]) -> Result<Vec<u8>, MacError> {
    Ok(match hash_type {
        1 => sha1::Sha1::digest(data).to_vec(),
        2 => sha2::Sha256::digest(data).to_vec(),
        3 => sha2::Sha256::digest(data)[..20].to_vec(),
        4 => sha2::Sha384::digest(data).to_vec(),
        t => return Err(bad(format!("未知的签名哈希类型 {t}"))),
    })
}

/// 改写程序签名中 Info.plist（槽 1）与 CodeResources（槽 3）的哈希。返回改写的目录数。
pub fn patch_signature(
    bin: &mut [u8],
    info_plist: &[u8],
    code_resources: &[u8],
) -> Result<usize, MacError> {
    let mut patched = 0;
    for (base, size) in slices(bin)? {
        let (soff, slen) = signature_range(&bin[base..base + size])?;
        let sb = base + soff;
        if be32(bin, sb)? != CSMAGIC_EMBEDDED_SIGNATURE {
            return Err(bad("签名格式无法识别"));
        }
        let count = be32(bin, sb + 8)? as usize;
        if count > 64 {
            return Err(bad("签名索引异常"));
        }
        for i in 0..count {
            let boff = be32(bin, sb + 12 + i * 8 + 4)? as usize;
            let cd = sb + boff;
            if boff >= slen || be32(bin, cd)? != CSMAGIC_CODEDIRECTORY {
                continue;
            }
            let cd_len = be32(bin, cd + 4)? as usize;
            let hash_off = be32(bin, cd + 16)? as usize;
            let n_special = be32(bin, cd + 24)? as usize;
            let hash_size = *bin.get(cd + 36).ok_or_else(|| bad("签名目录损坏"))? as usize;
            let hash_type = *bin.get(cd + 37).ok_or_else(|| bad("签名目录损坏"))?;
            if n_special < 3 {
                return Err(bad("模板程序没有按应用包签名（缺少资源哈希槽）"));
            }
            if hash_off > cd_len || hash_off < 3 * hash_size || boff + cd_len > slen {
                return Err(bad("签名目录越界"));
            }
            for (slot, data) in [(1usize, info_plist), (3, code_resources)] {
                let h = digest(hash_type, data)?;
                if h.len() != hash_size {
                    return Err(bad("签名哈希长度不符"));
                }
                let at = cd + hash_off - slot * hash_size;
                bin[at..at + hash_size].copy_from_slice(&h);
            }
            patched += 1;
        }
    }
    if patched == 0 {
        return Err(bad("没有找到签名目录"));
    }
    Ok(patched)
}

// ---------------------------------------------------------------------------
// CodeResources / Info.plist
// ---------------------------------------------------------------------------

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// 把 `from` 之后第一个 `<data>…</data>` 的内容换成 `b64`，返回替换结束的位置。
fn replace_data(xml: &mut String, from: usize, until: usize, b64: &str) -> Option<usize> {
    let a = from + xml[from..until].find("<data>")? + "<data>".len();
    let b = a + xml[a..until].find("</data>")?;
    xml.replace_range(a..b, b64);
    Some(a + b64.len())
}

/// 更新 CodeResources 中 `Resources/payload.seal` 的哈希（files 用 SHA-1，files2 用 SHA-256）。
pub fn update_code_resources(
    template: &str,
    sha1: &[u8],
    sha256: &[u8],
) -> Result<String, MacError> {
    let mut xml = template.to_string();
    let key = format!("<key>{RES_KEY}</key>");
    let (s1, s2) = (base64(sha1), base64(sha256));
    let mut pos = 0;
    let mut hits = 0;
    while let Some(i) = xml[pos..].find(&key) {
        let start = pos + i + key.len();
        let rest = xml[start..].trim_start();
        let vstart = xml.len() - rest.len();
        if rest.starts_with("<data>") {
            let until = xml.len();
            pos = replace_data(&mut xml, vstart, until, &s1)
                .ok_or_else(|| bad("CodeResources 格式异常"))?;
        } else if rest.starts_with("<dict>") {
            let end = vstart
                + xml[vstart..]
                    .find("</dict>")
                    .ok_or_else(|| bad("CodeResources 格式异常"))?;
            let mut changed = false;
            for (k, v) in [("<key>hash</key>", &s1), ("<key>hash2</key>", &s2)] {
                let end = vstart + xml[vstart..].find("</dict>").unwrap_or(end - vstart);
                if let Some(ki) = xml[vstart..end].find(k) {
                    replace_data(&mut xml, vstart + ki + k.len(), end, v)
                        .ok_or_else(|| bad("CodeResources 格式异常"))?;
                    changed = true;
                }
            }
            if !changed {
                return Err(bad("CodeResources 里找不到哈希"));
            }
            pos = vstart + xml[vstart..].find("</dict>").unwrap_or(0) + "</dict>".len();
        } else {
            return Err(bad("CodeResources 格式异常"));
        }
        hits += 1;
    }
    if hits == 0 {
        return Err(bad("模板签名时没有包含 Resources/payload.seal 占位文件"));
    }
    Ok(xml)
}

fn xml_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => o.push(c),
        }
    }
    o
}

fn plist_string(xml: &str, key: &str) -> Option<String> {
    let k = format!("<key>{key}</key>");
    let rest = xml[xml.find(&k)? + k.len()..].trim_start();
    let rest = rest.strip_prefix("<string>")?;
    Some(rest[..rest.find("</string>")?].trim().to_string())
}

/// 文件名安全的应用名。
pub fn app_name(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let s = s.trim().trim_matches('.').trim().to_string();
    let s: String = s.chars().take(80).collect();
    if s.is_empty() {
        "交付包".into()
    } else {
        s
    }
}

// ---------------------------------------------------------------------------
// 组装
// ---------------------------------------------------------------------------

struct Template {
    info_plist: String,
    code_resources: String,
    exe_rel: String,
    exe: Vec<u8>,
    /// 其他文件：（相对路径，绝对路径，是否可执行）
    files: Vec<(String, PathBuf, bool)>,
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        let ft = e.file_type()?;
        if ft.is_dir() {
            walk(&p, root, out)?;
        } else if ft.is_file() {
            let rel = p
                .strip_prefix(root)
                .map_err(|_| io::Error::other("路径异常"))?
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.push((rel, p));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn is_exec(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}
#[cfg(not(unix))]
fn is_exec(_: &Path) -> bool {
    false
}

fn load_template(app: &Path) -> Result<Template, MacError> {
    let info_path = app.join("Contents/Info.plist");
    let info_plist = fs::read_to_string(&info_path).map_err(|_| bad("缺少 Contents/Info.plist"))?;
    let exe_name = plist_string(&info_plist, "CFBundleExecutable")
        .filter(|n| !n.is_empty() && !n.contains(['/', '\\']))
        .ok_or_else(|| bad("Info.plist 缺少 CFBundleExecutable"))?;
    let exe_rel = format!("Contents/MacOS/{exe_name}");
    let exe = fs::read(app.join(&exe_rel)).map_err(|_| bad(format!("缺少 {exe_rel}")))?;
    let code_resources = fs::read_to_string(app.join("Contents/_CodeSignature/CodeResources"))
        .map_err(|_| bad("模板没有签名（缺少 _CodeSignature/CodeResources）"))?;
    let mut all = Vec::new();
    walk(app, app, &mut all)?;
    let skip = [
        "Contents/Info.plist",
        "Contents/_CodeSignature/CodeResources",
        PAYLOAD_REL,
        exe_rel.as_str(),
    ];
    let files = all
        .into_iter()
        .filter(|(r, _)| !skip.contains(&r.as_str()) && !r.ends_with(".DS_Store"))
        .map(|(r, p)| {
            let x = r.starts_with("Contents/MacOS/") || is_exec(&p);
            (r, p, x)
        })
        .collect();
    Ok(Template {
        info_plist,
        code_resources,
        exe_rel,
        exe,
        files,
    })
}

/// 检查模板是否可用（制作界面用来判断「macOS」选项是否可选）。
pub fn check_template(app: &Path) -> Result<(), MacError> {
    let t = load_template(app)?;
    let mut exe = t.exe;
    patch_signature(
        &mut exe,
        t.info_plist.as_bytes(),
        t.code_resources.as_bytes(),
    )?;
    update_code_resources(&t.code_resources, &[0; 20], &[0; 32])?;
    Ok(())
}

/// 打包 `src`，组装成 `<标题>.app` 并写成 zip。`template` 是已签名的查看器模板 `.app` 目录。
pub fn pack_app_zip(
    src: &Path,
    out_zip: &Path,
    template: &Path,
    opts: &PackOptions,
    progress: &mut dyn FnMut(&Progress) -> bool,
) -> Result<PackSummary, MacError> {
    let tpl = load_template(template)?;
    let dir = out_zip
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let stem = out_zip
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "sealbox".into());
    let payload = Temp(dir.join(format!(".{stem}.payload.sealtmp")));
    let zip_tmp = Temp(dir.join(format!(".{stem}.sealtmp")));

    let mut summary = pack(src, &payload.0, None, opts, progress)?;

    let app = format!("{}.app", app_name(&opts.title));
    let info = tpl
        .info_plist
        .replace(TITLE_PLACEHOLDER, &xml_escape(&opts.title));
    let total = fs::metadata(&payload.0)?.len();

    let mut zw = ZipWriter::new(File::create(&zip_tmp.0)?);
    let dir_opt = SimpleFileOptions::default().unix_permissions(0o755);
    let deflate = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o644);
    let mut dirs: Vec<String> = Vec::new();
    let mut ensure_dirs = |zw: &mut ZipWriter<File>, rel: &str| -> Result<(), MacError> {
        let mut acc = app.clone();
        if !dirs.contains(&acc) {
            zw.add_directory(format!("{acc}/"), dir_opt)?;
            dirs.push(acc.clone());
        }
        let parts: Vec<&str> = rel.split('/').collect();
        for p in &parts[..parts.len() - 1] {
            acc = format!("{acc}/{p}");
            if !dirs.contains(&acc) {
                zw.add_directory(format!("{acc}/"), dir_opt)?;
                dirs.push(acc.clone());
            }
        }
        Ok(())
    };

    // 数据：已加密，不再压缩；边写边算哈希。
    ensure_dirs(&mut zw, PAYLOAD_REL)?;
    zw.start_file(
        format!("{app}/{PAYLOAD_REL}"),
        SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .unix_permissions(0o644)
            .large_file(total >= 0xFFFF_0000),
    )?;
    let mut h1 = sha1::Sha1::new();
    let mut h2 = sha2::Sha256::new();
    let mut r = BufReader::with_capacity(1 << 20, File::open(&payload.0)?);
    let mut buf = vec![0u8; 1 << 20];
    let mut done = 0u64;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h1.update(&buf[..n]);
        h2.update(&buf[..n]);
        zw.write_all(&buf[..n])?;
        done += n as u64;
        let go = progress(&Progress {
            stage: Stage::Finish,
            done_bytes: done,
            total_bytes: total,
            current: app.clone(),
        });
        if !go {
            return Err(MacError::Cancelled);
        }
    }
    drop(r);

    let code_res = update_code_resources(&tpl.code_resources, &h1.finalize(), &h2.finalize())?;
    let mut exe = tpl.exe;
    patch_signature(&mut exe, info.as_bytes(), code_res.as_bytes())?;

    for (rel, bytes, mode) in [
        ("Contents/Info.plist", info.as_bytes(), 0o644),
        (
            "Contents/_CodeSignature/CodeResources",
            code_res.as_bytes(),
            0o644,
        ),
        (tpl.exe_rel.as_str(), exe.as_slice(), 0o755),
    ] {
        ensure_dirs(&mut zw, rel)?;
        zw.start_file(format!("{app}/{rel}"), deflate.unix_permissions(mode))?;
        zw.write_all(bytes)?;
    }
    for (rel, path, x) in &tpl.files {
        ensure_dirs(&mut zw, rel)?;
        zw.start_file(
            format!("{app}/{rel}"),
            deflate.unix_permissions(if *x { 0o755 } else { 0o644 }),
        )?;
        io::copy(&mut File::open(path)?, &mut zw)?;
    }
    zw.finish()?.sync_all()?;
    fs::rename(&zip_tmp.0, out_zip)?;
    summary.output_bytes = fs::metadata(out_zip)?.len();
    Ok(summary)
}

/// 出错或取消时删除的临时文件。
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests;

/// 解压随安装包分发的 macOS 模板（`sealbox-viewer-macos.app.zip`）到 `dest`，返回其中的 `.app` 目录。
/// 已解压且完整时直接复用。zip 内路径逐项校验，拒绝越出目标目录的条目。
pub fn extract_template(zip_path: &Path, dest: &Path) -> Result<PathBuf, MacError> {
    let mut z = zip::ZipArchive::new(File::open(zip_path)?)?;
    let root = (0..z.len())
        .find_map(|i| {
            let n = z.by_index(i).ok()?.name().to_string();
            n.split('/')
                .next()
                .filter(|r| r.ends_with(".app"))
                .map(str::to_string)
        })
        .ok_or_else(|| bad("模板压缩包里没有 .app"))?;
    let app = dest.join(&root);
    if check_template(&app).is_ok() {
        return Ok(app);
    }
    let tmp = dest.join(format!(".{root}.extracting"));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let Some(rel) = f.enclosed_name() else {
            return Err(bad("模板压缩包包含不安全的路径"));
        };
        let out = tmp.join(rel);
        if f.is_dir() {
            fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(p) = out.parent() {
            fs::create_dir_all(p)?;
        }
        let mut w = File::create(&out)?;
        io::copy(&mut f, &mut w)?;
        #[cfg(unix)]
        if let Some(m) = f.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&out, fs::Permissions::from_mode(m & 0o755))?;
        }
    }
    let _ = fs::remove_dir_all(&app);
    fs::rename(tmp.join(&root), &app)?;
    let _ = fs::remove_dir_all(&tmp);
    check_template(&app)?;
    Ok(app)
}
