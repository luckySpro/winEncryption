use super::*;

const CR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>files</key>
	<dict>
		<key>Resources/icon.icns</key>
		<data>
		AAAAAAAAAAAAAAAAAAAAAAAAAAA=
		</data>
		<key>Resources/payload.seal</key>
		<data>
		2jmj7l5rSw0yVb/vlWAYkK/YBwk=
		</data>
	</dict>
	<key>files2</key>
	<dict>
		<key>Resources/icon.icns</key>
		<dict>
			<key>hash2</key>
			<data>
			AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=
			</data>
		</dict>
		<key>Resources/payload.seal</key>
		<dict>
			<key>hash</key>
			<data>
			2jmj7l5rSw0yVb/vlWAYkK/YBwk=
			</data>
			<key>hash2</key>
			<data>
			47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=
			</data>
		</dict>
	</dict>
	<key>rules</key>
	<dict/>
</dict>
</plist>
"#;

const INFO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
	<key>CFBundleExecutable</key>
	<string>sealbox</string>
	<key>CFBundleName</key>
	<string>__SEALBOX_TITLE__</string>
</dict>
</plist>
"#;

/// 造一个最小的 64 位 Mach-O：一条 LC_CODE_SIGNATURE，签名里一个 SHA-256 签名目录（3 个特殊槽 + 2 个代码槽）。
fn thin_macho() -> Vec<u8> {
    let mut b = vec![0u8; 64];
    b[0..4].copy_from_slice(&MH_MAGIC_64.to_le_bytes());
    b[16..20].copy_from_slice(&1u32.to_le_bytes()); // ncmds
    b[32..36].copy_from_slice(&LC_CODE_SIGNATURE.to_le_bytes());
    b[36..40].copy_from_slice(&16u32.to_le_bytes());
    // 签名目录：头 44 字节 + 标识 "x\0" 对齐到 48，之后 3 个特殊槽、2 个代码槽
    let ident = 44u32;
    let hash_off: u32 = 48 + 3 * 32;
    let cd_len = hash_off + 2 * 32;
    let mut cd = vec![0u8; cd_len as usize];
    cd[0..4].copy_from_slice(&CSMAGIC_CODEDIRECTORY.to_be_bytes());
    cd[4..8].copy_from_slice(&cd_len.to_be_bytes());
    cd[8..12].copy_from_slice(&0x20400u32.to_be_bytes());
    cd[16..20].copy_from_slice(&hash_off.to_be_bytes());
    cd[20..24].copy_from_slice(&ident.to_be_bytes());
    cd[24..28].copy_from_slice(&3u32.to_be_bytes());
    cd[28..32].copy_from_slice(&2u32.to_be_bytes());
    cd[36] = 32;
    cd[37] = 2;
    cd[44] = b'x';
    for (i, v) in cd[hash_off as usize..].iter_mut().enumerate() {
        *v = 0xC0 ^ (i as u8); // 代码槽：不应被改动
    }
    let mut sb = Vec::new();
    sb.extend_from_slice(&CSMAGIC_EMBEDDED_SIGNATURE.to_be_bytes());
    sb.extend_from_slice(&(20 + cd_len).to_be_bytes());
    sb.extend_from_slice(&1u32.to_be_bytes());
    sb.extend_from_slice(&0u32.to_be_bytes());
    sb.extend_from_slice(&20u32.to_be_bytes());
    sb.extend_from_slice(&cd);
    let off = b.len() as u32;
    b[40..44].copy_from_slice(&off.to_le_bytes());
    b[44..48].copy_from_slice(&(sb.len() as u32).to_le_bytes());
    b.extend_from_slice(&sb);
    b
}

fn fat(slices: &[Vec<u8>]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&FAT_MAGIC.to_be_bytes());
    b.extend_from_slice(&(slices.len() as u32).to_be_bytes());
    let mut off = 4096u32;
    let mut body = Vec::new();
    for s in slices {
        b.extend_from_slice(&[0u8; 8]);
        b.extend_from_slice(&off.to_be_bytes());
        b.extend_from_slice(&(s.len() as u32).to_be_bytes());
        b.extend_from_slice(&12u32.to_be_bytes());
        body.push((off, s));
        off += 4096;
    }
    for (o, s) in body {
        b.resize(o as usize, 0);
        b.extend_from_slice(s);
    }
    b
}

