//! Skill parsing and metadata types
//!
//! This module implements the Agent Skills specification (https://agentskills.io/specification)
//! with backward compatibility for legacy skillterm-specific fields.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Metadata parsed from SKILL.md YAML frontmatter
///
/// Follows the Agent Skills specification with backward compatibility
/// for legacy root-level fields (version, author, tags, etc.)
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SkillMetadata {
    // === Required fields (per Agent Skills spec) ===
    /// Unique identifier: max 64 chars, lowercase letters, numbers, hyphens only
    pub name: String,

    /// What the skill does and when to use it: max 1024 chars
    #[serde(default)]
    pub description: String,

    // === Optional standard fields (per Agent Skills spec) ===
    /// License name or reference to bundled license file
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,

    /// Environment requirements (max 500 chars)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compatibility: Option<String>,

    /// Space-delimited list of pre-approved tools (experimental)
    #[serde(
        default,
        rename = "allowed-tools",
        skip_serializing_if = "Option::is_none"
    )]
    pub allowed_tools: Option<String>,

    /// Arbitrary key-value mapping for extension fields
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub metadata: HashMap<String, JsonValue>,

    // === Legacy fields (backward compatibility, should be migrated to metadata) ===
    /// Skill format version (legacy: use metadata.version)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<String>,

    /// CLI tool version documented (legacy: use metadata.tool-version)
    #[serde(
        default,
        rename = "tool-version",
        skip_serializing_if = "Option::is_none"
    )]
    tool_version: Option<String>,

    /// API version for SaaS products (legacy: use metadata.api-version)
    #[serde(
        default,
        rename = "api-version",
        skip_serializing_if = "Option::is_none"
    )]
    api_version: Option<String>,

    /// When the skill was generated (legacy: use metadata.generated)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generated: Option<String>,

    /// Categorization tags (legacy: use metadata.tags)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,

    /// Command usage hint (legacy: use metadata.argument-hint)
    #[serde(
        default,
        rename = "argument-hint",
        skip_serializing_if = "Option::is_none"
    )]
    argument_hint: Option<String>,

    /// Skill author (legacy: use metadata.author)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
}

impl SkillMetadata {
    /// Check if this skill uses legacy root-level fields that should be migrated
    pub fn has_legacy_fields(&self) -> bool {
        self.version.is_some()
            || self.tool_version.is_some()
            || self.api_version.is_some()
            || self.generated.is_some()
            || !self.tags.is_empty()
            || self.argument_hint.is_some()
            || self.author.is_some()
    }

    /// Get version (checks metadata first, then legacy field)
    pub fn get_version(&self) -> Option<String> {
        self.metadata
            .get("version")
            .and_then(|v| v.as_str().map(String::from))
            .or_else(|| self.version.clone())
    }

    /// Get tool version (checks metadata first, then legacy field)
    pub fn get_tool_version(&self) -> Option<String> {
        self.metadata
            .get("tool-version")
            .and_then(|v| v.as_str().map(String::from))
            .or_else(|| self.tool_version.clone())
    }

    /// Get API version (checks metadata first, then legacy field)
    pub fn get_api_version(&self) -> Option<String> {
        self.metadata
            .get("api-version")
            .and_then(|v| v.as_str().map(String::from))
            .or_else(|| self.api_version.clone())
    }

    /// Get generated date (checks metadata first, then legacy field)
    pub fn get_generated(&self) -> Option<String> {
        self.metadata
            .get("generated")
            .and_then(|v| v.as_str().map(String::from))
            .or_else(|| self.generated.clone())
    }

    /// Get tags (checks metadata first, then legacy field)
    pub fn get_tags(&self) -> Vec<String> {
        if let Some(tags) = self.metadata.get("tags") {
            if let Some(arr) = tags.as_array() {
                return arr
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect();
            }
        }
        self.tags.clone()
    }

    /// Get argument hint (checks metadata first, then legacy field)
    pub fn get_argument_hint(&self) -> Option<String> {
        self.metadata
            .get("argument-hint")
            .and_then(|v| v.as_str().map(String::from))
            .or_else(|| self.argument_hint.clone())
    }

    /// Get author (checks metadata first, then legacy field)
    pub fn get_author(&self) -> Option<String> {
        self.metadata
            .get("author")
            .and_then(|v| v.as_str().map(String::from))
            .or_else(|| self.author.clone())
    }

