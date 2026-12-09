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

    /// Skills folder [default: your agent's skills folder]
    #[arg(long, value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,
}

/// Update status of one installed skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Up to date.
    Current,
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
                let entry =
                    index_cache
                        .entry(o.location.clone())
                        .or_insert(match client.load().await {
                            Ok(l) => Ok(l.index),
                            Err(e) => Err(e.to_string()),
                        });
                match entry {
                    Err(e) => Status::Unknown(e.clone()),
                    Ok(index) => match index.get(o.id.as_deref().unwrap_or(&t.skill.dir_name())) {
                        None => Status::Missing,
                        Some(e)
                            if Some(&e.version) != o.version.as_ref() && !e.version.is_empty() =>
                        {
                            Status::Outdated(e.version.clone())
                        }
                        Some(_) => Status::Current,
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
        let client = skillterm_registry::pro::ProClient::new(url, crate::auth::token());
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
    for (t, status) in items.iter().zip(&statuses) {
        let name = t.skill.dir_name();
        let wants = match status {
            Status::Outdated(_) => true,
            Status::Unversioned => o.name.is_some(),
            Status::Local if o.name.is_some() => {
                println!(
                    "{} {name} was made locally; regenerate it with {}",
                    ui::dim("•"),
                    ui::cmd(&format!("skillterm generate {name} --force"))
                );
                false
            }
            Status::Unknown(e) => {
                ui::warn(format!("{name}: couldn't check for updates: {e}"));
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
        if o.dry_run {
            println!("{} would update {name} ({})", ui::dim("•"), status.label());
            continue;
        }
        let dir = t.skill.path.parent().map(PathBuf::from).unwrap_or_default();
        match super::install::fetch(app, &source).await {
            Ok(staged) => {
                installed::install(&staged.root, &dir, &name, Some(&staged.origin), true)?;
                updated += 1;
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
            }
            Err(e) => {
                failed += 1;
                ui::warn(format!("{name}: {e:#}"));
            }
        }
    }
    if updated == 0 && failed == 0 && !o.dry_run {
        println!("{} Everything is up to date.", ui::green("✓"));
    }
    if failed > 0 {
        anyhow::bail!("{failed} skill(s) failed to update");
    }
    Ok(())
}
