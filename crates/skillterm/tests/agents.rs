//! skillterm run *by* coding agents: detection, destinations, JSON, guide.

mod common;

use common::{Env, write_skill};
use predicates::prelude::*;
use serde_json::Value;

fn json_out(out: std::process::Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("not JSON ({e}): {}", String::from_utf8_lossy(&out.stdout)))
}

#[test]
fn inside_codex_installs_where_codex_reads_skills() {
    let env = Env::new().with("CODEX_THREAD_ID", "t1");
    let src = tempfile::tempdir().unwrap();
    let out = env
        .cmd()
        .arg("install")
        .arg(write_skill(src.path(), "demo", ""))
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = json_out(out);
    assert_eq!(v["installed"], "demo");
    assert!(
        std::path::Path::new(v["path"].as_str().unwrap()).ends_with(".agents/skills/demo"),
        "{v}"
    );
    assert!(
        v["loaded_by"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "Codex")
    );
    assert!(env.home().join(".agents/skills/demo/SKILL.md").is_file());
}

#[test]
fn inside_claude_code_installs_where_claude_reads_skills() {
    let env = Env::new().with("CLAUDECODE", "1");
    let src = tempfile::tempdir().unwrap();
    let out = env
        .cmd()
        .arg("install")
        .arg(write_skill(src.path(), "demo", ""))
        .arg("--json")
        .output()
        .unwrap();
    let v = json_out(out);
    assert!(
        std::path::Path::new(v["path"].as_str().unwrap()).ends_with(".claude/skills/demo"),
        "{v}"
    );
    assert_eq!(v["loaded_by"][0], "Claude Code");
}

#[test]
fn explicit_agent_and_skills_dir_win() {
    let env = Env::new().with("CLAUDECODE", "1");
    let src = tempfile::tempdir().unwrap();
    let skill = write_skill(src.path(), "demo", "");
    let v = json_out(
        env.cmd()
            .args(["--agent", "codex", "install"])
            .arg(&skill)
            .arg("--json")
            .output()
            .unwrap(),
    );
    assert!(
        std::path::Path::new(v["path"].as_str().unwrap()).ends_with(".agents/skills/demo"),
        "{v}"
    );
    let custom = env.home().join("custom");
    let v = json_out(
        env.cmd()
            .arg("install")
            .arg(&skill)
            .arg("--skills-dir")
            .arg(&custom)
            .arg("--json")
            .output()
            .unwrap(),
    );
    assert!(
        v["path"]
            .as_str()
            .unwrap()
            .starts_with(custom.to_str().unwrap())
    );
}

#[cfg(unix)]
#[test]
fn sandboxed_agent_falls_back_to_the_project_folder() {
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new().with("CODEX_THREAD_ID", "t1");
    // The agent's user folder exists but is read-only, as in a sandbox.
    let agents = env.home().join(".agents");
    std::fs::create_dir_all(&agents).unwrap();
    std::fs::set_permissions(&agents, std::fs::Permissions::from_mode(0o555)).unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    let src = tempfile::tempdir().unwrap();
    let out = env
        .cmd_in(repo.path())
        .arg("install")
        .arg(write_skill(src.path(), "demo", ""))
        .arg("--json")
        .output()
        .unwrap();
    std::fs::set_permissions(&agents, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("isn't writable"));
    let v = json_out(out);
    // Canonical paths: on macOS the temp folder is reached through a symlink.
    let expected = repo
        .path()
        .join(".agents/skills/demo")
        .canonicalize()
        .unwrap();
    let got = std::path::Path::new(v["path"].as_str().unwrap())
        .canonicalize()
        .unwrap();
    assert_eq!(got, expected);
}

