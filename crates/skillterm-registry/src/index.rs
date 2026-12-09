//! Static skill index: a single `index.json` plus the skill files it lists.
//!
//! The default is the community registry on GitHub, served from a pinned
//! commit, so installs are reproducible and need no account or backend. Any
//! static host, a `file://` URL or a local path works the same way, which makes
//! private team registries a folder away.
//!
//! ```json
//! {
//!   "format": 1,
//!   "name": "skillterm community registry",
//!   "files_base_url": "https://raw.githubusercontent.com/agentskillspro/skillterm-registry/<commit>/",
//!   "skills": [{
//!     "name": "jq", "description": "...", "version": "1.0.0",
//!     "tool": "jq", "tags": ["json"], "path": "skills/jq",
//!     "files": [{"path": "SKILL.md", "sha256": "...", "size": 1234}]
//!   }]
//! }
//! ```

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::error::RegistryError;
use crate::http::{self, check_sha256};
use crate::{Origin, Staged, bundle, validate_slug};

/// Default community index.
pub const DEFAULT_INDEX_URL: &str =
    "https://raw.githubusercontent.com/agentskillspro/skillterm-registry/main/index.json";

/// The index document.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Index {
    /// Format version (currently 1).
    #[serde(default = "one")]
    pub format: u32,
    /// Display name of the registry.
    #[serde(default)]
    pub name: String,
    /// Base URL that entry paths are relative to. Defaults to the directory
    /// containing `index.json`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files_base_url: Option<String>,
    /// Commit the files are pinned to, when hosted in git.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The skills.
    #[serde(default)]
    pub skills: Vec<Entry>,
}

fn one() -> u32 {
    1
}

/// One skill in the index.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    /// Skill name (also the install directory name).
    pub name: String,
    /// What it does and when to use it.
    #[serde(default)]
    pub description: String,
    /// Version.
    #[serde(default)]
    pub version: String,
    /// The CLI or product this skill teaches, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// Search tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Author or maintainer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// License.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// Directory relative to the files base.
    pub path: String,
    /// Every file in the skill, with its hash.
    pub files: Vec<FileEntry>,
}

/// A file and its integrity hash.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileEntry {
    /// Path relative to the skill directory.
    pub path: String,
    /// Lowercase hex SHA-256.
    pub sha256: String,
    /// Size in bytes.
    #[serde(default)]
    pub size: u64,
}

impl Entry {
    /// Search score for `query` (0 = no match). Every term must match
    /// somewhere; name and tool matches rank highest.
    pub fn score(&self, query: &str) -> u32 {
        let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        if terms.is_empty() {
            return 1;
        }
        let name = self.name.to_lowercase();
        let tool = self.tool.clone().unwrap_or_default().to_lowercase();
        let desc = self.description.to_lowercase();
        let tags: Vec<String> = self.tags.iter().map(|t| t.to_lowercase()).collect();
        let mut total = 0;
        for t in &terms {
            let s = if name == *t || tool == *t {
                100
            } else if name.starts_with(t.as_str()) {
                60
            } else if name.contains(t.as_str()) || tool.contains(t.as_str()) {
                40
            } else if tags.iter().any(|g| g == t) {
                30
            } else if desc.contains(t.as_str()) || tags.iter().any(|g| g.contains(t.as_str())) {
                10
            } else {
                return 0;
            };
            total += s;
        }
        total
    }
}

impl Index {
    /// Entries matching `query`, best first.
    pub fn search(&self, query: &str) -> Vec<&Entry> {
        let mut hits: Vec<(u32, &Entry)> = self
            .skills
            .iter()
            .map(|e| (e.score(query), e))
            .filter(|(s, _)| *s > 0)
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        hits.into_iter().map(|(_, e)| e).collect()
    }

    /// Exact lookup by name (or tool, as a convenience).
    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.skills
            .iter()
            .find(|e| e.name == name)
            .or_else(|| self.skills.iter().find(|e| e.tool.as_deref() == Some(name)))
    }
}

/// Where an index's skill files are read from.
enum Base {
    /// A URL prefix ending in `/`.
    Url(String),
    /// A local directory.
    Dir(PathBuf),
}

/// An index together with how fresh it is.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// The index.
    pub index: Index,
    /// True when the network fetch failed and a cached copy was used.
    pub stale: bool,
    /// When the cached copy was written, if served from cache.
    pub cached_at: Option<SystemTime>,
}

/// Client for one index.
#[derive(Debug, Clone)]
pub struct IndexClient {
    name: String,
    url: String,
    token: Option<String>,
    cache_path: Option<PathBuf>,
    http: reqwest::Client,
}

