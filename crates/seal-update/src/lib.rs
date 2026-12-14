//! 升级策略：发布时生成 `policy.json`（version / minimum / notes / pub_date），
//! 用与 Tauri updater 相同的 minisign 私钥签名，得到 `policy.json.sig`。
//! 应用只信任验签通过的策略；网络失败绝不触发强制升级；缓存只升不降，
//! 防止旧镜像或离线把最低版本降回去（见 DECISIONS D16）。

use base64::Engine as _;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Policy {
    pub version: String,
    pub minimum: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub pub_date: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    UpToDate,
    Optional,
    Required,
    Unknown,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("升级公钥无效")]
    BadKey,
    #[error("升级策略签名无效")]
    BadSignature,
    #[error("升级策略格式错误：{0}")]
    BadPolicy(String),
}

fn b64_text(s: &str) -> Option<String> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(s.trim())
        .ok()?;
    String::from_utf8(raw).ok()
}

/// 验证签名并解析策略。`pubkey` 与 `sig` 都是 Tauri 约定的 base64（整份 minisign 文本再编码）。
pub fn verify_policy(json: &[u8], sig: &str, pubkey: &str) -> Result<Policy, UpdateError> {
    let pk = b64_text(pubkey)
        .and_then(|t| PublicKey::decode(&t).ok())
        .ok_or(UpdateError::BadKey)?;
    let sg = b64_text(sig)
        .and_then(|t| Signature::decode(&t).ok())
        .ok_or(UpdateError::BadSignature)?;
    pk.verify(json, &sg, false)
        .map_err(|_| UpdateError::BadSignature)?;
    let p: Policy =
        serde_json::from_slice(json).map_err(|e| UpdateError::BadPolicy(e.to_string()))?;
    let v = parse(&p.version)?;
    let m = parse(&p.minimum)?;
    if m > v {
        return Err(UpdateError::BadPolicy("最低版本高于最新版本".into()));
    }
    Ok(p)
}

fn parse(s: &str) -> Result<Version, UpdateError> {
    Version::parse(s.trim().trim_start_matches('v'))
        .map_err(|e| UpdateError::BadPolicy(format!("{s}: {e}")))
}

/// 当前版本相对策略的状态。
pub fn evaluate(current: &str, policy: Option<&Policy>) -> Status {
    let (Some(p), Ok(cur)) = (policy, parse(current)) else {
        return Status::Unknown;
    };
    let (Ok(v), Ok(m)) = (parse(&p.version), parse(&p.minimum)) else {
        return Status::Unknown;
    };
    if cur < m {
        Status::Required
    } else if cur < v {
        Status::Optional
    } else {
        Status::UpToDate
    }
}

/// 合并缓存与新取得的策略：最新版本、最低版本各取较大值，旧镜像不能把它们降下来。
pub fn merge(cached: Option<Policy>, fresh: Option<Policy>) -> Option<Policy> {
    match (cached, fresh) {
        (None, f) => f,
        (c, None) => c,
        (Some(c), Some(f)) => {
            let gt = |a: &str, b: &str| match (parse(a), parse(b)) {
                (Ok(x), Ok(y)) => x > y,
                (Ok(_), Err(_)) => true,
                _ => false,
            };
            let mut out = if gt(&c.version, &f.version) {
                c.clone()
            } else {
                f.clone()
            };
            out.minimum = if gt(&c.minimum, &f.minimum) {
                c.minimum
            } else {
                f.minimum
            };
            Some(out)
        }
    }
}

#[cfg(feature = "app")]
pub mod app;

#[cfg(test)]
mod tests;
