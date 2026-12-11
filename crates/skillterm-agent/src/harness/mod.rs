//! Headless agent CLIs ("harnesses") the user already has installed.
//!
//! Every harness runs in an empty temporary working directory with tools
//! disabled (or limited to web search), so it can only answer, never touch the
//! user's files. The prompt is sent on stdin to avoid command-line length limits.

use async_trait::async_trait;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::backend::{Backend, BackendKind, Completion, CompletionRequest, Purpose, Usage};
use crate::error::AgentError;

/// The supported agent CLIs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarnessKind {
    /// Anthropic's Claude Code (`claude`).
    ClaudeCode,
    /// OpenAI's Codex CLI (`codex`).
    Codex,
    /// Google's Gemini CLI (`gemini`).
    GeminiCli,
    /// opencode (`opencode`).
    OpenCode,
    /// Cursor's CLI agent (`cursor-agent`).
    CursorAgent,
}

impl HarnessKind {
    /// Stable identifier.
    pub fn id(self) -> &'static str {
        match self {
            HarnessKind::ClaudeCode => "claude-code",
            HarnessKind::Codex => "codex",
            HarnessKind::GeminiCli => "gemini-cli",
            HarnessKind::OpenCode => "opencode",
            HarnessKind::CursorAgent => "cursor-agent",
        }
    }

    /// Display name.
    pub fn display_name(self) -> &'static str {
        match self {
            HarnessKind::ClaudeCode => "Claude Code",
            HarnessKind::Codex => "Codex CLI",
            HarnessKind::GeminiCli => "Gemini CLI",
            HarnessKind::OpenCode => "opencode",
            HarnessKind::CursorAgent => "Cursor Agent",
        }
    }

    /// Executable name looked up on PATH.
    pub fn binary(self) -> &'static str {
        match self {
            HarnessKind::ClaudeCode => "claude",
            HarnessKind::Codex => "codex",
            HarnessKind::GeminiCli => "gemini",
            HarnessKind::OpenCode => "opencode",
            HarnessKind::CursorAgent => "cursor-agent",
        }
    }

    /// Install hint shown when the binary is missing.
    pub fn install_hint(self) -> &'static str {
        match self {
            HarnessKind::ClaudeCode => "npm install -g @anthropic-ai/claude-code",
            HarnessKind::Codex => "npm install -g @openai/codex",
            HarnessKind::GeminiCli => "npm install -g @google/gemini-cli",
            HarnessKind::OpenCode => "curl -fsSL https://opencode.ai/install | bash",
            HarnessKind::CursorAgent => "curl https://cursor.com/install -fsS | bash",
        }
    }
}

/// A harness backend bound to a resolved binary path.
pub struct Harness {
    kind: HarnessKind,
    binary: PathBuf,
}

impl Harness {
    /// Use an explicit binary path.
    pub fn with_binary(kind: HarnessKind, binary: PathBuf) -> Self {
        Self { kind, binary }
    }

    /// Build the argument list. Pure, so it is unit-tested.
    pub(crate) fn args(
        &self,
        req: &CompletionRequest,
        model: Option<&str>,
        files: &Files,
    ) -> Vec<String> {
        let mut args: Vec<String> = Vec::new();
        let mut push = |s: &str| args.push(s.to_string());
        match self.kind {
            HarnessKind::ClaudeCode => {
                for a in [
                    "-p",
                    "--output-format",
                    "json",
                    "--no-session-persistence",
                    "--strict-mcp-config",
                ] {
                    push(a);
                }
                if req.web_search {
                    for a in [
                        "--tools",
                        "WebSearch,WebFetch",
                        "--allowedTools",
                        "WebSearch,WebFetch",
                    ] {
                        push(a);
                    }
                } else {
                    push("--tools");
                    push("");
                }
                if !req.system.trim().is_empty() {
                    push("--system-prompt-file");
                    push(&files.system.display().to_string());
                }
                if let Some(m) = model {
                    push("--model");
                    push(m);
                }
            }
            HarnessKind::Codex => {
                for a in [
                    "exec",
                    "--skip-git-repo-check",
                    "--ephemeral",
                    "--sandbox",
                    "read-only",
                    "--color",
                    "never",
                    "-o",
                ] {
                    push(a);
                }
                push(&files.output.display().to_string());
                if let Some(m) = model {
                    push("-m");
                    push(m);
                }
                push("-");
            }
            HarnessKind::GeminiCli => {
                push("--output-format");
                push("json");
                if let Some(m) = model {
                    push("-m");
                    push(m);
                }
            }
            HarnessKind::OpenCode => {
                push("run");
                push("--format");
                push("json");
                if let Some(m) = model {
                    push("-m");
                    push(m);
                }
            }
            HarnessKind::CursorAgent => {
                push("-p");
                push("--output-format");
                push("json");
                if let Some(m) = model {
                    push("--model");
                    push(m);
                }
            }
        }
        args
    }