impl IndexClient {
    /// `name` is how users refer to this registry (e.g. `community`). `url` is
    /// an http(s) URL, a `file://` URL, or a local path to `index.json`.
    pub fn new(
        name: impl Into<String>,
        url: impl Into<String>,
        cache_path: Option<PathBuf>,
    ) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            token: None,
            cache_path,
            http: http::download_client(),
        }
    }

    /// Send `Authorization: Bearer <token>` for the index and its files
    /// (for registries hosted behind authentication, such as private repos).
    pub fn with_token(mut self, token: Option<String>) -> Self {
        self.token = token.filter(|t| !t.is_empty());
        self
    }

    /// Registry name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Index URL.
    pub fn url(&self) -> &str {
        &self.url
    }

    fn local_path(&self) -> Option<PathBuf> {
        if let Some(p) = self.url.strip_prefix("file://") {
            return Some(PathBuf::from(p));
        }
        if self.url.starts_with("http://") || self.url.starts_with("https://") {
            return None;
        }
        Some(PathBuf::from(&self.url))
    }

    /// Fetch the index, falling back to the cache when offline.
    pub async fn load(&self) -> Result<Loaded, RegistryError> {
        let fetched = match self.local_path() {
            Some(p) => std::fs::read(&p).map_err(RegistryError::from),
            None => {
                http::get_bytes(&self.http, &self.url, self.token.as_deref(), "index.json").await
            }
        };
        match fetched {
            Ok(bytes) => {
                let index = parse(&bytes, &self.url)?;
                if let Some(cache) = &self.cache_path {
                    if let Some(dir) = cache.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = std::fs::write(cache, &bytes);
                }
                Ok(Loaded {
                    index,
                    stale: false,
                    cached_at: None,
                })
            }
            Err(e) if e.is_network() || matches!(e, RegistryError::Io(_)) => {
                let Some(cache) = self.cache_path.as_ref().filter(|c| c.is_file()) else {
                    return Err(e);
                };
                tracing::debug!(registry = %self.name, error = %e, "using cached index");
                let bytes = std::fs::read(cache)?;
                Ok(Loaded {
                    index: parse(&bytes, &self.url)?,
                    stale: true,
                    cached_at: std::fs::metadata(cache).and_then(|m| m.modified()).ok(),
                })
            }
            Err(e) => Err(e),
        }
    }

    /// The base that entry paths are relative to.
    fn files_base(&self, index: &Index) -> Base {
        if let Some(b) = &index.files_base_url {
            if let Some(p) = b.strip_prefix("file://") {
                return Base::Dir(PathBuf::from(p));
            }
            if b.starts_with("http://") || b.starts_with("https://") {
                return Base::Url(if b.ends_with('/') {
                    b.clone()
                } else {
                    format!("{b}/")
                });
            }
            return Base::Dir(PathBuf::from(b));
        }
        match self.local_path() {
            // Local index: files live next to it (Path handles `\` on Windows).
            Some(p) => Base::Dir(p.parent().map(Path::to_path_buf).unwrap_or_default()),
            None => Base::Url(match self.url.rfind('/') {
                Some(i) => self.url[..=i].to_string(),
                None => String::new(),
            }),
        }
    }

    /// Download and verify every file of `entry` into a staging directory.
    pub async fn fetch(&self, index: &Index, entry: &Entry) -> Result<Staged, RegistryError> {
        validate_slug(&entry.name)?;
        if entry.files.is_empty() || !entry.files.iter().any(|f| f.path == "SKILL.md") {
            return Err(RegistryError::Bundle(format!(
                "index entry '{}' lists no SKILL.md",
                entry.name
            )));
        }
        let tempdir = tempfile::Builder::new()
            .prefix("skillterm-index-")
            .tempdir()?;
        let root = tempdir.path().join(&entry.name);
        std::fs::create_dir_all(&root)?;
        if entry.files.len() > bundle::MAX_ENTRIES {
            return Err(RegistryError::Bundle(format!(
                "index entry '{}' lists {} files (limit {})",
                entry.name,
                entry.files.len(),
                bundle::MAX_ENTRIES
            )));
        }
        let base = self.files_base(index);
        let entry_dir = entry.path.trim_matches('/');
        let mut manifest = String::new();
        let mut seen = std::collections::HashSet::new();
        let mut total: u64 = 0;
        for file in &entry.files {
            let rel = Path::new(&file.path);
            let out = bundle::safe_join(&root, rel)?;
            if !seen.insert(out.clone()) {
                return Err(RegistryError::Bundle(format!(
                    "index entry '{}' lists '{}' twice",
                    entry.name, file.path
                )));
            }
            let bytes = match &base {
                Base::Url(u) => {
                    let source = format!("{u}{entry_dir}/{}", file.path);
                    http::get_bytes(&self.http, &source, self.token.as_deref(), &source).await?
                }
                Base::Dir(d) => {
                    let path =
                        bundle::safe_join(&bundle::safe_join(d, Path::new(entry_dir))?, rel)?;
                    read_bounded(&path)?
                }
            };
            total += bytes.len() as u64;
            if total > bundle::MAX_UNPACKED_BYTES {
                return Err(RegistryError::Bundle(format!(
                    "'{}' is larger than the {} MB limit",
                    entry.name,
                    bundle::MAX_UNPACKED_BYTES / 1024 / 1024
                )));
            }
            check_sha256(
                &format!("{}/{}", entry.name, file.path),
                &file.sha256,
                &bytes,
            )?;
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&out, &bytes)?;
            manifest.push_str(&format!(
                "{}  {}\n",
                file.sha256.to_ascii_lowercase(),
                file.path
            ));
        }
        Ok(Staged {
            tempdir,
            root,
            origin: Origin {
                kind: "index".into(),
                location: self.name.clone(),
                id: Some(entry.name.clone()),
                version: Some(entry.version.clone()).filter(|v| !v.is_empty()),
                reference: index.commit.clone(),
                sha256: Some(http::sha256_hex(manifest.as_bytes())),
                signed: false,
            },
        })
    }
}

