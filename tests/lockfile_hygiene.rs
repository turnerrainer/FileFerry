//! Cargo.lock hygiene regression guard.
//!
//! Background: the daily `security` workflow (`cargo audit --deny
//! warnings`) went red when crates.io yanked `serde`, `serde_core`
//! and `serde_derive` 1.0.229. Yanked releases are reported by
//! cargo-audit as warnings, which `--deny warnings` promotes to
//! errors. The fix was a lockfile-only bump to 1.0.230.
//!
//! These tests run offline (no advisory DB, no network) and fail fast
//! in `cargo test` if the known-yanked versions come back, or if the
//! three serde crates drift out of lockstep (serde pins
//! `serde_core`/`serde_derive` to its own version).
//!
//! Add a version to `KNOWN_YANKED` whenever a future yank is fixed.

use std::collections::BTreeMap;

const LOCK: &str = include_str!("../Cargo.lock");

/// (crate, version) pairs yanked from crates.io that must never
/// reappear in Cargo.lock.
const KNOWN_YANKED: &[(&str, &str)] = &[
    ("serde", "1.0.229"),
    ("serde_core", "1.0.229"),
    ("serde_derive", "1.0.229"),
];

/// Parse `[[package]]` blocks into name -> versions.
fn packages() -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut name: Option<String> = None;
    for line in LOCK.lines() {
        if line.starts_with("[[package]]") {
            name = None;
        } else if let Some(v) = line.strip_prefix("name = ") {
            name = Some(v.trim_matches('"').to_string());
        } else if let Some(v) = line.strip_prefix("version = ") {
            if let Some(n) = name.take() {
                out.entry(n)
                    .or_default()
                    .push(v.trim_matches('"').to_string());
            }
        }
    }
    out
}

fn version_tuple(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect()
}

#[test]
fn parser_sees_packages() {
    let p = packages();
    assert!(
        p.len() > 100,
        "lockfile parse looks broken: {} pkgs",
        p.len()
    );
    assert!(p.contains_key("serde"));
}

#[test]
fn no_known_yanked_versions_in_lockfile() {
    let p = packages();
    for (name, bad) in KNOWN_YANKED {
        let present = p.get(*name).is_some_and(|vs| vs.iter().any(|v| v == bad));
        assert!(
            !present,
            "{name} {bad} is yanked on crates.io; run `cargo update -p {name}`"
        );
    }
}

#[test]
fn serde_family_is_in_lockstep_and_past_yanked_release() {
    let p = packages();
    let one = |n: &str| -> String {
        let vs = &p[n];
        assert_eq!(vs.len(), 1, "expected exactly one {n} version, got {vs:?}");
        vs[0].clone()
    };
    let (s, core, derive) = (one("serde"), one("serde_core"), one("serde_derive"));
    assert_eq!(s, core, "serde and serde_core must match");
    assert_eq!(s, derive, "serde and serde_derive must match");
    assert!(
        version_tuple(&s) >= version_tuple("1.0.230"),
        "serde {s} is older than the first non-yanked fix release 1.0.230"
    );
}
