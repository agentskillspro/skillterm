//! Parse what the user passes to `skillterm install`.
//!
//! | Input | Source |
//! |---|---|
//! | `jq`, `jq@1.2.0` | configured registries, in order |
//! | `community:jq`, `pro:stripe-refunds@1.0.0` | one named registry |
//! | `gh:owner/repo`, `gh:owner/repo/path/to/skill@v1` | GitHub |
//! | `https://github.com/owner/repo/tree/main/skills/x` | GitHub |
//! | `https://host/repo.git`, `git@host:repo.git#ref:path` | any git remote (needs `git`) |
//! | `./my-skill`, `~/skills/x`, `skill.tar.gz`, `SKILL.md` | local path |

use std::path::{Path, PathBuf};

use crate::error::RegistryError;

/// Where to get a skill from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A registry name lookup. `registry` of `None` searches all, in order.
    Registry {
        /// Registry to use, if pinned with `name:`.
        registry: Option<String>,
        /// Skill name or slug.
        name: String,
        /// Pinned version.
        version: Option<String>,
    },
    /// A GitHub repository.
    GitHub {
        /// Owner.
        owner: String,
        /// Repository.
        repo: String,
        /// Path within the repository.
        path: Option<String>,
        /// Branch, tag or commit.
        reference: Option<String>,
    },
    /// Any git remote.
    Git {
        /// Clone URL.
        url: String,
        /// Branch, tag or commit.
        reference: Option<String>,
        /// Path within the repository.
        path: Option<String>,
    },
    /// A local directory, archive or SKILL.md.
    Local(PathBuf),
}

impl Source {
    /// Parse user input. `known_registries` are the names accepted before `:`.
    pub fn parse(input: &str, known_registries: &[&str]) -> Result<Source, RegistryError> {
        let input = input.trim();
        if input.is_empty() {
            return Err(RegistryError::InvalidSource("nothing to install".into()));
        }

        if let Some(rest) = input
            .strip_prefix("gh:")
            .or_else(|| input.strip_prefix("github:"))
        {
            return parse_gh_shorthand(rest, input);
        }
        if let Some(rest) = input
            .strip_prefix("https://github.com/")
            .or_else(|| input.strip_prefix("http://github.com/"))
            .filter(|r| !r.ends_with(".git") && !r.contains(".git#"))
        {
            return parse_github_url(rest, input);
        }
        if input.starts_with("git@")
            || input.starts_with("ssh://")
            || input.starts_with("git://")
            || input.starts_with("git+")
            || input.contains(".git#")
            || input.ends_with(".git")
        {
            let input = input.strip_prefix("git+").unwrap_or(input);
            let (url, frag) = match input.split_once('#') {
                Some((u, f)) => (u.to_string(), Some(f)),
                None => (input.to_string(), None),
            };
            let (reference, path) = match frag {
                Some(f) => match f.split_once(':') {
                    Some((r, p)) => (non_empty(r), non_empty(p)),
                    None => (non_empty(f), None),
                },
                None => (None, None),
            };
            return Ok(Source::Git {
                url,
                reference,
                path,
            });
        }
        if input.starts_with("http://") || input.starts_with("https://") {
            return Err(RegistryError::InvalidSource(format!(
                "don't know how to install from '{input}'. Use a GitHub URL, a .git URL, or download the archive and pass its path"
            )));
        }

        if looks_like_path(input) {
            return Ok(Source::Local(expand_home(input)));
        }

        let (registry, rest) = match input.split_once(':') {
            Some((r, rest)) if known_registries.contains(&r) => (Some(r.to_string()), rest),
            Some((r, _)) => {
                return Err(RegistryError::InvalidSource(format!(
                    "unknown registry '{r}'. Configured registries: {}",
                    known_registries.join(", ")
                )));
            }
            None => (None, input),
        };
        let (name, version) = match rest.split_once('@') {
            Some((n, v)) => (n.to_string(), non_empty(v)),
            None => (rest.to_string(), None),
        };
        crate::validate_slug(&name)?;
        Ok(Source::Registry {
            registry,
            name,
            version,
        })
    }
}

fn non_empty(s: &str) -> Option<String> {
    let s = s.trim().trim_matches('/');
    (!s.is_empty()).then(|| s.to_string())
}

fn looks_like_path(s: &str) -> bool {
    s.starts_with('.')
        || s.starts_with('/')
        || s.starts_with('~')
        || s.contains('/')
        || s.contains('\\')
        || s.ends_with(".md")
        || s.ends_with(".tar.gz")
        || s.ends_with(".tgz")
        || s.ends_with(".tar.zst")
        || s.ends_with(".tar")
        || Path::new(s).exists()
}

