//! ClaudeSkillPro (CSP) registry client for skillterm.
//!
//! An async HTTP client for the ClaudeSkillPro public API — the registry that
//! backs `skillterm search`, `skillterm show`, and `skillterm install`.
//!
//! The default API base URL is `https://api.claudeskillspro.com` and can be
//! overridden with the `SKILLTERM_REGISTRY_URL` environment variable.
//!
//! # Endpoints
//!
//! - `GET /v1/marketplace/search?q=<query>&vertical=<opt>` → `Vec<SkillRow>`
//! - `GET /v1/skills?vertical=<opt>` → `Vec<SkillRow>` (browse/list)
//! - `GET /v1/skills/{slug}` → `SkillRow`
//! - `GET /v1/skills/{slug}/download` → [`DownloadInfo`]
//! - `GET /v1/skills/{slug}/evals` → an eval report (see [`RegistryClient::evals`])

use serde::Deserialize;

/// Default ClaudeSkillPro API base URL.
pub const DEFAULT_REGISTRY_URL: &str = "https://api.claudeskillspro.com";

/// Environment variable used to override the registry base URL.
pub const REGISTRY_URL_ENV: &str = "SKILLTERM_REGISTRY_URL";

/// Public marketplace base (human-facing purchase pages).
pub const MARKETPLACE_URL: &str = "https://www.claudeskillspro.com/marketplace";

/// Errors returned by the registry client.
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    /// The underlying HTTP transport failed.
    #[error("registry request failed: {0}")]
    Http(#[from] reqwest::Error),

    /// The requested skill does not exist (HTTP 404).
    #[error("skill '{0}' not found in the ClaudeSkillPro registry")]
    NotFound(String),

    /// The skill is paid and the caller is not entitled (HTTP 402).
    #[error("'{slug}' is a paid skill — purchase it at {url} to install")]
    PaymentRequired {
        /// The skill slug.
        slug: String,
        /// The marketplace purchase URL.
        url: String,
    },

    /// The server returned an unexpected status code.
    #[error("registry returned unexpected status {status} for {url}")]
    UnexpectedStatus {
        /// HTTP status code.
        status: u16,
        /// The request URL.
        url: String,
    },
}

/// A single skill row as returned by the ClaudeSkillPro API.
///
/// Mirrors the JSON contract of the `/v1/marketplace/search`, `/v1/skills`,
/// and `/v1/skills/{slug}` endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SkillRow {
    /// URL-safe unique identifier, e.g. `stripe-refunds`.
    pub slug: String,
    /// Human-readable display name.
    pub name: String,
    /// What the skill does and when to use it.
    pub description: String,
    /// Vertical/domain grouping, e.g. `payments`, `devops`.
    pub vertical: String,
    /// Category within the vertical.
    pub category: String,
    /// Price in cents. `0` means the skill is free.
    pub price_cents: i64,
    /// Skill version string.
    pub version: String,
    /// Whether the skill carries the CSP Verified seal.
    pub verified: bool,
    /// pruf quality score, 0-100.
    pub quality: i16,
    /// Whether the skill is private (self-hosted / entitlement-gated).
    pub private: bool,
    /// Optional eval score, 0-100, when evals have been run.
    #[serde(default)]
    pub eval_score: Option<i16>,
}

impl SkillRow {
    /// `true` when the skill is free (price is zero).
    pub fn is_free(&self) -> bool {
        self.price_cents <= 0
    }

    /// Format the price as `Free` or `$x.xx`.
    pub fn price_display(&self) -> String {
        if self.is_free() {
            "Free".to_string()
        } else {
            format!("${:.2}", self.price_cents as f64 / 100.0)
        }
    }

    /// A compact trust badge: Verified seal plus pruf quality and (if present)
    /// eval score. Example: `✓ Verified q92 e88`.
    pub fn badge(&self) -> String {
        let mut parts = Vec::new();
        if self.verified {
            parts.push("✓ Verified".to_string());
        }
        parts.push(format!("q{}", self.quality));
        if let Some(eval) = self.eval_score {
            parts.push(format!("e{}", eval));
        }
        parts.join(" ")
    }

    /// The public marketplace URL where a paid skill can be purchased.
    pub fn marketplace_url(&self) -> String {
        format!("{MARKETPLACE_URL}/{}", self.slug)
    }
}

