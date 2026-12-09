//! Gathering source documentation for `generate`.
//!
//! skillterm collects the material itself, so every LLM backend gets the same
//! facts and none of them needs shell access:
//!
//! - `<tool> --help` (and `-h`), plus `--help` for up to a dozen subcommands
//!   found in it. Run with no stdin, a minimal environment, a 5 second timeout
//!   and an output cap.
//! - `man <tool>`, rendered as plain text.
//! - Documentation pages from `--from-url`, converted from HTML to text.
//!
//! Results are cached for 7 days in `~/.skillterm/cache/docs/`.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::process::Command;

const RUN_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_COMMAND_OUTPUT: usize = 64 * 1024;
const MAX_URL_TEXT: usize = 120 * 1024;
const MAX_SUBCOMMANDS: usize = 12;
/// Total budget for all gathered text (roughly 60k tokens).
const MAX_TOTAL: usize = 240 * 1024;
const CACHE_TTL: Duration = Duration::from_secs(7 * 24 * 3600);

/// Which sources to read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sources {
    /// Run `--help`.
    pub help: bool,
    /// Read the man page.
    pub man: bool,
    /// Fetch these URLs.
    pub urls: Vec<String>,
}

/// One piece of gathered documentation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Section {
    /// Where it came from, e.g. `jq --help` or a URL.
    pub source: String,
    /// The text.
    pub text: String,
}

/// Everything gathered for a tool.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Gathered {
    /// Whether the tool is on PATH.
    pub installed: bool,
    /// First line of `--version`, if available.
    pub version: Option<String>,
    /// Documentation sections.
    pub sections: Vec<Section>,
}

impl Gathered {
    /// Total characters gathered.
    pub fn len(&self) -> usize {
        self.sections.iter().map(|s| s.text.len()).sum()
    }

    /// True when nothing useful was found.
    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    /// Human summary like `--help, 3 subcommands, man page`.
    pub fn summary(&self) -> String {
        let help = self
            .sections
            .iter()
            .filter(|s| s.source.ends_with("--help") || s.source.ends_with(" -h"))
            .count();
        let man = self.sections.iter().any(|s| s.source.starts_with("man "));
        let urls = self
            .sections
            .iter()
            .filter(|s| s.source.starts_with("http"))
            .count();
        let mut parts = Vec::new();
        if help > 0 {
            parts.push(if help > 1 {
                format!("--help + {} subcommands", help - 1)
            } else {
                "--help".into()
            });
        }
        if man {
            parts.push("man page".into());
        }
        if urls > 0 {
            parts.push(format!(
                "{urls} web page{}",
                if urls == 1 { "" } else { "s" }
            ));
        }
        if parts.is_empty() {
            "nothing".into()
        } else {
            parts.join(", ")
        }
    }
}

/// Gather documentation for `tool`, using the cache unless `no_cache`.
pub async fn gather(
    tool: &str,
    sources: &Sources,
    cache_dir: Option<&Path>,
    no_cache: bool,
) -> Result<Gathered> {
    // Resolve the binary first: the cache is keyed on its identity, so
    // upgrading a tool (or a different one earlier on PATH) re-reads its docs.
    let binary = which::which(tool).ok();
    let cache_file = cache_dir.map(|d| {
        d.join(format!(
            "{}.json",
            cache_key(tool, sources, binary.as_deref())
        ))
    });
    if !no_cache
        && let Some(f) = &cache_file
        && let Some(hit) = read_cache(f)
    {
        tracing::debug!(tool, "using cached docs");
        return Ok(hit);
    }

    let sandbox = tempfile::tempdir()?;
    let cwd = sandbox.path();
    let mut g = Gathered {
        installed: binary.is_some(),
        ..Default::default()
    };
    if let Some(bin) = &binary {
        g.version = version(cwd, bin).await;
        if sources.help
            && let Some(help) = help_text(cwd, bin, &[]).await
        {
            let subs = subcommands(&help);
            g.sections.push(Section {
                source: format!("{tool} --help"),
                text: help,
            });
            for sub in subs.into_iter().take(MAX_SUBCOMMANDS) {
                if g.len() > MAX_TOTAL / 2 {
                    break;
                }
                if let Some(text) = help_text(cwd, bin, &[sub.as_str()]).await {
                    g.sections.push(Section {
                        source: format!("{tool} {sub} --help"),
                        text,
                    });
                }
            }
        }
    }
    if sources.man
        && let Some(text) = man_page(cwd, tool).await
    {
        g.sections.push(Section {
            source: format!("man {tool}"),
            text,
        });
    }
    for url in &sources.urls {
        let text = fetch_url(url)
            .await
            .with_context(|| format!("fetching {url}"))?;
        g.sections.push(Section {
            source: url.clone(),
            text,
        });
    }

    // Keep within budget: trim the largest sections first.
    while g.len() > MAX_TOTAL {
        let (i, _) = g
            .sections
            .iter()
            .enumerate()
            .max_by_key(|(_, s)| s.text.len())
            .expect("non-empty when over budget");
        let s = &mut g.sections[i];
        let keep = s.text.len() * 3 / 4;
        s.text = cut(&s.text, keep);
        s.text.push_str("\n[... truncated ...]");
    }

    if let Some(f) = &cache_file
        && !g.is_empty()
    {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, serde_json::to_vec(&g).unwrap_or_default());
    }
    Ok(g)
}

