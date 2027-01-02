//! Everything that must work with no network, no account and no config.

mod common;

use common::{Env, write_skill};
use predicates::prelude::*;

#[test]
fn quickstart_with_nothing_configured() {
    let env = Env::new();
    env.cmd()
        .assert()
        .success()
        .stdout(predicate::str::contains("make your coding agent fluent"))
        .stdout(predicate::str::contains("none yet"))
        .stdout(predicate::str::contains("skillterm search"));
}

#[test]
fn version_and_help() {
    let env = Env::new();
    env.cmd()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("skillterm 0."));
    env.cmd()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("generate").and(predicate::str::contains("install")));
}

#[test]
fn list_is_helpful_when_empty() {
    Env::new()
        .cmd()
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("No skills installed yet"))
        .stdout(predicate::str::contains("skillterm generate <tool>"));
}

#[test]
fn defaults_to_claude_skills_when_claude_is_set_up() {
    let env = Env::new();
    std::fs::create_dir_all(env.home().join(".claude")).unwrap();
    let src = tempfile::tempdir().unwrap();
    write_skill(src.path(), "demo", "");
    env.cmd()
        .args(["install"])
        .arg(src.path().join("demo"))
        .assert()
        .success();
    assert!(env.home().join(".claude/skills/demo/SKILL.md").is_file());
}

