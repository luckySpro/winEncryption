use std::fs;
use std::path::Path;

use seal_format::*;

fn fast_opts(issuer: &IssuerSecret) -> PackOptions {
    let mut o = PackOptions::new("测试交付", issuer.public());
    o.recipient = "华东设计院".into();
    o.argon = Argon2Params {
        m_kib: 256,
        t: 1,
        p: 1,
    };
    o.chunk_size = 4096; // 小分块便于覆盖跨块读取
    o
}

/// 生成演示目录：可预览文件、仅导出文件、空目录、空文件、跨多块大文件、排除目录。
fn sample(dir: &Path) {
    fs::create_dir_all(dir.join("01-设计文档")).unwrap();
    fs::create_dir_all(dir.join("空目录")).unwrap();
    fs::create_dir_all(dir.join(".git/objects")).unwrap();
    fs::write(dir.join(".git/objects/x"), b"secret git").unwrap();
    fs::write(dir.join("01-设计文档/说明.md"), "# 标题\n正文".repeat(500)).unwrap();
    fs::write(dir.join("01-设计文档/管网总图.dwg"), vec![0xABu8; 10_000]).unwrap();
    fs::write(dir.join("空文件.txt"), b"").unwrap();
    let big: Vec<u8> = (0..50_000u32)
        .flat_map(|i| (i.wrapping_mul(2654435761)).to_le_bytes())
        .collect();
    fs::write(dir.join("data.json"), &big).unwrap();
}

fn build(
    tmp: &Path,
    host: Option<&[u8]>,
    password: Option<&str>,
) -> (std::path::PathBuf, IssuerSecret) {
    let src = tmp.join("src");
    sample(&src);
    let issuer = IssuerSecret::generate().unwrap();
    let mut o = fast_opts(&issuer);
    o.password = password.map(String::from);
    let host_path = host.map(|h| {
        let p = tmp.join("viewer.exe");
        fs::write(&p, h).unwrap();
        p
    });
    let out = tmp.join("out.exe");
    let s = pack(&src, &out, host_path.as_deref(), &o, &mut |_| true).unwrap();
    assert_eq!(s.files, 4);
    assert_eq!(s.export_files, 1);
    assert_eq!(s.dirs, 2);
    (out, issuer)
}

#[test]
fn roundtrip_view_and_export() {
    let t = tempfile::tempdir().unwrap();
    let (out, issuer) = build(t.path(), None, None);
    let mut p = Package::open(&out, None).unwrap();
    let m = p.manifest();
    assert_eq!(m.title, "测试交付");
    assert!(
        m.entries.iter().all(|e| !e.path.starts_with(".git")),
        "默认排除 .git"
    );

    // 跨块随机读取
    let src_big = fs::read(t.path().join("src/data.json")).unwrap();
    let idx = p.find("data.json").unwrap();
    assert_eq!(
        p.read_range(idx, 4000, 9000).unwrap(),
        &src_big[4000..13000]
    );
    assert_eq!(
        p.read_range(idx, src_big.len() as u64 - 5, 100).unwrap(),
        &src_big[src_big.len() - 5..]
    );
    assert!(p
        .read_range(idx, src_big.len() as u64 + 1, 10)
        .unwrap()
        .is_empty());

    // 仅导出文件在没有导出密钥时不可读
    let dwg = p.find("01-设计文档/管网总图.dwg").unwrap();
    assert!(matches!(
        p.read_range(dwg, 0, 10),
        Err(FormatError::NeedExportKey)
    ));
    let r = p.verify();
    assert_eq!(
        (r.checked, r.skipped_export_only, r.failures.len()),
        (3, 1, 0)
    );
    assert!(matches!(
        p.export_all(&t.path().join("x"), &mut |_, _| true),
        Err(FormatError::NeedExportKey)
    ));

    // 错误的授权工具密钥被拒绝
    let wrong = IssuerSecret::generate().unwrap();
    assert!(p.unlock_export_with_issuer(&wrong).is_err());

    p.unlock_export_with_issuer(&issuer).unwrap();
    assert_eq!(p.verify().failures.len(), 0);
    let dest = t.path().join("导出");
    let rep = p.export_all(&dest, &mut |_, _| true).unwrap();
    assert_eq!(rep.files, 4);
    for f in [
        "01-设计文档/说明.md",
        "01-设计文档/管网总图.dwg",
        "空文件.txt",
        "data.json",
    ] {
        assert_eq!(
            fs::read(dest.join(f)).unwrap(),
            fs::read(t.path().join("src").join(f)).unwrap(),
            "{f}"
        );
    }
    assert!(dest.join("空目录").is_dir());
    // 不覆盖已有文件
    assert!(matches!(
        p.export_all(&dest, &mut |_, _| true),
        Err(FormatError::Exists(_))
    ));
}