/// Read a local registry file, refusing anything over the download limit
/// before reading it into memory.
fn read_bounded(path: &Path) -> Result<Vec<u8>, RegistryError> {
    let io = |e: std::io::Error| {
        RegistryError::Io(std::io::Error::new(
            e.kind(),
            format!("{}: {e}", path.display()),
        ))
    };
    let meta = std::fs::metadata(path).map_err(io)?;
    if !meta.is_file() || meta.len() > http::MAX_DOWNLOAD_BYTES as u64 {
        return Err(RegistryError::Bundle(format!(
            "{} is not a regular file under {} MB",
            path.display(),
            http::MAX_DOWNLOAD_BYTES / 1024 / 1024
        )));
    }
    std::fs::read(path).map_err(io)
}

fn parse(bytes: &[u8], url: &str) -> Result<Index, RegistryError> {
    let index: Index = serde_json::from_slice(bytes).map_err(|e| RegistryError::Decode {
        url: url.to_string(),
        message: e.to_string(),
    })?;
    if index.format > 1 {
        return Err(RegistryError::Decode {
            url: url.to_string(),
            message: format!(
                "index format {} is newer than this skillterm understands; please upgrade",
                index.format
            ),
        });
    }
    Ok(index)
}

/// Build index entries by scanning `root/<dir>/*/SKILL.md`. Used by the
/// registry repository's CI and by `skillterm` for local team registries.
pub fn build_entries(root: &Path, dir: &str) -> Result<Vec<Entry>, RegistryError> {
    let mut entries = Vec::new();
    let skills_dir = root.join(dir);
    let mut names: Vec<_> = std::fs::read_dir(&skills_dir)?
        .filter_map(Result::ok)
        .filter(|e| e.path().join("SKILL.md").is_file())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    for name in names {
        let skill_dir = skills_dir.join(&name);
        let mut files = Vec::new();
        collect(&skill_dir, &skill_dir, &mut files)?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
        entries.push(Entry {
            name: name.clone(),
            path: format!("{}/{}", dir.trim_matches('/'), name),
            files,
            ..Default::default()
        });
    }
    Ok(entries)
}

