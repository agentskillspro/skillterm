//! `skillterm update` and the update check behind `list --outdated`.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use skillterm_registry::source::Source;

use crate::app::{App, Registry};
use crate::installed::{self, Record};
use crate::skill::Skill;
use crate::{paths, ui};

#[derive(Args)]
pub struct Opts {
    /// Skill to update (omit with --all to update everything)
    #[arg(required_unless_present = "all")]
    pub name: Option<String>,

    /// Update every skill that has a newer version
    #[arg(long, conflicts_with = "name")]
    pub all: bool,

    /// Show what would change without installing
    #[arg(long)]
    pub dry_run: bool,

    /// Replace skills even if you edited them locally (your edits are lost)
    #[arg(long)]
    pub force: bool,

    /// Skills folder [default: your agent's skills folder]
    #[arg(long, value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,
}

/// Update status of one installed skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Up to date.
    Current,
    /// The installed version is newer than the source's.
    Ahead(String),
    /// A newer version exists.
    Outdated(String),
    /// Source has no versions (git, GitHub): update re-fetches.
    Unversioned,
    /// Made locally (generated or from a path): nothing to check.
    Local,
    /// The source no longer lists it.
    Missing,
    /// The check failed.
    Unknown(String),
}

impl Status {
    pub fn label(&self) -> String {
        match self {
            Status::Current => "up to date".into(),
            Status::Ahead(v) => format!("newer than the registry's {v}"),
            Status::Outdated(v) => format!("{v} available"),
            Status::Unversioned => "unversioned".into(),
            Status::Local => "local".into(),
            Status::Missing => "no longer listed".into(),
            Status::Unknown(e) => format!("unknown ({e})"),
        }
    }
}

/// One installed skill with provenance.
pub struct Tracked {
    pub skill: Skill,
    pub record: Option<Record>,
}

/// Installed skills in `dirs` with their provenance.
pub fn tracked(dirs: &[PathBuf]) -> Vec<Tracked> {
    let mut out: Vec<Tracked> = Vec::new();
    for d in dirs {
        for skill in Skill::load_all(d).unwrap_or_default() {
            if out.iter().any(|t| t.skill.dir_name() == skill.dir_name()) {
                continue;
            }
            let record = installed::read_record(&skill.path);
            out.push(Tracked { skill, record });
        }
    }
    out
}

/// Check every tracked skill against its source.
pub async fn check(app: &App, items: &[Tracked]) -> Vec<Status> {
    let registries = app.registries().unwrap_or_default();
    let mut index_cache: HashMap<String, Result<skillterm_registry::index::Index, String>> =
        HashMap::new();
    let mut statuses = vec![Status::Local; items.len()];

    // AgentSkillsPro: one batch request per API.
    let mut pro_batches: HashMap<String, Vec<(usize, String, String)>> = HashMap::new();

    for (i, t) in items.iter().enumerate() {
        let Some(r) = &t.record else { continue };
        let o = &r.origin;
        statuses[i] = match o.kind.as_str() {
            "index" => {
                let Some(Registry::Index(client)) =
                    registries.iter().find(|x| x.name() == o.location)
                else {
                    statuses[i] =
                        Status::Unknown(format!("registry '{}' is not configured", o.location));
                    continue;
                };
                // Load each registry once, however many skills come from it.
                if !index_cache.contains_key(&o.location) {
                    let loaded = match client.load().await {
                        Ok(l) if l.stale => {
                            Err("registry unreachable; only a cached copy is available".to_string())
                        }
                        Ok(l) => Ok(l.index),
                        Err(e) => Err(e.to_string()),
                    };
                    index_cache.insert(o.location.clone(), loaded);
                }
                match &index_cache[&o.location] {
                    Err(e) => Status::Unknown(e.clone()),
                    Ok(index) => match index.get(o.id.as_deref().unwrap_or(&t.skill.dir_name())) {
                        None => Status::Missing,
                        Some(e) => compare(o.version.as_deref(), &e.version),
                    },
                }
            }
            "pro" => {
                if let (Some(id), Some(v)) = (&o.id, &o.version) {
                    pro_batches.entry(o.location.clone()).or_default().push((
                        i,
                        id.clone(),
                        v.clone(),
                    ));
                }
                Status::Unknown("not checked".into())
            }
            "github" | "git" => Status::Unversioned,
            _ => Status::Local,
        };
    }

    for (url, batch) in pro_batches {
        // Only talk to registries the user configured, never to a URL taken
        // from a skill's provenance file: a cloned repo could plant one.
        let Some(client) = registries.iter().find_map(|r| match r {
            Registry::Pro { client, .. }
                if client.base_url().trim_end_matches('/') == url.trim_end_matches('/') =>
            {
                Some(client)
            }
            _ => None,
        }) else {
            for (i, _, _) in &batch {
                statuses[*i] = Status::Unknown(format!("registry {url} is not configured"));
            }
            continue;
        };
        let pairs: Vec<(String, String)> = batch
            .iter()
            .map(|(_, s, v)| (s.clone(), v.clone()))
            .collect();
        match client.check_updates(&pairs).await {
            Ok(rows) => {
                for ((i, _, _), row) in batch.iter().zip(rows) {
                    statuses[*i] = if row.unknown {
                        Status::Missing
                    } else if row.update_available {
                        Status::Outdated(row.latest.unwrap_or_default())
                    } else {
                        Status::Current
                    };
                }
            }
            Err(e) => {
                for (i, _, _) in &batch {
                    statuses[*i] = Status::Unknown(e.to_string());
                }
            }
        }
    }
    statuses
}

