//! Header / Footer 的二进制布局（小端）。

use seal_crypto::{Argon2Params, ViewSlot};

use crate::FormatError;

pub const MAGIC: &[u8; 8] = b"YTSEALBX";
pub const FOOT_MAGIC: &[u8; 8] = b"YTSBFOOT";
pub const FORMAT_VERSION: u16 = 1;
pub const FOOTER_LEN: usize = 72;
const MAX_HEADER: usize = 4096;

pub const FLAG_PASSWORD: u16 = 1;

#[derive(Debug, Clone)]
pub struct Header {
    pub version: u16,
    pub flags: u16,
    pub chunk_size: u32,
    pub package_id: [u8; 16],
    pub export_epk: [u8; 32],
    pub slot: ViewSlot,
}

impl Header {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(160);
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&self.version.to_le_bytes());
        b.extend_from_slice(&self.flags.to_le_bytes());
        b.extend_from_slice(&self.chunk_size.to_le_bytes());
        b.extend_from_slice(&self.package_id);
        b.extend_from_slice(&self.export_epk);
        let (kind, body) = match &self.slot {
            ViewSlot::Embedded { masked } => (0u8, masked.to_vec()),
            ViewSlot::Password {
                salt,
                params,
                wrapped,
            } => {
                let mut v = salt.to_vec();
                for x in [params.m_kib, params.t, params.p] {
                    v.extend_from_slice(&x.to_le_bytes());
                }
                v.extend_from_slice(wrapped);
                (1u8, v)
            }
        };
        b.push(kind);
        b.extend_from_slice(&(body.len() as u16).to_le_bytes());
        b.extend_from_slice(&body);
        b
    }

    pub fn decode(b: &[u8]) -> Result<Self, FormatError> {
        let mut r = Cur(b);
        if r.take(8)? != MAGIC {
            return Err(FormatError::NotSealed);
        }
        let version = r.u16()?;
        if version != FORMAT_VERSION {
            return Err(FormatError::UnsupportedVersion(version));
        }
        let flags = r.u16()?;
        let chunk_size = r.u32()?;
        if !(4096..=16 * 1024 * 1024).contains(&chunk_size) {
            return Err(FormatError::Corrupt("分块大小无效"));
        }
        let package_id = r.arr::<16>()?;
        let export_epk = r.arr::<32>()?;
        let kind = r.take(1)?[0];
        let len = r.u16()? as usize;
        let body = r.take(len)?;
        let mut s = Cur(body);
        let slot = match kind {
            0 => ViewSlot::Embedded {
                masked: s.arr::<32>()?,
            },
            1 => {
                let salt = s.arr::<16>()?;
                let params = Argon2Params {
                    m_kib: s.u32()?,
                    t: s.u32()?,
                    p: s.u32()?,
                };
                if params.m_kib > 4 * 1024 * 1024 || params.t > 64 || params.p > 16 {
                    return Err(FormatError::Corrupt("密码参数超出范围"));
                }
                ViewSlot::Password {
                    salt,
                    params,
                    wrapped: s.0.to_vec(),
                }
            }
            _ => return Err(FormatError::Corrupt("未知密钥槽")),
        };
        if !r.0.is_empty() {
            return Err(FormatError::Corrupt("头部长度不符"));
        }
        Ok(Header {
            version,
            flags,
            chunk_size,
            package_id,
            export_epk,
            slot,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Footer {
    pub header_len: u32,
    pub manifest_off: u64,
    pub manifest_len: u64,
    pub payload_len: u64,
    pub header_hash: [u8; 32],
}

impl Footer {
    pub fn encode(&self) -> [u8; FOOTER_LEN] {
        let mut b = [0u8; FOOTER_LEN];
        b[..8].copy_from_slice(FOOT_MAGIC);
        b[8..12].copy_from_slice(&self.header_len.to_le_bytes());
        // 12..16 保留
        b[16..24].copy_from_slice(&self.manifest_off.to_le_bytes());
        b[24..32].copy_from_slice(&self.manifest_len.to_le_bytes());
        b[32..40].copy_from_slice(&self.payload_len.to_le_bytes());
        b[40..72].copy_from_slice(&self.header_hash);
        b
    }

    pub fn decode(b: &[u8; FOOTER_LEN]) -> Result<Self, FormatError> {
        if &b[..8] != FOOT_MAGIC {
            return Err(FormatError::NotSealed);
        }
        let u64_at = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
        let f = Footer {
            header_len: u32::from_le_bytes(b[8..12].try_into().unwrap()),
            manifest_off: u64_at(16),
            manifest_len: u64_at(24),
            payload_len: u64_at(32),
            header_hash: b[40..72].try_into().unwrap(),
        };
        let hl = f.header_len as u64;
        if hl < 64
            || hl as usize > MAX_HEADER
            || f.payload_len < hl + FOOTER_LEN as u64
            || f.manifest_off < hl
            || f.manifest_off
                .checked_add(f.manifest_len)
                .and_then(|e| e.checked_add(FOOTER_LEN as u64))
                != Some(f.payload_len)
            || f.manifest_len > 512 * 1024 * 1024
        {
            return Err(FormatError::Corrupt("尾部定位信息无效"));
        }
        Ok(f)
    }
}

struct Cur<'a>(&'a [u8]);
impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], FormatError> {
        if self.0.len() < n {
            return Err(FormatError::Corrupt("头部被截断"));
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn arr<const N: usize>(&mut self) -> Result<[u8; N], FormatError> {
        Ok(self.take(N)?.try_into().unwrap())
    }
    fn u16(&mut self) -> Result<u16, FormatError> {
        Ok(u16::from_le_bytes(self.arr()?))
    }
    fn u32(&mut self) -> Result<u32, FormatError> {
        Ok(u32::from_le_bytes(self.arr()?))
    }
}

/// 分块 AAD：把块绑定到包、文件序号、块序号和块总数，防止替换、重排与截断。
pub fn chunk_aad(
    package_id: &[u8; 16],
    file_idx: u32,
    chunk_idx: u32,
    chunk_count: u32,
    z: bool,
) -> [u8; 34] {
    let mut a = [0u8; 34];
    a[..16].copy_from_slice(package_id);
    a[16..21].copy_from_slice(b"chunk");
    a[21..25].copy_from_slice(&file_idx.to_le_bytes());
    a[25..29].copy_from_slice(&chunk_idx.to_le_bytes());
    a[29..33].copy_from_slice(&chunk_count.to_le_bytes());
    a[33] = z as u8;
    a
}

pub fn manifest_aad(header: &[u8]) -> Vec<u8> {
    let mut a = header.to_vec();
    a.extend_from_slice(b"manifest");
    a
}