fn expand_home(s: &str) -> PathBuf {
    if let Some(rest) = s.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(s)
}

fn invalid_github(input: &str) -> RegistryError {
    RegistryError::InvalidSource(format!(
        "'{input}' is not a GitHub source. Use gh:owner/repo[/path][@ref]"
    ))
}

fn parse_gh_shorthand(rest: &str, input: &str) -> Result<Source, RegistryError> {
    let (spec, reference) = match rest.rsplit_once('@') {
        Some((s, r)) => (s, non_empty(r)),
        None => (rest, None),
    };
    let mut parts = spec.trim_matches('/').splitn(3, '/');
    let owner = parts
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| invalid_github(input))?;
    let repo = parts
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| invalid_github(input))?;
    Ok(Source::GitHub {
        owner: owner.to_string(),
        repo: repo.to_string(),
        path: parts.next().and_then(non_empty),
        reference,
    })
}

fn parse_github_url(rest: &str, input: &str) -> Result<Source, RegistryError> {
    let segs: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
    if segs.len() < 2 || segs[0].is_empty() || segs[1].is_empty() {
        return Err(invalid_github(input));
    }
    let (owner, repo) = (segs[0].to_string(), segs[1].to_string());
    let (reference, path) = if segs.len() >= 4 && (segs[2] == "tree" || segs[2] == "blob") {
        let mut path = segs[4..].join("/");
        if let Some(p) = path.strip_suffix("SKILL.md") {
            path = p.trim_end_matches('/').to_string();
        }
        (non_empty(segs[3]), non_empty(&path))
    } else {
        (None, None)
    };
    Ok(Source::GitHub {
        owner,
        repo,
        path,
        reference,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const REG: &[&str] = &["community", "pro"];

    fn p(s: &str) -> Source {
        Source::parse(s, REG).unwrap()
    }

    #[test]
    fn registry_names() {
        assert_eq!(
            p("jq"),
            Source::Registry {
                registry: None,
                name: "jq".into(),
                version: None
            }
        );
        assert_eq!(
            p("pro:stripe-refunds@1.0.0"),
            Source::Registry {
                registry: Some("pro".into()),
                name: "stripe-refunds".into(),
                version: Some("1.0.0".into())
            }
        );
        assert!(
            Source::parse("nope:jq", REG)
                .unwrap_err()
                .to_string()
                .contains("community, pro")
        );
        assert!(Source::parse("Bad Name", REG).is_err());
    }

    #[test]
    fn github_forms() {
        assert_eq!(
            p("gh:anthropics/skills/skills/pdf@main"),
            Source::GitHub {
                owner: "anthropics".into(),
                repo: "skills".into(),
                path: Some("skills/pdf".into()),
                reference: Some("main".into())
            }
        );
        assert_eq!(
            p("https://github.com/o/r/tree/v2/skills/x"),
            Source::GitHub {
                owner: "o".into(),
                repo: "r".into(),
                path: Some("skills/x".into()),
                reference: Some("v2".into())
            }
        );
        assert_eq!(
            p("https://github.com/o/r/blob/main/a/SKILL.md"),
            Source::GitHub {
                owner: "o".into(),
                repo: "r".into(),
                path: Some("a".into()),
                reference: Some("main".into())
            }
        );
        assert_eq!(
            p("https://github.com/o/r"),
            Source::GitHub {
                owner: "o".into(),
                repo: "r".into(),
                path: None,
                reference: None
            }
        );
        assert!(Source::parse("gh:onlyowner", REG).is_err());
    }

    #[test]
    fn git_forms() {
        assert_eq!(
            p("git@gitlab.com:team/skills.git#v1:tools/jq"),
            Source::Git {
                url: "git@gitlab.com:team/skills.git".into(),
                reference: Some("v1".into()),
                path: Some("tools/jq".into())
            }
        );
        assert_eq!(
            p("https://github.com/o/r.git"),
            Source::Git {
                url: "https://github.com/o/r.git".into(),
                reference: None,
                path: None
            }
        );
    }

    #[test]
    fn local_forms() {
        assert_eq!(p("./my-skill"), Source::Local("./my-skill".into()));
        assert_eq!(p("bundle.tar.gz"), Source::Local("bundle.tar.gz".into()));
        assert!(matches!(p("~/x"), Source::Local(_)));
        assert!(Source::parse("https://example.com/x.zip", REG).is_err());
    }
}
