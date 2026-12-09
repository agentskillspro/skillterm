//! Safe unpacking and packing of skill bundles.
//!
//! Accepts `.tar.zst` (AgentSkillsPro), `.tar.gz` (GitHub tarballs), plain
//! `.tar`, or a bare `SKILL.md`. Rejects absolute paths, `..`, symlinks, hard
//! links and device files, and caps total size and entry count, because the
//! result lands in a directory your agent reads instructions from.

use std::io::Read;
use std::path::{Component, Path, PathBuf};

use crate::error::RegistryError;

/// Most bytes unpacked from one bundle.
pub const MAX_UNPACKED_BYTES: u64 = 50 * 1024 * 1024;
/// Most entries in one bundle.
pub const MAX_ENTRIES: usize = 2_000;

/// Detected archive format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Zstandard-compressed tar.
    TarZst,
    /// Gzip-compressed tar.
    TarGz,
    /// Uncompressed tar.
    Tar,
    /// A single markdown file with YAML frontmatter.
    SkillMd,
}

/// Sniff the format from magic bytes.
pub fn detect_format(bytes: &[u8]) -> Option<Format> {
    if bytes.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
        Some(Format::TarZst)
    } else if bytes.starts_with(&[0x1f, 0x8b]) {
        Some(Format::TarGz)
    } else if bytes.len() > 262 && &bytes[257..262] == b"ustar" {
        Some(Format::Tar)
    } else if String::from_utf8_lossy(&bytes[..bytes.len().min(16)])
        .trim_start_matches('\u{feff}')
        .trim_start()
        .starts_with("---")
    {
        Some(Format::SkillMd)
    } else {
        None
    }
}

/// Unpack `bytes` into `dest` (which must exist). Returns the number of files.
pub fn unpack(bytes: &[u8], dest: &Path) -> Result<usize, RegistryError> {
    unpack_with(bytes, dest, false)
}

/// Like [`unpack`], but symlinks and hard links are skipped instead of
/// rejected (never created). For whole-repository tarballs, where a link
/// elsewhere in the repo shouldn't block installing an unrelated skill.
pub fn unpack_skipping_links(bytes: &[u8], dest: &Path) -> Result<usize, RegistryError> {
    unpack_with(bytes, dest, true)
}

fn unpack_with(bytes: &[u8], dest: &Path, skip_links: bool) -> Result<usize, RegistryError> {
    match detect_format(bytes) {
        Some(Format::TarZst) => {
            let decoder = zstd::stream::read::Decoder::new(bytes)
                .map_err(|e| RegistryError::Bundle(format!("bad zstd stream: {e}")))?;
            unpack_tar(decoder, dest, skip_links)
        }
        Some(Format::TarGz) => unpack_tar(flate2::read::GzDecoder::new(bytes), dest, skip_links),
        Some(Format::Tar) => unpack_tar(bytes, dest, skip_links),
        Some(Format::SkillMd) => {
            std::fs::write(dest.join("SKILL.md"), bytes)?;
            Ok(1)
        }
        None => Err(RegistryError::Bundle(
            "not a .tar.zst, .tar.gz, .tar or SKILL.md file".into(),
        )),
    }
}

fn unpack_tar<R: Read>(reader: R, dest: &Path, skip_links: bool) -> Result<usize, RegistryError> {
    let mut archive = tar::Archive::new(reader);
    let mut files = 0usize;
    let mut entries_seen = 0usize;
    let mut total: u64 = 0;
    let entries = archive
        .entries()
        .map_err(|e| RegistryError::Bundle(format!("unreadable archive: {e}")))?;
    for entry in entries {
        let mut entry =
            entry.map_err(|e| RegistryError::Bundle(format!("unreadable archive: {e}")))?;
        entries_seen += 1;
        if entries_seen > MAX_ENTRIES {
            return Err(RegistryError::Bundle(format!(
                "more than {MAX_ENTRIES} entries"
            )));
        }
        let rel = entry
            .path()
            .map_err(|e| RegistryError::Bundle(format!("bad path: {e}")))?
            .into_owned();
        let kind = entry.header().entry_type();
        if kind.is_pax_global_extensions()
            || kind.is_pax_local_extensions()
            || kind.is_gnu_longname()
        {
            continue;
        }
        let out = safe_join(dest, &rel)?;
        if kind.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if skip_links && (kind.is_symlink() || kind.is_hard_link()) {
            continue;
        }
        if !kind.is_file() {
            return Err(RegistryError::Bundle(format!(
                "refusing {} entry '{}' (only regular files are allowed)",
                entry_kind_name(kind),
                rel.display()
            )));
        }
        total += entry.header().size().unwrap_or(0);
        if total > MAX_UNPACKED_BYTES {
            return Err(RegistryError::Bundle(format!(
                "unpacks to more than {} MB",
                MAX_UNPACKED_BYTES / 1024 / 1024
            )));
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let executable = entry.header().mode().is_ok_and(|m| m & 0o111 != 0);
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf)?;
        std::fs::write(&out, &buf)?;
        // Keep scripts runnable, but never carry over setuid/setgid/sticky or
        // world-writable bits from the archive.
        #[cfg(unix)]
        if executable {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755))?;
        }
        #[cfg(not(unix))]
        let _ = executable;
        files += 1;
    }
    Ok(files)
}

