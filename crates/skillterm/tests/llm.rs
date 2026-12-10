//! generate and assist against mocked APIs and fake agent CLIs.

mod common;

use common::{Env, generated_output};
use predicates::prelude::*;
use serde_json::json;
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn anthropic(text: &str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", "sk-test"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "model": "claude-opus-5-5", "stop_reason": "end_turn",
            "content": [{"type": "text", "text": text}],
            "usage": {"input_tokens": 1200, "output_tokens": 800}
        })))
        .mount(&server)
        .await;
    server
}

async fn docs_page() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html")
                .set_body_string("<html><body><h1>widget CLI</h1><p>Usage: widget build --release</p></body></html>"),
        )
        .mount(&server)
        .await;
    server
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn generate_with_api_key_from_url() {
    let llm = anthropic(&generated_output("widget")).await;
    let docs = docs_page().await;
    let env = Env::new()
        .with("ANTHROPIC_API_KEY", "sk-test")
        .with("ANTHROPIC_BASE_URL", llm.uri());
    env.cmd()
        .args(["generate", "widget", "--from-url"])
        .arg(format!("{}/docs", docs.uri()))
        .assert()
        .success()
        .stdout(predicate::str::contains("Created widget").and(predicate::str::contains("2 files")))
        .stderr(predicate::str::contains("1 web page"));
    let skill = std::fs::read_to_string(env.skills().join("widget/SKILL.md")).unwrap();
    assert!(skill.starts_with("---\nname: widget"));
    assert!(env.skills().join("widget/references/commands.md").is_file());

    // The page text reached the model.
    let reqs = llm.received_requests().await.unwrap();
    let body = String::from_utf8_lossy(&reqs[0].body);
    assert!(
        body.contains("widget build --release"),
        "docs were not sent to the model"
    );
    assert!(body.contains("claude-opus-5-5"));

    // Existing skill is protected, before any model call.
    let before = llm.received_requests().await.unwrap().len();
    env.cmd()
        .args(["generate", "widget", "--from-url"])
        .arg(format!("{}/docs", docs.uri()))
        .assert()
        .code(1)
        .stderr(predicate::str::contains("already exists"));
    assert_eq!(llm.received_requests().await.unwrap().len(), before);

    // --dry-run prints instead of writing.
    env.cmd()
        .args([
            "generate",
            "widget",
            "--name",
            "widget-two",
            "--dry-run",
            "--from-url",
        ])
        .arg(format!("{}/docs", docs.uri()))
        .assert()
        .success()
        .stdout(
            predicate::str::contains("=== SKILL.md ===")
                .and(predicate::str::contains("name: widget-two")),
        );
    assert!(!env.skills().join("widget-two").exists());
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn generate_reads_local_help_and_subcommands() {
    let llm = anthropic(&generated_output("widget")).await;
    let env = Env::new()
        .with("ANTHROPIC_API_KEY", "sk-test")
        .with("ANTHROPIC_BASE_URL", llm.uri());
    // A tool with a subcommand; prints a marker when run with stdin attached.
    env.shim(
        "widget",
        "#!/bin/sh\ncase \"$1\" in\n  --version) echo 'widget 2.4.1';;\n  deploy) echo 'Usage: widget deploy --env <name>  DEPLOY-HELP';;\n  *) echo 'Usage: widget [OPTIONS] <COMMAND>'; echo; echo 'Commands:'; echo '  deploy   Ship it'; echo '  help     Help';;\nesac\n",
    );
    env.cmd()
        .args(["generate", "widget", "--from-help", "--no-cache"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "Read --help + 1 subcommands for widget (widget 2.4.1)",
        ));
    let reqs = llm.received_requests().await.unwrap();
    let body = String::from_utf8_lossy(&reqs[0].body);
    assert!(body.contains("widget --help") && body.contains("DEPLOY-HELP"));
    assert!(body.contains("tool-version"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn generate_repairs_invalid_output_once() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(body_string_contains("previous output had these problems"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "stop_reason": "end_turn", "content": [{"type": "text", "text": generated_output("widget")}]
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "stop_reason": "end_turn", "content": [{"type": "text", "text": "=== FILE: SKILL.md ===\n---\nname: widget\n---\nno description\n=== END FILE ==="}]
        })))
        .mount(&server)
        .await;
    let docs = docs_page().await;
    let env = Env::new()
        .with("ANTHROPIC_API_KEY", "sk-test")
        .with("ANTHROPIC_BASE_URL", server.uri());
    env.cmd()
        .args(["generate", "widget", "--from-url"])
        .arg(format!("{}/docs", docs.uri()))
        .assert()
        .success();
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn generate_missing_tool_without_web_search_explains() {
    let env = Env::new()
        .with("OPENAI_API_KEY", "sk-test")
        .with("OPENAI_BASE_URL", "http://127.0.0.1:9");
    env.cmd()
        .args(["generate", "definitely-not-installed-tool"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--from-url"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn generate_missing_tool_uses_web_search_on_anthropic() {
    let llm = anthropic(&generated_output("acmecloud")).await;
    let env = Env::new()
        .with("ANTHROPIC_API_KEY", "sk-test")
        .with("ANTHROPIC_BASE_URL", llm.uri());
    env.cmd()
        .args(["generate", "acmecloud"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "research its documentation on the web",
        ));
    let reqs = llm.received_requests().await.unwrap();
    assert!(String::from_utf8_lossy(&reqs[0].body).contains("web_search_"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn assist_with_openai_compatible() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "model": "gpt-5-mini",
            "choices": [{"finish_reason": "stop", "message": {"content": "```bash\nfind . -size +100M\n```"}}]
        })))
        .mount(&server)
        .await;
    let env = Env::new()
        .with("OPENAI_API_KEY", "sk-test")
        .with("OPENAI_BASE_URL", format!("{}/v1", server.uri()));
    env.cmd()
        .args(["assist", "files", "over", "100MB"])
        .assert()
        .success()
        .stdout("find . -size +100M");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn assist_includes_relevant_skill() {
    let llm = anthropic("kubectl get pods -A").await;
    let env = Env::new()
        .with("ANTHROPIC_API_KEY", "sk-test")
        .with("ANTHROPIC_BASE_URL", llm.uri());
    common::write_skill(&env.skills(), "kubectl", "UNIQUE-KUBECTL-GUIDANCE");
    env.cmd()
        .args(["assist", "--", "kubectl list all pods"])
        .assert()
        .success()
        .stdout("kubectl get pods -A");
    let body = String::from_utf8_lossy(&llm.received_requests().await.unwrap()[0].body).to_string();
    assert!(body.contains("UNIQUE-KUBECTL-GUIDANCE"));
    assert!(
        body.contains("claude-haiku-4-5"),
        "assist uses the fast model"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn api_errors_map_to_exit_codes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"type": "error", "error": {"type": "authentication_error", "message": "invalid x-api-key"}})))
        .mount(&server)
        .await;
    let env = Env::new()
        .with("ANTHROPIC_API_KEY", "bad")
        .with("ANTHROPIC_BASE_URL", server.uri());
    env.cmd()
        .args(["assist", "x"])
        .assert()
        .code(4)
        .stderr(predicate::str::contains("invalid x-api-key"));
    let env = Env::new()
        .with("ANTHROPIC_API_KEY", "k")
        .with("ANTHROPIC_BASE_URL", "http://127.0.0.1:9");
    env.cmd().args(["assist", "x"]).assert().code(3);
}