    /// Convert to spec-compliant format (migrate legacy fields to metadata)
    pub fn to_spec_compliant(&self) -> Self {
        let mut metadata = self.metadata.clone();

        // Migrate legacy fields to metadata
        if let Some(v) = &self.version {
            metadata
                .entry("version".to_string())
                .or_insert_with(|| JsonValue::String(v.clone()));
        }
        if let Some(v) = &self.tool_version {
            metadata
                .entry("tool-version".to_string())
                .or_insert_with(|| JsonValue::String(v.clone()));
        }
        if let Some(v) = &self.api_version {
            metadata
                .entry("api-version".to_string())
                .or_insert_with(|| JsonValue::String(v.clone()));
        }
        if let Some(v) = &self.generated {
            metadata
                .entry("generated".to_string())
                .or_insert_with(|| JsonValue::String(v.clone()));
        }
        if !self.tags.is_empty() {
            metadata.entry("tags".to_string()).or_insert_with(|| {
                JsonValue::Array(self.tags.iter().map(|t| JsonValue::String(t.clone())).collect())
            });
        }
        if let Some(v) = &self.argument_hint {
            metadata
                .entry("argument-hint".to_string())
                .or_insert_with(|| JsonValue::String(v.clone()));
        }
        if let Some(v) = &self.author {
            metadata
                .entry("author".to_string())
                .or_insert_with(|| JsonValue::String(v.clone()));
        }

        Self {
            name: self.name.clone(),
            description: self.description.clone(),
            license: self.license.clone(),
            compatibility: self.compatibility.clone(),
            allowed_tools: self.allowed_tools.clone(),
            metadata,
            // Clear legacy fields
            version: None,
            tool_version: None,
            api_version: None,
            generated: None,
            tags: Vec::new(),
            argument_hint: None,
            author: None,
        }
    }

    /// Validate skill metadata according to Agent Skills spec
    // Kept as public spec-validation API surface; exercised by unit tests and
    // available to callers (e.g. lint/publish tooling) even if no command wires
    // it yet. Pairs with pruf validation in the ClaudeSkillPro toolchain.
    #[allow(dead_code)]
    pub fn validate(&self) -> Vec<String> {
        let mut warnings = Vec::new();

        // Name validation
        if self.name.is_empty() {
            warnings.push("name is required".to_string());
        } else if self.name.len() > 64 {
            warnings.push(format!(
                "name exceeds 64 characters ({})",
                self.name.len()
            ));
        } else {
            // Check for valid characters
            let valid_chars = self
                .name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            if !valid_chars {
                warnings.push("name must only contain lowercase letters, numbers, and hyphens".to_string());
            }
            if self.name.starts_with('-') || self.name.ends_with('-') {
                warnings.push("name must not start or end with a hyphen".to_string());
            }
            if self.name.contains("--") {
                warnings.push("name must not contain consecutive hyphens".to_string());
            }
        }

        // Description validation
        if self.description.is_empty() {
            warnings.push("description is required".to_string());
        } else if self.description.len() > 1024 {
            warnings.push(format!(
                "description exceeds 1024 characters ({})",
                self.description.len()
            ));
        }

        // Compatibility validation
        if let Some(compat) = &self.compatibility {
            if compat.len() > 500 {
                warnings.push(format!(
                    "compatibility exceeds 500 characters ({})",
                    compat.len()
                ));
            }
        }

        // Legacy field warnings
        if self.has_legacy_fields() {
            warnings.push("uses legacy root-level fields; run 'skillterm migrate' to update".to_string());
        }

        warnings
    }
}

impl Default for SkillMetadata {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            license: None,
            compatibility: None,
            allowed_tools: None,
            metadata: HashMap::new(),
            version: None,
            tool_version: None,
            api_version: None,
            generated: None,
            tags: Vec::new(),
            argument_hint: None,
            author: None,
        }
    }
}

/// A loaded skill with metadata and file information
#[derive(Debug, Clone)]
pub struct Skill {
    pub metadata: SkillMetadata,
    pub path: PathBuf,
    pub reference_files: Vec<String>,
    pub total_size: u64,
}

