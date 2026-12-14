//! 申请码与授权码。
//!
//! 申请码（接收方 → 交付方）：`SBX1-…`
//! ```text
//! ver(1) | 包临时公钥 epk(32) | 设备指纹 fp(16) | 设备公钥 X25519(32) | 时间(4) | 校验(4)
//! ```
//! 授权码（交付方 → 接收方）：`SBL1-…`
//! ```text
//! ver(1) | 包 ID(16) | 设备指纹(16) | 签发时间(4) | 过期时间(4, 0=不过期) | 范围(1)
//!   | 一次性公钥(32) | 加密的导出密钥(24+32+16)
//! ```
//! 导出密钥用「一次性私钥 × 设备公钥」协商出的密钥加密，AAD 覆盖前面全部字段：
//! 只有申请时的那台设备（持有设备私钥）能解开，改动包 ID、指纹或期限都会让解密失败。

use data_encoding::BASE32_NOPAD;
use seal_crypto::{
    hkdf32, open, package_id_from, random_array, seal, sha256, x25519, x25519_public, CryptoError,
    IssuerSecret, Key,
};

const REQ_PREFIX: &str = "SBX1";
const LIC_PREFIX: &str = "SBL1";
const VERSION: u8 = 1;
const REQ_LEN: usize = 1 + 32 + 16 + 32 + 4 + 4;
const LIC_HEAD: usize = 1 + 16 + 16 + 4 + 4 + 1 + 32;
const LIC_LEN: usize = LIC_HEAD + 24 + 32 + 16;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LicenseError {
    #[error("代码格式不正确，请完整复制后再粘贴")]
    Malformed,
    #[error("这是申请码，不是授权码")]
    IsRequest,
    #[error("这是授权码，不是申请码")]
    IsLicense,
    #[error("授权码不属于这个交付包")]
    WrongPackage,
    #[error("授权码不属于这台电脑，请用本机的申请码重新申请")]
    WrongDevice,
    #[error("授权码已过期，请重新申请")]
    Expired,
    #[error("授权码无效或已被改动")]
    Invalid,
    #[error("授权密钥与交付包不匹配")]
    WrongIssuer,
}

impl From<CryptoError> for LicenseError {
    fn from(_: CryptoError) -> Self {
        LicenseError::Invalid
    }
}

fn encode(prefix: &str, bytes: &[u8]) -> String {
    let b = BASE32_NOPAD.encode(bytes);
    let groups: Vec<&str> = b
        .as_bytes()
        .chunks(5)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect();
    format!("{prefix}-{}", groups.join("-"))
}

fn decode(prefix: &str, s: &str) -> Result<Vec<u8>, LicenseError> {
    let clean: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    let other = if prefix == REQ_PREFIX {
        LIC_PREFIX
    } else {
        REQ_PREFIX
    };
    if clean.starts_with(other) {
        return Err(if prefix == REQ_PREFIX {
            LicenseError::IsLicense
        } else {
            LicenseError::IsRequest
        });
    }
    let body = clean.strip_prefix(prefix).ok_or(LicenseError::Malformed)?;
    // 用户手抄时常把 0/O、1/I 混淆：Base32 字母表不含 0、1、8、9，统一纠正。
    let body: String = body
        .chars()
        .map(|c| match c {
            '0' => 'O',
            '1' => 'I',
            '8' => 'B',
            c => c,
        })
        .collect();
    BASE32_NOPAD
        .decode(body.as_bytes())
        .map_err(|_| LicenseError::Malformed)
}

/// 申请码。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// 交付包的导出临时公钥（同时决定包 ID）。
    pub epk: [u8; 32],
    pub fingerprint: [u8; 16],
    pub device_pub: [u8; 32],
    pub time: u32,
}

impl Request {
    pub fn package_id(&self) -> [u8; 16] {
        package_id_from(&self.epk)
    }

    /// 设备短码，界面与水印中显示，便于双方核对。
    pub fn device_code(&self) -> String {
        device_code(&self.fingerprint)
    }

    pub fn encode(&self) -> String {
        let mut b = Vec::with_capacity(REQ_LEN);
        b.push(VERSION);
        b.extend_from_slice(&self.epk);
        b.extend_from_slice(&self.fingerprint);
        b.extend_from_slice(&self.device_pub);
        b.extend_from_slice(&self.time.to_le_bytes());
        let c = sha256(&b);
        b.extend_from_slice(&c[..4]);
        encode(REQ_PREFIX, &b)
    }

