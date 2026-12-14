//! 按扩展名决定文件能否在应用内预览，以及是否值得压缩。

/// 默认排除的目录/文件名（制作端界面可修改）。
pub const DEFAULT_EXCLUDES: &[&str] = &[
    ".git",
    ".svn",
    ".hg",
    "node_modules",
    ".DS_Store",
    "Thumbs.db",
    "desktop.ini",
    "__MACOSX",
];

const PREVIEW: &[&str] = &[
    // 文档
    "pdf",
    "docx",
    "xlsx",
    "xlsm",
    "csv",
    "tsv",
    "pptx",
    "md",
    "markdown",
    // 图片
    "png",
    "jpg",
    "jpeg",
    "gif",
    "webp",
    "bmp",
    "svg",
    "ico",
    "tif",
    "tiff",
    "avif",
    // 音视频
    "mp4",
    "webm",
    "m4v",
    "mov",
    "mp3",
    "m4a",
    "aac",
    "wav",
    "ogg",
    "oga",
    "flac",
    // 文本与代码
    "txt",
    "log",
    "json",
    "jsonc",
    "xml",
    "yaml",
    "yml",
    "toml",
    "ini",
    "conf",
    "cfg",
    "properties",
    "env",
    "html",
    "htm",
    "css",
    "scss",
    "less",
    "js",
    "mjs",
    "cjs",
    "ts",
    "tsx",
    "jsx",
    "vue",
    "svelte",
    "rs",
    "go",
    "py",
    "java",
    "kt",
    "kts",
    "swift",
    "c",
    "h",
    "cc",
    "cpp",
    "hpp",
    "cs",
    "php",
    "rb",
    "lua",
    "sh",
    "bash",
    "zsh",
    "ps1",
    "bat",
    "cmd",
    "sql",
    "graphql",
    "proto",
    "gradle",
    "dockerfile",
    "makefile",
    "gitignore",
    "editorconfig",
    "lock",
];

const INCOMPRESSIBLE: &[&str] = &[
    "zip", "7z", "rar", "gz", "tgz", "bz2", "xz", "zst", "jar", "apk", "ipa", "dmg", "jpg", "jpeg",
    "png", "gif", "webp", "avif", "heic", "mp4", "m4v", "mov", "mkv", "webm", "avi", "mp3", "m4a",
    "aac", "ogg", "flac", "docx", "xlsx", "xlsm", "pptx",
];

fn ext_of(name: &str) -> String {
    let base = name.rsplit('/').next().unwrap_or(name);
    let lower = base.to_ascii_lowercase();
    match lower.rsplit_once('.') {
        Some(("", e)) => e.to_string(), // .gitignore
        Some((_, e)) => e.to_string(),
        None => lower, // Makefile / Dockerfile
    }
}

/// 应用内可预览：可预览文件只用查看密钥加密，其余文件只用导出密钥加密。
pub fn is_previewable(path: &str) -> bool {
    PREVIEW.contains(&ext_of(path).as_str())
}

pub(crate) fn worth_compressing(path: &str) -> bool {
    !INCOMPRESSIBLE.contains(&ext_of(path).as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classify() {
        assert!(is_previewable("a/B.PDF"));
        assert!(is_previewable("Makefile"));
        assert!(is_previewable(".gitignore"));
        assert!(!is_previewable("管网总图.dwg"));
        assert!(!is_previewable("archive.zip"));
        assert!(!worth_compressing("v.MP4"));
        assert!(worth_compressing("a.txt"));
    }
}
