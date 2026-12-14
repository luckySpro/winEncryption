//! 测试用密钥对仅用于本文件（`tests-data/test.key.pub`），与正式升级密钥无关。
use super::*;

const POLICY: &[u8] = include_bytes!("../tests-data/policy.json");
const SIG: &str = include_str!("../tests-data/policy.json.sig");
const PK: &str = include_str!("../tests-data/test.key.pub");

fn p(v: &str, m: &str) -> Policy {
    Policy {
        version: v.into(),
        minimum: m.into(),
        notes: String::new(),
        pub_date: String::new(),
    }
}

#[test]
fn verifies_signed_policy() {
    let pol = verify_policy(POLICY, SIG, PK).unwrap();
    assert_eq!(pol.version, "0.3.0");
    assert_eq!(pol.minimum, "0.2.0");
}

#[test]
fn rejects_tampering() {
    let mut forged = POLICY.to_vec();
    let i = forged.windows(5).position(|w| w == b"0.2.0").unwrap();
    forged[i..i + 5].copy_from_slice(b"0.3.0");
    assert!(matches!(
        verify_policy(&forged, SIG, PK),
        Err(UpdateError::BadSignature)
    ));
    assert!(verify_policy(POLICY, "AAAA", PK).is_err());
    assert!(matches!(
        verify_policy(POLICY, SIG, "bm90IGEga2V5"),
        Err(UpdateError::BadKey)
    ));
}

#[test]
fn semver_not_string_order() {
    assert_eq!(
        evaluate("0.9.0", Some(&p("0.10.0", "0.1.0"))),
        Status::Optional
    );
    assert_eq!(
        evaluate("0.9.0", Some(&p("0.10.0", "0.10.0"))),
        Status::Required
    );
    assert_eq!(
        evaluate("0.10.0", Some(&p("0.10.0", "0.9.0"))),
        Status::UpToDate
    );
    assert_eq!(
        evaluate("v1.2.3", Some(&p("1.2.3", "1.0.0"))),
        Status::UpToDate
    );
}

#[test]
fn failure_never_forces() {
    assert_eq!(evaluate("0.1.0", None), Status::Unknown);
    assert_eq!(
        evaluate("garbage", Some(&p("9.0.0", "9.0.0"))),
        Status::Unknown
    );
}

#[test]
fn cache_never_lowers() {
    let cached = Some(p("0.5.0", "0.4.0"));
    let old_mirror = Some(p("0.3.0", "0.1.0"));
    assert_eq!(merge(cached.clone(), old_mirror), Some(p("0.5.0", "0.4.0")));
    let newer = Some(p("0.6.0", "0.2.0"));
    assert_eq!(merge(cached.clone(), newer), Some(p("0.6.0", "0.4.0")));
    assert_eq!(merge(cached.clone(), None), cached);
    assert_eq!(
        merge(None, Some(p("1.0.0", "1.0.0"))),
        Some(p("1.0.0", "1.0.0"))
    );
}
