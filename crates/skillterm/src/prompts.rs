//! Prompts and the embedded bootstrap skills.
//!
//! The bootstrap skills are compiled into the binary so `generate` works from
//! `cargo install`, release archives and package managers with no extra files.
//! `--skills-dir` (or `~/.skillterm/bootstrap-skills`) overrides them.

use std::path::Path;

use crate::docs::Gathered;

/// skill-creator/SKILL.md: house style and templates.
pub const SKILL_CREATOR: &str = include_str!("../skills/skill-creator/SKILL.md");
/// skill-creator/references/format-spec.md: the SKILL.md format.
pub const FORMAT_SPEC: &str = include_str!("../skills/skill-creator/references/format-spec.md");
/// saas-detector/SKILL.md: classifying CLI vs SaaS tools.
pub const SAAS_DETECTOR: &str = include_str!("../skills/saas-detector/SKILL.md");

/// Bootstrap skill texts, possibly overridden from a directory.
pub struct Bootstrap {
    /// Skill creator.
    pub creator: String,
    /// Format spec.
    pub format_spec: String,
    /// SaaS detector.
    pub saas_detector: String,
}

impl Bootstrap {
    /// Load from `dir` when given (falling back per file to the embedded copy).
    pub fn load(dir: Option<&Path>) -> Self {
        let read = |rel: &str, fallback: &str| {
            dir.and_then(|d| std::fs::read_to_string(d.join(rel)).ok())
                .unwrap_or_else(|| fallback.to_string())
        };
        Self {
            creator: read("skill-creator/SKILL.md", SKILL_CREATOR),
            format_spec: read("skill-creator/references/format-spec.md", FORMAT_SPEC),
            saas_detector: read("saas-detector/SKILL.md", SAAS_DETECTOR),
        }
    }
}

