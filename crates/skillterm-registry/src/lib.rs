//! Find, fetch and verify Agent Skills.
//!
//! Sources, all of which end in the same safe, verified staging directory:
//!
//! - [`index`]: a static `index.json` (by default the community registry on
//!   GitHub). Free, anonymous, works with any static host or a local folder.
//! - [`pro`]: the AgentSkillsPro API: verified and paid skills, optional login.
//! - [`github`]: `gh:owner/repo[/path][@ref]` and github.com URLs.
//! - Git URLs (needs `git`) and local directories or archives.
//!
//! [`source::Source`] parses what the user typed; [`bundle`] extracts archives
//! with path-traversal, link and size protection; [`verify`] checks Ed25519
//! signatures from AgentSkillsPro.

pub mod bundle;
mod error;
pub mod github;
pub mod http;
pub mod index;
pub mod pro;
pub mod source;
pub mod verify;

pub use error::RegistryError;

/// A skill fetched and unpacked into a temporary directory, ready to install.
#[derive(Debug)]
pub struct Staged {
    /// Keeps the temporary directory alive until the skill is installed.
    pub tempdir: tempfile::TempDir,
    /// The directory containing `SKILL.md`.
    pub root: std::path::PathBuf,
    /// Where it came from, for update checks and display.
    pub origin: Origin,
}

/// Provenance recorded next to an installed skill.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Origin {
    /// `index`, `pro`, `github`, `git` or `local`.
    pub kind: String,
    /// Registry name, repository, URL or path.
    pub location: String,
    /// Name or slug within the source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Version, when the source has versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Git ref or commit, when relevant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// SHA-256 of what was verified (bundle or file manifest).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// True when an Ed25519 signature was checked.
    #[serde(default)]
    pub signed: bool,
}

/// Validate a skill name or registry slug before it is used in a path or URL.
///
/// Allows lowercase letters, digits, `-`, `_` and `.`, must start with a letter
/// or digit, at most 100 characters, and never `..`.
pub fn validate_slug(slug: &str) -> Result<(), RegistryError> {
    let ok = !slug.is_empty()
        && slug.len() <= 100
        && slug
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
        && !slug.contains("..");
    if ok {
        Ok(())
    } else {
        Err(RegistryError::InvalidName(slug.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        for ok in ["jq", "stripe-refunds", "k8s.debug", "a_b", "0x"] {
            assert!(validate_slug(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "../x",
            "A",
            "-x",
            "a/b",
            "a..b",
            "a b",
            &"x".repeat(101),
        ] {
            assert!(validate_slug(bad).is_err(), "{bad}");
        }
    }
}
