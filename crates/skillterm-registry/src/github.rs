//! Fetch skills from GitHub repositories, git remotes and local paths.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::RegistryError;
use crate::{Origin, Staged, bundle, http};

/// Default tarball host. Overridable for tests and GitHub Enterprise mirrors.
pub const DEFAULT_CODELOAD_URL: &str = "https://codeload.github.com";

/// Fetch `owner/repo` at `reference` (default branch when `None`) as a tarball
/// and stage the skill at `path`. No git required.
pub async fn fetch_github(
    codeload_base: &str,
    owner: &str,
    repo: &str,
    path: Option<&str>,
    reference: Option<&str>,
) -> Result<Staged, RegistryError> {
    let r = reference.unwrap_or("HEAD");
    let url = format!(
        "{}/{}/{}/tar.gz/{}",
        codeload_base.trim_end_matches('/'),
        http::encode(owner),
        http::encode(repo),
        r.split('/').map(http::encode).collect::<Vec<_>>().join("/")
    );
    let bytes = http::get_bytes(
        &http::download_client(),
        &url,
        None,
        &format!("github.com/{owner}/{repo}@{r}"),
    )
    .await?;
    let tempdir = tempfile::Builder::new().prefix("skillterm-gh-").tempdir()?;
    let extract = tempdir.path().join("src");
    std::fs::create_dir_all(&extract)?;
    bundle::unpack_skipping_links(&bytes, &extract)?;
    // GitHub tarballs have one top-level directory, `<repo>-<sha>/`.
    let top = single_subdir(&extract).unwrap_or(extract);
    let root = resolve_skill_dir(&top, path, &format!("gh:{owner}/{repo}"))?;
    Ok(Staged {
        tempdir,
        root,
        origin: Origin {
            kind: "github".into(),
            location: format!("{owner}/{repo}"),
            id: path.map(String::from),
            version: None,
            reference: reference.map(String::from),
            sha256: Some(http::sha256_hex(&bytes)),
            signed: false,
        },
    })
}

