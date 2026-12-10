//! Shared state for commands: config, directories, registries and credentials.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use skillterm_registry::index::IndexClient;
use skillterm_registry::pro::ProClient;

use crate::config::{self, Config, RegistryKind};
use crate::paths::{self, Choice};
use crate::{auth, ui};

/// A configured registry.
pub enum Registry {
    /// A static index.
    Index(IndexClient),
    /// The AgentSkillsPro API.
    Pro {
        /// Registry name.
        name: String,
        /// The client.
        client: ProClient,
    },
}

impl Registry {
    /// Registry name.
    pub fn name(&self) -> &str {
        match self {
            Registry::Index(c) => c.name(),
            Registry::Pro { name, .. } => name,
        }
    }
}

/// Command context.
pub struct App {
    /// Loaded config.
    pub cfg: Config,
    /// Where the config lives.
    pub cfg_path: PathBuf,
    /// `--provider`.
    pub provider: Option<String>,
    /// Set by [`App::target_dir`] when the agent's skills folders can't be
    /// written (sandbox) and the skill is staged in a temp folder instead.
    pub staged_for: Option<StagedFor>,
}

/// Where a staged skill should have gone.
#[derive(Debug, Clone)]
pub struct StagedFor {
    /// The agent that should load it.
    pub agent: paths::Agent,
    /// The folder it belongs in.
    pub intended: PathBuf,
}

impl App {
    /// Load config from `path` (or the default location).
    pub fn new(path: Option<PathBuf>, provider: Option<String>) -> Result<Self> {
        let cfg_path = match path {
            Some(p) => p,
            None => config::default_path()?,
        };
        let cfg = Config::load(&cfg_path)?;
        Ok(Self {
            cfg,
            cfg_path,
            provider,
            staged_for: None,
        })
    }

    /// The directory to write skills to. When several agents are installed and
    /// nothing is configured, asks once (interactive sessions only) and saves
    /// the answer.
    pub fn target_dir(
        &mut self,
        flag: Option<&Path>,
        project: bool,
        for_write: bool,
    ) -> Result<PathBuf> {
        if project {
            let dir = paths::project_dir(None)?;
            if for_write
                && let Some(agent) = paths::calling_agent()
                && !paths::writable(&dir)
            {
                return self.stage(agent, dir);
            }
            return Ok(dir);
        }
        let (dir, choice) = paths::resolve_target(flag, &self.cfg)?;
        // Inside an agent sandbox the user folder may be read-only: use the
        // agent's project folder if the sandbox allows that, else stage.
        if for_write
            && let Choice::Calling(agent) = &choice
            && !paths::writable(&dir)
        {
            let project = paths::project_dir(Some(*agent))?;
            if paths::writable(&project) {
                ui::note(format!(
                    "{} {} isn't writable here (sandbox?); using this project's {} instead",
                    ui::dim("•"),
                    paths::display(&dir),
                    agent.project_subdir()
                ));
                return Ok(project);
            }
            return self.stage(*agent, dir);
        }
        if let (true, Choice::Ambiguous(agents)) = (for_write, &choice)
            && ui::interactive()
        {
            let mut options: Vec<String> = agents
                .iter()
                .map(|a| format!("{} ({})", paths::display(&a.path), a.agent))
                .collect();
            let fallback = paths::fallback_dir()?;
            options.push(format!("{} (skillterm only)", paths::display(&fallback)));
            let pick = ui::choose(
                "Several coding agents are installed. Where should skills go? (saved to config; change with `skillterm config set skills_dir <dir>`)",
                &options,
                0,
            );
            let chosen = agents.get(pick).map(|a| a.path.clone()).unwrap_or(fallback);
            self.cfg.skills_dir = Some(paths::display(&chosen));
            if let Err(e) = self.cfg.save(&self.cfg_path) {
                ui::warn(format!("could not save your choice: {e}"));
            }
            return Ok(chosen);
        }
        Ok(dir)
    }

    /// Neither the agent's user folder nor its project folder is writable (Codex
    /// sandboxes protect both): put the skill in a temp folder the sandbox
    /// allows and remember where it should go, so the command can say how to
    /// finish once someone approves writing outside the sandbox.
    fn stage(&mut self, agent: paths::Agent, intended: PathBuf) -> Result<PathBuf> {
        let dir = std::env::temp_dir()
            .join("skillterm-staged")
            .join(agent.name().to_lowercase().replace(' ', "-"));
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("creating {}", paths::display(&dir)))?;
        ui::note(format!(
            "{} {}'s skills folders aren't writable from this sandbox; staging in {}",
            ui::dim("•"),
            agent.name(),
            paths::display(&dir)
        ));
        self.staged_for = Some(StagedFor { agent, intended });
        Ok(dir)
    }

    /// All directories to read skills from, target first.
    pub fn read_dirs(&self, flag: Option<&Path>) -> Result<Vec<PathBuf>> {
        if let Some(f) = flag {
            return Ok(vec![f.to_path_buf()]);
        }
        let (target, _) = paths::resolve_target(None, &self.cfg)?;
        Ok(paths::read_dirs(&target))
    }

    /// Cache directory.
    pub fn cache_dir(&self) -> Result<PathBuf> {
        Ok(config::home_dir()?.join("cache"))
    }

    /// A AgentSkillsPro client, with the login token when present.
    pub fn pro(&self) -> ProClient {
        ProClient::new(
            self.cfg.pro_url(),
            auth::token_for(&self.cfg.pro_url(), &self.cfg.pro_url()),
        )
    }

    /// The configured registries, in search order.
    pub fn registries(&self) -> Result<Vec<Registry>> {
        let cache = self.cache_dir()?.join("registries");
        Ok(self
            .cfg
            .effective_registries()
            .into_iter()
            .map(|r| match r.kind {
                RegistryKind::Index => {
                    let url = if r.url.starts_with("~/") {
                        config::expand(&r.url).display().to_string()
                    } else {
                        r.url
                    };
                    Registry::Index(
                        IndexClient::new(
                            r.name.clone(),
                            url,
                            Some(cache.join(format!("{}.json", paths::slugify(&r.name)))),
                        )
                        .with_token(r.token_env.as_deref().and_then(config::env)),
                    )
                }
                RegistryKind::Pro => Registry::Pro {
                    client: ProClient::new(
                        r.url.clone(),
                        auth::token_for(&r.url, &self.cfg.pro_url()),
                    ),
                    name: r.name,
                },
            })
            .collect())
    }

    /// Names of configured registries.
    pub fn registry_names(&self) -> Vec<String> {
        self.cfg
            .effective_registries()
            .into_iter()
            .map(|r| r.name)
            .collect()
    }
}
