//! Terminal output helpers: color, spinners and prompts.
//!
//! Color is on only when stdout is a terminal, `NO_COLOR` is unset and
//! `--no-color` was not passed. Progress goes to stderr so stdout stays clean
//! for pipes and `--json`.

use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static COLOR: AtomicBool = AtomicBool::new(false);
static QUIET: AtomicBool = AtomicBool::new(false);
static JSON: AtomicBool = AtomicBool::new(false);

/// Turn on machine-readable output (`--json` or `SKILLTERM_JSON=1`).
pub fn set_json(on: bool) {
    JSON.store(on, Ordering::Relaxed);
}

/// True when results should be printed as JSON.
pub fn json() -> bool {
    JSON.load(Ordering::Relaxed)
}

/// Print `value` as pretty JSON on stdout.
pub fn print_json(value: &serde_json::Value) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).unwrap_or_default()
    );
}

/// Initialise output settings once at startup.
pub fn init(no_color: bool, quiet: bool) {
    let color = !no_color
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var("TERM").map(|t| t != "dumb").unwrap_or(true)
        && std::io::stdout().is_terminal();
    COLOR.store(color, Ordering::Relaxed);
    QUIET.store(quiet, Ordering::Relaxed);
}

/// True when `--quiet` was passed.
pub fn quiet() -> bool {
    QUIET.load(Ordering::Relaxed)
}

fn paint(code: &str, s: &str) -> String {
    if COLOR.load(Ordering::Relaxed) {
        format!("\x1b[{code}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

/// Bold text.
pub fn bold(s: &str) -> String {
    paint("1", s)
}
/// Dimmed text.
pub fn dim(s: &str) -> String {
    paint("2", s)
}
/// Green text.
pub fn green(s: &str) -> String {
    paint("32", s)
}
/// Yellow text.
pub fn yellow(s: &str) -> String {
    paint("33", s)
}
/// Red text.
pub fn red(s: &str) -> String {
    paint("31", s)
}
/// Cyan text (commands the user can copy).
pub fn cmd(s: &str) -> String {
    paint("36", s)
}

/// Dimmed label padded to `width` visible characters (pad before coloring,
/// or escape codes break alignment).
pub fn label(s: &str, width: usize) -> String {
    dim(&format!("{s:<width$}"))
}

/// A copyable command padded to `width` visible characters.
pub fn cmd_padded(s: &str, width: usize) -> String {
    cmd(&format!("{s:<width$}"))
}

/// A check mark or cross.
pub fn mark(ok: bool) -> String {
    if ok { green("✓") } else { dim("✗") }
}

/// Print a status line to stderr unless quiet.
pub fn note(msg: impl AsRef<str>) {
    if !quiet() {
        eprintln!("{}", msg.as_ref());
    }
}

/// Print a warning to stderr (even when quiet).
pub fn warn(msg: impl AsRef<str>) {
    eprintln!("{} {}", yellow("warning:"), msg.as_ref());
}

/// A spinner on stderr; invisible when stderr is not a terminal or quiet.
pub struct Spinner(Option<indicatif::ProgressBar>);

impl Spinner {
    /// Start a spinner with `msg`.
    pub fn start(msg: impl Into<String>) -> Self {
        if quiet() {
            return Self(None);
        }
        if !std::io::stderr().is_terminal() {
            // Agents and logs get one plain progress line per step, so a long
            // step (generate takes minutes) never looks like a hang.
            eprintln!("{}…", msg.into());
            return Self(None);
        }
        let pb = indicatif::ProgressBar::new_spinner();
        pb.set_style(
            indicatif::ProgressStyle::with_template("{spinner} {msg} {elapsed:.dim}")
                .expect("static template")
                .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ "),
        );
        pb.set_message(msg.into());
        pb.enable_steady_tick(Duration::from_millis(90));
        Self(Some(pb))
    }

    /// Update the message.
    pub fn set(&self, msg: impl Into<String>) {
        match &self.0 {
            Some(pb) => pb.set_message(msg.into()),
            None if !quiet() => eprintln!("{}…", msg.into()),
            None => {}
        }
    }

    /// Stop and clear the spinner.
    pub fn stop(self) {
        if let Some(pb) = self.0 {
            pb.finish_and_clear();
        }
    }
}

/// True when we may ask the user questions.
pub fn interactive() -> bool {
    std::io::stdin().is_terminal()
        && std::io::stderr().is_terminal()
        && std::env::var_os("CI").is_none()
}

/// Ask a yes/no question on stderr. Non-interactive sessions get `default`.
pub fn confirm(question: &str, default: bool) -> bool {
    if !interactive() {
        return default;
    }
    let hint = if default { "[Y/n]" } else { "[y/N]" };
    eprint!("{question} {hint} ");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return default;
    }
    match line.trim().to_ascii_lowercase().as_str() {
        "" => default,
        "y" | "yes" => true,
        _ => false,
    }
}

/// Ask the user to pick one of `options` (1-based on screen). Returns the index.
pub fn choose(question: &str, options: &[String], default: usize) -> usize {
    if !interactive() {
        return default;
    }
    eprintln!("{question}");
    for (i, o) in options.iter().enumerate() {
        eprintln!("  {}) {o}", i + 1);
    }
    eprint!("Choose [1-{}] (default {}): ", options.len(), default + 1);
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return default;
    }
    line.trim()
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=options.len()).contains(n))
        .map(|n| n - 1)
        .unwrap_or(default)
}