fn entry_kind_name(kind: tar::EntryType) -> &'static str {
    if kind.is_symlink() {
        "symlink"
    } else if kind.is_hard_link() {
        "hard link"
    } else {
        "special"
    }
}

/// Join an archive-relative path onto `base`, rejecting anything that could
/// escape it.
pub fn safe_join(base: &Path, rel: &Path) -> Result<PathBuf, RegistryError> {
    let mut out = base.to_path_buf();
    for comp in rel.components() {
        match comp {
            Component::Normal(c) => out.push(c),
            Component::CurDir => {}
            _ => {
                return Err(RegistryError::Bundle(format!(
                    "refusing unsafe path '{}'",
                    rel.display()
                )));
            }
        }
    }
    Ok(out)
}

/// Find the skill root inside an unpacked tree: `dir` itself if it holds
/// `SKILL.md`, or its single top-level subdirectory that does.
pub fn find_skill_root(dir: &Path) -> Result<PathBuf, RegistryError> {
    if dir.join("SKILL.md").is_file() {
        return Ok(dir.to_path_buf());
    }
    let subdirs: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    if let [only] = subdirs.as_slice()
        && only.join("SKILL.md").is_file()
    {
        return Ok(only.clone());
    }
    Err(RegistryError::Bundle("no SKILL.md at the top level".into()))
}

/// Every directory under `dir` (depth-limited) that contains a `SKILL.md`,
/// relative to `dir`. Used to explain multi-skill repositories.
pub fn list_skill_dirs(dir: &Path, max_depth: usize) -> Vec<PathBuf> {
    fn walk(base: &Path, dir: &Path, depth: usize, max: usize, out: &mut Vec<PathBuf>) {
        if dir.join("SKILL.md").is_file() {
            out.push(dir.strip_prefix(base).unwrap_or(dir).to_path_buf());
            return;
        }
        if depth >= max {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        let mut children: Vec<PathBuf> = rd
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && !p
                        .file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
            })
            .collect();
        children.sort();
        for c in children {
            walk(base, &c, depth + 1, max, out);
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, 0, max_depth, &mut out);
    out
}

/// Copy a local skill directory, skipping symlinks, VCS metadata and anything
/// over the size limits. Returns the number of files copied.
pub fn copy_dir(src: &Path, dest: &Path) -> Result<usize, RegistryError> {
    let mut files = 0usize;
    let mut total = 0u64;
    copy_inner(src, dest, &mut files, &mut total)?;
    Ok(files)
}