#[cfg(unix)]
#[test]
fn harness_claude_code_shim() {
    let env = Env::new();
    // A fake Claude Code: checks it was called safely, echoes canned output.
    env.shim(
        "claude",
        r#"#!/bin/sh
for a in "$@"; do
  case "$a" in *dangerously*) echo '{"type":"result","is_error":true,"result":"unsafe flag"}'; exit 1;; esac
done
cat > /dev/null
printf '{"type":"result","subtype":"success","is_error":false,"result":"echo from-claude","total_cost_usd":0.001}'
"#,
    );
    env.cmd()
        .args(["assist", "say hi"])
        .assert()
        .success()
        .stdout("echo from-claude");
    env.cmd()
        .args(["doctor", "--offline"])
        .assert()
        .success()
        .stdout(predicate::str::contains("using claude-code"));
}

#[cfg(unix)]
#[test]
fn harness_codex_shim_generates() {
    let env = Env::new().with("SKILLTERM_PROVIDER", "codex");
    let out = generated_output("widget").replace('\'', "'\\''");
    env.shim(
        "codex",
        &format!(
            "#!/bin/sh\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = -o ]; then shift; f=\"$1\"; fi\n  shift\ndone\ncat > /dev/null\nprintf '%s' '{out}' > \"$f\"\n"
        ),
    );
    let docs_dir = tempfile::tempdir().unwrap();
    let page = docs_dir.path().join("widget.md");
    std::fs::write(&page, "widget build --release").unwrap();
    // Local-only run: shim the tool's own --help so no network is needed.
    env.shim("widget", "#!/bin/sh\necho 'Usage: widget [OPTIONS] <COMMAND>'\necho 'Commands:'\necho '  build   Build it'\n");
    env.cmd()
        .args(["generate", "widget"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Created widget"));
    assert!(env.skills().join("widget/SKILL.md").is_file());
}

#[cfg(unix)]
#[test]
fn harness_failure_message_is_surfaced() {
    let env = Env::new();
    env.shim("claude", "#!/bin/sh\ncat >/dev/null\necho '{\"type\":\"result\",\"is_error\":true,\"result\":\"Not logged in · Please run /login\"}'\nexit 1\n");
    env.cmd()
        .args(["assist", "x"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("Not logged in"));
}

#[cfg(unix)]
#[test]
fn custom_command_provider() {
    let env = Env::new();
    let cfg = env.home().join("custom.toml");
    std::fs::write(&cfg, "provider = \"custom\"\n[providers.custom]\ncommand = [\"sh\", \"-c\", \"cat >/dev/null; echo ls -la\"]\n").unwrap();
    env.cmd()
        .arg("--config")
        .arg(&cfg)
        .args(["assist", "list"])
        .assert()
        .success()
        .stdout("ls -la");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sandboxed_generate_pays_once_and_stages() {
    use std::os::unix::fs::PermissionsExt;
    let llm = anthropic(&generated_output("widget")).await;
    let docs = docs_page().await;
    let env = Env::new()
        .with("ANTHROPIC_API_KEY", "sk-test")
        .with("ANTHROPIC_BASE_URL", llm.uri())
        .with("CODEX_THREAD_ID", "t1");
    let tmp = env.home().join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    for d in [env.home().join(".agents"), repo.path().join(".agents")] {
        std::fs::create_dir_all(&d).unwrap();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
    }
    let out = env
        .cmd_in(repo.path())
        .env("TMPDIR", &tmp)
        .args(["generate", "widget", "--json", "--from-url"])
        .arg(format!("{}/docs", docs.uri()))
        .output()
        .unwrap();
    for d in [env.home().join(".agents"), repo.path().join(".agents")] {
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert_eq!(
        out.status.code(),
        Some(5),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["staged"], true);
    assert!(std::path::Path::new(v["use_now"].as_str().unwrap()).is_file());
    assert_eq!(
        llm.received_requests().await.unwrap().len(),
        1,
        "the model is called once"
    );
}
