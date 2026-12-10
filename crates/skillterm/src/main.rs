//! skillterm: make your coding agent fluent in any CLI.
//!
//! Generate Agent Skills (SKILL.md) from `--help`, man pages or docs with the
//! LLM you already have, install skills from the community registry, GitHub or
//! AgentSkillsPro, and turn plain English into shell commands with Ctrl+G.

mod app;
mod auth;
mod commands;
mod config;
mod docs;
mod installed;
mod llm;
mod paths;
mod prompts;
mod skill;
mod ui;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};

/// Exit codes.
pub mod exit {
    /// Success.
    pub const OK: u8 = 0;
    /// General failure.
    pub const ERROR: u8 = 1;
    /// Bad usage.
    pub const USAGE: u8 = 2;
    /// Network or service unavailable.
    pub const NETWORK: u8 = 3;
    /// Login, API key or payment needed.
    pub const AUTH: u8 = 4;
    /// The skill was staged, not installed: writing the agent's skills folder
    /// needs permission outside its sandbox.
    pub const NEEDS_PERMISSION: u8 = 5;
}

/// The command printed its outcome already (e.g. a JSON summary) and only
/// needs to exit with this code.
#[derive(Debug)]
pub struct Reported(pub u8);

impl std::fmt::Display for Reported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "exit {}", self.0)
    }
}

impl std::error::Error for Reported {}

/// An extra line of advice for errors an agent or person can act on.
fn hint(e: &anyhow::Error) -> Option<String> {
    let network = exit_code(e) == exit::NETWORK;
    if network && config::env("CODEX_SANDBOX_NETWORK_DISABLED").is_some() {
        return Some(
            "this Codex sandbox has no network access; rerun with network enabled (or ask the user to approve it)"
                .into(),
        );
    }
    None
}

/// A usage error from our own validation (exit code 2).
#[derive(Debug)]
pub struct UsageError(pub String);

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UsageError {}

#[derive(Parser)]
#[command(
    name = "skillterm",
    version,
    about = "Make your coding agent fluent in any CLI",
    long_about = "Make your coding agent fluent in any CLI.\n\n\
        Generate Agent Skills (SKILL.md) from --help, man pages or docs with the LLM you already have,\n\
        install skills from the community registry, GitHub or AgentSkillsPro, and turn plain English\n\
        into shell commands with Ctrl+G. Run `skillterm` with no arguments for a personalised quickstart.",
    after_help = "AI agents: run `skillterm guide` for a one-page guide, and add --json to any command.\nDocs: https://skillterm.agentskillspro.com/docs/",
    propagate_version = true
)]
struct Cli {
    #[command(flatten)]
    global: Global,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Args)]
struct Global {
    /// Config file [default: ~/.skillterm/config.toml]
    #[arg(
        short = 'c',
        long,
        global = true,
        env = "SKILLTERM_CONFIG",
        value_name = "PATH"
    )]
    config: Option<PathBuf>,

    /// LLM provider: anthropic, openai, gemini, openrouter, groq, ollama, claude-code, codex, gemini-cli, cursor-agent, opencode, custom
    #[arg(long, global = true, value_name = "NAME")]
    provider: Option<String>,

    /// More logging (-v info, -vv debug)
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    verbose: u8,

    /// Only print results and errors
    #[arg(short, long, global = true)]
    quiet: bool,

    /// Disable colored output (also honours NO_COLOR)
    #[arg(long, global = true)]
    no_color: bool,

    /// Machine-readable JSON on stdout, including errors (also SKILLTERM_JSON=1)
    #[arg(long, global = true)]
    json: bool,

    /// Work for this agent: claude, codex, gemini, cursor, opencode, agents [default: detected]
    #[arg(long, global = true, value_enum, value_name = "AGENT")]
    agent: Option<paths::Agent>,
}

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Table,
    Json,
    Plain,
}

#[derive(Subcommand)]
enum Command {
    /// Write a skill for a CLI or product from its --help, man page or docs
    #[command(visible_alias = "gen")]
    Generate(commands::generate::Opts),

    /// Turn plain English into a shell command (bound to Ctrl+G by `init`)
    Assist(commands::assist::Opts),

    /// Find skills in your skills folders and registries
    Search(commands::search::Opts),

