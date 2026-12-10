//! `skillterm auth`: optional AgentSkillsPro login via the device flow.

use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use clap::Subcommand;
use skillterm_registry::pro::{DevicePoll, ProClient};

use crate::app::App;
use crate::auth::{self, Credentials};
use crate::{installed, paths, ui};

#[derive(Subcommand)]
pub enum Cmd {
    /// Log in from this terminal (opens a browser page with a short code)
    Login {
        /// Don't try to open a browser
        #[arg(long)]
        no_browser: bool,
    },
    /// Forget the stored login
    Logout,
    /// Show whether you are logged in
    Status,
}

pub async fn run(app: &App, cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::Login { no_browser } => login(app, no_browser).await,
        Cmd::Logout => {
            if auth::clear()? {
                println!("{} Logged out.", ui::green("✓"));
            } else {
                println!("You weren't logged in.");
            }
            Ok(())
        }
        Cmd::Status => {
            if ui::json() {
                let env_token = crate::config::env("SKILLTERM_TOKEN").is_some();
                let creds = auth::load();
                ui::print_json(&serde_json::json!({
                    "logged_in": env_token || creds.is_some(),
                    "source": if env_token { Some("SKILLTERM_TOKEN") } else if creds.is_some() { Some("credentials file") } else { None },
                    "api_url": creds.as_ref().map(|c| c.api_url.clone()),
                    "workspace_id": creds.as_ref().and_then(|c| c.workspace_id.clone()),
                    "required_for": ["paid skills", "publish"],
                }));
                return Ok(());
            }
            if crate::config::env("SKILLTERM_TOKEN").is_some() {
                println!(
                    "{} Using SKILLTERM_TOKEN from the environment.",
                    ui::green("✓")
                );
            } else if let Some(c) = auth::load() {
                println!(
                    "{} Logged in to {}{} since {}",
                    ui::green("✓"),
                    c.api_url,
                    c.workspace_id
                        .map(|w| format!(" (workspace {w})"))
                        .unwrap_or_default(),
                    c.created_at
                );
            } else {
                println!(
                    "Not logged in. Everything except paid skills and publishing works without an account."
                );
                println!("Log in with: {}", ui::cmd("skillterm auth login"));
            }
            Ok(())
        }
    }
}

async fn login(app: &App, no_browser: bool) -> Result<()> {
    let api = app.cfg.pro_url();
    let client = ProClient::new(&api, None);
    let start = client.device_start().await?;
    println!(
        "To log in, open {} and enter this code:",
        ui::bold(&start.verification_uri)
    );
    println!();
    println!("    {}", ui::bold(&start.user_code));
    println!();
    if !no_browser && ui::interactive() {
        open_browser(&start.verification_uri);
    }
    let spinner = ui::Spinner::start("Waiting for you to approve in the browser");
    let deadline = Instant::now() + Duration::from_secs(start.expires_in.max(30));
    let mut interval = Duration::from_secs(start.interval.max(1));
    let outcome = loop {
        tokio::time::sleep(interval).await;
        if Instant::now() > deadline {
            break Err(anyhow::anyhow!(
                "the login code expired; run `skillterm auth login` again"
            ));
        }
        match client.device_poll(&start.device_code).await {
            Ok(DevicePoll::Pending) => {}
            Ok(DevicePoll::SlowDown(s)) => {
                interval = Duration::from_secs(s.max(interval.as_secs() + 1))
            }
            Ok(DevicePoll::Granted {
                token,
                workspace_id,
            }) => break Ok((token, workspace_id)),
            Ok(DevicePoll::Denied) => break Err(anyhow::anyhow!("the login was declined")),
            Ok(DevicePoll::Expired) => {
                break Err(anyhow::anyhow!(
                    "the login code expired; run `skillterm auth login` again"
                ));
            }
            Err(e) if e.is_network() => {
                tracing::debug!(error = %e, "poll failed; retrying");
            }
            Err(e) => break Err(e.into()),
        }
    };
    spinner.stop();
    let (token, workspace_id) = outcome?;
    if token.is_empty() {
        bail!("the server returned an empty token");
    }
    let path = auth::save(&Credentials {
        token,
        workspace_id,
        api_url: api,
        created_at: installed::now_rfc3339(),
    })?;
    println!(
        "{} Logged in. Token saved to {}",
        ui::green("✓"),
        paths::display(&path)
    );
    Ok(())
}

fn open_browser(url: &str) {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program)
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}