/// Truncate to `max` characters with an ellipsis.
pub fn truncate(s: &str, max: usize) -> String {
    let s = s.replace('\n', " ");
    if s.chars().count() <= max {
        s
    } else {
        let head: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", head.trim_end())
    }
}

/// Display width of `s`, ignoring ANSI color codes.
pub fn visible_len(s: &str) -> usize {
    let mut n = 0;
    let mut in_escape = false;
    for c in s.chars() {
        match (in_escape, c) {
            (false, '\x1b') => in_escape = true,
            (true, c) if c.is_ascii_alphabetic() => in_escape = false,
            (true, _) => {}
            (false, _) => n += 1,
        }
    }
    n
}

/// Render rows as an aligned table. The last column is not padded.
pub fn table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let cols = headers.len();
    let mut widths: Vec<usize> = headers.iter().map(|h| visible_len(h)).collect();
    for r in rows {
        for (i, c) in r.iter().enumerate().take(cols) {
            widths[i] = widths[i].max(visible_len(c));
        }
    }
    let mut out = String::new();
    let line = |cells: Vec<String>, out: &mut String, header: bool| {
        let mut parts = Vec::new();
        for (i, c) in cells.iter().enumerate() {
            let pad = if i + 1 == cols {
                0
            } else {
                widths[i] - visible_len(c)
            };
            let cell = if header { dim(c) } else { c.clone() };
            parts.push(format!("{cell}{}", " ".repeat(pad)));
        }
        out.push_str(parts.join("  ").trim_end());
        out.push('\n');
    };
    line(
        headers.iter().map(|s| s.to_string()).collect(),
        &mut out,
        true,
    );
    for r in rows {
        line(r.clone(), &mut out, false);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncation_is_char_safe() {
        assert_eq!(truncate("héllo wörld", 6), "héllo…");
        assert_eq!(truncate("short", 10), "short");
    }

    #[test]
    fn visible_len_ignores_ansi() {
        assert_eq!(visible_len("\x1b[1mjq\x1b[0m"), 2);
        assert_eq!(visible_len("plain"), 5);
    }

    #[test]
    fn table_aligns() {
        let t = table(&["A", "BB"], &[vec!["xxx".into(), "y".into()]]);
        assert_eq!(t, "A    BB\nxxx  y\n");
    }
}