    /// Install a skill from a registry, GitHub, a git URL or a local path
    #[command(visible_alias = "add")]
    Install(commands::install::Opts),

    /// List installed skills
    #[command(visible_alias = "ls")]
    List(commands::list::Opts),

    /// Show a skill's details (installed, or from a registry with --registry)
    Show(commands::show::Opts),

    /// Update installed skills from where they came from
    #[command(visible_alias = "upgrade")]
    Update(commands::update::Opts),

    /// Delete an installed skill
    #[command(visible_alias = "rm")]
    Remove(commands::remove::Opts),

    /// Upgrade legacy SKILL.md frontmatter to the Agent Skills spec
    Migrate(commands::migrate::Opts),

    /// Build index.json for a folder of skills (a private team registry)
    Index(commands::index::Opts),

    /// Publish a skill to AgentSkillsPro (optional account)
    Publish(commands::publish::Opts),

    /// Print shell integration: Ctrl+G assist and skill-powered Tab completion
    Init(commands::init::Opts),

    /// Teach your coding agents to use skillterm (installs its skill for them)
    Setup(commands::guide::SetupOpts),

    /// Print a concise guide for AI agents using skillterm
    Guide,

    /// Check your setup: LLM, skills folders, registries, shell
    Doctor(commands::doctor::Opts),

    /// Log in to AgentSkillsPro (optional: paid skills and publishing)
    #[command(subcommand)]
    Auth(commands::auth::Cmd),

    /// View or change settings
    #[command(subcommand)]
    Config(commands::config_cmd::Cmd),

    /// Suggest completions for a command line from installed skills
    Complete(commands::complete::Opts),

    /// Print shell completions for skillterm itself
    Completions(commands::completions::Opts),

    /// Print the CLI structure as JSON (used to build the docs)
    #[command(name = "__cli-json", hide = true)]
    CliJson,
}

fn main() -> ExitCode {
    reset_sigpipe();
    let cli = Cli::parse();
    ui::init(cli.global.no_color, cli.global.quiet);
    let json = cli.global.json
        || config::env("SKILLTERM_JSON")
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    ui::set_json(json);
    paths::set_agent_flag(cli.global.agent);
    init_logging(cli.global.verbose, &cli.command);

    let runtime = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("{} {e}", ui::red("error:"));
            return ExitCode::from(exit::ERROR);
        }
    };
    let quiet_errors = matches!(cli.command, Some(Command::Complete(_)));
    match runtime.block_on(run(cli)) {
        Ok(()) => ExitCode::from(exit::OK),
        Err(e) => {
            let code = exit_code(&e);
            if e.downcast_ref::<Reported>().is_some() {
                // The command already printed its own result.
            } else if ui::json() {
                let mut err = serde_json::json!({
                    "error": { "message": format_error(&e), "exit_code": code }
                });
                if let Some(h) = hint(&e) {
                    err["error"]["hint"] = serde_json::json!(h);
                }
                ui::print_json(&err);
            } else if !quiet_errors {
                eprintln!("{} {}", ui::red("error:"), format_error(&e));
                if let Some(h) = hint(&e) {
                    eprintln!("{} {h}", ui::dim("hint:"));
                }
            }
            ExitCode::from(code)
        }
    }
}

/// Exit quietly when stdout is closed early (`skillterm list | head`) instead of
/// panicking on a broken pipe.
fn reset_sigpipe() {
    #[cfg(unix)]
    // SAFETY: restoring the default SIGPIPE disposition at startup, before any
    // threads exist, is the standard fix for Rust CLIs used in pipelines.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    // Windows has no SIGPIPE: printing to a closed pipe makes println! panic.
    // Treat that as the reader being done and exit quietly; keep every other
    // panic's normal report.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info
            .payload()
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| info.payload().downcast_ref::<&str>().copied())
            .unwrap_or("");
        if msg.contains("failed printing to stdout") {
            std::process::exit(exit::OK as i32);
        }
        default_hook(info);
    }));
}

