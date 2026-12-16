//! 云图SealBox 容器格式 SEAL v1。
//!
//! 数据区可以单独成文件，也可以追加在查看器可执行文件末尾：
//!
//! ```text
//! [宿主程序（可选）][Header][Chunk…][Manifest（加密）][Footer 72B]
//! ```
//!
//! 偏移量都相对数据区起点；数据区起点 = 文件长度 − Footer 中的 payload_len。

mod classify;
mod error;
mod layout;
mod localname;
mod manifest;
mod reader;
mod writer;

pub use classify::{is_previewable, DEFAULT_EXCLUDES};
pub use error::FormatError;
pub use layout::{FOOTER_LEN, FORMAT_VERSION};
pub use manifest::{ChunkRef, Entry, EntryKind, KeyClass, Manifest};
pub use reader::{ExportReport, Package, Probe, VerifyReport};
pub use seal_crypto::{Argon2Params, IssuerSecret, Key};
pub use writer::{
    pack, scan_source, PackOptions, PackSummary, Progress, ScanEntry, ScanResult, Stage,
};

/// 校验并规范化包内相对路径（来自不可信数据）。只允许 `/` 分隔的普通段。
pub fn validate_rel_path(p: &str) -> Result<(), FormatError> {
    let bad = || FormatError::BadPath(p.to_string());
    if p.is_empty() || p.len() > 4096 || p.starts_with('/') || p.contains('\\') || p.contains('\0')
    {
        return Err(bad());
    }
    for seg in p.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." || seg.contains(':') {
            return Err(bad());
        }
        let stem = seg.split('.').next().unwrap_or("").to_ascii_uppercase();
        let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.len() == 4
                && stem.as_bytes()[3].is_ascii_digit());
        if reserved || seg.ends_with(' ') || seg.ends_with('.') {
            return Err(bad());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_rel_path as v;
    #[test]
    fn paths() {
        assert!(v("a/b.txt").is_ok());
        assert!(v("设计文档/总体 说明.pdf").is_ok());
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "a/../../x",
            "a//b",
            "a\\b",
            "C:/x",
            "a/./b",
            "con.txt",
            "x/LPT1",
            "a. ",
            "a/b.",
        ] {
            assert!(v(bad).is_err(), "{bad}");
        }
    }
}