    /// What goes to stdin. Claude Code gets the system prompt as a file; the
    /// others receive both in one message.
    fn stdin_text(&self, req: &CompletionRequest) -> String {
        match self.kind {
            HarnessKind::ClaudeCode => req.prompt.clone(),
            _ => req.combined_prompt(),
        }
    }

    /// Turn the process output into a completion.
    pub(crate) fn parse(&self, stdout: &str, files: &Files) -> Result<Completion, AgentError> {
        let bad = |message: String| AgentError::BadOutput {
            backend: self.kind.id().to_string(),
            message,
        };
        match self.kind {
            HarnessKind::ClaudeCode | HarnessKind::CursorAgent => {
                let v: Value = last_json_object(stdout).ok_or_else(|| bad(snippet(stdout)))?;
                let text = v
                    .get("result")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                if v.get("is_error").and_then(Value::as_bool).unwrap_or(false) {
                    return Err(AgentError::NonZeroExit {
                        program: self.kind.binary().into(),
                        code: 1,
                        message: if text.is_empty() {
                            snippet(stdout)
                        } else {
                            text
                        },
                    });
                }
                let usage = v.get("usage").map(|u| Usage {
                    // Claude Code reports cached input separately.
                    input_tokens: [
                        "input_tokens",
                        "cache_creation_input_tokens",
                        "cache_read_input_tokens",
                    ]
                    .iter()
                    .filter_map(|k| u.get(*k).and_then(Value::as_u64))
                    .sum(),
                    output_tokens: u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0),
                });
                let model = v
                    .get("modelUsage")
                    .and_then(Value::as_object)
                    .and_then(|m| m.keys().next().cloned());
                Ok(Completion {
                    text,
                    model,
                    usage,
                    cost_usd: v.get("total_cost_usd").and_then(Value::as_f64),
                })
            }
            HarnessKind::Codex => {
                let text = std::fs::read_to_string(&files.output).unwrap_or_default();
                Ok(Completion {
                    text,
                    model: None,
                    usage: None,
                    cost_usd: None,
                })
            }
            HarnessKind::GeminiCli => {
                let v: Value = last_json_object(stdout).ok_or_else(|| bad(snippet(stdout)))?;
                if let Some(err) = v.get("error").filter(|e| !e.is_null()) {
                    let message = err
                        .get("message")
                        .and_then(Value::as_str)
                        .map(String::from)
                        .unwrap_or_else(|| err.to_string());
                    return Err(AgentError::NonZeroExit {
                        program: "gemini".into(),
                        code: 1,
                        message,
                    });
                }
                Ok(Completion {
                    text: v
                        .get("response")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    model: None,
                    usage: None,
                    cost_usd: None,
                })
            }
            HarnessKind::OpenCode => {
                // JSONL events. opencode exits 0 even on failure, so errors must
                // be read from the stream.
                let mut text = String::new();
                for line in stdout.lines() {
                    let Ok(ev) = serde_json::from_str::<Value>(line) else {
                        continue;
                    };
                    match ev.get("type").and_then(Value::as_str) {
                        Some("error") => {
                            let message = ev
                                .pointer("/error/message")
                                .and_then(Value::as_str)
                                .unwrap_or("unknown error")
                                .to_string();
                            return Err(AgentError::NonZeroExit {
                                program: "opencode".into(),
                                code: 1,
                                message,
                            });
                        }
                        Some("text") => {
                            if let Some(t) = ev.pointer("/part/text").and_then(Value::as_str) {
                                text.push_str(t);
                            }
                        }
                        _ => {}
                    }
                }
                Ok(Completion {
                    text,
                    model: None,
                    usage: None,
                    cost_usd: None,
                })
            }
        }
    }
}

/// Temporary files for one harness invocation.
pub(crate) struct Files {
    _dir: tempfile::TempDir,
    pub(crate) cwd: PathBuf,
    pub(crate) system: PathBuf,
    pub(crate) output: PathBuf,
}

