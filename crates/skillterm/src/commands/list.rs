//! `skillterm list`: installed skills across your agents' folders.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, ValueEnum};
use serde::Serialize;

use super::update::{self, Status};
use crate::app::App;
use crate::{Format, paths, ui};

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Name,
    Updated,
    Size,
}

#[derive(Args)]
pub struct Opts {
    /// Only skills with a newer version available
    #[arg(long)]
    pub outdated: bool,

    /// Only skills with this tag
    #[arg(long, visible_alias = "category")]
    pub tag: Option<String>,

    /// Sort order
    #[arg(long, value_enum, default_value_t = Sort::Name)]
    pub sort: Sort,

    /// Output format
    #[arg(long, value_enum, default_value_t = Format::Table)]
    pub format: Format,

    /// Shorthand for --format json
    #[arg(long)]
    pub json: bool,

    /// Only this skills folder
    #[arg(long, value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,
}

#[derive(Serialize)]
struct Row {
    name: String,
    description: String,
    version: Option<String>,
    source: Option<String>,
    tags: Vec<String>,
    path: String,
    size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
}

pub async fn run(app: &App, o: Opts) -> Result<()> {
    let format = if o.json { Format::Json } else { o.format };
    let dirs = app.read_dirs(o.skills_dir.as_deref())?;
    let mut items = update::tracked(&dirs);
    if let Some(tag) = &o.tag {
        items.retain(|t| {
            t.skill
                .metadata
                .get_tags()
                .iter()
                .any(|x| x.eq_ignore_ascii_case(tag))
        });
    }
    match o.sort {
        Sort::Name => items.sort_by_key(|t| t.skill.dir_name()),
        Sort::Size => items.sort_by_key(|t| std::cmp::Reverse(t.skill.total_size)),
        Sort::Updated => items.sort_by_key(|t| {
            std::cmp::Reverse(
                std::fs::metadata(t.skill.path.join("SKILL.md"))
                    .and_then(|m| m.modified())
                    .ok(),
            )
        }),
    }

    let statuses: Vec<Option<Status>> = if o.outdated {
        let spinner = ui::Spinner::start("Checking for updates");
        let s = update::check(app, &items).await;
        spinner.stop();
        for (t, st) in items.iter().zip(&s) {
            if let Status::Unknown(e) = st {
                ui::warn(format!(
                    "{}: couldn't check for updates: {e}",
                    t.skill.dir_name()
                ));
            }
        }
        s.into_iter().map(Some).collect()
    } else {
        vec![None; items.len()]
    };

    let unchecked = statuses
        .iter()
        .filter(|s| matches!(s, Some(Status::Unknown(_))))
        .count();
    let rows: Vec<(Row, Option<Status>)> = items
        .iter()
        .zip(statuses)
        .filter(|(_, s)| !o.outdated || matches!(s, Some(Status::Outdated(_))))
        .map(|(t, s)| {
            let version = t
                .record
                .as_ref()
                .and_then(|r| r.origin.version.clone())
                .or_else(|| t.skill.metadata.get_version());
            (
                Row {
                    name: t.skill.dir_name(),
                    description: t.skill.metadata.description.trim().to_string(),
                    version,
                    source: t.record.as_ref().map(|r| source_label(&r.origin)),
                    tags: t.skill.metadata.get_tags(),
                    path: t.skill.path.display().to_string(),
                    size: t.skill.total_size,
                    status: s.as_ref().map(Status::label),
                },
                s,
            )
        })
        .collect();

    match format {
        Format::Json => {
            let v: Vec<&Row> = rows.iter().map(|(r, _)| r).collect();
            println!("{}", serde_json::to_string_pretty(&v)?);
        }
        Format::Plain => {
            for (r, _) in &rows {
                println!("{}\t{}", r.name, r.path);
            }
        }
        Format::Table => {
            if rows.is_empty() {
                if o.outdated && unchecked > 0 {
                    println!(
                        "No updates found, but {unchecked} skill(s) couldn't be checked (see warnings)."
                    );
                } else if o.outdated {
                    println!("{} Everything is up to date.", ui::green("✓"));
                } else {
                    let (target, _) = paths::resolve_target(o.skills_dir.as_deref(), &app.cfg)?;
                    println!(
                        "No skills installed yet (looked in {}).",
                        dirs.iter()
                            .map(|d| paths::display(d))
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    println!();
                    println!("  Get one:   {}", ui::cmd("skillterm search <topic>"));
                    println!("  Make one:  {}", ui::cmd("skillterm generate <tool>"));
                    println!("  New skills go to {}", paths::display(&target));
                }
                return Ok(());
            }
            let table: Vec<Vec<String>> = rows
                .iter()
                .map(|(r, s)| {
                    let mut v = vec![
                        ui::bold(&r.name),
                        r.version.clone().unwrap_or_else(|| "-".into()),
                        r.source.clone().unwrap_or_else(|| "-".into()),
                    ];
                    if o.outdated {
                        v.push(s.as_ref().map(Status::label).unwrap_or_default());
                    }
                    v.push(ui::truncate(
                        r.description.split(". ").next().unwrap_or(""),
                        60,
                    ));
                    v
                })
                .collect();
            let headers: &[&str] = if o.outdated {
                &["NAME", "VERSION", "SOURCE", "STATUS", "DESCRIPTION"]
            } else {
                &["NAME", "VERSION", "SOURCE", "DESCRIPTION"]
            };
            print!("{}", ui::table(headers, &table));
            if o.outdated {
                println!();
                println!("Update with: {}", ui::cmd("skillterm update --all"));
            } else if !ui::quiet() {
                println!();
                println!(
                    "{}",
                    ui::dim(&format!(
                        "{} skill(s) in {}",
                        rows.len(),
                        dirs.iter()
                            .map(|d| paths::display(d))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                );
            }
        }
    }
    Ok(())
}

fn source_label(o: &skillterm_registry::Origin) -> String {
    match o.kind.as_str() {
        "index" => o.location.clone(),
        "pro" => "pro".into(),
        "github" => format!("gh:{}", o.location),
        "git" => "git".into(),
        "generated" => format!("generated ({})", o.location),
        other => other.to_string(),
    }
}