#[test]
fn appended_to_host_executable() {
    let t = tempfile::tempdir().unwrap();
    let host = b"MZ\x90\x00fake viewer program bytes".repeat(1000);
    let (out, _) = build(t.path(), Some(&host), None);
    let bytes = fs::read(&out).unwrap();
    assert_eq!(&bytes[..host.len()], &host[..], "宿主程序原样保留");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let host_mode = fs::metadata(t.path().join("viewer.exe"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(
            fs::metadata(&out).unwrap().permissions().mode(),
            host_mode,
            "沿用宿主权限"
        );
    }
    let probe = Package::probe(&out).unwrap();
    assert_eq!(probe.base, host.len() as u64);
    let p = Package::open(&out, None).unwrap();
    assert_eq!(p.verify().failures.len(), 0);
    // 明文不出现在输出中
    assert!(!bytes.windows(6).any(|w| w == "# 标题".as_bytes()));
}

#[test]
fn password_slot() {
    let t = tempfile::tempdir().unwrap();
    let (out, _) = build(t.path(), None, Some("123456"));
    assert!(Package::probe(&out).unwrap().needs_password);
    assert!(Package::open(&out, None).is_err());
    assert!(Package::open(&out, Some("wrong")).is_err());
    assert!(Package::open(&out, Some("123456")).is_ok());
}

#[test]
fn not_sealed_and_truncated() {
    let t = tempfile::tempdir().unwrap();
    let plain = t.path().join("plain.exe");
    fs::write(&plain, b"just a program").unwrap();
    assert!(matches!(
        Package::probe(&plain),
        Err(FormatError::NotSealed)
    ));

    let (out, _) = build(t.path(), None, None);
    let mut b = fs::read(&out).unwrap();
    b.drain(100..200); // 中间截掉一段
    fs::write(&out, &b).unwrap();
    assert!(Package::open(&out, None).is_err());
}

/// 逐字节翻转数据区中的若干位置：要么打不开，要么校验报告失败；绝不能静默返回错误内容。
#[test]
fn tamper_is_detected() {
    let t = tempfile::tempdir().unwrap();
    let (out, issuer) = build(t.path(), None, None);
    let orig = fs::read(&out).unwrap();
    let len = orig.len();
    let positions: Vec<usize> = (0..40)
        .map(|i| 1 + i * (len - 2) / 40)
        .chain([len - 1, len - 40, 20])
        .collect();
    for pos in positions {
        let mut b = orig.clone();
        b[pos] ^= 0x01;
        let path = t.path().join("tampered.bin");
        fs::write(&path, &b).unwrap();
        let detected = match Package::open(&path, None) {
            Err(_) => true,
            Ok(mut p) => {
                p.unlock_export_with_issuer(&issuer).is_err() || !p.verify().failures.is_empty()
            }
        };
        assert!(detected, "第 {pos} 字节被修改却未被发现");
    }
}

/// 交换两个分块：AAD 绑定位置，必须失败。
#[test]
fn chunk_swap_is_detected() {
    let t = tempfile::tempdir().unwrap();
    let (out, _) = build(t.path(), None, None);
    let p = Package::open(&out, None).unwrap();
    let e = &p.manifest().entries[p.find("data.json").unwrap()];
    let (a, b) = (e.chunks[0].clone(), e.chunks[1].clone());
    assert_eq!(a.len, b.len);
    drop(p);
    let mut bytes = fs::read(&out).unwrap();
    let (ao, bo, n) = (a.off as usize, b.off as usize, a.len as usize);
    let ca = bytes[ao..ao + n].to_vec();
    let cb = bytes[bo..bo + n].to_vec();
    bytes[ao..ao + n].copy_from_slice(&cb);
    bytes[bo..bo + n].copy_from_slice(&ca);
    fs::write(&out, &bytes).unwrap();
    let p = Package::open(&out, None).unwrap();
    assert!(p.read_range(p.find("data.json").unwrap(), 0, 10).is_err());
}

#[test]
fn cancel_removes_temp() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    sample(&src);
    let issuer = IssuerSecret::generate().unwrap();
    let out = t.path().join("out.exe");
    let mut n = 0;
    let r = pack(&src, &out, None, &fast_opts(&issuer), &mut |_| {
        n += 1;
        n < 5
    });
    assert!(matches!(r, Err(FormatError::Cancelled)));
    let left: Vec<_> = fs::read_dir(t.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, vec![std::ffi::OsString::from("src")], "不留下半成品");
}

#[test]
fn scan_preview() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    sample(&src);
    let ex: Vec<String> = DEFAULT_EXCLUDES.iter().map(|s| s.to_string()).collect();
    let r = scan_source(&src, &ex).unwrap();
    assert_eq!(r.excluded, vec![".git".to_string()]);
    assert_eq!(r.entries.iter().filter(|e| !e.dir).count(), 4);
    assert_eq!(
        r.entries
            .iter()
            .filter(|e| !e.dir && !e.previewable)
            .count(),
        1
    );
}