#[test]
fn errors_are_json_with_exit_codes() {
    let env = Env::new();
    let out = env
        .cmd()
        .args(["install", "nope-not-real", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let v = json_out(out);
    assert_eq!(v["error"]["exit_code"], 3);
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("unreachable")
    );
    let out = env
        .cmd()
        .args(["install", "Bad Name", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(json_out(out)["error"]["exit_code"], 2);
    // SKILLTERM_JSON works like --json.
    let out = env
        .cmd()
        .args(["show", "missing"])
        .env("SKILLTERM_JSON", "1")
        .output()
        .unwrap();
    assert_eq!(json_out(out)["error"]["exit_code"], 1);
}

#[test]
fn codex_sandbox_without_network_gets_a_hint() {
    let env = Env::new()
        .with("CODEX_THREAD_ID", "t1")
        .with("CODEX_SANDBOX_NETWORK_DISABLED", "1");
    let out = env
        .cmd()
        .args(["search", "jq", "--remote", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(
        json_out(out)["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("no network access")
    );
}

#[test]
fn guide_is_one_command_away() {
    let env = Env::new();
    env.cmd().arg("guide").assert().success().stdout(
        predicate::str::contains("name: skillterm").and(predicate::str::contains("--json")),
    );
    env.cmd()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("skillterm guide"));
    let v = json_out(env.cmd().args(["guide", "--json"]).output().unwrap());
    assert!(v["guide"].as_str().unwrap().contains("Exit codes"));
}

#[test]
fn setup_teaches_every_installed_agent() {
    let env = Env::new();
    std::fs::create_dir_all(env.home().join(".claude")).unwrap();
    std::fs::create_dir_all(env.home().join(".codex")).unwrap();
    let v = json_out(env.cmd().args(["setup", "--json"]).output().unwrap());
    let results = v["results"].as_array().unwrap();
    assert_eq!(results.len(), 2, "{v}");
    assert!(
        env.home()
            .join(".claude/skills/skillterm/SKILL.md")
            .is_file()
    );
    assert!(
        env.home()
            .join(".agents/skills/skillterm/SKILL.md")
            .is_file()
    );
    // Idempotent, and local edits are respected.
    let md = env.home().join(".claude/skills/skillterm/SKILL.md");
    std::fs::write(
        &md,
        std::fs::read_to_string(&md).unwrap() + "\nTeam note.\n",
    )
    .unwrap();
    let v = json_out(env.cmd().args(["setup", "--json"]).output().unwrap());
    assert!(
        v["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["action"] == "kept_local_changes")
    );
    assert!(std::fs::read_to_string(&md).unwrap().contains("Team note."));
}

#[test]
fn setup_inside_an_agent_targets_that_agent() {
    let env = Env::new().with("CODEX_THREAD_ID", "t1");
    let v = json_out(env.cmd().args(["setup", "--json"]).output().unwrap());
    assert_eq!(v["results"][0]["agent"], "Codex");
    assert!(
        env.home()
            .join(".agents/skills/skillterm/SKILL.md")
            .is_file()
    );
}

#[test]
fn non_interactive_runs_print_progress_lines() {
    let env = Env::new().with("CODEX_THREAD_ID", "t1");
    env.cmd()
        .args(["search", "jq", "--remote"])
        .assert()
        .stderr(predicate::str::contains("Searching registries…"));
}

#[test]
fn json_flags_everywhere_agents_need_them() {
    let env = Env::new();
    let src = tempfile::tempdir().unwrap();
    env.cmd()
        .arg("install")
        .arg(write_skill(src.path(), "demo", ""))
        .assert()
        .success();
    for args in [
        vec!["list", "--json"],
        vec!["show", "demo", "--json"],
        vec!["doctor", "--offline", "--json"],
        vec!["auth", "status", "--json"],
        vec!["config", "show", "--json"],
        vec!["remove", "demo", "--dry-run", "--json"],
    ] {
        let out = env.cmd().args(&args).output().unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        json_out(out);
    }
    let v = json_out(
        env.cmd()
            .args(["remove", "demo", "--force", "--json"])
            .output()
            .unwrap(),
    );
    assert_eq!(v["removed"], "demo");
}

#[cfg(unix)]
#[test]
fn fully_sandboxed_agent_gets_a_staged_skill_and_a_finish_command() {
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new().with("CODEX_THREAD_ID", "t1").with("TMPDIR", "");
    let tmp = env.home().join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    // Both the user folder and the repo's .agents/ are read-only, as in Codex.
    let ro = std::fs::Permissions::from_mode(0o555);
    std::fs::create_dir_all(env.home().join(".agents")).unwrap();
    std::fs::set_permissions(env.home().join(".agents"), ro.clone()).unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    std::fs::create_dir(repo.path().join(".agents")).unwrap();
    std::fs::set_permissions(repo.path().join(".agents"), ro).unwrap();

    let src = tempfile::tempdir().unwrap();
    let out = env
        .cmd_in(repo.path())
        .env("TMPDIR", &tmp)
        .arg("install")
        .arg(write_skill(src.path(), "demo", ""))
        .arg("--json")
        .output()
        .unwrap();
    let rw = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(env.home().join(".agents"), rw.clone()).unwrap();
    std::fs::set_permissions(repo.path().join(".agents"), rw).unwrap();

    assert_eq!(
        out.status.code(),
        Some(5),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = json_out(out);
    assert_eq!(v["installed"], false);
    assert_eq!(v["staged"], true);
    let staged = std::path::PathBuf::from(v["path"].as_str().unwrap());
    assert!(staged.starts_with(&tmp), "{v}");
    assert!(std::path::Path::new(v["use_now"].as_str().unwrap()).is_file());
    assert!(
        std::path::Path::new(v["intended_path"].as_str().unwrap()).ends_with(".agents/skills/demo")
    );

    // Outside the sandbox, the finish command completes the install.
    let finish: Vec<String> = v["finish_with"]
        .as_str()
        .unwrap()
        .split_whitespace()
        .skip(1)
        .map(String::from)
        .collect();
    env.cmd().args(&finish).assert().success();
    assert!(env.home().join(".agents/skills/demo/SKILL.md").is_file());
}
