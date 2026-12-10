//! `skillterm search`: installed skills and every configured registry at once.

use anyhow::{Result, bail};
use clap::Args;
use serde::Serialize;

use crate::app::{App, Registry};
use crate::skill::Skill;
use crate::{Format, paths, ui};

#[derive(Args)]
pub struct Opts {
    /// What you're looking for: a tool, product or task
    #[arg(num_args = 0.., value_name = "QUERY")]
    pub query: Vec<String>,

    /// Only search installed skills
    #[arg(long, conflicts_with = "remote")]
    pub local: bool,

    /// Only search registries
    #[arg(long)]
    pub remote: bool,

    /// Only search this registry (e.g. community, pro)
    #[arg(long, value_name = "NAME")]
    pub registry: Option<String>,

    /// AgentSkillsPro vertical or category (e.g. payments, devops)
    #[arg(long, visible_alias = "vertical", value_name = "NAME")]
    pub category: Option<String>,

    /// Only skills by this author
    #[arg(long)]
    pub author: Option<String>,

    /// Maximum results
    #[arg(long, default_value_t = 20)]
    pub limit: usize,

    /// Output format
    #[arg(long, value_enum, default_value_t = Format::Table)]
    pub format: Format,
}

/// One search result.
#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub name: String,
    pub source: String,
    pub version: String,
    pub price: String,
    pub verified: bool,
    pub description: String,
    pub install: String,
    #[serde(skip)]
    score: u32,
}

