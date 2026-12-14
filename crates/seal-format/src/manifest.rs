use serde::{Deserialize, Serialize};

use crate::{validate_rel_path, FormatError};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    File,
    Dir,
}

/// 文件用哪把密钥加密。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum KeyClass {
    /// 可预览，查看密钥。
    View,
    /// 不可预览，仅导出密钥。
    Export,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChunkRef {
    /// 相对数据区起点的偏移。
    pub off: u64,
    /// 密文长度（含 nonce 与 tag）。
    pub len: u32,
    /// 明文长度。
    pub plain: u32,
    /// 是否 zstd 压缩。
    pub z: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub kind: EntryKind,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub mtime: i64,
    #[serde(default)]
    pub sha256: String,
    pub class: KeyClass,
    #[serde(default)]
    pub chunks: Vec<ChunkRef>,
}

impl Entry {
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub title: String,
    #[serde(default)]
    pub recipient: String,
    #[serde(default)]
    pub watermark: String,
    pub created: i64,
    /// 可选查看有效期（Unix 秒）。
    #[serde(default)]
    pub view_until: Option<i64>,
    /// 导出密钥校验值（十六进制），见 `seal_crypto::export_check`。
    #[serde(default)]
    pub export_check: String,
    pub entries: Vec<Entry>,
}

impl Manifest {
    pub fn file_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.kind == EntryKind::File)
            .count()
    }
    pub fn total_size(&self) -> u64 {
        self.entries.iter().map(|e| e.size).sum()
    }

    /// 解析后对不可信字段做一致性检查。
    pub(crate) fn validate(&self, chunk_size: u32, data_end: u64) -> Result<(), FormatError> {
        let mut seen = std::collections::HashSet::new();
        for e in &self.entries {
            validate_rel_path(&e.path)?;
            if !seen.insert(e.path.to_lowercase()) {
                return Err(FormatError::Corrupt("目录清单中有重复路径"));
            }
            let mut total = 0u64;
            for (i, c) in e.chunks.iter().enumerate() {
                let last = i + 1 == e.chunks.len();
                if c.plain == 0 || c.plain > chunk_size || (!last && c.plain != chunk_size) {
                    return Err(FormatError::Corrupt("分块长度不一致"));
                }
                if c.off
                    .checked_add(c.len as u64)
                    .is_none_or(|end| end > data_end)
                {
                    return Err(FormatError::Corrupt("分块越界"));
                }
                total += c.plain as u64;
            }
            if e.kind == EntryKind::Dir && !e.chunks.is_empty() || total != e.size {
                return Err(FormatError::Corrupt("文件大小与分块不一致"));
            }
        }
        Ok(())
    }
}
