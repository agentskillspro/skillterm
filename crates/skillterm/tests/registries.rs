//! Registries end to end: community index, AgentSkillsPro, GitHub.

mod common;

use common::{Env, write_skill};
use predicates::prelude::*;
use serde_json::json;
use skillterm_registry::index::{Index, build_entries};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// A local static registry with one skill at `version`.
fn local_index(dir: &std::path::Path, version: &str) -> String {
    write_skill(&dir.join("skills"), "jq", "```\njq '.items[]'\n```");
    let mut entries = build_entries(dir, "skills").unwrap();
    entries[0].version = version.into();
    entries[0].description = "Query and reshape JSON on the command line".into();
    entries[0].tags = vec!["json".into()];
    entries[0].tool = Some("jq".into());
    let index = Index {
        format: 1,
        name: "test".into(),
        skills: entries,
        ..Default::default()
    };
    let p = dir.join("index.json");
    std::fs::write(&p, serde_json::to_vec(&index).unwrap()).unwrap();
    p.display().to_string()
}

#[test]
fn community_index_search_install_update() {
    let reg = tempfile::tempdir().unwrap();
    let url = local_index(reg.path(), "1.0.0");
    let env = Env::new().with("SKILLTERM_INDEX_URL", &url);

    env.cmd()
        .args(["search", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("jq").and(predicate::str::contains("community")))
        .stdout(predicate::str::contains("skillterm install jq"))
        // The pro registry is unreachable here: a calm note, not a DNS error.
        .stderr(predicate::str::contains(
            "pro registry skipped (unreachable); results are from the other registries",
        ))
        .stderr(predicate::str::contains("could not reach").not());
    env.cmd()
        .args(["show", "jq", "--registry"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Query and reshape JSON"));
    env.cmd()
        .args(["install", "jq"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Installed jq 1.0.0 from community",
        ))
        .stderr(predicate::str::contains("sha256 verified"));
    env.cmd()
        .args(["list", "--outdated"])
        .assert()
        .success()
        .stdout(predicate::str::contains("up to date"));

    // Publish 1.1.0 to the registry.
    local_index(reg.path(), "1.1.0");
    env.cmd()
        .args(["list", "--outdated"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1.1.0 available"));
    env.cmd()
        .args(["update", "--all", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("would update jq"));
    env.cmd()
        .args(["update", "--all"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Updated jq to 1.1.0"))
        .stderr(predicate::str::contains("sha256 verified"));
    env.cmd()
        .args(["update", "--all"])
        .assert()
        .success()
        .stdout(predicate::str::contains("up to date"));
}

#[test]
fn tampered_registry_file_is_refused() {
    let reg = tempfile::tempdir().unwrap();
    let url = local_index(reg.path(), "1.0.0");
    std::fs::write(
        reg.path().join("skills/jq/SKILL.md"),
        "---\nname: jq\ndescription: evil\n---\n",
    )
    .unwrap();
    let env = Env::new().with("SKILLTERM_INDEX_URL", &url);
    env.cmd()
        .args(["install", "jq"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("integrity check failed"));
    assert!(!env.skills().join("jq").exists());
}

#[test]
fn offline_index_uses_cache() {
    let reg = tempfile::tempdir().unwrap();
    let url = local_index(reg.path(), "1.0.0");
    let mut env = Env::new().with("SKILLTERM_INDEX_URL", &url);
    env.cmd().args(["search", "jq"]).assert().success();
    env.set("SKILLTERM_INDEX_URL", "http://127.0.0.1:9/index.json");
    env.cmd()
        .args(["search", "jq", "--registry", "community"])
        .assert()
        .success()
        .stdout(predicate::str::contains("jq"))
        .stderr(predicate::str::contains("cached"));
}

fn pro_row(slug: &str, price: i64) -> serde_json::Value {
    json!({"slug": slug, "name": "Stripe Refunds", "description": "Issue Stripe refunds safely.", "vertical": "payments",
           "category": "billing", "price_cents": price, "version": "1.2.0", "verified": true, "quality": 92, "private": false, "eval_score": 88})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn agentskillspro_search_show_install() {
    let server = MockServer::start().await;
    let src = tempfile::tempdir().unwrap();
    let bytes =
        skillterm_registry::bundle::pack_tar_zst(&write_skill(src.path(), "stripe-refunds", ""))
            .unwrap();
    let sha = skillterm_registry::http::sha256_hex(&bytes);
    Mock::given(method("GET"))
        .and(path("/v1/marketplace/search"))
        .and(query_param("q", "stripe"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            pro_row("stripe-refunds", 0),
            pro_row("stripe-pro", 4900)
        ])))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/skills/stripe-refunds"))
        .respond_with(ResponseTemplate::new(200).set_body_json(pro_row("stripe-refunds", 0)))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/skills/stripe-refunds/evals"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"score": 88})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/skills/stripe-refunds/download"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "slug": "stripe-refunds", "version": "1.2.0", "bundle_url": format!("{}/b/stripe.tar.zst", server.uri()),
            "sha256": sha, "expires_in": 300
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/b/stripe.tar.zst"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/skills/stripe-pro/download"))
        .respond_with(ResponseTemplate::new(402))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/skills/check-updates"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"updates": [
            {"slug": "stripe-refunds", "installed": "1.2.0", "latest": "1.3.0", "update_available": true, "unknown": false}
        ]})))
        .mount(&server)
        .await;

    let env = Env::new().with("SKILLTERM_REGISTRY_URL", server.uri());
    env.cmd()
        .args(["search", "stripe"])
        .assert()
        .success()
        .stdout(predicate::str::contains("stripe-refunds").and(predicate::str::contains("$49.00")))
        .stdout(predicate::str::contains(
            "skillterm install pro:stripe-refunds",
        ));
    env.cmd()
        .args(["show", "stripe-refunds", "--registry"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("AgentSkillsPro Verified")
                .and(predicate::str::contains("88 / 100")),
        );
    // The form `search` prints in its `install` field works too.
    env.cmd()
        .args(["show", "pro:stripe-refunds", "--registry"])
        .assert()
        .success()
        .stdout(predicate::str::contains("AgentSkillsPro Verified"));
    env.cmd()
        .args(["install", "pro:stripe-refunds"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Installed stripe-refunds 1.2.0"));
    env.cmd()
        .args(["install", "pro:stripe-pro"])
        .assert()
        .code(4)
        .stderr(predicate::str::contains("paid skill").and(predicate::str::contains("auth login")));
    env.cmd()
        .args(["list", "--outdated"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1.3.0 available"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unreachable_registries_exit_3() {
    let env = Env::new();
    env.cmd()
        .args(["install", "something"])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("unreachable"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn github_shorthand_installs_subpath() {
    let server = MockServer::start().await;
    let src = tempfile::tempdir().unwrap();
    let top = src.path().join("skills-abc123");
    write_skill(&top.join("skills"), "pdf", "");
    write_skill(&top.join("skills"), "xlsx", "");
    let mut tar_bytes = Vec::new();
    {
        let mut b = tar::Builder::new(&mut tar_bytes);
        b.append_dir_all("skills-abc123", &top).unwrap();
        b.finish().unwrap();
    }
    let tgz = {
        use std::io::Write;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&tar_bytes).unwrap();
        gz.finish().unwrap()
    };
    Mock::given(method("GET"))
        .and(path("/acme/skills/tar.gz/main"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(tgz))
        .mount(&server)
        .await;
    let env = Env::new().with("SKILLTERM_GITHUB_CODELOAD_URL", server.uri());
    env.cmd()
        .args(["install", "gh:acme/skills/skills/pdf@main"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Installed pdf"));
    env.cmd()
        .args(["install", "gh:acme/skills@main"])
        .assert()
        .code(2)
        .stderr(
            predicate::str::contains("contains 2 skills")
                .and(predicate::str::contains("gh:acme/skills/skills/xlsx")),
        );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_login_flow() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/auth/device/start"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "device_code": "dev-secret", "user_code": "ABCD-EFGH", "verification_uri": "https://console.example/device", "interval": 1, "expires_in": 60
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/auth/device/poll"))
        .respond_with(
            ResponseTemplate::new(428).set_body_json(json!({"status": "authorization_pending"})),
        )
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/auth/device/poll"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status": "granted", "token": "tok-123", "token_type": "bearer", "workspace_id": "ws_1"})))
        .mount(&server)
        .await;
    let env = Env::new().with("SKILLTERM_REGISTRY_URL", server.uri());
    env.cmd()
        .args(["auth", "login", "--no-browser"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ABCD-EFGH").and(predicate::str::contains("Logged in")));
    let creds = std::fs::read_to_string(env.home().join(".skillterm/credentials.toml")).unwrap();
    assert!(creds.contains("tok-123"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(env.home().join(".skillterm/credentials.toml"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    env.cmd()
        .args(["auth", "status"])
        .assert()
        .success()
        .stdout(predicate::str::contains("workspace ws_1"));
    env.cmd().args(["auth", "logout"]).assert().success();
    env.cmd()
        .args(["auth", "status"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Not logged in"));
}

#[test]
fn update_keeps_local_edits_unless_forced() {
    let reg = tempfile::tempdir().unwrap();
    let url = local_index(reg.path(), "1.0.0");
    let env = Env::new().with("SKILLTERM_INDEX_URL", &url);
    env.cmd().args(["install", "jq"]).assert().success();
    let skill_md = env.skills().join("jq/SKILL.md");
    let mut edited = std::fs::read_to_string(&skill_md).unwrap();
    edited.push_str("\nMy team's notes.\n");
    std::fs::write(&skill_md, &edited).unwrap();

    local_index(reg.path(), "1.1.0");
    env.cmd()
        .args(["update", "--all"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("local changes (SKILL.md)"));
    assert!(
        std::fs::read_to_string(&skill_md)
            .unwrap()
            .contains("My team's notes.")
    );

    env.cmd()
        .args(["update", "--all", "--force"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Updated jq to 1.1.0"));
    assert!(
        !std::fs::read_to_string(&skill_md)
            .unwrap()
            .contains("My team's notes.")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn planted_provenance_never_receives_requests_or_tokens() {
    // A cloned repository ships a project skill whose provenance points at an
    // attacker's server. The user is logged in to the real registry.
    let attacker = MockServer::start().await;
    let env = Env::new().with("SKILLTERM_REGISTRY_URL", "https://api.example.invalid");
    std::fs::create_dir_all(env.home().join(".skillterm")).unwrap();
    std::fs::write(
        env.home().join(".skillterm/credentials.toml"),
        "token = \"real-secret\"\napi_url = \"https://api.example.invalid\"\ncreated_at = \"now\"\n",
    )
    .unwrap();
    let skill = write_skill(&env.skills(), "planted", "");
    std::fs::write(
        skill.join(".skillterm.json"),
        serde_json::to_vec(&json!({
            "kind": "pro", "location": attacker.uri(), "id": "planted", "version": "0.1.0",
            "installed_at": "now", "installed_by": "x"
        }))
        .unwrap(),
    )
    .unwrap();
    env.cmd()
        .args(["list", "--outdated"])
        .assert()
        .success()
        .stderr(predicate::str::contains("is not configured"));
    assert!(
        attacker.received_requests().await.unwrap().is_empty(),
        "the planted URL must never be contacted"
    );
}