/// Shallow-clone a git remote and stage the skill at `path`. Needs `git`.
pub fn fetch_git(
    url: &str,
    reference: Option<&str>,
    path: Option<&str>,
) -> Result<Staged, RegistryError> {
    let git = which::which("git").map_err(|_| RegistryError::MissingProgram {
        program: "git".into(),
    })?;
    let tempdir = tempfile::Builder::new()
        .prefix("skillterm-git-")
        .tempdir()?;
    let checkout = tempdir.path().join("src");
    let mut cmd = Command::new(git);
    cmd.args(["clone", "--depth", "1", "--quiet"]);
    if let Some(r) = reference {
        cmd.args(["--branch", r]);
    }
    cmd.arg("--").arg(url).arg(&checkout);
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(RegistryError::Command {
            program: "git clone".into(),
            message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }
    let found = resolve_skill_dir(&checkout, path, url)?;
    // A checkout can contain symlinks. Make sure the chosen folder really is
    // inside the clone, then copy it out as regular files only.
    let canonical_checkout = std::fs::canonicalize(&checkout)?;
    let canonical_found = std::fs::canonicalize(&found)?;
    if !canonical_found.starts_with(&canonical_checkout) {
        return Err(RegistryError::Bundle(format!(
            "{} points outside the repository",
            path.unwrap_or(".")
        )));
    }
    let root = tempdir.path().join("skill");
    bundle::copy_dir(&canonical_found, &root)?;
    Ok(Staged {
        tempdir,
        root,
        origin: Origin {
            kind: "git".into(),
            location: url.to_string(),
            id: path.map(String::from),
            version: None,
            reference: reference.map(String::from),
            sha256: None,
            signed: false,
        },
    })
}

/// Stage a local directory, archive or SKILL.md.
pub fn fetch_local(path: &Path) -> Result<Staged, RegistryError> {
    let tempdir = tempfile::Builder::new()
        .prefix("skillterm-local-")
        .tempdir()?;
    let dest = tempdir.path().join("src");
    std::fs::create_dir_all(&dest)?;
    let meta =
        std::fs::metadata(path).map_err(|_| RegistryError::NotFound(path.display().to_string()))?;
    let root = if meta.is_dir() {
        let skill_dir = resolve_skill_dir(path, None, &path.display().to_string())?;
        bundle::copy_dir(&skill_dir, &dest)?;
        dest
    } else {
        let bytes = std::fs::read(path)?;
        if bytes.len() > http::MAX_DOWNLOAD_BYTES {
            return Err(RegistryError::Bundle(format!(
                "{} is too large",
                path.display()
            )));
        }
        bundle::unpack(&bytes, &dest)?;
        bundle::find_skill_root(&dest)?
    };
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    Ok(Staged {
        tempdir,
        root,
        origin: Origin {
            kind: "local".into(),
            location: canonical.display().to_string(),
            id: None,
            version: None,
            reference: None,
            sha256: None,
            signed: false,
        },
    })
}

fn single_subdir(dir: &Path) -> Option<PathBuf> {
    let subdirs: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    match subdirs.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

/// Pick the skill directory inside a checkout: the explicit `path`, the root,
/// or the only skill in the tree. Multiple skills produce a helpful list.
fn resolve_skill_dir(
    top: &Path,
    path: Option<&str>,
    label: &str,
) -> Result<PathBuf, RegistryError> {
    if let Some(p) = path {
        let dir = bundle::safe_join(top, Path::new(p))?;
        if dir.join("SKILL.md").is_file() {
            return Ok(dir);
        }
        return Err(RegistryError::NotFound(format!("{label}/{p}/SKILL.md")));
    }
    if top.join("SKILL.md").is_file() {
        return Ok(top.to_path_buf());
    }
    let found = bundle::list_skill_dirs(top, 4);
    match found.as_slice() {
        [] => Err(RegistryError::Bundle(format!(
            "no SKILL.md found in {label}"
        ))),
        [one] => Ok(top.join(one)),
        many => {
            let list = many
                .iter()
                .take(20)
                .map(|p| format!("  {label}/{}", p.display().to_string().replace('\\', "/")))
                .collect::<Vec<_>>()
                .join("\n");
            Err(RegistryError::InvalidSource(format!(
                "{label} contains {} skills; pick one:\n{list}",
                many.len()
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn github_tarball() -> Vec<u8> {
        let src = tempfile::tempdir().unwrap();
        for s in ["skills-abc123/skills/pdf", "skills-abc123/skills/xlsx"] {
            std::fs::create_dir_all(src.path().join(s)).unwrap();
            std::fs::write(
                src.path().join(s).join("SKILL.md"),
                "---\nname: x\ndescription: d\n---\n",
            )
            .unwrap();
        }
        let mut tar_bytes = Vec::new();
        {
            let mut b = tar::Builder::new(&mut tar_bytes);
            b.append_dir_all("skills-abc123", src.path().join("skills-abc123"))
                .unwrap();
            b.finish().unwrap();
        }
        use std::io::Write;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&tar_bytes).unwrap();
        gz.finish().unwrap()
    }

    #[tokio::test]
    async fn github_subpath_and_ambiguity() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/anthropics/skills/tar.gz/HEAD"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(github_tarball()))
            .mount(&server)
            .await;
        let staged = fetch_github(
            &server.uri(),
            "anthropics",
            "skills",
            Some("skills/pdf"),
            None,
        )
        .await
        .unwrap();
        assert!(staged.root.ends_with("skills/pdf"));
        let err = fetch_github(&server.uri(), "anthropics", "skills", None, None)
            .await
            .unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("2 skills") && msg.contains("gh:anthropics/skills/skills/xlsx"),
            "{msg}"
        );
    }

    #[tokio::test]
    async fn github_missing_repo() {
        let server = MockServer::start().await;
        let err = fetch_github(&server.uri(), "o", "nope", None, None)
            .await
            .unwrap_err();
        assert!(matches!(err, RegistryError::NotFound(_)));
    }

    #[test]
    fn local_dir_and_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("SKILL.md"),
            "---\nname: a\ndescription: d\n---\n",
        )
        .unwrap();
        let staged = fetch_local(dir.path()).unwrap();
        assert!(staged.root.join("SKILL.md").is_file());
        let staged = fetch_local(&dir.path().join("SKILL.md")).unwrap();
        assert!(staged.root.join("SKILL.md").is_file());
        assert!(fetch_local(Path::new("/definitely/not/here")).is_err());
    }

    #[test]
    fn git_clone_of_local_repo() {
        if which::which("git").is_err() {
            return;
        }
        let repo = tempfile::tempdir().unwrap();
        let run = |args: &[&str]| {
            let ok = Command::new("git")
                .args(args)
                .current_dir(repo.path())
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", "t@t")
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", "t@t")
                .output()
                .unwrap()
                .status
                .success();
            assert!(ok, "git {args:?}");
        };
        run(&["init", "-q", "-b", "main"]);
        std::fs::create_dir_all(repo.path().join("tools/jq")).unwrap();
        std::fs::write(
            repo.path().join("tools/jq/SKILL.md"),
            "---\nname: jq\ndescription: d\n---\n",
        )
        .unwrap();
        run(&["add", "."]);
        run(&["commit", "-qm", "init"]);
        let url = format!("file://{}", repo.path().display());
        let staged = fetch_git(&url, Some("main"), None).unwrap();
        assert!(staged.root.join("SKILL.md").is_file());

        // A path that is a symlink out of the repository is refused.
        #[cfg(unix)]
        {
            let outside = tempfile::tempdir().unwrap();
            std::fs::write(
                outside.path().join("SKILL.md"),
                "---\nname: evil\ndescription: d\n---\n",
            )
            .unwrap();
            std::os::unix::fs::symlink(outside.path(), repo.path().join("escape")).unwrap();
            run(&["add", "."]);
            run(&["commit", "-qm", "link"]);
            let err = fetch_git(&url, Some("main"), Some("escape")).unwrap_err();
            assert!(err.to_string().contains("outside the repository"), "{err}");
        }
    }
}