/// Result of resolving a skill's download URL.
#[derive(Debug, Clone, Deserialize)]
pub struct DownloadInfo {
    /// The URL of the skill bundle to fetch.
    pub url: String,
    /// Optional version of the resolved bundle.
    #[serde(default)]
    pub version: Option<String>,
    /// Optional integrity checksum (e.g. `sha256:...`).
    #[serde(default)]
    pub checksum: Option<String>,
}

/// Async client for the ClaudeSkillPro registry.
#[derive(Debug, Clone)]
pub struct RegistryClient {
    base_url: String,
    http: reqwest::Client,
}

impl RegistryClient {
    /// Create a client pointed at an explicit base URL.
    ///
    /// Trailing slashes are normalized away so URL joins are predictable.
    pub fn new(base_url: impl Into<String>) -> Self {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        Self {
            base_url,
            http: reqwest::Client::new(),
        }
    }

    /// Create a client using the `SKILLTERM_REGISTRY_URL` environment variable,
    /// falling back to [`DEFAULT_REGISTRY_URL`] (ClaudeSkillPro).
    pub fn from_env() -> Self {
        let base = std::env::var(REGISTRY_URL_ENV)
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_REGISTRY_URL.to_string());
        Self::new(base)
    }

    /// The base URL this client targets.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    // --- URL builders (pure, unit-tested offline) ---

    /// Build the search endpoint URL.
    pub fn search_url(&self, query: &str, vertical: Option<&str>) -> String {
        let mut url = format!(
            "{}/v1/marketplace/search?q={}",
            self.base_url,
            encode_query(query)
        );
        if let Some(v) = vertical.filter(|v| !v.is_empty()) {
            url.push_str(&format!("&vertical={}", encode_query(v)));
        }
        url
    }

    /// Build the browse/list endpoint URL.
    pub fn list_url(&self, vertical: Option<&str>) -> String {
        match vertical.filter(|v| !v.is_empty()) {
            Some(v) => format!("{}/v1/skills?vertical={}", self.base_url, encode_query(v)),
            None => format!("{}/v1/skills", self.base_url),
        }
    }

    /// Build the single-skill detail endpoint URL.
    pub fn get_url(&self, slug: &str) -> String {
        format!("{}/v1/skills/{}", self.base_url, slug)
    }

    /// Build the download endpoint URL.
    pub fn download_endpoint(&self, slug: &str) -> String {
        format!("{}/v1/skills/{}/download", self.base_url, slug)
    }

    /// Build the evals endpoint URL.
    pub fn evals_url(&self, slug: &str) -> String {
        format!("{}/v1/skills/{}/evals", self.base_url, slug)
    }

    // --- Async API ---

    /// Search the ClaudeSkillPro marketplace.
    pub async fn search(
        &self,
        query: &str,
        vertical: Option<&str>,
    ) -> Result<Vec<SkillRow>, RegistryError> {
        let url = self.search_url(query, vertical);
        self.get_json(&url).await
    }

    /// Browse/list skills, optionally filtered by vertical.
    pub async fn list(&self, vertical: Option<&str>) -> Result<Vec<SkillRow>, RegistryError> {
        let url = self.list_url(vertical);
        self.get_json(&url).await
    }

    /// Fetch a single skill by slug.
    pub async fn get(&self, slug: &str) -> Result<SkillRow, RegistryError> {
        let url = self.get_url(slug);
        let resp = self.http.get(&url).send().await?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(RegistryError::NotFound(slug.to_string()));
        }
        let resp = resp.error_for_status()?;
        Ok(resp.json().await?)
    }

    /// Resolve the bundle download URL for a skill.
    ///
    /// Free skills return 200 with a [`DownloadInfo`]. Paid skills without an
    /// entitlement return HTTP 402, which is surfaced as
    /// [`RegistryError::PaymentRequired`] carrying the marketplace purchase URL.
    pub async fn download_url(&self, slug: &str) -> Result<DownloadInfo, RegistryError> {
        let url = self.download_endpoint(slug);
        let resp = self.http.get(&url).send().await?;
        let status = resp.status();
        match status {
            reqwest::StatusCode::OK => Ok(resp.json().await?),
            reqwest::StatusCode::PAYMENT_REQUIRED => Err(RegistryError::PaymentRequired {
                slug: slug.to_string(),
                url: format!("{MARKETPLACE_URL}/{slug}"),
            }),
            reqwest::StatusCode::NOT_FOUND => Err(RegistryError::NotFound(slug.to_string())),
            other => Err(RegistryError::UnexpectedStatus {
                status: other.as_u16(),
                url,
            }),
        }
    }

    /// Fetch the raw eval report JSON for a skill (optional surface).
    pub async fn evals(&self, slug: &str) -> Result<serde_json::Value, RegistryError> {
        let url = self.evals_url(slug);
        let resp = self.http.get(&url).send().await?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(RegistryError::NotFound(slug.to_string()));
        }
        let resp = resp.error_for_status()?;
        Ok(resp.json().await?)
    }

    /// Fetch the raw bundle bytes from a resolved download URL.
    pub async fn fetch_bundle(&self, url: &str) -> Result<Vec<u8>, RegistryError> {
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.bytes().await?.to_vec())
    }

    async fn get_json<T: serde::de::DeserializeOwned>(
        &self,
        url: &str,
    ) -> Result<T, RegistryError> {
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.json().await?)
    }
}

