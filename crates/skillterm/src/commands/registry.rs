//! Registry commands - search, show, and install skills from ClaudeSkillPro.
//!
//! These commands talk to the ClaudeSkillPro (CSP) registry via
//! [`skillterm_registry::RegistryClient`]. The registry base URL defaults to
//! `https://api.claudeskillspro.com` and can be overridden with the
//! `SKILLTERM_REGISTRY_URL` environment variable.

use anyhow::{Context, Result};
use std::io::Read;
use std::path::PathBuf;

use skillterm_registry::{DownloadInfo, RegistryClient, RegistryError, SkillRow, format_search_table};

/// Default local skills directory: `~/.skillterm/skills`.
fn default_skills_dir(explicit: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(dir) = explicit {
        return Ok(dir);
    }
    let home = dirs::home_dir().context("Could not determine home directory")?;
    Ok(home.join(".skillterm").join("skills"))
}

/// `skillterm search <query>` — search the ClaudeSkillPro marketplace.
pub async fn search(query: String, vertical: Option<String>, json: bool) -> Result<()> {
    let client = RegistryClient::from_env();
    let rows = client
        .search(&query, vertical.as_deref())
        .await
        .with_context(|| format!("searching ClaudeSkillPro registry ({})", client.base_url()))?;

    if json {
        println!("{}", serde_json::to_string_pretty(&rows_as_json(&rows))?);
    } else {
        println!();
        print!("{}", format_search_table(&rows));
        println!();
        if !rows.is_empty() {
            println!(
                "{} result(s) from ClaudeSkillPro. Install with: skillterm install <slug>",
                rows.len()
            );
        }
    }
    Ok(())
}

/// `skillterm show <slug>` — fetch skill details and evals from the registry.
pub async fn show(slug: String, json: bool) -> Result<()> {
    let client = RegistryClient::from_env();
    let row = client.get(&slug).await.map_err(map_registry_err)?;

    // Evals are optional; a failure here should not abort the command.
    let evals = client.evals(&slug).await.ok();

    if json {
        let mut value = rows_as_json(std::slice::from_ref(&row))
            .into_iter()
            .next()
            .unwrap_or(serde_json::Value::Null);
        if let (Some(obj), Some(evals)) = (value.as_object_mut(), &evals) {
            obj.insert("evals".to_string(), evals.clone());
        }
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }

    println!();
    println!("Name:        {}", row.name);
    println!("Slug:        {}", row.slug);
    println!("Description: {}", row.description);
    println!("Vertical:    {}", row.vertical);
    println!("Category:    {}", row.category);
    println!("Version:     {}", row.version);
    println!("Price:       {}", row.price_display());
    println!(
        "Verified:    {}",
        if row.verified { "✓ CSP Verified" } else { "no" }
    );
    println!("Quality:     {} / 100 (pruf)", row.quality);
    match row.eval_score {
        Some(score) => println!("Eval score:  {} / 100", score),
        None => println!("Eval score:  n/a"),
    }
    if row.private {
        println!("Access:      private (self-hosted / entitlement required)");
    }
    if !row.is_free() {
        println!("Purchase:    {}", row.marketplace_url());
    }

    if let Some(evals) = evals {
        println!();
        println!("Eval report:");
        println!("{}", serde_json::to_string_pretty(&evals)?);
    }

    println!();
    println!("Install with: skillterm install {}", row.slug);
    Ok(())
}

/// `skillterm install <slug>` — resolve, download, and install a skill locally.
pub async fn install(slug: String, skills_dir: Option<PathBuf>) -> Result<()> {
    let client = RegistryClient::from_env();
    let skills_dir = default_skills_dir(skills_dir)?;

    println!("Resolving '{}' from ClaudeSkillPro...", slug);
    let info: DownloadInfo = match client.download_url(&slug).await {
        Ok(info) => info,
        Err(RegistryError::PaymentRequired { slug, url }) => {
            println!();
            println!("'{slug}' is a paid skill.");
            println!("Purchase it to unlock installation: {url}");
            return Ok(());
        }
        Err(e) => return Err(map_registry_err(e)),
    };

    println!("Downloading bundle...");
    let bytes = client
        .fetch_bundle(&info.url)
        .await
        .with_context(|| format!("fetching skill bundle from {}", info.url))?;

    let dest = skills_dir.join(&slug);
    let installed = install_bundle(&bytes, &dest)
        .with_context(|| format!("installing '{}' into {}", slug, dest.display()))?;

    println!();
    println!("Installed '{}' -> {}", slug, dest.display());
    if let Some(version) = info.version {
        println!("Version: {}", version);
    }
    println!("Files written: {}", installed);
    Ok(())
}

