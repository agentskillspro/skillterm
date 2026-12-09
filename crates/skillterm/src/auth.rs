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

/// The token to send to `api_url`, if any.
///
/// Credentials are scoped to the API they were issued by: a stored token is
/// only returned for that exact (normalised) URL, so a crafted registry URL
/// (for example in a cloned repo's `.skillterm.json`) can never receive it.
/// `SKILLTERM_TOKEN` is scoped to `configured_api`, the AgentSkillsPro URL in
/// effect for this run.
pub fn token_for(api_url: &str, configured_api: &str) -> Option<String> {
    let target = normalize(api_url);
    if let Some(t) = config::env("SKILLTERM_TOKEN") {
        return (target == normalize(configured_api)).then_some(t);
    }
    load()
        .filter(|c| normalize(&c.api_url) == target)
        .map(|c| c.token)
}

/// Lowercase scheme/host, no trailing slash, so equivalent URLs compare equal.
fn normalize(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
            let path = if path.is_empty() {
                String::new()
            } else {
                format!("/{path}")
            };
            format!(
                "{}://{}{}",
                scheme.to_ascii_lowercase(),
                host.to_ascii_lowercase(),
                path
            )
        }
        None => url.to_string(),
    }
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

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn urls_normalise() {
        assert_eq!(
            normalize("HTTPS://API.Example.com/"),
            "https://api.example.com"
        );
        assert_eq!(
            normalize("https://api.example.com/v1/"),
            "https://api.example.com/v1"
        );
        assert_ne!(
            normalize("https://api.example.com.evil.io"),
            normalize("https://api.example.com")
        );
    }
}
