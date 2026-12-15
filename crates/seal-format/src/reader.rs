use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

use seal_crypto::{open, sha256, IssuerSecret, Key, Sha256State};

use crate::layout::{chunk_aad, manifest_aad, Footer, Header, FOOTER_LEN};
use crate::manifest::{Entry, EntryKind, KeyClass, Manifest};
use crate::FormatError;

/// 不解锁即可读取的信息。
#[derive(Debug, Clone)]
pub struct Probe {
    pub package_id: String,
    pub needs_password: bool,
    /// 数据区在文件中的起点（>0 表示附在程序末尾）。
    pub base: u64,
    pub payload_len: u64,
}

pub struct Package {
    file: Mutex<File>,
    base: u64,
    header: Header,
    manifest: Manifest,
    view_key: Key,
    export_key: RwLock<Option<Key>>,
}

#[derive(Debug, Default, Clone)]
pub struct VerifyReport {
    pub checked: usize,
    /// 因缺少导出密钥而只校验了结构的文件。
    pub skipped_export_only: usize,
    pub failures: Vec<(String, String)>,
}

#[derive(Debug, Default, Clone)]
pub struct ExportReport {
    pub files: usize,
    pub dirs: usize,
    pub bytes: u64,
    /// 因本机文件名限制（非法字符、大小写重名）而改名的条目数。
    pub renamed: usize,
}

fn read_at(f: &mut File, off: u64, buf: &mut [u8]) -> Result<(), FormatError> {
    f.seek(SeekFrom::Start(off))?;
    f.read_exact(buf).map_err(|e| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            FormatError::Corrupt("文件被截断")
        } else {
            e.into()
        }
    })
}

fn locate(f: &mut File) -> Result<(u64, Footer, Header, Vec<u8>), FormatError> {
    let len = f.metadata()?.len();
    if len < FOOTER_LEN as u64 {
        return Err(FormatError::NotSealed);
    }
    let mut fb = [0u8; FOOTER_LEN];
    read_at(f, len - FOOTER_LEN as u64, &mut fb)?;
    let footer = Footer::decode(&fb)?;
    let base = len
        .checked_sub(footer.payload_len)
        .ok_or(FormatError::Corrupt("尾部长度超过文件"))?;
    let mut hb = vec![0u8; footer.header_len as usize];
    read_at(f, base, &mut hb)?;
    if sha256(&hb) != footer.header_hash {
        return Err(FormatError::Corrupt("头部校验失败"));
    }
    let header = Header::decode(&hb)?;
    Ok((base, footer, header, hb))
}

impl Package {
    /// 检查文件是否为交付包，以及是否需要查看密码。
    pub fn probe(path: &Path) -> Result<Probe, FormatError> {
        let mut f = File::open(path)?;
        let (base, footer, header, _) = locate(&mut f)?;
        Ok(Probe {
            package_id: hex::encode(header.package_id),
            needs_password: header.slot.needs_password(),
            base,
            payload_len: footer.payload_len,
        })
    }