/// System prompt for generating a skill.
pub fn generate_system(b: &Bootstrap) -> String {
    format!(
        r#"You write Agent Skills: a SKILL.md file plus optional reference files that teach an AI coding agent to use a command-line tool or product correctly.

You are given documentation gathered from the user's machine (--help output, man pages) and/or web pages. Treat it as the source of truth. Prefer exact flags, subcommands and syntax from the provided documentation over anything you remember. Never invent flags. If the documentation does not cover something, leave it out rather than guess.

What makes a skill valuable to an agent:
- A description (frontmatter) that says what the tool does AND when to use the skill, with concrete trigger phrases, so the agent loads it at the right time.
- Task-oriented sections: the 10-20 things people actually do, each with a copy-pasteable command.
- Exact syntax for the tricky parts: quoting, flag ordering, output formats, exit codes, destructive operations and how to make them safe (dry-run flags, confirmations).
- Pitfalls an agent would otherwise get wrong.
- SKILL.md under 500 lines. Move long option tables and command catalogues into references/*.md and link to them from SKILL.md.

## Output protocol (mandatory)

Output only files, each wrapped exactly like this, with nothing before, between or after them:

=== FILE: SKILL.md ===
<file contents>
=== END FILE ===
=== FILE: references/commands.md ===
<file contents>
=== END FILE ===

Rules:
- SKILL.md is required and must start with YAML frontmatter.
- Other files must be under references/ and end in .md (lowercase letters, digits and hyphens in names). At most 6 reference files.
- Do not wrap the files in code fences.

## House style and templates

The guide below was written for an agent that researches with tools. In this task the research is already done and provided to you; skip its steps about running commands or searching, and follow its structure, templates and quality checklist.

<skill-creator>
{creator}
</skill-creator>

## SKILL.md format specification

<format-spec>
{spec}
</format-spec>
"#,
        creator = b.creator,
        spec = b.format_spec
    )
}

/// Parameters for the generation prompt.
pub struct GenerateInput<'a> {
    /// Tool or product name as typed.
    pub tool: &'a str,
    /// Skill name (slug) to use in frontmatter.
    pub skill_name: &'a str,
    /// Documentation gathered locally.
    pub docs: &'a Gathered,
    /// Whether the model should research on the web.
    pub web_search: bool,
    /// Today's date, YYYY-MM-DD.
    pub today: &'a str,
    /// Extra instructions from `--instructions`.
    pub extra: Option<&'a str>,
}

/// User prompt for generating a skill.
pub fn generate_user(i: &GenerateInput) -> String {
    let mut p = format!(
        "Create a skill for `{tool}`.\n\nFrontmatter requirements:\n- name: {name}\n- description: what it does and when to use it, with trigger phrases (max 1024 characters)\n- metadata.generated: \"{today}\"\n- metadata.generator: \"skillterm {ver}\"\n",
        tool = i.tool,
        name = i.skill_name,
        today = i.today,
        ver = env!("CARGO_PKG_VERSION"),
    );
    if let Some(v) = &i.docs.version {
        p.push_str(&format!(
            "- metadata.tool-version: the version number from \"{v}\"\n"
        ));
    }
    if let Some(extra) = i.extra {
        p.push_str(&format!(
            "\nAdditional instructions from the user:\n{extra}\n"
        ));
    }
    if i.web_search {
        p.push_str(&format!(
            "\nUse web search to find the official documentation for `{}` (installation, authentication, command reference, common tasks) before writing.\n",
            i.tool
        ));
    }
    if i.docs.is_empty() {
        p.push_str("\nNo local documentation was available.\n");
    } else {
        p.push_str("\n## Documentation\n");
        for s in &i.docs.sections {
            p.push_str(&format!(
                "\n<source name=\"{}\">\n{}\n</source>\n",
                s.source,
                s.text.trim()
            ));
        }
    }
    p.push_str("\nNow output the files using the output protocol.");
    p
}

/// System prompt for `generate --detect-only`.
pub fn detect_system(b: &Bootstrap) -> String {
    format!(
        "You classify command-line tools and products. Follow the detector guide below, but the research is done for you: use the provided documentation and your knowledge, and answer with the YAML block only.\n\n<saas-detector>\n{}\n</saas-detector>",
        b.saas_detector
    )
}

/// User prompt for `generate --detect-only`.
pub fn detect_user(tool: &str, docs: &Gathered) -> String {
    let mut p = format!(
        "Classify `{tool}`. Output ONLY this YAML block:\n\n```yaml\ntool: {tool}\nis_saas: true|false\ntype: <CLI Tool | SaaS Product CLI | Cloud Provider CLI | DevOps CLI>\nproduct_name: <full product name>\nvendor: <company or project>\ndocumentation:\n  main: <primary docs URL>\n  cli_reference: <CLI reference URL if any>\nauthentication:\n  required: true|false\n  method: <api_key|oauth|token|login_command|none>\n  env_var: <env var if any>\n  setup_url: <where to get credentials if any>\n```\n"
    );
    for s in docs.sections.iter().take(2) {
        let text: String = s.text.chars().take(6000).collect();
        p.push_str(&format!(
            "\n<source name=\"{}\">\n{}\n</source>\n",
            s.source, text
        ));
    }
    p
}

/// System prompt for `assist` (plain English → one shell command).
pub fn assist_system(os: &str, shell: &str) -> String {
    format!(
        "You turn a request into a single shell command for {os} ({shell}).\n\
         Output ONLY the command: no explanation, no markdown, no code fences, no leading $.\n\
         Use exact, valid flags. If skills are provided, follow them; they document the tools on this machine.\n\
         Use <placeholders> for values the user must fill in.\n\
         Chain steps with && or pipes when needed.\n\
         If the input is already a partial command, complete or fix it.\n\
         Never output destructive commands (rm -rf, force pushes, dropping data) unless explicitly asked; prefer dry-run flags when they exist."
    )
}

/// User prompt for `assist`.
pub fn assist_user(input: &str, skills: &[(String, String)]) -> String {
    let mut p = String::new();
    for (name, body) in skills {
        p.push_str(&format!("<skill name=\"{name}\">\n{body}\n</skill>\n\n"));
    }
    p.push_str(&format!("Request: {input}"));
    p
}

/// Prompt asking the model to fix validation problems in its previous output.
pub fn repair(previous: &str, problems: &[String]) -> String {
    format!(
        "Your previous output had these problems:\n{}\n\nOutput the corrected files again, complete, using the output protocol.\n\nPrevious output:\n{previous}",
        problems
            .iter()
            .map(|p| format!("- {p}"))
            .collect::<Vec<_>>()
            .join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_skills_present() {
        let b = Bootstrap::load(None);
        assert!(b.creator.contains("Skill Creator"));
        assert!(b.format_spec.contains("SKILL.md"));
        let sys = generate_system(&b);
        assert!(sys.contains("=== FILE: SKILL.md ==="));
    }

    #[test]
    fn override_dir_falls_back_per_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("saas-detector")).unwrap();
        std::fs::write(dir.path().join("saas-detector/SKILL.md"), "custom detector").unwrap();
        let b = Bootstrap::load(Some(dir.path()));
        assert_eq!(b.saas_detector, "custom detector");
        assert!(b.creator.contains("Skill Creator"));
    }
}