impl Files {
    pub(crate) fn new(system: &str) -> Result<Self, AgentError> {
        let io = |source| AgentError::Process {
            program: "skillterm".into(),
            source,
        };
        let dir = tempfile::Builder::new()
            .prefix("skillterm-")
            .tempdir()
            .map_err(io)?;
        let cwd = dir.path().join("work");
        std::fs::create_dir_all(&cwd).map_err(io)?;
        let system_path = dir.path().join("system.md");
        std::fs::write(&system_path, system).map_err(io)?;
        Ok(Self {
            cwd,
            system: system_path,
            output: dir.path().join("last-message.txt"),
            _dir: dir,
        })
    }
}

#[async_trait]
impl Backend for Harness {
    fn id(&self) -> &'static str {
        self.kind.id()
    }

    fn display_name(&self) -> &'static str {
        self.kind.display_name()
    }

    fn kind(&self) -> BackendKind {
        BackendKind::Harness
    }

    fn default_model(&self, purpose: Purpose) -> Option<String> {
        match (self.kind, purpose) {
            (HarnessKind::ClaudeCode, Purpose::Generate) => Some("opus".into()),
            (HarnessKind::ClaudeCode, Purpose::Assist) => Some("haiku".into()),
            _ => None,
        }
    }

    fn supports_web_search(&self) -> bool {
        self.kind == HarnessKind::ClaudeCode
    }

    async fn complete(&self, req: &CompletionRequest) -> Result<Completion, AgentError> {
        let files = Files::new(&req.system)?;
        let model = self.resolve_model(req);
        let args = self.args(req, model.as_deref(), &files);
        let program = self.kind.binary().to_string();
        tracing::debug!(harness = self.kind.id(), ?args, "running harness");

        let mut cmd = Command::new(&self.binary);
        cmd.args(&args)
            .current_dir(&files.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env("NO_COLOR", "1")
            .kill_on_drop(true);
        scrub_env(&mut cmd, self.kind.own_credentials());
        let output = run_with_input(cmd, &program, self.stdin_text(req), req.timeout).await?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() {
            // Claude Code reports errors as JSON on stdout; prefer that text.
            let message = last_json_object(&stdout)
                .and_then(|v| v.get("result").and_then(Value::as_str).map(String::from))
                .filter(|m| !m.trim().is_empty())
                .unwrap_or_else(|| {
                    let s = if stderr.trim().is_empty() {
                        &stdout
                    } else {
                        &stderr
                    };
                    snippet(s)
                });
            return Err(AgentError::NonZeroExit {
                program,
                code: output.status.code().unwrap_or(-1),
                message,
            });
        }

        let completion = self.parse(&stdout, &files)?;
        if completion.text.trim().is_empty() {
            return Err(AgentError::BadOutput {
                backend: self.kind.id().into(),
                message: format!("empty response; stderr: {}", snippet(&stderr)),
            });
        }
        Ok(completion)
    }
}

/// A user-defined command that reads the prompt on stdin and prints the answer.
pub struct Custom {
    program: String,
    args: Vec<String>,
}

impl Custom {
    /// Create from `command` (`[program, args...]`).
    pub fn new(command: Vec<String>) -> Result<Self, AgentError> {
        let mut it = command.into_iter();
        let program = it.next().filter(|p| !p.trim().is_empty()).ok_or_else(|| {
            AgentError::NotConfigured("custom provider has an empty command".into())
        })?;
        Ok(Self {
            program,
            args: it.collect(),
        })
    }
}

#[async_trait]
impl Backend for Custom {
    fn id(&self) -> &'static str {
        "custom"
    }

    fn display_name(&self) -> &'static str {
        "Custom command"
    }

    fn kind(&self) -> BackendKind {
        BackendKind::Harness
    }

    fn default_model(&self, _purpose: Purpose) -> Option<String> {
        None
    }

    async fn complete(&self, req: &CompletionRequest) -> Result<Completion, AgentError> {
        let files = Files::new(&req.system)?;
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args)
            .current_dir(&files.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(model) = self.resolve_model(req) {
            cmd.env("SKILLTERM_MODEL", model);
        }
        // A custom command chooses its own provider; only never leak our token.
        scrub_env(&mut cmd, &PROVIDER_CREDENTIALS);
        let program = self.program.clone();
        let output = run_with_input(cmd, &program, req.combined_prompt(), req.timeout).await?;
        if !output.status.success() {
            return Err(AgentError::NonZeroExit {
                program,
                code: output.status.code().unwrap_or(-1),
                message: snippet(&String::from_utf8_lossy(&output.stderr)),
            });
        }
        Ok(Completion {
            text: String::from_utf8_lossy(&output.stdout).to_string(),
            model: None,
            usage: None,
            cost_usd: None,
        })
    }
}