/// The install source that reproduces a record.
fn source_for(app: &App, record: &Record, dir_name: &str) -> Option<Source> {
    let o = &record.origin;
    match o.kind.as_str() {
        "index" | "pro" => {
            let registry = if o.kind == "index" {
                Some(o.location.clone())
            } else {
                app.cfg
                    .effective_registries()
                    .into_iter()
                    .find(|r| r.url.trim_end_matches('/') == o.location.trim_end_matches('/'))
                    .map(|r| r.name)
            };
            Some(Source::Registry {
                registry,
                name: o.id.clone().unwrap_or_else(|| dir_name.to_string()),
                version: None,
            })
        }
        "github" => {
            let (owner, repo) = o.location.split_once('/')?;
            Some(Source::GitHub {
                owner: owner.into(),
                repo: repo.into(),
                path: o.id.clone(),
                reference: o.reference.clone(),
            })
        }
        "git" => Some(Source::Git {
            url: o.location.clone(),
            reference: o.reference.clone(),
            path: o.id.clone(),
        }),
        _ => None,
    }
}

/// Compare an installed version with the source's latest.
///
/// Semantic versions (with or without a leading `v`) are ordered properly, so
/// an installed 2.0.0 is never "updated" to a registry's 1.0.0. Versions that
/// aren't semver are only compared for equality.
pub fn compare(installed: Option<&str>, latest: &str) -> Status {
    let latest = latest.trim();
    if latest.is_empty() {
        return Status::Current;
    }
    let Some(installed) = installed.map(str::trim).filter(|v| !v.is_empty()) else {
        return Status::Outdated(latest.to_string());
    };
    let parse = |v: &str| semver::Version::parse(v.trim_start_matches('v')).ok();
    match (parse(installed), parse(latest)) {
        (Some(a), Some(b)) if b > a => Status::Outdated(latest.to_string()),
        (Some(a), Some(b)) if b < a => Status::Ahead(latest.to_string()),
        (Some(_), Some(_)) => Status::Current,
        _ if installed == latest => Status::Current,
        _ => Status::Outdated(latest.to_string()),
    }
}