fn cache_key(tool: &str, sources: &Sources, binary: Option<&Path>) -> String {
    let mut key = serde_json::to_vec(sources).unwrap_or_default();
    if let Some(bin) = binary {
        let resolved = std::fs::canonicalize(bin).unwrap_or_else(|_| bin.to_path_buf());
        key.extend(resolved.to_string_lossy().as_bytes());
        if let Ok(m) = std::fs::metadata(&resolved) {
            key.extend(m.len().to_le_bytes());
            if let Ok(t) = m.modified().and_then(|t| {
                t.duration_since(std::time::UNIX_EPOCH)
                    .map_err(std::io::Error::other)
            }) {
                key.extend(t.as_nanos().to_le_bytes());
            }
        }
    }
    let mut h: u64 = 0xcbf29ce484222325;
    for b in key {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{}-{h:016x}", crate::paths::slugify(tool))
}

fn read_cache(f: &PathBuf) -> Option<Gathered> {
    let meta = std::fs::metadata(f).ok()?;
    let age = SystemTime::now()
        .duration_since(meta.modified().ok()?)
        .ok()?;
    if age > CACHE_TTL {
        return None;
    }
    serde_json::from_slice(&std::fs::read(f).ok()?).ok()
}

/// Run `bin args...` in a minimal, non-interactive environment.
async fn run(
    cwd: &Path,
    bin: &Path,
    args: &[&str],
    extra_env: &[(&str, &str)],
    min_len: usize,
) -> Option<String> {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_clear()
        .env("TERM", "dumb")
        .env("NO_COLOR", "1")
        .env("PAGER", "cat")
        .env("GIT_PAGER", "cat")
        .env("COLUMNS", "100")
        .kill_on_drop(true);
    for key in [
        "PATH",
        "HOME",
        "LANG",
        "LC_ALL",
        "SystemRoot",
        "USERPROFILE",
        "TMPDIR",
        "TEMP",
    ] {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    // Run somewhere harmless, never in the user's project.
    cmd.current_dir(cwd);
    let (stdout, stderr) = tokio::time::timeout(RUN_TIMEOUT, run_bounded(cmd))
        .await
        .ok()?
        .ok()?;
    // Many tools print help to stderr or exit non-zero on --help; accept both.
    let mut text = String::from_utf8_lossy(&stdout).to_string();
    if text.trim().len() < 40 {
        text.push_str(&String::from_utf8_lossy(&stderr));
    }
    let text = clean(&text);
    (text.trim().len() >= min_len).then(|| cut(&text, MAX_COMMAND_OUTPUT))
}

/// Run `cmd` reading at most [`MAX_COMMAND_OUTPUT`] bytes from each stream;
/// the process is killed once both readers stop, so a helper that prints
/// forever can't exhaust memory.
async fn run_bounded(mut cmd: Command) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
    use tokio::io::AsyncReadExt;
    let mut child = cmd.spawn()?;
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let (mut out_done, mut err_done) = (false, false);
    let (mut b1, mut b2) = ([0u8; 8192], [0u8; 8192]);
    // Stop as soon as either stream is full (or both end), then kill the
    // child: a tool that prints forever must not hold us until the timeout.
    while !out_done || !err_done {
        tokio::select! {
            r = stdout.read(&mut b1), if !out_done => {
                let n = r?;
                out.extend_from_slice(&b1[..n.min(MAX_COMMAND_OUTPUT + 1 - out.len())]);
                if n == 0 || out.len() > MAX_COMMAND_OUTPUT { out_done = true; }
            }
            r = stderr.read(&mut b2), if !err_done => {
                let n = r?;
                err.extend_from_slice(&b2[..n.min(MAX_COMMAND_OUTPUT + 1 - err.len())]);
                if n == 0 || err.len() > MAX_COMMAND_OUTPUT { err_done = true; }
            }
        }
        if out.len() > MAX_COMMAND_OUTPUT || err.len() > MAX_COMMAND_OUTPUT {
            break;
        }
    }
    let _ = child.start_kill();
    let _ = child.wait().await;
    Ok((out, err))
}

async fn version(cwd: &Path, bin: &Path) -> Option<String> {
    // Only flags: a `version` subcommand may be parsed as data by some tools.
    for flag in ["--version", "-V"] {
        if let Some(v) = run(cwd, bin, &[flag], &[], 1).await {
            let first = v.lines().find(|l| !l.trim().is_empty())?.trim().to_string();
            let lower = first.to_lowercase();
            let bad = [
                "error",
                "unknown",
                "invalid",
                "unrecognized",
                "usage",
                "not ",
            ]
            .iter()
            .any(|w| lower.contains(w));
            if !bad && first.chars().any(|c| c.is_ascii_digit()) && first.len() < 200 {
                return Some(first);
            }
        }
    }
    None
}

async fn help_text(cwd: &Path, bin: &Path, sub: &[&str]) -> Option<String> {
    for flag in ["--help", "-h"] {
        let mut args: Vec<&str> = sub.to_vec();
        args.push(flag);
        if let Some(t) = run(cwd, bin, &args, &[], 20).await
            && looks_like_help(&t)
        {
            return Some(t);
        }
    }
    None
}

fn looks_like_help(t: &str) -> bool {
    let l = t.to_lowercase();
    l.contains("usage") || l.contains("options") || l.contains("commands") || l.contains("--")
}

async fn man_page(cwd: &Path, tool: &str) -> Option<String> {
    if cfg!(windows) {
        return None;
    }
    let man = which::which("man").ok()?;
    let text = run(
        cwd,
        &man,
        &["-P", "cat", tool],
        &[("MANWIDTH", "100"), ("MAN_KEEP_FORMATTING", "")],
        20,
    )
    .await?;
    (!text.to_lowercase().contains("no manual entry")).then_some(text)
}

/// Extract likely subcommand names from help output ("Commands:" style sections).
pub fn subcommands(help: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_section = false;
    for line in help.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();
        if lower.ends_with(':')
            && lower.contains("command")
            && !lower.contains("option")
            && !lower.contains("flag")
            && !lower.contains("usage")
        {
            in_section = true;
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        if in_section {
            if !line.starts_with(' ') && !line.starts_with('\t') {
                in_section = false;
                continue;
            }
            let word = trimmed.split_whitespace().next().unwrap_or("");
            let word = word.trim_end_matches(',').trim_end_matches(':');
            let valid = word.len() > 1
                && word.len() < 30
                && word.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
            if valid && word != "help" && !out.iter().any(|w| w == word) {
                out.push(word.to_string());
            }
        }
    }
    out
}

/// Fetch a documentation page as text.
pub async fn fetch_url(url: &str) -> Result<String> {
    let client = reqwest::Client::builder()
        .user_agent(skillterm_registry::http::USER_AGENT)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(30))
        .build()?;
    let resp = client.get(url).send().await?.error_for_status()?;
    let is_html = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.contains("html"));
    // Stream with a cap instead of buffering an arbitrarily large body.
    const MAX_PAGE: usize = 4 * 1024 * 1024;
    let mut resp = resp;
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        let room = MAX_PAGE - body.len();
        body.extend_from_slice(&chunk[..chunk.len().min(room)]);
        if body.len() >= MAX_PAGE {
            break;
        }
    }
    let bytes = &body[..];
    let text = if is_html || looks_like_html(bytes) {
        html2text::from_read(bytes, 100)
            .unwrap_or_else(|_| String::from_utf8_lossy(bytes).to_string())
    } else {
        String::from_utf8_lossy(bytes).to_string()
    };
    let text = clean(&text);
    if text.trim().is_empty() {
        anyhow::bail!("the page had no readable text");
    }
    Ok(cut(&text, MAX_URL_TEXT))
}