pub async fn run(app: &App, o: Opts) -> Result<()> {
    let query = o.query.join(" ");
    let format = if crate::ui::json() {
        Format::Json
    } else {
        o.format
    };
    let mut hits: Vec<Hit> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut network_errors: Vec<skillterm_registry::RegistryError> = Vec::new();
    let mut remote_ok = 0usize;
    let mut remote_tried = 0usize;

    if !o.remote {
        for dir in app.read_dirs(None)? {
            for s in Skill::load_all(&dir).unwrap_or_default() {
                let score = score_local(&s, &query);
                if score > 0
                    && author_matches(s.metadata.get_author().as_deref(), o.author.as_deref())
                {
                    hits.push(Hit {
                        name: s.dir_name(),
                        source: format!("installed ({})", paths::display(&dir)),
                        version: s.metadata.get_version().unwrap_or_default(),
                        price: String::new(),
                        verified: false,
                        description: s.metadata.description.trim().to_string(),
                        install: String::new(),
                        score: score + 1000,
                    });
                }
            }
        }
    }

    if !o.local {
        let registries = app.registries()?;
        if let Some(r) = &o.registry
            && !registries.iter().any(|x| x.name() == r)
        {
            bail!(
                "no registry named '{r}'. Configured: {}",
                app.registry_names().join(", ")
            );
        }
        let first_name = registries.first().map(|r| r.name().to_string());
        let spinner = ui::Spinner::start("Searching registries");
        for reg in registries
            .iter()
            .filter(|r| o.registry.as_deref().is_none_or(|n| n == r.name()))
        {
            remote_tried += 1;
            let prefix = if Some(reg.name()) == first_name.as_deref() {
                String::new()
            } else {
                format!("{}:", reg.name())
            };
            match reg {
                Registry::Index(client) => match client.load().await {
                    Ok(loaded) => {
                        remote_ok += 1;
                        if loaded.stale {
                            warnings.push(format!(
                                "{} is unreachable; showing cached results",
                                client.name()
                            ));
                        }
                        for e in loaded.index.search(&query) {
                            if !author_matches(e.author.as_deref(), o.author.as_deref()) {
                                continue;
                            }
                            if let Some(c) = &o.category
                                && !e.tags.iter().any(|t| t.eq_ignore_ascii_case(c))
                            {
                                continue;
                            }
                            hits.push(Hit {
                                name: e.name.clone(),
                                source: client.name().into(),
                                version: e.version.clone(),
                                price: "Free".into(),
                                verified: false,
                                description: e.description.clone(),
                                install: format!("{prefix}{}", e.name),
                                score: e.score(&query),
                            });
                        }
                    }
                    Err(e) => {
                        warnings.push(skipped(client.name(), &e));
                        network_errors.push(e);
                    }
                },
                Registry::Pro { name, client } => {
                    if query.trim().is_empty() && o.category.is_none() {
                        continue;
                    }
                    match client.search(&query, o.category.as_deref()).await {
                        Ok(rows) => {
                            remote_ok += 1;
                            for (i, r) in rows.into_iter().enumerate() {
                                hits.push(Hit {
                                    install: format!("{prefix}{}", r.slug),
                                    name: r.slug.clone(),
                                    source: name.clone(),
                                    version: r.version.clone(),
                                    price: r.price_display(),
                                    verified: r.verified,
                                    description: r.description.clone(),
                                    score: 90u32.saturating_sub(i as u32),
                                });
                            }
                        }
                        Err(e) => {
                            warnings.push(skipped(name, &e));
                            network_errors.push(e);
                        }
                    }
                }
            }
        }
        spinner.stop();
        if o.remote && remote_tried > 0 && remote_ok == 0 && !network_errors.is_empty() {
            let first = network_errors.swap_remove(0);
            return Err(anyhow::Error::new(first).context("no registry could be reached"));
        }
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    hits.truncate(o.limit);

    if remote_ok > 0 {
        // Other sources answered: a skipped registry is a note, not a failure.
        for w in warnings.iter_mut() {
            if w.ends_with(UNREACHABLE) {
                w.push_str("; results are from the other registries");
            }
        }
    }
    for w in &warnings {
        ui::warn(w);
    }
    match format {
        Format::Json => println!("{}", serde_json::to_string_pretty(&hits)?),
        Format::Plain => {
            for h in &hits {
                println!(
                    "{}\t{}\t{}",
                    if h.install.is_empty() {
                        &h.name
                    } else {
                        &h.install
                    },
                    h.source,
                    h.description.replace('\n', " ")
                );
            }
        }
        Format::Table => print_table(&hits, &query),
    }
    Ok(())
}

fn print_table(hits: &[Hit], query: &str) {
    if hits.is_empty() {
        println!("No skills match '{query}'.");
        println!();
        println!(
            "Make one from the tool's own docs: {}",
            ui::cmd(&format!(
                "skillterm generate {}",
                query.split_whitespace().next().unwrap_or("<tool>")
            ))
        );
        return;
    }
    let rows: Vec<Vec<String>> = hits
        .iter()
        .map(|h| {
            let name = if h.verified {
                format!("{} {}", h.name, ui::green("✓"))
            } else {
                h.name.clone()
            };
            let source = if h.source.starts_with("installed") {
                ui::green("installed")
            } else {
                h.source.clone()
            };
            vec![
                name,
                source,
                h.price.clone(),
                ui::truncate(&first_sentence(&h.description), 70),
            ]
        })
        .collect();
    print!(
        "{}",
        ui::table(&["NAME", "SOURCE", "PRICE", "DESCRIPTION"], &rows)
    );
    if let Some(h) = hits.iter().find(|h| !h.install.is_empty()) {
        println!();
        println!(
            "Install with: {}",
            ui::cmd(&format!("skillterm install {}", h.install))
        );
    }
}

fn first_sentence(s: &str) -> String {
    let s = s.trim().replace('\n', " ");
    s.split(". ").next().unwrap_or(&s).to_string()
}

fn author_matches(author: Option<&str>, want: Option<&str>) -> bool {
    match want {
        None => true,
        Some(w) => author.is_some_and(|a| a.to_lowercase().contains(&w.to_lowercase())),
    }
}

fn score_local(s: &Skill, query: &str) -> u32 {
    let entry = skillterm_registry::index::Entry {
        name: s.dir_name(),
        description: s.metadata.description.clone(),
        tags: s.metadata.get_tags(),
        ..Default::default()
    };
    entry.score(query)
}

const UNREACHABLE: &str = " skipped (unreachable)";

/// One-line warning for a registry that failed. Network failures are common
/// (offline, sandboxed, DNS) and shouldn't read like a crash.
fn skipped(name: &str, e: &skillterm_registry::RegistryError) -> String {
    match e {
        skillterm_registry::RegistryError::Network { .. } => {
            tracing::debug!("{name}: {e}");
            format!("{name} registry{UNREACHABLE}")
        }
        _ => format!("{name}: {e}"),
    }
}
