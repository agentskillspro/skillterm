//! Installing staged skills into a skills directory, and their provenance.
//!
//! Each installed skill gets a `.skillterm.json` recording where it came from
//! and a hash of every file, which powers `update`, `list --outdated` and
//! local-edit detection. Every install path goes through [`install`], which
//! validates the skill, refuses symlinks, and moves files into place with a
//! rename so an agent never sees half a skill. If a replacement can't complete,
//! the previous version is kept and its location reported.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use skillterm_registry::Origin;

use crate::paths;
use crate::skill::{Skill, parse_frontmatter};

/// Provenance file name inside each skill directory.
pub const ORIGIN_FILE: &str = ".skillterm.json";

/// What is stored in `.skillterm.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Record {
    /// Where the skill came from.
    #[serde(flatten)]
    pub origin: Origin,
    /// When it was installed (RFC 3339, UTC).
    pub installed_at: String,
    /// skillterm version that installed it.
    pub installed_by: String,
    /// SHA-256 of every installed file (relative path → hex), to detect edits.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub files: std::collections::BTreeMap<String, String>,
}

/// Read a skill's provenance, if any.
pub fn read_record(skill_dir: &Path) -> Option<Record> {
    serde_json::from_slice(&std::fs::read(skill_dir.join(ORIGIN_FILE)).ok()?).ok()
}

/// Check that a staged directory is a usable skill. Returns problems that
/// block installation.
pub fn check_staged(root: &Path) -> Result<Skill> {
    let md = root.join("SKILL.md");
    let meta = std::fs::symlink_metadata(&md).context("the skill has no SKILL.md")?;
    if !meta.file_type().is_file() {
        bail!("SKILL.md must be a regular file, not a symlink or directory");
    }
    let text = std::fs::read_to_string(&md).context("reading SKILL.md")?;
    let meta = parse_frontmatter(&text).context("SKILL.md has invalid frontmatter")?;
    if meta.name.trim().is_empty() {
        bail!("SKILL.md frontmatter has no name");
    }
    Skill::load(root)
}

/// The directory name a staged skill installs as: `name` if given, otherwise
/// the frontmatter name (slugified).
pub fn install_name(skill: &Skill, name: Option<&str>) -> String {
    match name {
        Some(n) => n.to_string(),
        None => paths::slugify(&skill.metadata.name),
    }
}

/// Validate `staged_root` and move it into `target_dir/name`, replacing an
/// existing install only when `force`. Writes the provenance record (with a
/// file manifest when `origin` is given). Returns the final path.
pub fn install(
    staged_root: &Path,
    target_dir: &Path,
    name: &str,
    origin: Option<&Origin>,
    force: bool,
) -> Result<PathBuf> {
    // Validation is part of installing, not a caller convention: updates and
    // fresh installs get the same checks.
    check_staged(staged_root)?;
    let dest = paths::skill_dir(target_dir, name)?;
    std::fs::create_dir_all(target_dir)
        .with_context(|| format!("creating {}", paths::display(target_dir)))?;
    if dest.exists() && !force {
        bail!(
            "'{name}' is already installed at {}. Use --force to replace it, or `skillterm update {name}`",
            paths::display(&dest)
        );
    }

    // Stage next to the destination so the final rename stays on one filesystem.
    let tmp = tempfile::Builder::new()
        .prefix(&format!(".{name}.installing-"))
        .tempdir_in(target_dir)
        .context("creating a staging directory")?;
    let incoming = tmp.path().join("skill");
    copy_tree(staged_root, &incoming)?;
    if let Some(o) = origin {
        let record = Record {
            origin: o.clone(),
            installed_at: now_rfc3339(),
            installed_by: format!("skillterm {}", env!("CARGO_PKG_VERSION")),
            files: manifest(&incoming)?,
        };
        std::fs::write(
            incoming.join(ORIGIN_FILE),
            serde_json::to_vec_pretty(&record)?,
        )?;
    }

    let backup = tmp.path().join("previous");
    if dest.exists() {
        std::fs::rename(&dest, &backup)
            .with_context(|| format!("moving aside {}", paths::display(&dest)))?;
    }
    if let Err(e) = std::fs::rename(&incoming, &dest) {
        if backup.exists() && std::fs::rename(&backup, &dest).is_err() {
            // Neither the new nor the old version is in place: keep the
            // staging directory (it holds the previous version) and say where.
            let kept = tmp.keep();
            bail!(
                "installing into {} failed ({e}) and the previous version could not be restored; it is preserved at {}",
                paths::display(&dest),
                paths::display(&kept.join("previous"))
            );
        }
        return Err(e).with_context(|| format!("installing into {}", paths::display(&dest)));
    }
    Ok(dest)
}

/// Files whose contents differ from what was installed (edited, added or
/// deleted), relative to the skill folder. Empty when there is no manifest.
pub fn local_changes(skill_dir: &Path) -> Vec<String> {
    let Some(record) = read_record(skill_dir) else {
        return Vec::new();
    };
    if record.files.is_empty() {
        return Vec::new();
    }
    let Ok(now) = manifest(skill_dir) else {
        return vec!["(unreadable)".into()];
    };
    let mut changed: Vec<String> = now
        .iter()
        .filter(|(p, h)| record.files.get(*p) != Some(*h))
        .map(|(p, _)| p.clone())
        .collect();
    changed.extend(
        record
            .files
            .keys()
            .filter(|p| !now.contains_key(*p))
            .map(|p| format!("{p} (deleted)")),
    );
    changed.sort();
    changed
}