fn looks_like_html(b: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&b[..b.len().min(512)]).to_lowercase();
    head.contains("<html") || head.contains("<!doctype html")
}

/// Strip ANSI escapes and backspace overstrike (man pages), normalise newlines.
pub fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => {
                if chars.peek() == Some(&'[') {
                    chars.next();
                    for n in chars.by_ref() {
                        if n.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
            }
            '\x08' => {
                out.pop();
            }
            '\r' => {}
            _ => out.push(c),
        }
    }
    // Collapse runs of blank lines.
    let mut collapsed = String::with_capacity(out.len());
    let mut blank = 0;
    for line in out.lines() {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        collapsed.push_str(line.trim_end());
        collapsed.push('\n');
    }
    collapsed
}

fn cut(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_subcommands() {
        let help = "Usage: tool [OPTIONS] <COMMAND>\n\nCommands:\n  build    Compile\n  run, r   Run it\n  help     Print help\n\nOptions:\n  -v  verbose\n";
        assert_eq!(subcommands(help), vec!["build", "run"]);
        assert!(
            subcommands(
                "Command options:\n  -n, --null-input  use null\n  --arg name value  set\n"
            )
            .is_empty()
        );
        let kubectl = "Basic Commands (Beginner):\n  create        Create a resource\n  expose        Take a replication controller\n\nUsage:\n  kubectl [flags]\n";
        assert_eq!(subcommands(kubectl), vec!["create", "expose"]);
    }

    #[test]
    fn cleans_overstrike_and_ansi() {
        assert_eq!(clean("N\x08NA\x08AM\x08ME\x08E\n"), "NAME\n");
        assert_eq!(clean("\x1b[1mbold\x1b[0m\r\n\n\n\nx"), "bold\n\nx\n");
    }

    #[test]
    fn cache_key_changes_with_the_binary() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("tool");
        std::fs::write(&bin, "v1").unwrap();
        let sources = Sources {
            help: true,
            man: false,
            urls: vec![],
        };
        let a = cache_key("tool", &sources, Some(&bin));
        std::fs::write(&bin, "version two").unwrap();
        let b = cache_key("tool", &sources, Some(&bin));
        assert_ne!(a, b, "an upgraded binary must not reuse cached docs");
        assert_ne!(cache_key("tool", &sources, None), a);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn endless_output_is_bounded() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "yes 'help text'"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let (out, _) = tokio::time::timeout(Duration::from_secs(10), run_bounded(cmd))
            .await
            .expect("bounded read returns")
            .unwrap();
        assert!(out.len() <= MAX_COMMAND_OUTPUT + 1);
    }

    #[test]
    fn cut_is_char_safe() {
        assert_eq!(cut("héllo", 2), "h");
    }

    #[tokio::test]
    async fn gathers_help_from_a_real_binary() {
        // `cargo` is always present where these tests run.
        let g = gather(
            "cargo",
            &Sources {
                help: true,
                man: false,
                urls: vec![],
            },
            None,
            true,
        )
        .await
        .unwrap();
        assert!(g.installed);
        assert!(g.version.as_deref().unwrap_or("").contains("cargo"));
        assert!(g.sections[0].text.contains("Usage"));
        assert!(g.sections.len() > 1, "subcommand help gathered");
    }

    #[tokio::test]
    async fn missing_tool_gathers_nothing() {
        let g = gather(
            "definitely-not-a-tool-xyz",
            &Sources {
                help: true,
                man: true,
                urls: vec![],
            },
            None,
            true,
        )
        .await
        .unwrap();
        assert!(!g.installed);
        assert!(g.is_empty());
    }
}