fn slot(bin: &[u8], base: usize, n: usize) -> Vec<u8> {
    let cd = base + 64 + 20;
    let at = cd + 48 + 3 * 32 - n * 32;
    bin[at..at + 32].to_vec()
}

#[test]
fn patches_every_arch() {
    let thin = thin_macho();
    let mut bin = fat(&[thin.clone(), thin.clone()]);
    let before = bin.clone();
    assert_eq!(patch_signature(&mut bin, b"info", b"res").unwrap(), 2);
    for base in [4096, 8192] {
        assert_eq!(slot(&bin, base, 1), sha2::Sha256::digest(b"info").to_vec());
        assert_eq!(slot(&bin, base, 3), sha2::Sha256::digest(b"res").to_vec());
        assert_eq!(slot(&bin, base, 2), vec![0u8; 32], "槽 2 不变");
    }
    // 除了两个槽，其余字节都不变
    let diff = bin.iter().zip(&before).filter(|(a, b)| a != b).count();
    assert!(diff <= 4 * 32);
    let mut t = thin.clone();
    assert_eq!(patch_signature(&mut t, b"i", b"r").unwrap(), 1);
}

#[test]
fn rejects_unsigned_and_foreign() {
    let mut t = thin_macho();
    t[32..36].copy_from_slice(&0x19u32.to_le_bytes()); // 不再是签名命令
    assert!(patch_signature(&mut t, b"", b"").is_err());
    assert!(patch_signature(&mut b"MZ\x90\0garbage".to_vec(), b"", b"").is_err());
    // 只签了程序、没有资源槽
    let mut t = thin_macho();
    let cd = 64 + 20;
    t[cd + 24..cd + 28].copy_from_slice(&0u32.to_be_bytes());
    assert!(patch_signature(&mut t, b"", b"").is_err());
}

#[test]
fn code_resources_updated() {
    let s1 = [1u8; 20];
    let s2 = [2u8; 32];
    let x = update_code_resources(CR, &s1, &s2).unwrap();
    assert_eq!(x.matches(&base64(&s1)).count(), 2, "files 与 files2/hash");
    assert_eq!(x.matches(&base64(&s2)).count(), 1);
    assert!(x.contains("AAAAAAAAAAAAAAAAAAAAAAAAAAA="), "其他文件不动");
    assert!(update_code_resources("<plist/>", &s1, &s2).is_err());
}

#[test]
fn base64_matches_reference() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(
        base64(&sha1::Sha1::digest(b"")),
        "2jmj7l5rSw0yVb/vlWAYkK/YBwk="
    );
}

#[test]
fn names() {
    assert_eq!(app_name("华东/二期: 交付?"), "华东_二期_ 交付_");
    assert_eq!(app_name("  ..  "), "交付包");
    assert_eq!(xml_escape("A&B<\"'>"), "A&amp;B&lt;&quot;&apos;&gt;");
}