pub async fn run(app: &mut App, o: Opts) -> Result<()> {
    let dirs = match &o.skills_dir {
        Some(d) => vec![d.clone()],
        None => app.read_dirs(None)?,
    };
    let mut items = tracked(&dirs);
    if let Some(n) = &o.name {
        items.retain(|t| t.skill.dir_name() == *n);
        if items.is_empty() {
            anyhow::bail!("skill '{n}' is not installed");
        }
    }
    let spinner = ui::Spinner::start("Checking for updates");
    let statuses = check(app, &items).await;
    spinner.stop();

    let mut updated = 0;
    let mut failed = 0;
    let mut unchecked = 0;
    let mut kept_edits = Vec::new();
    // One entry per skill that needed attention, for --json.
    let mut results: Vec<serde_json::Value> = Vec::new();
    let json = ui::json();
    for (t, status) in items.iter().zip(&statuses) {
        let name = t.skill.dir_name();
        let wants = match status {
            Status::Outdated(_) => true,
            Status::Unversioned => o.name.is_some(),
            Status::Local if o.name.is_some() => {
                results.push(serde_json::json!({"name": name, "action": "none", "reason": "made locally; regenerate with `skillterm generate --force`"}));
                if !json {
                    println!(
                        "{} {name} was made locally; regenerate it with {}",
                        ui::dim("•"),
                        ui::cmd(&format!("skillterm generate {name} --force"))
                    );
                }
                false
            }
            Status::Unknown(e) => {
                ui::warn(format!("{name}: couldn't check for updates: {e}"));
                results.push(serde_json::json!({"name": name, "action": "unchecked", "error": e}));
                unchecked += 1;
                false
            }
            _ => false,
        };
        if !wants {
            continue;
        }
        let Some(source) = t.record.as_ref().and_then(|r| source_for(app, r, &name)) else {
            continue;
        };
        let edits = installed::local_changes(&t.skill.path);
        if !edits.is_empty() && !o.force {
            ui::warn(format!(
                "{name} has local changes ({}); not updating. Re-run with --force to replace them",
                edits.join(", ")
            ));
            results.push(serde_json::json!({"name": name, "action": "kept_local_changes", "changed_files": edits}));
            kept_edits.push(name);
            continue;
        }
        if o.dry_run {
            results.push(serde_json::json!({"name": name, "action": "would_update", "status": status.label()}));
            if !json {
                println!("{} would update {name} ({})", ui::dim("•"), status.label());
            }
            continue;
        }
        let dir = t.skill.path.parent().map(PathBuf::from).unwrap_or_default();
        // A skill installed with a verified signature must stay signed.
        let was_signed = t.record.as_ref().is_some_and(|r| r.origin.signed);
        match super::install::fetch(app, &source, was_signed).await {
            Ok(staged) => {
                installed::install(&staged.root, &dir, &name, Some(&staged.origin), true)?;
                updated += 1;
                results.push(serde_json::json!({
                    "name": name,
                    "action": "updated",
                    "version": staged.origin.version,
                    "path": dir.join(&name).display().to_string(),
                    "sha256_verified": super::install::sha256_verified(&staged.origin),
                    "signature_verified": staged.origin.signed,
                }));
                if !json {
                    println!(
                        "{} Updated {name}{} in {}",
                        ui::green("✓"),
                        staged
                            .origin
                            .version
                            .as_deref()
                            .map(|v| format!(" to {v}"))
                            .unwrap_or_default(),
                        paths::display(&dir)
                    );
                    let trust = super::install::trust_note(&staged.origin);
                    if !trust.is_empty() {
                        ui::note(ui::dim(&format!("  {}", trust.join(", "))));
                    }
                }
            }
            Err(e) => {
                failed += 1;
                results.push(serde_json::json!({"name": name, "action": "failed", "error": format!("{e:#}")}));
                ui::warn(format!("{name}: {e:#}"));
            }
        }
    }
    let up_to_date =
        updated == 0 && failed == 0 && unchecked == 0 && kept_edits.is_empty() && !o.dry_run;
    if json {
        ui::print_json(&serde_json::json!({
            "up_to_date": up_to_date,
            "updated": updated,
            "results": results,
        }));
        let code = if failed > 0 || !kept_edits.is_empty() {
            crate::exit::ERROR
        } else if unchecked > 0 {
            crate::exit::NETWORK
        } else {
            crate::exit::OK
        };
        return if code == crate::exit::OK {
            Ok(())
        } else {
            Err(crate::Reported(code).into())
        };
    }
    if up_to_date {
        println!("{} Everything is up to date.", ui::green("✓"));
    }
    if failed > 0 {
        anyhow::bail!("{failed} skill(s) failed to update");
    }
    if unchecked > 0 {
        // Exit non-zero: "nothing to do" can't be claimed when checks failed.
        return Err(anyhow::Error::new(
            skillterm_registry::RegistryError::Network {
                url: "registries".into(),
                message: format!("couldn't check {unchecked} skill(s) for updates"),
            },
        ));
    }
    if !kept_edits.is_empty() {
        anyhow::bail!(
            "{} skill(s) not updated because of local changes: {}",
            kept_edits.len(),
            kept_edits.join(", ")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Status, compare};

    #[test]
    fn version_ordering() {
        assert_eq!(
            compare(Some("1.0.0"), "1.1.0"),
            Status::Outdated("1.1.0".into())
        );
        assert_eq!(
            compare(Some("2.0.0"), "1.0.0"),
            Status::Ahead("1.0.0".into())
        );
        assert_eq!(compare(Some("v1.2.0"), "1.2.0"), Status::Current);
        assert_eq!(
            compare(Some("1.0.0-rc.1"), "1.0.0"),
            Status::Outdated("1.0.0".into())
        );
        assert_eq!(compare(Some("2024-01"), "2024-01"), Status::Current);
        assert_eq!(
            compare(Some("2024-01"), "2024-02"),
            Status::Outdated("2024-02".into())
        );
        assert_eq!(compare(None, "1.0.0"), Status::Outdated("1.0.0".into()));
        assert_eq!(compare(Some("1.0.0"), ""), Status::Current);
    }
}