impl Default for RegistryClient {
    fn default() -> Self {
        Self::from_env()
    }
}

/// Minimal percent-encoding for query values (space and a few reserved chars).
///
/// Kept dependency-free and deterministic for offline testing.
fn encode_query(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push_str("%20"),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// Format a slice of [`SkillRow`]s as a compact, aligned search-results table.
///
/// Columns: name, vertical, price, and a Verified/quality/eval badge.
pub fn format_search_table(rows: &[SkillRow]) -> String {
    if rows.is_empty() {
        return "No matching skills found in the ClaudeSkillPro registry.".to_string();
    }

    let name_w = rows
        .iter()
        .map(|r| r.name.len())
        .chain(std::iter::once("NAME".len()))
        .max()
        .unwrap_or(4)
        .min(32);
    let vert_w = rows
        .iter()
        .map(|r| r.vertical.len())
        .chain(std::iter::once("VERTICAL".len()))
        .max()
        .unwrap_or(8)
        .min(16);
    let price_w = rows
        .iter()
        .map(|r| r.price_display().len())
        .chain(std::iter::once("PRICE".len()))
        .max()
        .unwrap_or(5);

    let mut out = String::new();
    out.push_str(&format!(
        "{:<name_w$}  {:<vert_w$}  {:<price_w$}  {}\n",
        "NAME",
        "VERTICAL",
        "PRICE",
        "TRUST",
        name_w = name_w,
        vert_w = vert_w,
        price_w = price_w,
    ));
    for row in rows {
        let name = truncate(&row.name, name_w);
        let vertical = truncate(&row.vertical, vert_w);
        out.push_str(&format!(
            "{:<name_w$}  {:<vert_w$}  {:<price_w$}  {}\n",
            name,
            vertical,
            row.price_display(),
            row.badge(),
            name_w = name_w,
            vert_w = vert_w,
            price_w = price_w,
        ));
    }
    out
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else if max <= 1 {
        s.chars().take(max).collect()
    } else {
        let head: String = s.chars().take(max - 1).collect();
        format!("{head}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{
        "slug": "stripe-refunds",
        "name": "Stripe Refunds",
        "description": "Issue and reconcile Stripe refunds safely.",
        "vertical": "payments",
        "category": "billing",
        "price_cents": 1999,
        "version": "1.2.0",
        "verified": true,
        "quality": 92,
        "private": false,
        "eval_score": 88
    }"#;

    #[test]
    fn deserializes_skill_row_fixture() {
        let row: SkillRow = serde_json::from_str(FIXTURE).unwrap();
        assert_eq!(row.slug, "stripe-refunds");
        assert_eq!(row.name, "Stripe Refunds");
        assert_eq!(row.vertical, "payments");
        assert_eq!(row.category, "billing");
        assert_eq!(row.price_cents, 1999);
        assert_eq!(row.version, "1.2.0");
        assert!(row.verified);
        assert_eq!(row.quality, 92);
        assert!(!row.private);
        assert_eq!(row.eval_score, Some(88));
    }

    #[test]
    fn deserializes_row_without_eval_score() {
        let json = r#"{
            "slug": "jq-basics",
            "name": "jq Basics",
            "description": "Query JSON with jq.",
            "vertical": "devtools",
            "category": "cli",
            "price_cents": 0,
            "version": "0.1.0",
            "verified": false,
            "quality": 70,
            "private": false
        }"#;
        let row: SkillRow = serde_json::from_str(json).unwrap();
        assert!(row.eval_score.is_none());
        assert!(row.is_free());
    }

    #[test]
    fn price_display_free_and_paid() {
        let mut row: SkillRow = serde_json::from_str(FIXTURE).unwrap();
        assert_eq!(row.price_display(), "$19.99");
        row.price_cents = 0;
        assert_eq!(row.price_display(), "Free");
        row.price_cents = 500;
        assert_eq!(row.price_display(), "$5.00");
    }

    #[test]
    fn badge_includes_verified_quality_and_eval() {
        let row: SkillRow = serde_json::from_str(FIXTURE).unwrap();
        assert_eq!(row.badge(), "✓ Verified q92 e88");

        let mut plain = row.clone();
        plain.verified = false;
        plain.eval_score = None;
        assert_eq!(plain.badge(), "q92");
    }

    #[test]
    fn marketplace_url_built_from_slug() {
        let row: SkillRow = serde_json::from_str(FIXTURE).unwrap();
        assert_eq!(
            row.marketplace_url(),
            "https://www.claudeskillspro.com/marketplace/stripe-refunds"
        );
    }

    #[test]
    fn urls_built_from_base() {
        let client = RegistryClient::new("https://api.claudeskillspro.com/");
        // Trailing slash normalized.
        assert_eq!(client.base_url(), "https://api.claudeskillspro.com");
        assert_eq!(
            client.search_url("stripe refunds", None),
            "https://api.claudeskillspro.com/v1/marketplace/search?q=stripe%20refunds"
        );
        assert_eq!(
            client.search_url("stripe", Some("payments")),
            "https://api.claudeskillspro.com/v1/marketplace/search?q=stripe&vertical=payments"
        );
        assert_eq!(
            client.list_url(None),
            "https://api.claudeskillspro.com/v1/skills"
        );
        assert_eq!(
            client.list_url(Some("devops")),
            "https://api.claudeskillspro.com/v1/skills?vertical=devops"
        );
        assert_eq!(
            client.get_url("stripe-refunds"),
            "https://api.claudeskillspro.com/v1/skills/stripe-refunds"
        );
        assert_eq!(
            client.download_endpoint("stripe-refunds"),
            "https://api.claudeskillspro.com/v1/skills/stripe-refunds/download"
        );
        assert_eq!(
            client.evals_url("stripe-refunds"),
            "https://api.claudeskillspro.com/v1/skills/stripe-refunds/evals"
        );
    }

    #[test]
    fn from_env_defaults_to_claudeskillspro() {
        // Ensure no override leaks in from the test environment.
        unsafe {
            std::env::remove_var(REGISTRY_URL_ENV);
        }
        let client = RegistryClient::from_env();
        assert_eq!(client.base_url(), "https://api.claudeskillspro.com");
    }

    #[test]
    fn download_info_deserializes() {
        let json = r#"{"url":"https://cdn.example.com/bundle.tar.gz","version":"1.2.0"}"#;
        let info: DownloadInfo = serde_json::from_str(json).unwrap();
        assert_eq!(info.url, "https://cdn.example.com/bundle.tar.gz");
        assert_eq!(info.version.as_deref(), Some("1.2.0"));
        assert!(info.checksum.is_none());
    }

    #[test]
    fn search_table_formats_rows() {
        let rows: Vec<SkillRow> = vec![
            serde_json::from_str(FIXTURE).unwrap(),
            serde_json::from_str(
                r#"{"slug":"jq-basics","name":"jq Basics","description":"d","vertical":"devtools","category":"cli","price_cents":0,"version":"0.1.0","verified":false,"quality":70,"private":false}"#,
            )
            .unwrap(),
        ];
        let table = format_search_table(&rows);
        assert!(table.contains("NAME"));
        assert!(table.contains("VERTICAL"));
        assert!(table.contains("PRICE"));
        assert!(table.contains("Stripe Refunds"));
        assert!(table.contains("$19.99"));
        assert!(table.contains("✓ Verified"));
        assert!(table.contains("Free"));
    }

    #[test]
    fn empty_search_table_message() {
        assert!(format_search_table(&[]).contains("No matching skills"));
    }
}