impl Skill {
    /// Load a skill from a directory containing SKILL.md
    pub fn load(skill_dir: &Path) -> Result<Self> {
        let skill_file = skill_dir.join("SKILL.md");

        if !skill_file.exists() {
            anyhow::bail!("SKILL.md not found in {}", skill_dir.display());
        }

        let content = fs::read_to_string(&skill_file)
            .with_context(|| format!("Failed to read {}", skill_file.display()))?;

        let metadata = parse_frontmatter(&content)
            .with_context(|| format!("Failed to parse frontmatter in {}", skill_file.display()))?;

        // Get reference files
        let refs_dir = skill_dir.join("references");
        let reference_files = if refs_dir.exists() {
            fs::read_dir(&refs_dir)?
                .filter_map(|entry| {
                    entry.ok().and_then(|e| {
                        let path = e.path();
                        if path.extension().map_or(false, |ext| ext == "md") {
                            path.file_name()
                                .map(|n| n.to_string_lossy().to_string())
                        } else {
                            None
                        }
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        // Calculate total size
        let total_size = calculate_dir_size(skill_dir)?;

        Ok(Self {
            metadata,
            path: skill_dir.to_path_buf(),
            reference_files,
            total_size,
        })
    }

    /// Load all skills from a skills directory
    pub fn load_all(skills_dir: &Path) -> Result<Vec<Self>> {
        if !skills_dir.exists() {
            return Ok(Vec::new());
        }

        let mut skills = Vec::new();

        for entry in fs::read_dir(skills_dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                let skill_file = path.join("SKILL.md");
                if skill_file.exists() {
                    match Self::load(&path) {
                        Ok(skill) => skills.push(skill),
                        Err(e) => {
                            tracing::warn!(
                                path = %path.display(),
                                error = %e,
                                "Failed to load skill"
                            );
                        }
                    }
                }
            }
        }

        // Sort by name
        skills.sort_by(|a, b| a.metadata.name.cmp(&b.metadata.name));

        Ok(skills)
    }

    /// Get a single skill by name
    pub fn get(name: &str, skills_dir: &Path) -> Result<Self> {
        let skill_dir = skills_dir.join(name);

        if !skill_dir.exists() {
            anyhow::bail!("Skill '{}' not found", name);
        }

        Self::load(&skill_dir)
    }

    /// Get the displayed version (tool-version or api-version or "n/a")
    pub fn displayed_version(&self) -> String {
        self.metadata
            .get_tool_version()
            .or_else(|| self.metadata.get_api_version())
            .unwrap_or_else(|| "n/a".to_string())
    }

    /// Format total size for display
    pub fn size_display(&self) -> String {
        if self.total_size < 1024 {
            format!("{} B", self.total_size)
        } else if self.total_size < 1024 * 1024 {
            format!("{:.1} KB", self.total_size as f64 / 1024.0)
        } else {
            format!("{:.1} MB", self.total_size as f64 / (1024.0 * 1024.0))
        }
    }

    /// Get truncated description for display
    // Retained display helper for compact skill listings; not wired to a
    // command path currently.
    #[allow(dead_code)]
    pub fn short_description(&self) -> String {
        let desc = self.metadata.description.replace('\n', " ");
        if desc.len() > 60 {
            format!("{}...", &desc[..57])
        } else {
            desc
        }
    }

    /// Get tags as comma-separated string
    pub fn tags_display(&self) -> String {
        let tags = self.metadata.get_tags();
        if tags.is_empty() {
            "-".to_string()
        } else if tags.len() > 3 {
            format!(
                "{}, +{}",
                tags[..3].join(", "),
                tags.len() - 3
            )
        } else {
            tags.join(", ")
        }
    }
}

/// Parse YAML frontmatter from markdown content
fn parse_frontmatter(content: &str) -> Result<SkillMetadata> {
    let content = content.trim();

    if !content.starts_with("---") {
        anyhow::bail!("No YAML frontmatter found (must start with ---)");
    }

    // Find the closing ---
    let rest = &content[3..];
    let end_pos = rest
        .find("\n---")
        .ok_or_else(|| anyhow::anyhow!("No closing --- found for frontmatter"))?;

    let yaml_content = &rest[..end_pos].trim();

    let metadata: SkillMetadata = serde_yaml::from_str(yaml_content)
        .with_context(|| "Failed to parse YAML frontmatter")?;

    Ok(metadata)
}

/// Calculate total size of a directory
fn calculate_dir_size(dir: &Path) -> Result<u64> {
    let mut size = 0;

    if dir.is_file() {
        return Ok(fs::metadata(dir)?.len());
    }

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_file() {
            size += fs::metadata(&path)?.len();
        } else if path.is_dir() {
            size += calculate_dir_size(&path)?;
        }
    }

    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_legacy_frontmatter() {
        let content = r#"---
name: test-skill
description: |
  A test skill for unit testing
version: "1.0.0"
tool-version: "2.5.0"
tags:
  - test
  - example
---

# Test Skill

Content here
"#;

        let metadata = parse_frontmatter(content).unwrap();
        assert_eq!(metadata.name, "test-skill");
        assert_eq!(metadata.get_version(), Some("1.0.0".to_string()));
        assert_eq!(metadata.get_tool_version(), Some("2.5.0".to_string()));
        assert_eq!(metadata.get_tags(), vec!["test", "example"]);
        assert!(metadata.has_legacy_fields());
    }

    #[test]
    fn test_parse_spec_compliant_frontmatter() {
        let content = r#"---
name: new-skill
description: A spec-compliant skill
license: MIT
compatibility: Requires git
metadata:
  version: "2.0.0"
  tool-version: "3.0.0"
  author: testauthor
  tags:
    - modern
    - spec
---

# New Skill

Content here
"#;

        let metadata = parse_frontmatter(content).unwrap();
        assert_eq!(metadata.name, "new-skill");
        assert_eq!(metadata.license, Some("MIT".to_string()));
        assert_eq!(metadata.compatibility, Some("Requires git".to_string()));
        assert_eq!(metadata.get_version(), Some("2.0.0".to_string()));
        assert_eq!(metadata.get_tool_version(), Some("3.0.0".to_string()));
        assert_eq!(metadata.get_author(), Some("testauthor".to_string()));
        assert_eq!(metadata.get_tags(), vec!["modern", "spec"]);
        assert!(!metadata.has_legacy_fields());
    }

    #[test]
    fn test_to_spec_compliant() {
        let legacy = SkillMetadata {
            name: "legacy-skill".to_string(),
            description: "A legacy skill".to_string(),
            version: Some("1.0.0".to_string()),
            tool_version: Some("2.0.0".to_string()),
            tags: vec!["old".to_string(), "legacy".to_string()],
            author: Some("testauthor".to_string()),
            ..Default::default()
        };

        assert!(legacy.has_legacy_fields());

        let migrated = legacy.to_spec_compliant();
        assert!(!migrated.has_legacy_fields());
        assert_eq!(migrated.get_version(), Some("1.0.0".to_string()));
        assert_eq!(migrated.get_tool_version(), Some("2.0.0".to_string()));
        assert_eq!(migrated.get_tags(), vec!["old", "legacy"]);
        assert_eq!(migrated.get_author(), Some("testauthor".to_string()));
    }

    #[test]
    fn test_validate_name() {
        let valid = SkillMetadata {
            name: "valid-skill".to_string(),
            description: "A valid skill".to_string(),
            ..Default::default()
        };
        let warnings = valid.validate();
        // No name/description warnings, just legacy field warning
        assert!(!warnings.iter().any(|w| w.contains("name")));

        let invalid_uppercase = SkillMetadata {
            name: "Invalid-Skill".to_string(),
            description: "Has uppercase".to_string(),
            ..Default::default()
        };
        assert!(invalid_uppercase
            .validate()
            .iter()
            .any(|w| w.contains("lowercase")));

        let invalid_start_hyphen = SkillMetadata {
            name: "-invalid".to_string(),
            description: "Starts with hyphen".to_string(),
            ..Default::default()
        };
        assert!(invalid_start_hyphen
            .validate()
            .iter()
            .any(|w| w.contains("start or end")));

        let invalid_consecutive = SkillMetadata {
            name: "invalid--name".to_string(),
            description: "Has consecutive hyphens".to_string(),
            ..Default::default()
        };
        assert!(invalid_consecutive
            .validate()
            .iter()
            .any(|w| w.contains("consecutive")));
    }
}
