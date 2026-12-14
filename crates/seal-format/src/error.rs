use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("不是云图SealBox 交付包")]
    NotSealed,
    #[error("交付包格式版本 {0} 不受支持，请升级云图SealBox")]
    UnsupportedVersion(u16),
    #[error("交付包已损坏：{0}")]
    Corrupt(&'static str),
    #[error(transparent)]
    Crypto(#[from] seal_crypto::CryptoError),
    #[error("读写失败：{0}")]
    Io(#[from] std::io::Error),
    #[error("包内路径不安全：{0}")]
    BadPath(String),
    #[error("该文件需要导出授权")]
    NeedExportKey,
    #[error("已取消")]
    Cancelled,
    #[error("目标已存在：{0}")]
    Exists(PathBuf),
    #[error("找不到文件：{0}")]
    NotFound(String),
}