/// Credentials a harness may need from the environment. Everything else in
/// [`SCRUBBED`] is removed before it runs.
const PROVIDER_CREDENTIALS: [&str; 7] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "OPENAI_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "OPENROUTER_API_KEY",
    "GROQ_API_KEY",
];

/// Secrets no harness ever receives, plus every provider credential it
/// doesn't own.
const SCRUBBED: [&str; 2] = ["SKILLTERM_TOKEN", "SKILLTERM_LIVE_API_URL"];

impl HarnessKind {
    /// Environment credentials this harness authenticates with.
    fn own_credentials(self) -> &'static [&'static str] {
        match self {
            HarnessKind::ClaudeCode => &["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"],
            HarnessKind::Codex => &["OPENAI_API_KEY"],
            HarnessKind::GeminiCli => &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
            // opencode routes to many providers, so it keeps all of them.
            HarnessKind::OpenCode => &PROVIDER_CREDENTIALS,
            HarnessKind::CursorAgent => &[],
        }
    }
}

/// Remove our login token and any provider key the child doesn't need.
fn scrub_env(cmd: &mut Command, keep: &[&str]) {
    for var in SCRUBBED {
        cmd.env_remove(var);
    }
    for var in PROVIDER_CREDENTIALS {
        if !keep.contains(&var) {
            cmd.env_remove(var);
        }
    }
}

/// Spawn `cmd`, write `input` to its stdin while draining stdout and stderr,
/// and wait for it under `timeout`. Writing and reading happen concurrently,
/// so a child that prints a lot before reading its input can't deadlock.
async fn run_with_input(
    mut cmd: Command,
    program: &str,
    input: String,
    timeout: std::time::Duration,
) -> Result<std::process::Output, AgentError> {
    // "Text file busy": the binary was just written (an upgrade in progress,
    // or a script another thread is still closing while this one forks).
    // It clears within milliseconds.
    let mut attempt = 0;
    let mut child = loop {
        match cmd.spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && attempt < 10 => {
                attempt += 1;
                tokio::time::sleep(std::time::Duration::from_millis(20 * attempt)).await;
            }
            other => {
                break other.map_err(|source| AgentError::Process {
                    program: program.to_string(),
                    source,
                })?;
            }
        }
    };
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let write = async move {
        // A child may exit without reading everything; that's its call.
        let _ = stdin.write_all(input.as_bytes()).await;
        let _ = stdin.shutdown().await;
    };
    let run = async move {
        let (_, output) = tokio::join!(write, child.wait_with_output());
        output
    };
    match tokio::time::timeout(timeout, run).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(source)) => Err(AgentError::Process {
            program: program.to_string(),
            source,
        }),
        Err(_) => Err(AgentError::Timeout(timeout)),
    }
}

/// The last line of `s` that parses as a JSON object (harnesses sometimes print
/// warnings before their JSON).
fn last_json_object(s: &str) -> Option<Value> {
    if let Ok(v) = serde_json::from_str::<Value>(s.trim())
        && v.is_object()
    {
        return Some(v);
    }
    s.lines()
        .rev()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .find(Value::is_object)
}

