//! Opt-in checks against a real AgentSkillsPro API (local, staging or production).
//!
//!     SKILLTERM_LIVE_API_URL=http://127.0.0.1:8080 \
//!     SKILLTERM_LIVE_FREE_SLUG=contract-review \
//!     SKILLTERM_LIVE_PAID_SLUG=credit-analyst \
//!     cargo test -p skillterm --test live_api -- --ignored
//!
//! Set SKILLTERM_LIVE_SIGNED=1 when the server signs bundles (production) to
//! require a verified signature.

mod common;

use common::Env;
use predicates::prelude::*;

fn live() -> Option<(String, Env)> {
    let url = std::env::var("SKILLTERM_LIVE_API_URL").ok()?;
    let env = Env::new()
        .with("SKILLTERM_REGISTRY_URL", &url)
        .with("SKILLTERM_INDEX_URL", "http://127.0.0.1:9/none.json");
    Some((url, env))
}

#[test]
#[ignore = "needs SKILLTERM_LIVE_API_URL"]
fn live_search_show_install() {
    let Some((_, env)) = live() else { return };
    let slug =
        std::env::var("SKILLTERM_LIVE_FREE_SLUG").unwrap_or_else(|_| "contract-review".into());
    env.cmd()
        .args(["search", &slug, "--registry", "pro"])
        .assert()
        .success()
        .stdout(predicate::str::contains(slug.as_str()));
    env.cmd()
        .args(["show", &slug, "--registry"])
        .assert()
        .success();
    let install = env
        .cmd()
        .args(["install", &format!("pro:{slug}")])
        .assert()
        .success();
    if std::env::var_os("SKILLTERM_LIVE_SIGNED").is_some() {
        install.stderr(predicate::str::contains("signature verified"));
    }
    env.cmd().args(["list", "--outdated"]).assert().success();
}

#[test]
#[ignore = "needs SKILLTERM_LIVE_API_URL"]
fn live_paid_skill_needs_purchase() {
    let Some((_, env)) = live() else { return };
    let slug =
        std::env::var("SKILLTERM_LIVE_PAID_SLUG").unwrap_or_else(|_| "credit-analyst".into());
    env.cmd()
        .args(["install", &format!("pro:{slug}")])
        .assert()
        .code(4)
        .stderr(predicate::str::contains("paid skill"));
}

#[test]
#[ignore = "needs SKILLTERM_LIVE_API_URL"]
fn live_signing_keys_published() {
    let Some((url, env)) = live() else { return };
    let out = env.cmd().args(["doctor", "--json"]).output().unwrap();
    assert!(out.status.success());
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let pro = doc["registries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "pro")
        .unwrap()
        .clone();
    assert!(pro["status"].as_str().unwrap().starts_with("ok"), "{pro}");
    assert!(url.starts_with("http"));
}
