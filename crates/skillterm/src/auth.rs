//! Optional AgentSkillsPro login token storage.
//!
//! Nothing requires a login. The token only unlocks paid skills you own and
//! publishing. `SKILLTERM_TOKEN` (for CI) takes precedence over the file.

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::config;

/// Stored credentials.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Credentials {
    /// Bearer token.
    pub token: String,
    /// Workspace id, when the server reported one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    /// API the token is for.
    pub api_url: String,
    /// When the login happened.
    pub created_at: String,
}

/// Path of the credentials file.
pub fn path() -> Result<PathBuf> {
    Ok(config::home_dir()?.join("credentials.toml"))
}

/// Load stored credentials.
pub fn load() -> Option<Credentials> {
    let text = std::fs::read_to_string(path().ok()?).ok()?;
    toml::from_str(&text).ok()
}

/// The token to send, if any.
pub fn token() -> Option<String> {
    config::env("SKILLTERM_TOKEN").or_else(|| load().map(|c| c.token))
}

/// Save credentials with owner-only permissions.
pub fn save(c: &Credentials) -> Result<PathBuf> {
    let p = path()?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let body = toml::to_string_pretty(c)?;
    write_private(&p, body.as_bytes()).with_context(|| format!("writing {}", p.display()))?;
    Ok(p)
}

/// Delete stored credentials. Returns whether a file was removed.
pub fn clear() -> Result<bool> {
    let p = path()?;
    match std::fs::remove_file(&p) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

#[cfg(unix)]
fn write_private(p: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(p)?;
    f.write_all(bytes)
}

#[cfg(not(unix))]
fn write_private(p: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(p, bytes)
}