    pub fn decode(s: &str) -> Result<Self, LicenseError> {
        let b = decode(REQ_PREFIX, s)?;
        if b.len() != REQ_LEN
            || b[0] != VERSION
            || sha256(&b[..REQ_LEN - 4])[..4] != b[REQ_LEN - 4..]
        {
            return Err(LicenseError::Malformed);
        }
        Ok(Request {
            epk: b[1..33].try_into().unwrap(),
            fingerprint: b[33..49].try_into().unwrap(),
            device_pub: b[49..81].try_into().unwrap(),
            time: u32::from_le_bytes(b[81..85].try_into().unwrap()),
        })
    }
}

/// 由指纹得到的 6 位设备短码，例如 `7F3A-K2`。
pub fn device_code(fp: &[u8; 16]) -> String {
    let s = BASE32_NOPAD.encode(&sha256(fp)[..5]);
    format!("{}-{}", &s[..4], &s[4..6])
}

/// 授权码。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct License {
    pub package_id: [u8; 16],
    pub fingerprint: [u8; 16],
    pub issued: u32,
    /// 0 表示不过期。
    pub expires: u32,
    /// 0 = 全部文件（保留给以后的「指定目录」）。
    pub scope: u8,
    eph_pub: [u8; 32],
    sealed: Vec<u8>,
}

fn license_key(shared: &[u8; 32], package_id: &[u8; 16]) -> Key {
    hkdf32(shared, package_id, b"yuntu-sealbox/license/v1")
}

impl License {
    fn head(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(LIC_HEAD);
        b.push(VERSION);
        b.extend_from_slice(&self.package_id);
        b.extend_from_slice(&self.fingerprint);
        b.extend_from_slice(&self.issued.to_le_bytes());
        b.extend_from_slice(&self.expires.to_le_bytes());
        b.push(self.scope);
        b.extend_from_slice(&self.eph_pub);
        b
    }

    /// 授权工具：为申请码签发授权。`issuer` 必须是制作该交付包时配置的授权密钥。
    pub fn issue(
        issuer: &IssuerSecret,
        req: &Request,
        now: u32,
        expires: u32,
    ) -> Result<License, LicenseError> {
        let k_export = issuer.export_key(&req.epk)?;
        let eph: [u8; 32] = random_array()?;
        let mut lic = License {
            package_id: req.package_id(),
            fingerprint: req.fingerprint,
            issued: now,
            expires,
            scope: 0,
            eph_pub: x25519_public(&eph),
            sealed: Vec::new(),
        };
        let key = license_key(&x25519(&eph, &req.device_pub)?, &lic.package_id);
        lic.sealed = seal(&key, &lic.head(), &k_export.0)?;
        Ok(lic)
    }

    pub fn encode(&self) -> String {
        let mut b = self.head();
        b.extend_from_slice(&self.sealed);
        encode(LIC_PREFIX, &b)
    }

    pub fn decode(s: &str) -> Result<Self, LicenseError> {
        let b = decode(LIC_PREFIX, s)?;
        if b.len() != LIC_LEN || b[0] != VERSION {
            return Err(LicenseError::Malformed);
        }
        Ok(License {
            package_id: b[1..17].try_into().unwrap(),
            fingerprint: b[17..33].try_into().unwrap(),
            issued: u32::from_le_bytes(b[33..37].try_into().unwrap()),
            expires: u32::from_le_bytes(b[37..41].try_into().unwrap()),
            scope: b[41],
            eph_pub: b[42..74].try_into().unwrap(),
            sealed: b[74..].to_vec(),
        })
    }