#[test]
fn builds_app_zip() {
    let t = tempfile::tempdir().unwrap();
    let tpl = t.path().join("tpl.app/Contents");
    fs::create_dir_all(tpl.join("MacOS")).unwrap();
    fs::create_dir_all(tpl.join("Resources")).unwrap();
    fs::create_dir_all(tpl.join("_CodeSignature")).unwrap();
    fs::write(tpl.join("Info.plist"), INFO).unwrap();
    fs::write(tpl.join("MacOS/sealbox"), fat(&[thin_macho()])).unwrap();
    fs::write(tpl.join("Resources/icon.icns"), b"icns").unwrap();
    fs::write(tpl.join("Resources/payload.seal"), b"").unwrap();
    fs::write(tpl.join("_CodeSignature/CodeResources"), CR).unwrap();
    let app = t.path().join("tpl.app");
    check_template(&app).unwrap();

    let src = t.path().join("src");
    fs::create_dir_all(src.join("doc")).unwrap();
    fs::write(src.join("doc/a.txt"), "你好").unwrap();
    let issuer = seal_format::IssuerSecret::generate().unwrap();
    let opts = PackOptions::new("华东 & 二期", issuer.public());
    let out = t.path().join("out.zip");
    pack_app_zip(&src, &out, &app, &opts, &mut |_| true).unwrap();

    let names: Vec<String> = fs::read_dir(t.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(!names.iter().any(|n| n.contains("sealtmp")), "{names:?}");

    let mut z = zip::ZipArchive::new(File::open(&out).unwrap()).unwrap();
    let read = |z: &mut zip::ZipArchive<File>, n: &str| {
        let mut f = z.by_name(n).unwrap();
        let mode = f.unix_mode();
        let mut v = Vec::new();
        f.read_to_end(&mut v).unwrap();
        (v, mode)
    };
    let root = "华东 & 二期.app/Contents";
    let (info, _) = read(&mut z, &format!("{root}/Info.plist"));
    let info = String::from_utf8(info).unwrap();
    assert!(info.contains("<string>华东 &amp; 二期</string>"));
    let (payload, _) = read(&mut z, &format!("{root}/Resources/payload.seal"));
    let (cr, _) = read(&mut z, &format!("{root}/_CodeSignature/CodeResources"));
    let cr = String::from_utf8(cr).unwrap();
    assert!(cr.contains(&base64(&sha2::Sha256::digest(&payload))));
    let (exe, mode) = read(&mut z, &format!("{root}/MacOS/sealbox"));
    assert_eq!(mode.unwrap() & 0o777, 0o755);
    assert_eq!(
        slot(&exe, 4096, 1),
        sha2::Sha256::digest(info.as_bytes()).to_vec()
    );
    assert_eq!(
        slot(&exe, 4096, 3),
        sha2::Sha256::digest(cr.as_bytes()).to_vec()
    );
    let (icon, _) = read(&mut z, &format!("{root}/Resources/icon.icns"));
    assert_eq!(icon, b"icns");

    // 数据可以被查看器正常打开
    let p = t.path().join("payload.seal");
    fs::write(&p, &payload).unwrap();
    let pkg = seal_format::Package::open(&p, None).unwrap();
    assert_eq!(pkg.manifest().title, "华东 & 二期");
    assert!(pkg.verify().failures.is_empty());
}

#[test]
fn cancel_leaves_nothing() {
    let t = tempfile::tempdir().unwrap();
    let app = t.path().join("x.app");
    fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    fs::create_dir_all(app.join("Contents/_CodeSignature")).unwrap();
    fs::write(app.join("Contents/Info.plist"), INFO).unwrap();
    fs::write(app.join("Contents/MacOS/sealbox"), thin_macho()).unwrap();
    fs::write(app.join("Contents/_CodeSignature/CodeResources"), CR).unwrap();
    let src = t.path().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.txt"), "a").unwrap();
    let issuer = seal_format::IssuerSecret::generate().unwrap();
    let out = t.path().join("out.zip");
    let r = pack_app_zip(
        &src,
        &out,
        &app,
        &PackOptions::new("t", issuer.public()),
        &mut |p| !(p.stage == Stage::Finish && p.current.ends_with(".app")),
    );
    assert!(matches!(r, Err(MacError::Cancelled)), "{r:?}");
    let left: Vec<_> = fs::read_dir(t.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 2, "{left:?}");
}

#[test]
fn template_zip_roundtrip() {
    let t = tempfile::tempdir().unwrap();
    let mut zw = ZipWriter::new(File::create(t.path().join("tpl.zip")).unwrap());
    let o = SimpleFileOptions::default().unix_permissions(0o644);
    for (n, b) in [
        ("x.app/Contents/Info.plist", INFO.as_bytes().to_vec()),
        (
            "x.app/Contents/_CodeSignature/CodeResources",
            CR.as_bytes().to_vec(),
        ),
        ("x.app/Contents/MacOS/sealbox", thin_macho()),
    ] {
        zw.start_file(
            n,
            if n.contains("MacOS") {
                o.unix_permissions(0o755)
            } else {
                o
            },
        )
        .unwrap();
        zw.write_all(&b).unwrap();
    }
    zw.finish().unwrap();
    let dest = t.path().join("cache");
    fs::create_dir_all(&dest).unwrap();
    let app = extract_template(&t.path().join("tpl.zip"), &dest).unwrap();
    assert!(app.ends_with("x.app"));
    check_template(&app).unwrap();
    // 第二次直接复用
    assert_eq!(
        extract_template(&t.path().join("tpl.zip"), &dest).unwrap(),
        app
    );

    // 路径穿越被拒绝
    let mut zw = ZipWriter::new(File::create(t.path().join("bad.zip")).unwrap());
    zw.start_file("x.app/../../evil", o).unwrap();
    zw.write_all(b"x").unwrap();
    zw.finish().unwrap();
    assert!(extract_template(&t.path().join("bad.zip"), &t.path().join("cache2")).is_err());
    assert!(!t.path().join("evil").exists());
}
