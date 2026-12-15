//! 设备指纹与设备密钥。
//!
//! - 指纹：系统机器 ID（Windows MachineGuid、macOS IOPlatformUUID、Linux machine-id）
//!   与包 ID 一起哈希，取 16 字节。不同交付包之间的指纹互不关联，原始机器 ID 不离开本机。
//! - 设备密钥：首次申请导出时生成的 X25519 私钥，保存在系统保护的位置：
//!   Windows 用 DPAPI 加密后存文件，macOS 存钥匙串，其他系统存权限 0600 的文件。
//!   授权码中的导出密钥只能用这把私钥解开，单纯复制指纹无法使用授权码。

use std::path::PathBuf;

use seal_crypto::{random_array, sha256};

#[derive(Debug)]
pub struct DeviceError(pub String);

impl std::fmt::Display for DeviceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "设备信息不可用：{}", self.0)
    }
}
impl std::error::Error for DeviceError {}

fn err(e: impl std::fmt::Display) -> DeviceError {
    DeviceError(e.to_string())
}

/// 本机机器 ID（可用环境变量 `SEALBOX_MACHINE_ID` 覆盖，仅供测试）。
fn machine_id() -> Result<String, DeviceError> {
    if let Ok(v) = std::env::var("SEALBOX_MACHINE_ID") {
        return Ok(v);
    }
    machine_uid::get()
        .map(|s| s.trim().to_lowercase())
        .map_err(err)
}

/// 本机针对某个交付包的指纹。
pub fn fingerprint(package_id: &[u8; 16]) -> Result<[u8; 16], DeviceError> {
    let mut b = b"yuntu-sealbox/fp/v1/".to_vec();
    b.extend_from_slice(package_id);
    b.extend_from_slice(machine_id()?.as_bytes());
    Ok(sha256(&b)[..16].try_into().unwrap())
}

fn data_dir() -> Result<PathBuf, DeviceError> {
    if let Some(d) = std::env::var_os("SEALBOX_DEVICE_DIR") {
        return Ok(d.into());
    }
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base =
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    base.map(|b| b.join("YuntuSealBox"))
        .ok_or_else(|| err("找不到用户数据目录"))
}

/// 防止把系统时钟调回去绕过有效期：返回 max(当前时间, 本机记录的该包最近一次使用时间, floor)，
/// 并把结果记下来。`floor` 一般传交付包的制作时间（时钟不可能早于它）。
/// 记录文件可以被删除，所以这是增加绕过成本的措施，不是强保证（见 DECISIONS D14）。
pub fn monotonic_now(package_id: &[u8; 16], floor: i64) -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let Ok(dir) = data_dir().map(|d| d.join("clock")) else {
        return now.max(floor);
    };
    let file = dir.join(hex_id(package_id));
    let last = std::fs::read_to_string(&file)
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(0);
    let t = now.max(last).max(floor);
    if t > last {
        let _ = std::fs::create_dir_all(&dir).and_then(|_| {
            let tmp = file.with_extension("tmp");
            std::fs::write(&tmp, t.to_string())?;
            std::fs::rename(&tmp, &file)
        });
    }
    t
}