#[test]
fn local_install_list_show_remove_cycle() {
    let env = Env::new();
    let src = tempfile::tempdir().unwrap();
    let skill = write_skill(src.path(), "demo-tool", "body");

    env.cmd()
        .arg("install")
        .arg(&skill)
        .assert()
        .success()
        .stdout(predicate::str::contains("Installed demo-tool"));
    assert!(env.skills().join("demo-tool/.skillterm.json").is_file());

    // Installing again without --force is refused.
    env.cmd()
        .arg("install")
        .arg(&skill)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("already installed"));
    env.cmd()
        .arg("install")
        .arg(&skill)
        .arg("--force")
        .assert()
        .success();

    env.cmd()
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("demo-tool"));
    let out = env.cmd().args(["list", "--json"]).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v[0]["name"], "demo-tool");
    assert_eq!(v[0]["source"], "local");

    env.cmd()
        .args(["show", "demo-tool"])
        .assert()
        .success()
        .stdout(predicate::str::contains("references/usage.md"));
    env.cmd()
        .args(["show", "demo-tool", "--raw"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with("---\nname: demo-tool"));
    let out = env
        .cmd()
        .args(["show", "demo-tool", "--path"])
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .ends_with("demo-tool")
    );
    let out = env
        .cmd()
        .args(["show", "demo-tool", "--json"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["origin"]["kind"], "local");

    // Non-interactive remove needs --force.
    env.cmd()
        .args(["remove", "demo-tool"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--force"));
    env.cmd()
        .args(["remove", "demo-tool", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("SKILL.md"));
    env.cmd()
        .args(["remove", "demo-tool", "--force"])
        .assert()
        .success();
    assert!(!env.skills().join("demo-tool").exists());
    env.cmd()
        .args(["show", "demo-tool"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("not installed"));
}

#[test]
fn install_from_archive_and_single_file() {
    let env = Env::new();
    let src = tempfile::tempdir().unwrap();
    let skill = write_skill(src.path(), "packed", "");
    let bundle = src.path().join("packed.tar.zst");
    std::fs::write(
        &bundle,
        skillterm_registry::bundle::pack_tar_zst(&skill).unwrap(),
    )
    .unwrap();
    env.cmd().arg("install").arg(&bundle).assert().success();
    assert!(env.skills().join("packed/references/usage.md").is_file());

    let md = src.path().join("SKILL.md");
    std::fs::write(
        &md,
        "---\nname: single\ndescription: One file skill\n---\nbody\n",
    )
    .unwrap();
    env.cmd().arg("install").arg(&md).assert().success();
    assert!(env.skills().join("single/SKILL.md").is_file());
}

#[test]
fn rejects_unsafe_names_and_sources() {
    let env = Env::new();
    env.cmd().args(["install", "Bad Name"]).assert().code(2);
    env.cmd()
        .args(["show", "../../etc"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("not a valid skill name"));
    env.cmd()
        .args(["install", "https://example.com/x.zip"])
        .assert()
        .code(2);
}

#[test]
fn search_local_works_offline() {
    let env = Env::new();
    let src = tempfile::tempdir().unwrap();
    env.cmd()
        .arg("install")
        .arg(write_skill(src.path(), "kubectl", "pods"))
        .assert()
        .success();
    env.cmd()
        .args(["search", "kubectl", "--local"])
        .assert()
        .success()
        .stdout(predicate::str::contains("kubectl").and(predicate::str::contains("installed")));
    // Registries unreachable: local results still print, with a warning.
    env.cmd()
        .args(["search", "kubectl"])
        .assert()
        .success()
        .stdout(predicate::str::contains("kubectl"))
        .stderr(predicate::str::contains("warning"));
    // --remote only and nothing reachable: network error.
    env.cmd()
        .args(["search", "kubectl", "--remote"])
        .assert()
        .code(3);
}

#[test]
fn shell_init_scripts() {
    let env = Env::new();
    for shell in ["zsh", "bash", "fish", "powershell"] {
        env.cmd()
            .args(["init", shell])
            .assert()
            .success()
            .stdout(predicate::str::contains("skillterm assist --"));
    }
    env.cmd().args(["init", "tcsh"]).assert().code(2);
    env.cmd()
        .args(["completions", "zsh"])
        .assert()
        .success()
        .stdout(predicate::str::contains("#compdef skillterm"));
}

#[test]
fn complete_from_skill() {
    let env = Env::new();
    let src = tempfile::tempdir().unwrap();
    env.cmd()
        .arg("install")
        .arg(write_skill(
            src.path(),
            "mytool",
            "```\nmytool deploy --env prod\nmytool status\n```",
        ))
        .assert()
        .success();
    env.cmd()
        .args(["complete", "--", "mytool "])
        .assert()
        .success()
        .stdout("deploy\nstatus\n");
    env.cmd()
        .args(["complete", "--", "mytool deploy --e"])
        .assert()
        .success()
        .stdout("--env\n");
}

#[test]
fn config_roundtrip() {
    let env = Env::new();
    env.cmd()
        .args(["config", "path"])
        .assert()
        .success()
        .stdout(predicate::str::contains("config.toml"));
    env.cmd().args(["config", "init"]).assert().success();
    env.cmd().args(["config", "init"]).assert().code(1);
    env.cmd()
        .args(["config", "set", "provider", "codex"])
        .assert()
        .success();
    env.cmd()
        .args(["config", "get", "provider"])
        .assert()
        .success()
        .stdout("codex\n");
    env.cmd()
        .args(["config", "set", "provider", "nope"])
        .assert()
        .code(1);
    env.cmd()
        .args(["config", "show"])
        .assert()
        .success()
        .stdout(predicate::str::contains("provider          = codex"));
    env.cmd()
        .args(["config", "set", "provider", ""])
        .assert()
        .success();
}

#[test]
fn doctor_json() {
    let out = Env::new()
        .cmd()
        .args(["doctor", "--offline", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(v["llm"]["active"].is_null());
    assert_eq!(v["llm"]["providers"].as_array().unwrap().len(), 12);
    assert!(
        v["tips"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t.as_str().unwrap().contains("ANTHROPIC_API_KEY"))
    );
}

#[test]
fn cli_json_describes_commands() {
    let out = Env::new().cmd().arg("__cli-json").output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let subs: Vec<&str> = v["subcommands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    for c in [
        "generate", "assist", "search", "install", "list", "show", "update", "remove", "publish",
        "init", "doctor", "auth", "config", "complete",
    ] {
        assert!(subs.contains(&c), "missing {c}");
    }
}

#[test]
fn migrate_legacy_frontmatter() {
    let env = Env::new();
    let d = env.skills().join("old");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("SKILL.md"),
        "---\nname: old\ndescription: legacy\nversion: \"1.0\"\ntags: [a]\n---\nbody\n",
    )
    .unwrap();
    env.cmd()
        .args(["migrate", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("WOULD MIGRATE"));
    env.cmd().arg("migrate").assert().success();
    let text = std::fs::read_to_string(d.join("SKILL.md")).unwrap();
    assert!(text.contains("metadata:") && text.ends_with("body\n"));
}

#[test]
fn publish_dry_run_validates() {
    let env = Env::new();
    let src = tempfile::tempdir().unwrap();
    let skill = write_skill(src.path(), "pub-me", "");
    env.cmd()
        .args(["publish", "--dry-run"])
        .arg(&skill)
        .assert()
        .success()
        .stdout(
            predicate::str::contains("pub-me 1.0.0")
                .and(predicate::str::contains("Valid and packaged")),
        );
    env.cmd()
        .args(["publish", "--to", "community"])
        .arg(&skill)
        .assert()
        .success()
        .stdout(predicate::str::contains("skillterm-registry"));
    // Publishing for real without login fails with the auth exit code.
    env.cmd().arg("publish").arg(&skill).assert().code(4);
    let bad = src.path().join("bad");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("SKILL.md"), "---\nname: Bad Name\n---\n").unwrap();
    env.cmd()
        .args(["publish", "--dry-run"])
        .arg(&bad)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("lowercase"));
}

#[test]
fn no_llm_gives_actionable_error() {
    let env = Env::new();
    env.cmd()
        .args(["generate", "cargo"])
        .assert()
        .code(4)
        .stderr(
            predicate::str::contains("no LLM available")
                .and(predicate::str::contains("ANTHROPIC_API_KEY")),
        );
    env.cmd()
        .args(["--provider", "anthropic", "assist", "list files"])
        .assert()
        .code(4)
        .stderr(predicate::str::contains("needs an API key"));
}

#[test]
fn auth_status_without_login() {
    Env::new()
        .cmd()
        .args(["auth", "status"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Not logged in"));
}

#[test]
fn team_registry_from_a_folder() {
    let env = Env::new();
    let team = tempfile::tempdir().unwrap();
    write_skill(
        &team.path().join("skills"),
        "deployctl",
        "```\ndeployctl ship --env staging\n```",
    );
    env.cmd()
        .arg("index")
        .arg(team.path())
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Wrote").and(predicate::str::contains("kind = \"index\"")),
        );
    let env = env.with(
        "SKILLTERM_INDEX_URL",
        team.path().join("index.json").display().to_string(),
    );
    env.cmd()
        .args(["install", "deployctl"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Installed deployctl"));
    // Invalid skills are refused.
    std::fs::write(
        team.path().join("skills/deployctl/SKILL.md"),
        "---\nname: other\ndescription: d\n---\n",
    )
    .unwrap();
    env.cmd()
        .arg("index")
        .arg(team.path())
        .assert()
        .code(1)
        .stderr(predicate::str::contains("must match"));
    env.cmd()
        .args(["index", "--check"])
        .arg(team.path())
        .assert()
        .code(1)
        .stderr(predicate::str::contains("must match"));
}

#[test]
fn index_check_is_read_only_even_when_stale() {
    let env = Env::new();
    let team = tempfile::tempdir().unwrap();
    let skills = team.path().join("skills");
    let file = team.path().join("index.json");
    write_skill(&skills, "deployctl", "deployctl ship");
    let check = |code| {
        let out = env
            .cmd()
            .current_dir(team.path())
            .args(["index", "--check", "--json"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        // CI must be able to parse the entire output, including on exit 1.
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };

    let missing = check(1);
    assert_eq!(missing["up_to_date"], false);
    assert_eq!(missing["added"], serde_json::json!(["deployctl"]));
    assert!(!file.exists());

    env.cmd().arg("index").arg(team.path()).assert().success();
    let original = std::fs::read(&file).unwrap();
    assert_eq!(check(0)["up_to_date"], true);

    write_skill(&skills, "deployctl", "deployctl ship --dry-run");
    for _ in 0..2 {
        assert_eq!(
            check(1),
            serde_json::json!({
                "index": file.canonicalize().unwrap(),
                "up_to_date": false,
                "added": [],
                "removed": [],
                "changed": ["deployctl"],
            })
        );
        assert_eq!(std::fs::read(&file).unwrap(), original);
    }

    env.cmd().arg("index").arg(team.path()).assert().success();
    assert_eq!(check(0)["up_to_date"], true);
    write_skill(&skills, "logs", "logs tail");
    assert_eq!(check(1)["added"], serde_json::json!(["logs"]));
    std::fs::remove_dir_all(skills.join("deployctl")).unwrap();
    assert_eq!(check(1)["removed"], serde_json::json!(["deployctl"]));
    env.cmd()
        .args(["index", "--check"])
        .arg(team.path())
        .assert()
        .code(1)
        .stderr(predicate::str::contains("logs").and(predicate::str::contains("deployctl")));
}

#[test]
fn index_check_compares_the_exact_bytes() {
    let env = Env::new();
    let team = tempfile::tempdir().unwrap();
    write_skill(&team.path().join("skills"), "logs", "logs tail");
    env.cmd().arg("index").arg(team.path()).assert().success();

    let file = team.path().join("index.json");
    let mut bytes = std::fs::read(&file).unwrap();
    assert_eq!(bytes.pop(), Some(b'\n'));
    std::fs::write(&file, &bytes).unwrap();
    env.cmd()
        .args(["index", "--check"])
        .arg(team.path())
        .assert()
        .code(1)
        .stderr(predicate::str::contains("index.json"));
    assert_eq!(std::fs::read(file).unwrap(), bytes);
}

#[test]
fn broken_pipe_is_quiet() {
    let env = Env::new();
    let src = tempfile::tempdir().unwrap();
    for i in 0..40 {
        env.cmd()
            .arg("install")
            .arg(write_skill(src.path(), &format!("tool{i}"), ""))
            .assert()
            .success();
    }
    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("skillterm"))
        .args(["list", "--format", "plain"])
        .env("HOME", env.home())
        .env("SKILLTERM_HOME", env.home().join(".skillterm"))
        .env("SKILLTERM_INDEX_URL", "x")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    assert!(!String::from_utf8_lossy(&out.stderr).contains("panicked"));
}
