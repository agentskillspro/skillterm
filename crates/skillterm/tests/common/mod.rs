//! Test harness: run the real binary in an isolated home with a controlled PATH.

#![allow(dead_code)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use assert_cmd::Command;

/// Environment variables that could leak the developer's setup into a test.
const SCRUB: &[&str] = &[
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "OPENAI_API_KEY",
    "OPENAI_BASE_URL",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "OPENROUTER_API_KEY",
    "GROQ_API_KEY",
    "OLLAMA_HOST",
    "SKILLTERM_CONFIG",
    "SKILLTERM_PROVIDER",
    "SKILLTERM_MODEL",
    "SKILLTERM_ASSIST_MODEL",
    "SKILLTERM_SKILLS_DIR",
    "SKILLTERM_REGISTRY_URL",
    "SKILLTERM_INDEX_URL",
    "SKILLTERM_TOKEN",
    "SKILLTERM_GITHUB_CODELOAD_URL",
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "RUST_LOG",
    "CI",
    // Agent markers: tests run inside agents too, and must not inherit them.
    "SKILLTERM_AGENT",
    "SKILLTERM_JSON",
    "CLAUDECODE",
    "AI_AGENT",
    "CODEX_THREAD_ID",
    "CODEX_SESSION_ID",
    "CODEX_TOOL_CALL_ID",
    "CODEX_SANDBOX_NETWORK_DISABLED",
    "GEMINI_CLI",
    "CURSOR_AGENT",
    "OPENCODE",
];

const HARNESSES: &[&str] = &["claude", "codex", "gemini", "opencode", "cursor-agent"];

/// An isolated environment.
pub struct Env {
    pub home: tempfile::TempDir,
    pub bin: PathBuf,
    path: OsString,
    vars: Vec<(String, String)>,
}

impl Env {
    pub fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        // Keep system tools (git, man, sh) but drop any directory that holds an
        // agent CLI, so detection only sees what the test installs.
        let original = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs = vec![bin.clone()];
        for d in std::env::split_paths(&original) {
            let has_harness = HARNESSES.iter().any(|h| {
                d.join(h).exists()
                    || d.join(format!("{h}.exe")).exists()
                    || d.join(format!("{h}.cmd")).exists()
            });
            if !has_harness {
                dirs.push(d);
            }
        }
        let path = std::env::join_paths(dirs).unwrap();
        let env = Self {
            home,
            bin,
            path,
            vars: Vec::new(),
        };
        // Offline by default: point the registries at nothing.
        env.with("SKILLTERM_INDEX_URL", "http://127.0.0.1:9/index.json")
            .with("SKILLTERM_REGISTRY_URL", "http://127.0.0.1:9")
    }

    pub fn with(mut self, k: &str, v: impl AsRef<str>) -> Self {
        self.vars.retain(|(x, _)| x != k);
        self.vars.push((k.to_string(), v.as_ref().to_string()));
        self
    }

    pub fn set(&mut self, k: &str, v: impl AsRef<str>) {
        self.vars.retain(|(x, _)| x != k);
        self.vars.push((k.to_string(), v.as_ref().to_string()));
    }

    pub fn home(&self) -> &Path {
        self.home.path()
    }

    pub fn skills(&self) -> PathBuf {
        self.home().join(".skillterm/skills")
    }

    /// Like [`Env::cmd`] but run from `dir` (e.g. a project checkout).
    pub fn cmd_in(&self, dir: &Path) -> Command {
        let mut c = self.cmd();
        c.current_dir(dir);
        c
    }

    pub fn cmd(&self) -> Command {
        let mut c = Command::cargo_bin("skillterm").unwrap();
        for k in SCRUB {
            c.env_remove(k);
        }
        // SKILLTERM_HOME wins over HOME, so set it explicitly: a developer's
        // exported value must never let tests touch their real state.
        c.env("HOME", self.home())
            .env("SKILLTERM_HOME", self.home().join(".skillterm"))
            .env("USERPROFILE", self.home())
            .env("PATH", &self.path)
            .env("NO_COLOR", "1")
            .current_dir(self.home());
        for (k, v) in &self.vars {
            c.env(k, v);
        }
        c
    }

    /// Install an executable script into the test PATH (unix only).
    #[cfg(unix)]
    pub fn shim(&self, name: &str, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        let p = self.bin.join(name);
        std::fs::write(&p, script).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// Write a skill folder.
pub fn write_skill(dir: &Path, name: &str, body: &str) -> PathBuf {
    let d = dir.join(name);
    std::fs::create_dir_all(d.join("references")).unwrap();
    std::fs::write(
        d.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: Use {name} well. Triggers on {name}.\nmetadata:\n  version: \"1.0.0\"\n  tags: [demo]\n---\n# {name}\n{body}\n"),
    )
    .unwrap();
    std::fs::write(d.join("references/usage.md"), format!("# {name} usage\n")).unwrap();
    d
}

/// The generated-skill text an LLM mock returns.
pub fn generated_output(name: &str) -> String {
    format!(
        "=== FILE: SKILL.md ===\n---\nname: {name}\ndescription: Do things with {name}. Use when the user mentions {name}.\n---\n# {name}\n\n```bash\n{name} build --release\n```\n=== END FILE ===\n=== FILE: references/commands.md ===\n# Commands\n=== END FILE ===\n"
    )
}