fn init_logging(verbose: u8, command: &Option<Command>) {
    use tracing_subscriber::EnvFilter;
    let default = match verbose {
        0 => "warn",
        1 => "info",
        _ => "debug",
    };
    // Shell integration must stay silent unless asked.
    let default =
        if matches!(command, Some(Command::Assist(_) | Command::Complete(_))) && verbose == 0 {
            "error"
        } else {
            default
        };
    // Shell integration ignores RUST_LOG unless -v is given: its stdout/stderr
    // feed straight into the user's prompt.
    let quiet_integration =
        matches!(command, Some(Command::Assist(_) | Command::Complete(_))) && verbose == 0;
    let filter = if quiet_integration {
        EnvFilter::new("error")
    } else {
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default))
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_writer(std::io::stderr)
        .without_time()
        .init();
}

async fn run(cli: Cli) -> anyhow::Result<()> {
    let mut app = app::App::new(cli.global.config, cli.global.provider)?;
    match cli.command {
        None => commands::quickstart::run(&app).await,
        Some(Command::Generate(o)) => commands::generate::run(&mut app, o).await,
        Some(Command::Assist(o)) => commands::assist::run(&app, o).await,
        Some(Command::Search(o)) => commands::search::run(&app, o).await,
        Some(Command::Install(o)) => commands::install::run(&mut app, o).await,
        Some(Command::List(o)) => commands::list::run(&app, o).await,
        Some(Command::Show(o)) => commands::show::run(&app, o).await,
        Some(Command::Update(o)) => commands::update::run(&mut app, o).await,
        Some(Command::Remove(o)) => commands::remove::run(&app, o),
        Some(Command::Migrate(o)) => commands::migrate::run(&app, o),
        Some(Command::Index(o)) => commands::index::run(o),
        Some(Command::Publish(o)) => commands::publish::run(&app, o).await,
        Some(Command::Init(o)) => commands::init::run(o),
        Some(Command::Setup(o)) => commands::guide::setup(&mut app, o),
        Some(Command::Guide) => commands::guide::guide(),
        Some(Command::Doctor(o)) => commands::doctor::run(&app, o).await,
        Some(Command::Auth(c)) => commands::auth::run(&app, c).await,
        Some(Command::Config(c)) => commands::config_cmd::run(&mut app, c),
        Some(Command::Complete(o)) => commands::complete::run(&app, o),
        Some(Command::Completions(o)) => commands::completions::run::<Cli>(o),
        Some(Command::CliJson) => commands::completions::cli_json::<Cli>(),
    }
}

/// Render an error chain as "outer: inner" without repeating identical text.
fn format_error(e: &anyhow::Error) -> String {
    let mut parts: Vec<String> = Vec::new();
    for cause in e.chain() {
        let s = cause.to_string();
        if !parts.iter().any(|p| p.contains(&s)) {
            parts.push(s);
        }
    }
    parts.join(": ")
}

fn exit_code(e: &anyhow::Error) -> u8 {
    for cause in e.chain() {
        if let Some(Reported(code)) = cause.downcast_ref::<Reported>() {
            return *code;
        }
        if cause.downcast_ref::<UsageError>().is_some() {
            return exit::USAGE;
        }
        if let Some(a) = cause.downcast_ref::<skillterm_agent::AgentError>() {
            if a.is_network() {
                return exit::NETWORK;
            }
            if a.is_auth() || matches!(a, skillterm_agent::AgentError::NotConfigured(_)) {
                return exit::AUTH;
            }
        }
        if let Some(r) = cause.downcast_ref::<skillterm_registry::RegistryError>() {
            if matches!(
                r,
                skillterm_registry::RegistryError::InvalidSource(_)
                    | skillterm_registry::RegistryError::InvalidName(_)
            ) {
                return exit::USAGE;
            }
            if r.is_network() {
                return exit::NETWORK;
            }
            if r.is_auth() {
                return exit::AUTH;
            }
        }
    }
    exit::ERROR
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn exit_codes() {
        let e = anyhow::Error::new(skillterm_registry::RegistryError::PaymentRequired {
            slug: "x".into(),
            url: "u".into(),
        });
        assert_eq!(exit_code(&e), exit::AUTH);
        let e = anyhow::Error::new(UsageError("bad".into())).context("while doing");
        assert_eq!(exit_code(&e), exit::USAGE);
        assert_eq!(exit_code(&anyhow::anyhow!("x")), exit::ERROR);
    }
}