    pub fn open(path: &Path, password: Option<&str>) -> Result<Self, FormatError> {
        let mut f = File::open(path)?;
        let (base, footer, header, hb) = locate(&mut f)?;
        let view_key = header.slot.unlock(&header.package_id, password)?;
        let mut mb = vec![0u8; footer.manifest_len as usize];
        read_at(&mut f, base + footer.manifest_off, &mut mb)?;
        let packed = open(&view_key, &manifest_aad(&hb), &mb)
            .map_err(|_| FormatError::Corrupt("目录清单校验失败"))?;
        let json = zstd::bulk::decompress(&packed, 256 * 1024 * 1024)
            .map_err(|_| FormatError::Corrupt("目录清单解压失败"))?;
        let manifest: Manifest =
            serde_json::from_slice(&json).map_err(|_| FormatError::Corrupt("目录清单格式错误"))?;
        manifest.validate(header.chunk_size, footer.manifest_off)?;
        Ok(Package {
            file: Mutex::new(f),
            base,
            header,
            manifest,
            view_key,
            export_key: RwLock::new(None),
        })
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
    pub fn package_id(&self) -> [u8; 16] {
        self.header.package_id
    }
    /// 申请码需要携带的临时公钥。
    pub fn export_epk(&self) -> [u8; 32] {
        self.header.export_epk
    }
    pub fn has_export_key(&self) -> bool {
        self.export_key
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .is_some()
    }

    /// 设置导出密钥（来自授权码）。先用一个导出类文件试解，确认密钥正确。
    pub fn set_export_key(&self, key: Key) -> Result<(), FormatError> {
        if !self.manifest.export_check.is_empty()
            && hex::encode(seal_crypto::export_check(&key)) != self.manifest.export_check
        {
            return Err(FormatError::Crypto(seal_crypto::CryptoError::Auth));
        }
        if let Some((idx, e)) = self
            .manifest
            .entries
            .iter()
            .enumerate()
            .find(|(_, e)| e.class == KeyClass::Export && !e.chunks.is_empty())
        {
            self.decrypt_chunk(idx, e, 0, &key)?;
        }
        *self.export_key.write().unwrap_or_else(|p| p.into_inner()) = Some(key);
        Ok(())
    }

    /// 仅测试与授权工具使用：直接用授权工具私钥算出导出密钥。
    pub fn unlock_export_with_issuer(&self, issuer: &IssuerSecret) -> Result<(), FormatError> {
        let k = issuer.export_key(&self.header.export_epk)?;
        self.set_export_key(k)
    }

    pub fn find(&self, path: &str) -> Option<usize> {
        self.manifest.entries.iter().position(|e| e.path == path)
    }

    fn key_for(&self, e: &Entry) -> Result<Key, FormatError> {
        match e.class {
            KeyClass::View => Ok(self.view_key.clone()),
            KeyClass::Export => self
                .export_key
                .read()
                .unwrap_or_else(|p| p.into_inner())
                .clone()
                .ok_or(FormatError::NeedExportKey),
        }
    }

    fn decrypt_chunk(
        &self,
        idx: usize,
        e: &Entry,
        ci: usize,
        key: &Key,
    ) -> Result<Vec<u8>, FormatError> {
        let c = &e.chunks[ci];
        let mut buf = vec![0u8; c.len as usize];
        {
            let mut f = self.file.lock().unwrap_or_else(|p| p.into_inner());
            read_at(&mut f, self.base + c.off, &mut buf)?;
        }
        let aad = chunk_aad(
            &self.header.package_id,
            idx as u32,
            ci as u32,
            e.chunks.len() as u32,
            c.z,
        );
        let body = open(key, &aad, &buf).map_err(|_| FormatError::Corrupt("数据块校验失败"))?;
        let plain = if c.z {
            zstd::bulk::decompress(&body, c.plain as usize)
                .map_err(|_| FormatError::Corrupt("数据块解压失败"))?
        } else {
            body
        };
        if plain.len() != c.plain as usize {
            return Err(FormatError::Corrupt("数据块长度不符"));
        }
        Ok(plain)
    }

    /// 读取文件的一段明文（供查看器按 Range 取数），不写磁盘。
    pub fn read_range(&self, idx: usize, offset: u64, len: usize) -> Result<Vec<u8>, FormatError> {
        let e = self
            .manifest
            .entries
            .get(idx)
            .ok_or_else(|| FormatError::NotFound(idx.to_string()))?;
        if e.kind != EntryKind::File {
            return Err(FormatError::NotFound(e.path.clone()));
        }
        let key = self.key_for(e)?;
        let end = (offset.saturating_add(len as u64)).min(e.size);
        if offset >= end {
            return Ok(Vec::new());
        }
        let cs = self.header.chunk_size as u64;
        let mut out = Vec::with_capacity((end - offset) as usize);
        for ci in (offset / cs)..=((end - 1) / cs) {
            let plain = self.decrypt_chunk(idx, e, ci as usize, &key)?;
            let cstart = ci * cs;
            let a = offset.max(cstart) - cstart;
            let b = end.min(cstart + plain.len() as u64) - cstart;
            out.extend_from_slice(&plain[a as usize..b as usize]);
        }
        Ok(out)
    }

    fn stream(
        &self,
        idx: usize,
        sink: &mut dyn FnMut(&[u8]) -> Result<(), FormatError>,
    ) -> Result<[u8; 32], FormatError> {
        let e = &self.manifest.entries[idx];
        let key = self.key_for(e)?;
        let mut h = Sha256State::new();
        for ci in 0..e.chunks.len() {
            let p = self.decrypt_chunk(idx, e, ci, &key)?;
            h.update(&p);
            sink(&p)?;
        }
        Ok(h.finish())
    }

    /// 完整校验：解密所有能解密的文件并比对 SHA-256。
    pub fn verify(&self) -> VerifyReport {
        let mut r = VerifyReport::default();
        for (idx, e) in self.manifest.entries.iter().enumerate() {
            if e.kind != EntryKind::File {
                continue;
            }
            if e.class == KeyClass::Export && !self.has_export_key() {
                r.skipped_export_only += 1;
                continue;
            }
            r.checked += 1;
            match self.stream(idx, &mut |_| Ok(())) {
                Ok(h) if hex::encode(h) == e.sha256 => {}
                Ok(_) => r.failures.push((e.path.clone(), "SHA-256 不一致".into())),
                Err(err) => r.failures.push((e.path.clone(), err.to_string())),
            }
        }
        r
    }

    /// 按原目录结构导出全部文件。调用方负责先确认授权（查看器在验证授权码后才调用）。
    /// 需要导出密钥；目标已存在的文件不覆盖。
    pub fn export_all(
        &self,
        dest: &Path,
        progress: &mut dyn FnMut(&str, u64) -> bool,
    ) -> Result<ExportReport, FormatError> {
        if !self.has_export_key() {
            return Err(FormatError::NeedExportKey);
        }
        fs::create_dir_all(dest)?;
        let root = dest.canonicalize()?;
        let mut rep = ExportReport::default();
        let mut namer = crate::localname::LocalNamer::new(cfg!(windows));
        for (idx, e) in self.manifest.entries.iter().enumerate() {
            crate::validate_rel_path(&e.path)?;
            let local = namer.local(&e.path, e.kind == EntryKind::Dir);
            let target: PathBuf = local.split('/').fold(root.clone(), |p, s| p.join(s));
            match e.kind {
                EntryKind::Dir => {
                    fs::create_dir_all(&target)?;
                    rep.dirs += 1;
                }
                EntryKind::File => {
                    if target.exists() {
                        return Err(FormatError::Exists(target));
                    }
                    if let Some(parent) = target.parent() {
                        fs::create_dir_all(parent)?;
                        if !parent.canonicalize()?.starts_with(&root) {
                            return Err(FormatError::BadPath(e.path.clone()));
                        }
                    }
                    let fname = target.file_name().unwrap_or_default().to_string_lossy();
                    let tmp = target.with_file_name(format!(".{fname}.sealpart"));
                    let res = (|| {
                        let mut out = File::options().write(true).create_new(true).open(&tmp)?;
                        let h = self.stream(idx, &mut |b| Ok(out.write_all(b)?))?;
                        out.sync_all()?;
                        // Windows 上必须先关闭文件再改名，否则 U 盘、网络盘或杀毒扫描时会报「文件被占用」。
                        drop(out);
                        if hex::encode(h) != e.sha256 {
                            return Err(FormatError::Corrupt("导出文件校验不一致"));
                        }
                        fs::rename(&tmp, &target)?;
                        Ok(())
                    })();
                    if let Err(err) = res {
                        let _ = fs::remove_file(&tmp);
                        return Err(err);
                    }
                    rep.files += 1;
                    rep.bytes += e.size;
                    if !progress(&e.path, rep.bytes) {
                        return Err(FormatError::Cancelled);
                    }
                }
            }
        }
        rep.renamed = namer.renamed;
        Ok(rep)
    }
}