/// SHA-256 of every regular file under `dir` except the provenance file.
fn manifest(dir: &Path) -> Result<std::collections::BTreeMap<String, String>> {
    use sha2::{Digest, Sha256};
    let mut out = std::collections::BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d)? {
            let entry = entry?;
            let ft = entry.file_type()?;
            let path = entry.path();
            if ft.is_dir() {
                stack.push(path);
            } else if ft.is_file() {
                let rel = path
                    .strip_prefix(dir)
                    .expect("walk stays under dir")
                    .to_string_lossy()
                    .replace('\\', "/");
                if rel != ORIGIN_FILE {
                    out.insert(rel, hex::encode(Sha256::digest(std::fs::read(&path)?)));
                }
            }
        }
    }
    Ok(out)
}

/// Copy a staged skill, refusing symlinks (they could point outside the skill)
/// and keeping executable bits so bundled scripts still run.
fn copy_tree(src: &Path, dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        let to = dest.join(entry.file_name());
        if ft.is_symlink() {
            bail!(
                "refusing to install a symlink: {}",
                entry
                    .path()
                    .strip_prefix(src)
                    .unwrap_or(&entry.path())
                    .display()
            );
        } else if ft.is_dir() {
            copy_tree(&entry.path(), &to)?;
        } else if ft.is_file() {
            std::fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

/// Current UTC time as RFC 3339 without pulling in a date crate.
pub fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    let rem = secs % 86_400;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Today's date (UTC) as YYYY-MM-DD.
pub fn today() -> String {
    now_rfc3339()[..10].to_string()
}

// Howard Hinnant's days-to-civil algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn staged() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("SKILL.md"),
            "---\nname: demo\ndescription: d\n---\n# Demo\n",
        )
        .unwrap();
        std::fs::create_dir(d.path().join("references")).unwrap();
        std::fs::write(d.path().join("references/a.md"), "a").unwrap();
        d
    }

    fn origin() -> Origin {
        Origin {
            kind: "local".into(),
            location: "/x".into(),
            id: None,
            version: Some("1.0.0".into()),
            reference: None,
            sha256: None,
            signed: false,
        }
    }

    #[test]
    fn installs_atomically_and_refuses_overwrite() {
        let src = staged();
        let target = tempfile::tempdir().unwrap();
        let dest = install(src.path(), target.path(), "demo", Some(&origin()), false).unwrap();
        assert!(dest.join("references/a.md").is_file());
        assert_eq!(
            read_record(&dest).unwrap().origin.version.as_deref(),
            Some("1.0.0")
        );
        assert!(install(src.path(), target.path(), "demo", None, false).is_err());
        std::fs::write(
            src.path().join("SKILL.md"),
            "---\nname: demo\ndescription: v2\n---\n",
        )
        .unwrap();
        install(src.path(), target.path(), "demo", None, true).unwrap();
        assert!(
            std::fs::read_to_string(dest.join("SKILL.md"))
                .unwrap()
                .contains("v2")
        );
        // No staging leftovers.
        let leftovers: Vec<_> = std::fs::read_dir(target.path()).unwrap().collect();
        assert_eq!(leftovers.len(), 1);
    }

    #[test]
    fn detects_local_edits() {
        let src = staged();
        let target = tempfile::tempdir().unwrap();
        let dest = install(src.path(), target.path(), "demo", Some(&origin()), false).unwrap();
        assert!(local_changes(&dest).is_empty());
        std::fs::write(
            dest.join("SKILL.md"),
            "---\nname: demo\ndescription: mine\n---\n",
        )
        .unwrap();
        std::fs::write(dest.join("notes.md"), "added").unwrap();
        std::fs::remove_file(dest.join("references/a.md")).unwrap();
        assert_eq!(
            local_changes(&dest),
            vec!["SKILL.md", "notes.md", "references/a.md (deleted)"]
        );
    }

    #[test]
    fn invalid_or_symlinked_skills_never_replace_an_install() {
        let src = staged();
        let target = tempfile::tempdir().unwrap();
        let dest = install(src.path(), target.path(), "demo", None, false).unwrap();
        let bad = tempfile::tempdir().unwrap();
        std::fs::write(bad.path().join("SKILL.md"), "no frontmatter").unwrap();
        assert!(install(bad.path(), target.path(), "demo", None, true).is_err());
        assert!(
            std::fs::read_to_string(dest.join("SKILL.md"))
                .unwrap()
                .contains("name: demo")
        );
        #[cfg(unix)]
        {
            let linked = tempfile::tempdir().unwrap();
            std::os::unix::fs::symlink(src.path().join("SKILL.md"), linked.path().join("SKILL.md"))
                .unwrap();
            let err = install(linked.path(), target.path(), "demo", None, true).unwrap_err();
            assert!(err.to_string().contains("regular file"), "{err}");
            let nested = staged();
            std::os::unix::fs::symlink("/etc/passwd", nested.path().join("references/passwd"))
                .unwrap();
            let err = install(nested.path(), target.path(), "demo", None, true).unwrap_err();
            assert!(err.to_string().contains("symlink"), "{err}");
        }
    }

    #[test]
    fn rejects_bad_names_and_frontmatter() {
        let src = staged();
        let target = tempfile::tempdir().unwrap();
        assert!(install(src.path(), target.path(), "../x", None, false).is_err());
        std::fs::write(src.path().join("SKILL.md"), "no frontmatter").unwrap();
        assert!(check_staged(src.path()).is_err());
    }

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(20_797), (2026, 12, 10));
        assert_eq!(today().len(), 10);
    }
}