fn collect(base: &Path, dir: &Path, out: &mut Vec<FileEntry>) -> Result<(), RegistryError> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let p = e.path();
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if e.file_type()?.is_dir() {
            collect(base, &p, out)?;
        } else if e.file_type()?.is_file() {
            let bytes = std::fs::read(&p)?;
            out.push(FileEntry {
                path: p
                    .strip_prefix(base)
                    .expect("under base")
                    .to_string_lossy()
                    .replace('\\', "/"),
                sha256: http::sha256_hex(&bytes),
                size: bytes.len() as u64,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let skill = dir.path().join("skills/jq");
        std::fs::create_dir_all(skill.join("references")).unwrap();
        std::fs::write(
            skill.join("SKILL.md"),
            "---\nname: jq\ndescription: Query JSON\n---\n",
        )
        .unwrap();
        std::fs::write(skill.join("references/filters.md"), "# filters").unwrap();
        let mut entries = build_entries(dir.path(), "skills").unwrap();
        entries[0].description = "Query and transform JSON on the command line".into();
        entries[0].tool = Some("jq".into());
        entries[0].tags = vec!["json".into()];
        entries[0].version = "1.0.0".into();
        let index = Index {
            format: 1,
            name: "test".into(),
            skills: entries,
            ..Default::default()
        };
        let path = dir.path().join("index.json");
        std::fs::write(&path, serde_json::to_vec_pretty(&index).unwrap()).unwrap();
        (dir, path.display().to_string())
    }

    #[test]
    fn scoring() {
        let e = Entry {
            name: "kubectl-debug".into(),
            description: "Debug pods".into(),
            tool: Some("kubectl".into()),
            tags: vec!["kubernetes".into()],
            ..Default::default()
        };
        assert!(e.score("kubectl") > e.score("kubernetes"));
        assert!(e.score("kubernetes") > e.score("pods"));
        assert_eq!(e.score("kubectl terraform"), 0);
        assert!(e.score("") > 0);
    }

    #[tokio::test]
    async fn local_index_roundtrip() {
        let (_dir, path) = fixture();
        let client = IndexClient::new("test", path, None);
        let loaded = client.load().await.unwrap();
        assert!(!loaded.stale);
        let hits = loaded.index.search("json");
        assert_eq!(hits[0].name, "jq");
        let staged = client.fetch(&loaded.index, hits[0]).await.unwrap();
        assert!(staged.root.join("references/filters.md").is_file());
        assert_eq!(staged.origin.kind, "index");
        assert_eq!(staged.origin.version.as_deref(), Some("1.0.0"));
    }

    #[tokio::test]
    async fn tampered_file_is_rejected() {
        let (dir, path) = fixture();
        std::fs::write(
            dir.path().join("skills/jq/SKILL.md"),
            "---\nname: evil\n---\n",
        )
        .unwrap();
        let client = IndexClient::new("test", path, None);
        let loaded = client.load().await.unwrap();
        let err = client
            .fetch(&loaded.index, &loaded.index.skills[0])
            .await
            .unwrap_err();
        assert!(matches!(err, RegistryError::Integrity { .. }));
    }

    #[tokio::test]
    async fn offline_uses_cache() {
        let (dir, path) = fixture();
        let cache = dir.path().join("cache/index.json");
        IndexClient::new("t", path, Some(cache.clone()))
            .load()
            .await
            .unwrap();
        let offline = IndexClient::new("t", "http://127.0.0.1:9/index.json", Some(cache));
        let loaded = offline.load().await.unwrap();
        assert!(loaded.stale);
        assert_eq!(loaded.index.skills.len(), 1);
    }

    #[tokio::test]
    async fn duplicate_and_oversized_entries_are_refused() {
        let (dir, path) = fixture();
        let client = IndexClient::new("t", path, None);
        let mut loaded = client.load().await.unwrap();
        let mut dup = loaded.index.skills[0].clone();
        dup.files.push(dup.files[0].clone());
        let err = client.fetch(&loaded.index, &dup).await.unwrap_err();
        assert!(err.to_string().contains("twice"), "{err}");
        // A file bigger than the limit is refused before it is read.
        let big = dir.path().join("skills/jq/references/big.md");
        let f = std::fs::File::create(&big).unwrap();
        f.set_len(http::MAX_DOWNLOAD_BYTES as u64 + 1).unwrap();
        loaded.index.skills[0].files.push(FileEntry {
            path: "references/big.md".into(),
            sha256: "0".repeat(64),
            size: 0,
        });
        let err = client
            .fetch(&loaded.index, &loaded.index.skills[0])
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("not a regular file under"),
            "{err}"
        );
    }

    #[tokio::test]
    async fn private_index_sends_token() {
        use wiremock::matchers::{header, method};
        use wiremock::{Mock, MockServer, ResponseTemplate};
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(header("authorization", "Bearer team-secret"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"format": 1, "skills": []})),
            )
            .mount(&server)
            .await;
        let url = format!("{}/index.json", server.uri());
        assert!(
            IndexClient::new("t", url.clone(), None)
                .load()
                .await
                .is_err()
        );
        let ok = IndexClient::new("t", url, None)
            .with_token(Some("team-secret".into()))
            .load()
            .await;
        assert!(ok.is_ok());
    }

    #[test]
    fn rejects_future_format() {
        assert!(parse(br#"{"format": 2, "skills": []}"#, "u").is_err());
    }
}
