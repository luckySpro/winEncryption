//! 云图SealBox 加密原语。
//!
//! - 内容加密：XChaCha20-Poly1305，每块随机 24 字节 nonce，AAD 绑定位置信息。
//! - 查看密钥 `K_view`：每包随机；嵌入方式见 [`ViewSlot`]。
//! - 导出密钥 `K_export`：制作端用一次性 X25519 密钥与授权工具公钥协商得出，
//!   制作端无需持有授权工具私钥；授权工具凭包内公开的临时公钥重新算出。

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::{Zeroize, ZeroizeOnDrop};

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 24;
pub const TAG_LEN: usize = 16;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CryptoError {
    #[error("数据校验失败（被篡改、损坏或密钥不正确）")]
    Auth,
    #[error("密码不正确")]
    BadPassword,
    #[error("系统随机数不可用")]
    Rng,
    #[error("密钥参数无效")]
    Param,
}

/// 32 字节对称密钥，离开作用域时清零。
#[derive(Clone, Zeroize, ZeroizeOnDrop, PartialEq, Eq)]
pub struct Key(pub [u8; KEY_LEN]);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(**)")
    }
}

impl Key {
    pub fn random() -> Result<Self, CryptoError> {
        Ok(Key(random_array()?))
    }
}

pub fn random_array<const N: usize>() -> Result<[u8; N], CryptoError> {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).map_err(|_| CryptoError::Rng)?;
    Ok(b)
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

/// 增量 SHA-256。
#[derive(Default)]
pub struct Sha256State(Sha256);

impl Sha256State {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }
    pub fn finish(self) -> [u8; 32] {
        self.0.finalize().into()
    }
}

/// HKDF-SHA256 派生 32 字节。
pub fn hkdf32(ikm: &[u8], salt: &[u8], info: &[u8]) -> Key {
    let hk = Hkdf::<Sha256>::new(Some(salt), ikm);
    let mut out = [0u8; KEY_LEN];
    hk.expand(info, &mut out)
        .expect("32 字节输出在 HKDF 上限内");
    Key(out)
}

/// 加密：输出 `nonce || ciphertext || tag`。
pub fn seal(key: &Key, aad: &[u8], plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    let nonce: [u8; NONCE_LEN] = random_array()?;
    let ct = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad })
        .map_err(|_| CryptoError::Auth)?;
    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// 解密 [`seal`] 的输出。
pub fn open(key: &Key, aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if sealed.len() < NONCE_LEN + TAG_LEN {
        return Err(CryptoError::Auth);
    }
    let (nonce, ct) = sealed.split_at(NONCE_LEN);
    XChaCha20Poly1305::new((&key.0).into())
        .decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad })
        .map_err(|_| CryptoError::Auth)
}

// ---------- 查看密钥的存放方式 ----------

/// 内置混淆常量。它不是秘密：只防止在包里直接看到明文密钥。
/// 真正的边界是「只读 + 水印 + 导出需授权」，见 PLAN.md 第 8 节。
const EMBED_PEPPER: &[u8] = b"yuntu-sealbox/view-embed/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Argon2Params {
    pub m_kib: u32,
    pub t: u32,
    pub p: u32,
}

impl Default for Argon2Params {
    fn default() -> Self {
        // 约 64 MiB、3 轮：桌面上 0.3–1 秒。
        Argon2Params {
            m_kib: 64 * 1024,
            t: 3,
            p: 1,
        }
    }
}

/// 查看密钥在包内的存放方式。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewSlot {
    /// 无查看密码：与包 ID 派生的掩码异或后存放。
    Embedded { masked: [u8; KEY_LEN] },
    /// 有查看密码：Argon2id 派生密钥加密存放。
    Password {
        salt: [u8; 16],
        params: Argon2Params,
        wrapped: Vec<u8>,
    },
}

fn xor32(a: &[u8; KEY_LEN], b: &[u8; KEY_LEN]) -> [u8; KEY_LEN] {
    std::array::from_fn(|i| a[i] ^ b[i])
}

fn embed_mask(package_id: &[u8; 16]) -> Key {
    hkdf32(EMBED_PEPPER, package_id, b"mask")
}

fn password_key(password: &str, salt: &[u8; 16], p: Argon2Params) -> Result<Key, CryptoError> {
    let params =
        argon2::Params::new(p.m_kib, p.t, p.p, Some(KEY_LEN)).map_err(|_| CryptoError::Param)?;
    let a = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut out = [0u8; KEY_LEN];
    a.hash_password_into(password.as_bytes(), salt, &mut out)
        .map_err(|_| CryptoError::Param)?;
    Ok(Key(out))
}

impl ViewSlot {
    pub fn embed(view: &Key, package_id: &[u8; 16]) -> Self {
        let m = embed_mask(package_id);
        ViewSlot::Embedded {
            masked: xor32(&view.0, &m.0),
        }
    }

    pub fn with_password(
        view: &Key,
        package_id: &[u8; 16],
        password: &str,
        params: Argon2Params,
    ) -> Result<Self, CryptoError> {
        let salt: [u8; 16] = random_array()?;
        let k = password_key(password, &salt, params)?;
        let wrapped = seal(&k, package_id, &view.0)?;
        Ok(ViewSlot::Password {
            salt,
            params,
            wrapped,
        })
    }

    pub fn needs_password(&self) -> bool {
        matches!(self, ViewSlot::Password { .. })
    }