    /// 查看器：在本机验证授权码并取出导出密钥。
    pub fn accept(
        &self,
        package_id: &[u8; 16],
        fingerprint: &[u8; 16],
        device_secret: &[u8; 32],
        now: u32,
    ) -> Result<Key, LicenseError> {
        if &self.package_id != package_id {
            return Err(LicenseError::WrongPackage);
        }
        if &self.fingerprint != fingerprint {
            return Err(LicenseError::WrongDevice);
        }
        let key = license_key(&x25519(device_secret, &self.eph_pub)?, &self.package_id);
        let k = open(&key, &self.head(), &self.sealed).map_err(|_| LicenseError::WrongDevice)?;
        if self.expires != 0 && now > self.expires {
            return Err(LicenseError::Expired);
        }
        Ok(Key(k
            .as_slice()
            .try_into()
            .map_err(|_| LicenseError::Invalid)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seal_crypto::{new_export_key, package_id_from};

    struct Fixture {
        issuer: IssuerSecret,
        k_export: Key,
        epk: [u8; 32],
        dev: [u8; 32],
        fp: [u8; 16],
    }

    fn fx() -> Fixture {
        let issuer = IssuerSecret::generate().unwrap();
        let (k_export, epk) = new_export_key(&issuer.public()).unwrap();
        Fixture {
            issuer,
            k_export,
            epk,
            dev: random_array().unwrap(),
            fp: random_array().unwrap(),
        }
    }

    fn req(f: &Fixture) -> Request {
        Request {
            epk: f.epk,
            fingerprint: f.fp,
            device_pub: x25519_public(&f.dev),
            time: 1_800_000_000,
        }
    }

    #[test]
    fn request_roundtrip_and_typos() {
        let f = fx();
        let r = req(&f);
        let s = r.encode();
        assert!(s.starts_with("SBX1-"));
        assert!(s.len() < 180, "{} 字符", s.len());
        assert_eq!(Request::decode(&s).unwrap(), r);
        // 小写、空格、换行都能识别
        let messy = s.to_lowercase().replace('-', " \n");
        assert_eq!(Request::decode(&messy).unwrap(), r);
        // 改一个字符：校验失败
        let mut bad: Vec<char> = s.chars().collect();
        let i = 20;
        bad[i] = if bad[i] == 'A' { 'B' } else { 'A' };
        assert_eq!(
            Request::decode(&bad.into_iter().collect::<String>()),
            Err(LicenseError::Malformed)
        );
        assert_eq!(Request::decode("hello"), Err(LicenseError::Malformed));
    }

    #[test]
    fn issue_and_accept() {
        let f = fx();
        let r = req(&f);
        let lic = License::issue(
            &f.issuer,
            &Request::decode(&r.encode()).unwrap(),
            1_800_000_000,
            1_800_604_800,
        )
        .unwrap();
        let code = lic.encode();
        assert!(code.starts_with("SBL1-"));
        let lic = License::decode(&code).unwrap();
        let pid = package_id_from(&f.epk);
        assert_eq!(
            lic.accept(&pid, &f.fp, &f.dev, 1_800_000_100).unwrap(),
            f.k_export
        );

        // 混淆码类型
        assert_eq!(License::decode(&r.encode()), Err(LicenseError::IsRequest));
        assert_eq!(Request::decode(&code), Err(LicenseError::IsLicense));
        // 过期
        assert_eq!(
            lic.accept(&pid, &f.fp, &f.dev, 1_800_604_801),
            Err(LicenseError::Expired)
        );
        // 其他包
        assert_eq!(
            lic.accept(&[0u8; 16], &f.fp, &f.dev, 1_800_000_100),
            Err(LicenseError::WrongPackage)
        );
        // 其他设备：指纹不同
        assert_eq!(
            lic.accept(&pid, &[1u8; 16], &f.dev, 1_800_000_100),
            Err(LicenseError::WrongDevice)
        );
        // 指纹相同但没有设备私钥（例如克隆了指纹）
        let other: [u8; 32] = random_array().unwrap();
        assert_eq!(
            lic.accept(&pid, &f.fp, &other, 1_800_000_100),
            Err(LicenseError::WrongDevice)
        );
    }

    #[test]
    fn tampered_expiry_is_rejected() {
        let f = fx();
        let lic = License::issue(&f.issuer, &req(&f), 1_800_000_000, 1_800_000_500).unwrap();
        let mut l2 = License::decode(&lic.encode()).unwrap();
        l2.expires = 0; // 改成永不过期
        let pid = package_id_from(&f.epk);
        assert_eq!(
            l2.accept(&pid, &f.fp, &f.dev, 1_800_000_100),
            Err(LicenseError::WrongDevice)
        );
    }

    #[test]
    fn wrong_issuer_gives_wrong_key() {
        let f = fx();
        let other = IssuerSecret::generate().unwrap();
        let lic = License::issue(&other, &req(&f), 1, 0).unwrap();
        let k = lic
            .accept(&package_id_from(&f.epk), &f.fp, &f.dev, 2)
            .unwrap();
        assert_ne!(
            k, f.k_export,
            "错误的授权密钥只能得到错误的导出密钥，会被清单校验值拒绝"
        );
        assert_eq!(device_code(&f.fp).len(), 7);
    }
}