/// Install a downloaded bundle into `dest`.
///
/// Supports the three realistic bundle shapes:
/// - gzip-compressed tarball (magic bytes `1f 8b`) → extracted into `dest`;
/// - a bare `SKILL.md` (text starting with `---`) → written as `dest/SKILL.md`;
/// - anything else → written verbatim as `dest/bundle.bin` (best effort).
///
/// Returns the number of files written.
fn install_bundle(bytes: &[u8], dest: &std::path::Path) -> Result<usize> {
    std::fs::create_dir_all(dest)?;

    // gzip magic → tar.gz archive
    if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let decoder = flate2::read::GzDecoder::new(bytes);
        let mut archive = tar::Archive::new(decoder);
        let mut count = 0usize;
        for entry in archive.entries()? {
            let mut entry = entry?;
            let path = entry.path()?.into_owned();
            let out_path = safe_join(dest, &path)?;
            if entry.header().entry_type().is_dir() {
                std::fs::create_dir_all(&out_path)?;
                continue;
            }
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            std::fs::write(&out_path, &buf)?;
            count += 1;
        }
        return Ok(count);
    }

    // Bare SKILL.md text
    let looks_like_markdown = bytes
        .iter()
        .take(8)
        .copied()
        .collect::<Vec<_>>()
        .starts_with(b"---");
    if looks_like_markdown {
        let out = dest.join("SKILL.md");
        std::fs::write(&out, bytes)?;
        return Ok(1);
    }

    // Fallback: save raw bytes.
    let out = dest.join("bundle.bin");
    std::fs::write(&out, bytes)?;
    Ok(1)
}

/// Join an archive-relative path onto `base`, rejecting path traversal.
fn safe_join(base: &std::path::Path, rel: &std::path::Path) -> Result<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in rel.components() {
        match comp {
            std::path::Component::Normal(c) => out.push(c),
            std::path::Component::CurDir => {}
            _ => anyhow::bail!("refusing unsafe path in bundle: {}", rel.display()),
        }
    }
    Ok(out)
}

/// Serialize skill rows to JSON values (SkillRow does not derive Serialize in
/// the registry crate, so we build a stable JSON shape here).
fn rows_as_json(rows: &[SkillRow]) -> Vec<serde_json::Value> {
    rows.iter()
        .map(|r| {
            serde_json::json!({
                "slug": r.slug,
                "name": r.name,
                "description": r.description,
                "vertical": r.vertical,
                "category": r.category,
                "price_cents": r.price_cents,
                "price": r.price_display(),
                "version": r.version,
                "verified": r.verified,
                "quality": r.quality,
                "private": r.private,
                "eval_score": r.eval_score,
            })
        })
        .collect()
}

fn map_registry_err(e: RegistryError) -> anyhow::Error {
    anyhow::anyhow!(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_bare_skill_markdown() {
        let tmp = std::env::temp_dir().join(format!("skillterm-test-{}", std::process::id()));
        let dest = tmp.join("md-skill");
        let content = b"---\nname: demo\ndescription: d\n---\n# Demo\n";
        let n = install_bundle(content, &dest).unwrap();
        assert_eq!(n, 1);
        assert!(dest.join("SKILL.md").exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn safe_join_rejects_traversal() {
        let base = std::path::Path::new("/tmp/skills");
        assert!(safe_join(base, std::path::Path::new("../escape")).is_err());
        assert!(safe_join(base, std::path::Path::new("a/b/c.md")).is_ok());
    }

    #[test]
    fn rows_as_json_has_price_field() {
        let row: SkillRow = serde_json::from_str(
            r#"{"slug":"s","name":"n","description":"d","vertical":"v","category":"c","price_cents":0,"version":"1.0.0","verified":true,"quality":90,"private":false}"#,
        )
        .unwrap();
        let json = rows_as_json(std::slice::from_ref(&row));
        assert_eq!(json[0]["price"], "Free");
        assert_eq!(json[0]["verified"], true);
    }
}