fn copy_inner(
    src: &Path,
    dest: &Path,
    files: &mut usize,
    total: &mut u64,
) -> Result<(), RegistryError> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == ".git" || name == ".skillterm.json" {
            continue;
        }
        let ft = entry.file_type()?;
        let to = dest.join(&name);
        if ft.is_symlink() {
            continue;
        } else if ft.is_dir() {
            copy_inner(&entry.path(), &to, files, total)?;
        } else if ft.is_file() {
            *files += 1;
            *total += entry.metadata()?.len();
            if *files > MAX_ENTRIES || *total > MAX_UNPACKED_BYTES {
                return Err(RegistryError::Bundle(format!(
                    "{} is too large to be a skill (over {MAX_ENTRIES} files or {} MB)",
                    src.display(),
                    MAX_UNPACKED_BYTES / 1024 / 1024
                )));
            }
            std::fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

/// Pack a skill directory as `.tar.zst` with `SKILL.md` at the root, the format
/// AgentSkillsPro accepts. Files are added in sorted order so output is stable.
pub fn pack_tar_zst(dir: &Path) -> Result<Vec<u8>, RegistryError> {
    if !dir.join("SKILL.md").is_file() {
        return Err(RegistryError::Bundle(format!(
            "{} has no SKILL.md",
            dir.display()
        )));
    }
    let mut paths = Vec::new();
    collect_files(dir, dir, &mut paths)?;
    paths.sort();
    let mut tar_bytes = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_bytes);
        builder.mode(tar::HeaderMode::Deterministic);
        for rel in &paths {
            builder.append_path_with_name(dir.join(rel), rel)?;
        }
        builder.finish()?;
    }
    zstd::stream::encode_all(&tar_bytes[..], 19).map_err(RegistryError::Io)
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), RegistryError> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let ft = entry.file_type()?;
        if ft.is_dir() {
            collect_files(base, &entry.path(), out)?;
        } else if ft.is_file() {
            out.push(
                entry
                    .path()
                    .strip_prefix(base)
                    .expect("walk stays under base")
                    .to_path_buf(),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tar_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut b = tar::Builder::new(&mut out);
            for (path, data) in entries {
                let mut h = tar::Header::new_gnu();
                h.set_size(data.len() as u64);
                h.set_mode(0o644);
                h.set_entry_type(tar::EntryType::Regular);
                // Write the raw name so traversal paths reach the extractor.
                let name = h.as_old_mut().name.as_mut();
                name[..path.len()].copy_from_slice(path.as_bytes());
                h.set_cksum();
                b.append(&h, *data).unwrap();
            }
            b.finish().unwrap();
        }
        out
    }

    #[test]
    fn unpacks_tar_zst_and_gz() {
        let raw = tar_with(&[
            ("SKILL.md", b"---\nname: a\n---\n"),
            ("references/x.md", b"x"),
        ]);
        for bytes in [
            zstd::stream::encode_all(&raw[..], 3).unwrap(),
            {
                use std::io::Write;
                let mut e =
                    flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(&raw).unwrap();
                e.finish().unwrap()
            },
            raw.clone(),
        ] {
            let dir = tempfile::tempdir().unwrap();
            assert_eq!(unpack(&bytes, dir.path()).unwrap(), 2);
            assert!(dir.path().join("references/x.md").is_file());
            assert_eq!(find_skill_root(dir.path()).unwrap(), dir.path());
        }
    }

    #[cfg(unix)]
    #[test]
    fn keeps_executable_bits_only() {
        use std::os::unix::fs::PermissionsExt;
        let mut out = Vec::new();
        {
            let mut b = tar::Builder::new(&mut out);
            for (name, mode) in [("SKILL.md", 0o644), ("scripts/run.sh", 0o4777)] {
                let mut h = tar::Header::new_gnu();
                h.set_size(2);
                h.set_mode(mode);
                h.set_entry_type(tar::EntryType::Regular);
                h.set_path(name).unwrap();
                h.set_cksum();
                b.append(&h, &b"x\n"[..]).unwrap();
            }
            b.finish().unwrap();
        }
        let dir = tempfile::tempdir().unwrap();
        unpack(&out, dir.path()).unwrap();
        let mode = |p: &str| {
            std::fs::metadata(dir.path().join(p))
                .unwrap()
                .permissions()
                .mode()
                & 0o7777
        };
        assert_eq!(
            mode("scripts/run.sh"),
            0o755,
            "executable, but no setuid or world-write"
        );
        assert_eq!(mode("SKILL.md") & 0o111, 0);
    }

    #[test]
    fn rejects_traversal() {
        let raw = tar_with(&[("../evil.md", b"x")]);
        let dir = tempfile::tempdir().unwrap();
        let err = unpack(&raw, dir.path()).unwrap_err();
        assert!(err.to_string().contains("unsafe path"), "{err}");
    }

    #[test]
    fn rejects_symlinks() {
        let mut out = Vec::new();
        {
            let mut b = tar::Builder::new(&mut out);
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_size(0);
            b.append_link(&mut h, "SKILL.md", "/etc/passwd").unwrap();
            b.finish().unwrap();
        }
        let dir = tempfile::tempdir().unwrap();
        let err = unpack(&out, dir.path()).unwrap_err();
        assert!(err.to_string().contains("symlink"), "{err}");
    }

    #[test]
    fn bare_skill_md_and_unknown() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(unpack(b"---\nname: x\n---\nbody", dir.path()).unwrap(), 1);
        assert!(unpack(b"PK\x03\x04zip", dir.path()).is_err());
    }

    #[test]
    fn finds_single_nested_root() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("repo-abc/skill")).unwrap();
        std::fs::write(dir.path().join("repo-abc/SKILL.md"), "---\n").unwrap();
        assert_eq!(
            find_skill_root(dir.path()).unwrap(),
            dir.path().join("repo-abc")
        );
    }

    #[test]
    fn lists_multi_skill_repos() {
        let dir = tempfile::tempdir().unwrap();
        for s in ["skills/a", "skills/b", ".hidden/c"] {
            std::fs::create_dir_all(dir.path().join(s)).unwrap();
            std::fs::write(dir.path().join(s).join("SKILL.md"), "---\n").unwrap();
        }
        let found = list_skill_dirs(dir.path(), 3);
        assert_eq!(
            found,
            vec![PathBuf::from("skills/a"), PathBuf::from("skills/b")]
        );
    }

    #[test]
    fn pack_roundtrip() {
        let src = tempfile::tempdir().unwrap();
        std::fs::write(src.path().join("SKILL.md"), "---\nname: a\n---\n").unwrap();
        std::fs::create_dir(src.path().join("references")).unwrap();
        std::fs::write(src.path().join("references/r.md"), "r").unwrap();
        std::fs::write(src.path().join(".skillterm.json"), "{}").unwrap();
        let bytes = pack_tar_zst(src.path()).unwrap();
        assert_eq!(detect_format(&bytes), Some(Format::TarZst));
        assert_eq!(bytes, pack_tar_zst(src.path()).unwrap(), "deterministic");
        let dest = tempfile::tempdir().unwrap();
        assert_eq!(unpack(&bytes, dest.path()).unwrap(), 2);
        assert!(!dest.path().join(".skillterm.json").exists());
    }
}