fn hex_id(id: &[u8; 16]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

/// 读取或创建本机设备私钥。
pub fn device_secret() -> Result<[u8; 32], DeviceError> {
    if let Some(k) = store::load()? {
        return Ok(k);
    }
    let k: [u8; 32] = random_array().map_err(err)?;
    store::save(&k)?;
    // 回读确认已持久化，避免授权码签发后私钥丢失。
    match store::load()? {
        Some(r) if r == k => Ok(k),
        _ => Err(err("设备密钥保存失败")),
    }
}

/// 设备公钥。
pub fn device_public() -> Result<[u8; 32], DeviceError> {
    Ok(seal_crypto::x25519_public(&device_secret()?))
}

#[cfg(windows)]
mod store {
    use super::*;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn path() -> Result<PathBuf, DeviceError> {
        Ok(data_dir()?.join("device.dpapi"))
    }

    fn call(data: &[u8], protect: bool) -> Result<Vec<u8>, DeviceError> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        // SAFETY: 输入缓冲在调用期间有效；输出由系统分配，复制后用 LocalFree 释放。
        let ok = unsafe {
            if protect {
                CryptProtectData(
                    &input,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )
            }
        };
        if ok == 0 || out.pbData.is_null() {
            return Err(err(std::io::Error::last_os_error()));
        }
        // SAFETY: 系统返回 cbData 字节的有效缓冲。
        let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
        unsafe { LocalFree(out.pbData as _) };
        Ok(v)
    }

    pub fn load() -> Result<Option<[u8; 32]>, DeviceError> {
        match std::fs::read(path()?) {
            Ok(b) => Ok(Some(
                call(&b, false)?
                    .as_slice()
                    .try_into()
                    .map_err(|_| err("设备密钥已损坏"))?,
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(err(e)),
        }
    }

    pub fn save(k: &[u8; 32]) -> Result<(), DeviceError> {
        let p = path()?;
        std::fs::create_dir_all(p.parent().unwrap()).map_err(err)?;
        // 先写临时文件再改名，避免写到一半断电留下损坏的设备密钥。
        let tmp = p.with_extension("dpapi.tmp");
        std::fs::write(&tmp, call(k, true)?).map_err(err)?;
        std::fs::rename(&tmp, &p).map_err(err)
    }
}

#[cfg(target_os = "macos")]
mod store {
    use super::*;
    use security_framework::passwords::{get_generic_password, set_generic_password};

    const SERVICE: &str = "com.mjgroup.yuntu.sealbox.device";
    const ACCOUNT: &str = "device-key-v1";

    fn file() -> Option<PathBuf> {
        std::env::var_os("SEALBOX_DEVICE_DIR").map(|d| PathBuf::from(d).join("device.key"))
    }

    pub fn load() -> Result<Option<[u8; 32]>, DeviceError> {
        if let Some(f) = file() {
            return Ok(std::fs::read(f).ok().and_then(|b| b.try_into().ok()));
        }
        match get_generic_password(SERVICE, ACCOUNT) {
            Ok(b) => Ok(Some(
                b.as_slice().try_into().map_err(|_| err("设备密钥已损坏"))?,
            )),
            Err(e) if e.code() == -25300 => Ok(None), // errSecItemNotFound
            Err(e) => Err(err(e)),
        }
    }

    pub fn save(k: &[u8; 32]) -> Result<(), DeviceError> {
        if let Some(f) = file() {
            std::fs::create_dir_all(f.parent().unwrap()).map_err(err)?;
            return std::fs::write(f, k).map_err(err);
        }
        set_generic_password(SERVICE, ACCOUNT, k).map_err(err)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod store {
    use super::*;
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    fn path() -> Result<PathBuf, DeviceError> {
        Ok(data_dir()?.join("device.key"))
    }

    pub fn load() -> Result<Option<[u8; 32]>, DeviceError> {
        match std::fs::read(path()?) {
            Ok(b) => Ok(Some(
                b.as_slice().try_into().map_err(|_| err("设备密钥已损坏"))?,
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(err(e)),
        }
    }

    pub fn save(k: &[u8; 32]) -> Result<(), DeviceError> {
        let p = path()?;
        std::fs::create_dir_all(p.parent().unwrap()).map_err(err)?;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&p)
            .map_err(err)?;
        f.write_all(k).map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_and_per_package() {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("SEALBOX_DEVICE_DIR", d.path());
        std::env::set_var("SEALBOX_MACHINE_ID", "test-machine");
        let a = fingerprint(&[1; 16]).unwrap();
        assert_eq!(a, fingerprint(&[1; 16]).unwrap());
        assert_ne!(
            a,
            fingerprint(&[2; 16]).unwrap(),
            "不同交付包的指纹互不关联"
        );
        let k1 = device_secret().unwrap();
        assert_eq!(k1, device_secret().unwrap(), "设备密钥持久化");
        assert_eq!(device_public().unwrap(), seal_crypto::x25519_public(&k1));

        // 时钟只进不退：记录过的未来时间、制作时间都是下限
        let id = [7u8; 16];
        let t0 = monotonic_now(&id, 0);
        let future = t0 + 86_400 * 30;
        std::fs::write(d.path().join("clock").join(hex_id(&id)), future.to_string()).unwrap();
        assert_eq!(monotonic_now(&id, 0), future, "调回时钟后仍按记录的时间");
        assert_eq!(monotonic_now(&id, future + 5), future + 5, "不早于制作时间");
        assert_eq!(monotonic_now(&id, 0), future + 5, "新的下限被记住");
        assert!(monotonic_now(&[8u8; 16], 0) < future, "各包独立");
    }
}