    pub fn unlock(
        &self,
        package_id: &[u8; 16],
        password: Option<&str>,
    ) -> Result<Key, CryptoError> {
        match self {
            ViewSlot::Embedded { masked } => Ok(Key(xor32(masked, &embed_mask(package_id).0))),
            ViewSlot::Password {
                salt,
                params,
                wrapped,
            } => {
                let pw = password.ok_or(CryptoError::BadPassword)?;
                let k = password_key(pw, salt, *params)?;
                let v = open(&k, package_id, wrapped).map_err(|_| CryptoError::BadPassword)?;
                let arr: [u8; KEY_LEN] = v.as_slice().try_into().map_err(|_| CryptoError::Auth)?;
                Ok(Key(arr))
            }
        }
    }
}

// ---------- 导出密钥协商 ----------

/// 授权工具的长期 X25519 密钥对（私钥只存在授权工具中）。
pub struct IssuerSecret(StaticSecret);

impl IssuerSecret {
    pub fn generate() -> Result<Self, CryptoError> {
        Ok(IssuerSecret(StaticSecret::from(random_array::<32>()?)))
    }
    pub fn from_bytes(b: [u8; 32]) -> Self {
        IssuerSecret(StaticSecret::from(b))
    }
    pub fn to_bytes(&self) -> [u8; 32] {
        self.0.to_bytes()
    }
    pub fn public(&self) -> [u8; 32] {
        PublicKey::from(&self.0).to_bytes()
    }
    /// 授权工具用包内公开的临时公钥重新算出某个包的导出密钥。
    pub fn export_key(&self, ephemeral_pub: &[u8; 32]) -> Result<Key, CryptoError> {
        let shared = self.0.diffie_hellman(&PublicKey::from(*ephemeral_pub));
        if !shared.was_contributory() {
            return Err(CryptoError::Param);
        }
        Ok(derive_export(shared.as_bytes(), ephemeral_pub))
    }
}

fn derive_export(shared: &[u8; 32], ephemeral_pub: &[u8; 32]) -> Key {
    hkdf32(shared, ephemeral_pub, b"yuntu-sealbox/export/v1")
}

/// 制作端：针对授权工具公钥生成本包的导出密钥。返回 (K_export, 临时公钥)。
/// 临时私钥用完即丢，制作端事后也无法再算出 K_export。
pub fn new_export_key(issuer_pub: &[u8; 32]) -> Result<(Key, [u8; 32]), CryptoError> {
    let eph = StaticSecret::from(random_array::<32>()?);
    let eph_pub = PublicKey::from(&eph).to_bytes();
    let shared = eph.diffie_hellman(&PublicKey::from(*issuer_pub));
    if !shared.was_contributory() {
        return Err(CryptoError::Param);
    }
    Ok((derive_export(shared.as_bytes(), &eph_pub), eph_pub))
}

/// 通用 X25519：由私钥求公钥。
pub fn x25519_public(secret: &[u8; 32]) -> [u8; 32] {
    PublicKey::from(&StaticSecret::from(*secret)).to_bytes()
}

/// 通用 X25519 密钥协商，拒绝低阶点。
pub fn x25519(secret: &[u8; 32], peer: &[u8; 32]) -> Result<[u8; 32], CryptoError> {
    let shared = StaticSecret::from(*secret).diffie_hellman(&PublicKey::from(*peer));
    if !shared.was_contributory() {
        return Err(CryptoError::Param);
    }
    Ok(*shared.as_bytes())
}

/// 导出密钥校验值：写入目录清单，用于确认授权码给出的导出密钥正确。
pub fn export_check(k: &Key) -> [u8; 16] {
    hkdf32(&k.0, b"yuntu-sealbox", b"export-check").0[..16]
        .try_into()
        .unwrap()
}

/// 包 ID 由临时公钥决定，申请码里只需带临时公钥。
pub fn package_id_from(ephemeral_pub: &[u8; 32]) -> [u8; 16] {
    let h = sha256(ephemeral_pub);
    h[..16].try_into().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_open_roundtrip_and_tamper() {
        let k = Key::random().unwrap();
        let mut s = seal(&k, b"aad", b"hello").unwrap();
        assert_eq!(open(&k, b"aad", &s).unwrap(), b"hello");
        assert_eq!(open(&k, b"other", &s), Err(CryptoError::Auth));
        let last = s.len() - 1;
        s[last] ^= 1;
        assert_eq!(open(&k, b"aad", &s), Err(CryptoError::Auth));
        assert_eq!(open(&k, b"aad", &[0u8; 10]), Err(CryptoError::Auth));
    }

    #[test]
    fn embedded_slot_roundtrip() {
        let k = Key::random().unwrap();
        let id = [7u8; 16];
        let slot = ViewSlot::embed(&k, &id);
        assert_eq!(slot.unlock(&id, None).unwrap(), k);
        if let ViewSlot::Embedded { masked } = &slot {
            assert_ne!(masked, &k.0, "不能明文存放");
        }
    }

    #[test]
    fn password_slot() {
        let fast = Argon2Params {
            m_kib: 256,
            t: 1,
            p: 1,
        };
        let k = Key::random().unwrap();
        let id = [1u8; 16];
        let slot = ViewSlot::with_password(&k, &id, "正确密码", fast).unwrap();
        assert_eq!(slot.unlock(&id, Some("正确密码")).unwrap(), k);
        assert_eq!(
            slot.unlock(&id, Some("错误")),
            Err(CryptoError::BadPassword)
        );
        assert_eq!(slot.unlock(&id, None), Err(CryptoError::BadPassword));
    }

    #[test]
    fn export_key_agreement() {
        let issuer = IssuerSecret::generate().unwrap();
        let (k, eph) = new_export_key(&issuer.public()).unwrap();
        assert_eq!(issuer.export_key(&eph).unwrap(), k);
        let other = IssuerSecret::generate().unwrap();
        assert_ne!(other.export_key(&eph).unwrap(), k);
        assert!(issuer.export_key(&[0u8; 32]).is_err(), "拒绝低阶点");
    }
}
