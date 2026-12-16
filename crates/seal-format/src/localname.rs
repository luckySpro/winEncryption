//! 导出时把包内路径转成本机可用的文件名。
//!
//! 包内路径在制作时已排除 `..`、保留名、末尾点或空格等（见 `validate_rel_path`），
//! 但 macOS / Linux 允许的 `< > " | ? *` 在 Windows 上不能用；只差大小写的两个文件
//! 在 Windows 和默认的 macOS 文件系统上也会互相覆盖。这里逐段替换非法字符，
//! 并对大小写不敏感地去重（`名字 (2).ext`），保证每个条目导出到不同的位置。

use std::collections::{HashMap, HashSet};

pub(crate) struct LocalNamer {
    windows: bool,
    /// 包内目录路径 → 本机相对路径
    dirs: HashMap<String, String>,
    /// 已占用的本机相对路径（小写）
    used: HashSet<String>,
    pub(crate) renamed: usize,
}

impl LocalNamer {
    pub(crate) fn new(windows: bool) -> Self {
        Self {
            windows,
            dirs: HashMap::new(),
            used: HashSet::new(),
            renamed: 0,
        }
    }

    fn clean(&self, seg: &str) -> String {
        if !self.windows {
            return seg.to_string();
        }
        seg.chars()
            .map(|c| {
                if r#"<>:"|?*\"#.contains(c) || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .collect()
    }

    /// 返回本机相对路径（`/` 分隔）。目录条目会被记住，供其下的文件使用。
    pub(crate) fn local(&mut self, rel: &str, is_dir: bool) -> String {
        if let Some(d) = self.dirs.get(rel) {
            return d.clone();
        }
        let (parent_rel, name) = match rel.rsplit_once('/') {
            Some((p, n)) => (Some(p), n),
            None => (None, rel),
        };
        let parent = parent_rel.map(|p| self.local(p, true));
        let join = |n: &str| match &parent {
            Some(p) => format!("{p}/{n}"),
            None => n.to_string(),
        };
        let base = self.clean(name);
        let mut out = join(&base);
        if self.used.contains(&out.to_lowercase()) {
            let (stem, ext) = match base.rfind('.') {
                Some(i) if i > 0 && !is_dir => (&base[..i], &base[i..]),
                _ => (base.as_str(), ""),
            };
            let mut n = 2;
            loop {
                out = join(&format!("{stem} ({n}){ext}"));
                if !self.used.contains(&out.to_lowercase()) {
                    break;
                }
                n += 1;
            }
        }
        if out != rel {
            self.renamed += 1;
        }
        self.used.insert(out.to_lowercase());
        if is_dir {
            self.dirs.insert(rel.to_string(), out.clone());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::LocalNamer;

    #[test]
    fn windows_chars_and_case() {
        let mut n = LocalNamer::new(true);
        assert_eq!(n.local("a?b", true), "a_b");
        assert_eq!(n.local("a?b/x<1>.txt", false), "a_b/x_1_.txt");
        assert_eq!(n.local("a?b/X<1>.TXT", false), "a_b/X_1_ (2).TXT");
        assert_eq!(n.local("Readme.md", false), "Readme.md");
        assert_eq!(n.local("README.md", false), "README (2).md");
        // 替换后与已有文件同名
        assert_eq!(n.local("a_b", true), "a_b (2)");
        assert_eq!(n.renamed, 5);
    }

    #[test]
    fn unix_keeps_chars_but_dedupes_case() {
        let mut n = LocalNamer::new(false);
        assert_eq!(n.local("q?.txt", false), "q?.txt");
        assert_eq!(n.local("Dir", true), "Dir");
        assert_eq!(n.local("dir/a", false), "dir (2)/a");
        assert_eq!(n.local("Dir/a", false), "Dir/a");
    }
}