fn snippet(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() {
        return "(no output)".into();
    }
    let tail: String = s
        .chars()
        .rev()
        .take(600)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    tail
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req() -> CompletionRequest {
        CompletionRequest::new(Purpose::Assist, "be terse", "list files")
    }

    #[test]
    fn claude_args_disable_tools_and_use_system_file() {
        let h = Harness::with_binary(HarnessKind::ClaudeCode, "claude".into());
        let files = Files::new("sys").unwrap();
        let args = h.args(&req(), Some("haiku"), &files);
        let pos = args.iter().position(|a| a == "--tools").unwrap();
        assert_eq!(args[pos + 1], "");
        assert!(args.contains(&"--system-prompt-file".to_string()));
        assert!(!args.iter().any(|a| a.contains("dangerously")));
        let web = h.args(&req().web_search(true), None, &files);
        assert!(web.contains(&"WebSearch,WebFetch".to_string()));
    }

    #[test]
    fn codex_args_are_read_only() {
        let h = Harness::with_binary(HarnessKind::Codex, "codex".into());
        let files = Files::new("").unwrap();
        let args = h.args(&req(), None, &files);
        assert_eq!(args[0], "exec");
        let pos = args.iter().position(|a| a == "--sandbox").unwrap();
        assert_eq!(args[pos + 1], "read-only");
        assert_eq!(args.last().unwrap(), "-");
    }

    #[test]
    fn parses_claude_json() {
        let h = Harness::with_binary(HarnessKind::ClaudeCode, "claude".into());
        let files = Files::new("").unwrap();
        let out = h
            .parse(
                r#"{"type":"result","subtype":"success","is_error":false,"result":"pong","total_cost_usd":0.0012,"usage":{"input_tokens":9,"output_tokens":2},"modelUsage":{"claude-haiku-4-5":{}}}"#,
                &files,
            )
            .unwrap();
        assert_eq!(out.text, "pong");
        assert_eq!(out.cost_usd, Some(0.0012));
        assert_eq!(out.model.as_deref(), Some("claude-haiku-4-5"));
    }

    #[test]
    fn parses_opencode_errors_and_text() {
        let h = Harness::with_binary(HarnessKind::OpenCode, "opencode".into());
        let files = Files::new("").unwrap();
        let err = h
            .parse(
                r#"{"type":"error","error":{"message":"This API key has expired."}}"#,
                &files,
            )
            .unwrap_err();
        assert!(err.to_string().contains("expired"));
        let ok = h
            .parse(
                "{\"type\":\"step_start\"}\n{\"type\":\"text\",\"part\":{\"type\":\"text\",\"text\":\"po\"}}\n{\"type\":\"text\",\"part\":{\"text\":\"ng\"}}\n",
                &files,
            )
            .unwrap();
        assert_eq!(ok.text, "pong");
    }

    #[test]
    fn parses_gemini_json() {
        let h = Harness::with_binary(HarnessKind::GeminiCli, "gemini".into());
        let files = Files::new("").unwrap();
        let out = h
            .parse(
                "Loaded cached credentials.\n{\"response\":\"ls\",\"stats\":{}}",
                &files,
            )
            .unwrap();
        assert_eq!(out.text, "ls");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn runs_a_fake_claude_binary_end_to_end() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("claude");
        // Echo stdin back inside Claude Code's JSON envelope; a large payload
        // proves the pipes cannot deadlock.
        std::fs::write(
            &bin,
            "#!/bin/sh\nin=$(cat)\nhead -c 300000 /dev/zero | tr '\\0' 'x' >&2\nprintf '{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"%s\"}' \"$in\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let h = Harness::with_binary(HarnessKind::ClaudeCode, bin);
        let out = h.complete(&req()).await.unwrap();
        assert_eq!(out.text, "list files");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn harness_gets_only_its_own_credentials() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("claude");
        std::fs::write(
            &bin,
            "#!/bin/sh\ncat >/dev/null\nprintf '{\"type\":\"result\",\"is_error\":false,\"result\":\"%s|%s|%s\"}' \"${ANTHROPIC_API_KEY:-none}\" \"${OPENAI_API_KEY:-none}\" \"${SKILLTERM_TOKEN:-none}\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut cmd = Command::new(&bin);
        cmd.env("ANTHROPIC_API_KEY", "a")
            .env("OPENAI_API_KEY", "o")
            .env("SKILLTERM_TOKEN", "t");
        scrub_env(&mut cmd, HarnessKind::ClaudeCode.own_credentials());
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let out = run_with_input(
            cmd,
            "claude",
            "x".into(),
            std::time::Duration::from_secs(10),
        )
        .await
        .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("a|none|none"), "{text}");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn chatty_child_that_reads_late_does_not_deadlock() {
        // Writes 1 MB before reading a 1 MB prompt: both pipes overflow if the
        // parent writes and reads sequentially.
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "head -c 1048576 /dev/zero; wc -c"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let out = run_with_input(
            cmd,
            "sh",
            "y".repeat(1 << 20),
            std::time::Duration::from_secs(20),
        )
        .await
        .unwrap();
        assert!(out.stdout.len() > 1 << 20);
        assert!(
            String::from_utf8_lossy(&out.stdout)
                .trim_end()
                .ends_with("1048576")
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn custom_command_reads_stdin() {
        let c = Custom::new(vec!["sh".into(), "-c".into(), "tr a-z A-Z".into()]).unwrap();
        let out = c
            .complete(&CompletionRequest::new(Purpose::Assist, "", "hello"))
            .await
            .unwrap();
        assert_eq!(out.text.trim(), "HELLO");
    }
}
