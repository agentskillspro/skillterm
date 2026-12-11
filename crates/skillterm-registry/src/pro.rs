//! AgentSkillsPro API client.
//!
//! Anonymous by default. A token from `skillterm auth login` is sent as a
//! Bearer header when present, which unlocks paid skills you own and
//! publishing.
//!
//! Endpoints used:
//! - `GET  /v1/marketplace/search?q=&vertical=` → `[SkillRow]`
//! - `GET  /v1/skills/{slug}` → `SkillRow`
//! - `GET  /v1/skills/{slug}/download[?version=]` → [`DownloadInfo`] (402 when paid)
//! - `GET  /v1/skills/{slug}/evals`
//! - `POST /v1/skills/check-updates`
//! - `GET  /.well-known/asp-pubkey.json`
//! - `POST /v1/auth/device/start`, `POST /v1/auth/device/poll`
//! - `POST /v1/marketplace/listings`, `.../{slug}/bundle`, `.../{slug}/bundle/confirm`

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::RegistryError;
use crate::http::{self, encode, status_error};
use crate::verify::{self, KeyDocument};
use crate::{Origin, Staged, bundle, validate_slug};

/// Default API base URL.
pub const DEFAULT_URL: &str = "https://api.agentskillspro.com";
/// Human-facing marketplace, for purchase links.
pub const MARKETPLACE_URL: &str = "https://www.agentskillspro.com/marketplace";

/// A skill as listed by the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillRow {
    /// Unique slug, e.g. `stripe-refunds`.
    pub slug: String,
    /// Display name.
    pub name: String,
    /// What it does and when to use it.
    #[serde(default)]
    pub description: String,
    /// Vertical, e.g. `payments`.
    #[serde(default)]
    pub vertical: String,
    /// Category within the vertical.
    #[serde(default)]
    pub category: String,
    /// Price in cents; 0 is free.
    #[serde(default)]
    pub price_cents: i64,
    /// Version string.
    #[serde(default)]
    pub version: String,
    /// Carries the AgentSkillsPro Verified seal.
    #[serde(default)]
    pub verified: bool,
    /// Quality score, 0-100.
    #[serde(default)]
    pub quality: i16,
    /// Private (entitlement-gated) listing.
    #[serde(default)]
    pub private: bool,
    /// Eval score, 0-100, when evals have run.
    #[serde(default)]
    pub eval_score: Option<i16>,
}

impl SkillRow {
    /// True when free.
    pub fn is_free(&self) -> bool {
        self.price_cents <= 0
    }

    /// `Free` or `$x.xx`.
    pub fn price_display(&self) -> String {
        if self.is_free() {
            "Free".into()
        } else {
            format!("${:.2}", self.price_cents as f64 / 100.0)
        }
    }

    /// Where to buy it.
    pub fn marketplace_url(&self) -> String {
        format!("{MARKETPLACE_URL}/{}", self.slug)
    }
}

/// Response of the download endpoint.
#[derive(Debug, Clone, Deserialize)]
pub struct DownloadInfo {
    /// The skill slug.
    pub slug: String,
    /// Bundle version.
    pub version: String,
    /// Short-lived URL of the `.tar.zst` bundle.
    pub bundle_url: String,
    /// Lowercase hex SHA-256 of the bundle, when known.
    #[serde(default)]
    pub sha256: Option<String>,
    /// Seconds until `bundle_url` expires.
    #[serde(default)]
    pub expires_in: Option<u64>,
    /// Base64 Ed25519 signature over [`verify::bundle_message`].
    #[serde(default)]
    pub signature: Option<String>,
    /// Key that produced `signature`.
    #[serde(default)]
    pub key_id: Option<String>,
}

/// One row of a check-updates response.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct UpdateRow {
    /// Slug.
    pub slug: String,
    /// The version sent.
    pub installed: String,
    /// Latest available version.
    #[serde(default)]
    pub latest: Option<String>,
    /// Whether `latest` is newer.
    #[serde(default)]
    pub update_available: bool,
    /// The slug is not in the registry (or is private to someone else).
    #[serde(default)]
    pub unknown: bool,
}

/// Device-login start response.
#[derive(Debug, Clone, Deserialize)]
pub struct DeviceStart {
    /// Secret polled by the CLI; never shown.
    pub device_code: String,
    /// Short code the human enters.
    pub user_code: String,
    /// Where to enter it.
    pub verification_uri: String,
    /// Seconds between polls.
    pub interval: u64,
    /// Seconds until expiry.
    pub expires_in: u64,
}

/// Device-login poll result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DevicePoll {
    /// Approved.
    Granted {
        /// Bearer token.
        token: String,
        /// Workspace the token belongs to.
        workspace_id: Option<String>,
    },
    /// Not yet approved.
    Pending,
    /// Polling too fast; wait this many seconds.
    SlowDown(u64),
    /// The user declined.
    Denied,
    /// The code expired.
    Expired,
}

/// Fields for publishing a listing.
#[derive(Debug, Clone, Serialize)]
pub struct Listing {
    /// Slug.
    pub slug: String,
    /// Display name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Vertical.
    pub vertical: String,
    /// Category.
    pub category: String,
    /// Price in cents (0 = free).
    pub price_cents: i64,
    /// Version.
    pub version: String,
    /// Private listing (Enterprise).
    pub private: bool,
}

/// Result of a successful publish.
#[derive(Debug, Clone, Deserialize)]
pub struct Published {
    /// Slug.
    pub slug: String,
    /// Version.
    pub version: String,
    /// Server-computed SHA-256.
    pub sha256: String,
    /// Bundle size in bytes.
    pub bytes: u64,
    /// Security scan status.
    #[serde(default)]
    pub scan: String,
}

/// How strictly to verify a download.
#[derive(Debug, Clone, Copy, Default)]
pub struct Trust<'a> {
    /// Keys to trust instead of the server's published keys (authoritative).
    pub keys: Option<&'a KeyDocument>,
    /// Require a valid signature even if the server publishes no keys.
    pub require_signature: bool,
}

/// AgentSkillsPro API client.
#[derive(Debug, Clone)]
pub struct ProClient {
    base_url: String,
    token: Option<String>,
    http: reqwest::Client,
    downloads: reqwest::Client,
}

impl ProClient {
    /// Create a client. `token` is the optional login token.
    pub fn new(base_url: impl Into<String>, token: Option<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            token: token.filter(|t| !t.is_empty()),
            http: http::api_client(),
            downloads: http::download_client(),
        }
    }

    /// The API base URL.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// True when a login token is set.
    pub fn is_logged_in(&self) -> bool {
        self.token.is_some()
    }

    fn get(&self, url: &str) -> reqwest::RequestBuilder {
        let rb = self.http.get(url);
        match &self.token {
            Some(t) => rb.bearer_auth(t),
            None => rb,
        }
    }

    fn post(&self, url: &str) -> reqwest::RequestBuilder {
        let rb = self.http.post(url);
        match &self.token {
            Some(t) => rb.bearer_auth(t),
            None => rb,
        }
    }

    async fn json<T: serde::de::DeserializeOwned>(
        &self,
        rb: reqwest::RequestBuilder,
        url: &str,
        not_found: &str,
    ) -> Result<T, RegistryError> {
        let resp = rb
            .send()
            .await
            .map_err(|e| RegistryError::network(url, e))?;
        let status = resp.status().as_u16();
        let text = resp
            .text()
            .await
            .map_err(|e| RegistryError::network(url, e))?;
        if status == 404 {
            return Err(RegistryError::NotFound(not_found.to_string()));
        }
        if !(200..300).contains(&status) {
            return Err(status_error(status, url, &text));
        }
        serde_json::from_str(&text).map_err(|e| RegistryError::Decode {
            url: url.to_string(),
            message: e.to_string(),
        })
    }

    /// Search the marketplace.
    pub async fn search(
        &self,
        query: &str,
        vertical: Option<&str>,
    ) -> Result<Vec<SkillRow>, RegistryError> {
        let mut url = format!(
            "{}/v1/marketplace/search?q={}",
            self.base_url,
            encode(query)
        );
        if let Some(v) = vertical.filter(|v| !v.is_empty()) {
            url.push_str(&format!("&vertical={}", encode(v)));
        }
        self.json(self.get(&url), &url, query).await
    }

    /// Fetch one skill.
    pub async fn get_skill(&self, slug: &str) -> Result<SkillRow, RegistryError> {
        validate_slug(slug)?;
        let url = format!("{}/v1/skills/{}", self.base_url, encode(slug));
        self.json(self.get(&url), &url, slug).await
    }

    /// Fetch the eval report (public).
    pub async fn evals(&self, slug: &str) -> Result<Value, RegistryError> {
        validate_slug(slug)?;
        let url = format!("{}/v1/skills/{}/evals", self.base_url, encode(slug));
        self.json(self.get(&url), &url, slug).await
    }

    /// Resolve the download for `slug`, optionally pinned to `version`.
    pub async fn download_info(
        &self,
        slug: &str,
        version: Option<&str>,
    ) -> Result<DownloadInfo, RegistryError> {
        validate_slug(slug)?;
        let mut url = format!("{}/v1/skills/{}/download", self.base_url, encode(slug));
        if let Some(v) = version {
            url.push_str(&format!("?version={}", encode(v)));
        }
        let resp = self
            .get(&url)
            .send()
            .await
            .map_err(|e| RegistryError::network(&url, e))?;
        let status = resp.status().as_u16();
        let text = resp
            .text()
            .await
            .map_err(|e| RegistryError::network(&url, e))?;
        match status {
            200 => serde_json::from_str(&text).map_err(|e| RegistryError::Decode {
                url,
                message: e.to_string(),
            }),
            402 => Err(RegistryError::PaymentRequired {
                slug: slug.to_string(),
                url: format!("{MARKETPLACE_URL}/{slug}"),
            }),
            404 => Err(RegistryError::NotFound(match version {
                Some(v) => format!("{slug}@{v}"),
                None => slug.to_string(),
            })),
            501 => Err(RegistryError::Status {
                status,
                url,
                message: "this registry server has no bundle storage configured".into(),
            }),
            _ => Err(status_error(status, &url, &text)),
        }
    }

    /// The server's published signing keys.
    pub async fn public_keys(&self) -> Result<KeyDocument, RegistryError> {
        let url = format!("{}/.well-known/asp-pubkey.json", self.base_url);
        self.json(self.http.get(&url), &url, "asp-pubkey.json")
            .await
    }

    /// Download, verify and unpack a skill.
    ///
    /// Verification never fails open:
    /// - the response must be for the requested slug (and pinned version);
    /// - a SHA-256 is required and must match the bytes;
    /// - a signature is required whenever the caller passes trusted keys,
    ///   asks for one (`trust.require_signature`, e.g. when updating a skill
    ///   that was installed signed), or the server publishes signing keys.
    ///   Trusted keys passed by the caller are authoritative: an unknown key id
    ///   is rejected, never looked up elsewhere.
    pub async fn fetch(
        &self,
        slug: &str,
        version: Option<&str>,
        trust: Trust<'_>,
    ) -> Result<Staged, RegistryError> {
        let info = self.download_info(slug, version).await?;
        if info.slug != slug {
            return Err(RegistryError::Signature(format!(
                "asked for '{slug}' but the registry answered with '{}'",
                info.slug
            )));
        }
        if let Some(v) = version
            && info.version.trim_start_matches('v') != v.trim_start_matches('v')
        {
            return Err(RegistryError::Signature(format!(
                "asked for {slug}@{v} but the registry answered with version {}",
                info.version
            )));
        }
        let expected = info.sha256.as_deref().ok_or_else(|| {
            RegistryError::Signature(format!(
                "the registry sent no sha256 for '{slug}'; refusing to install unverified bytes"
            ))
        })?;
        let bytes = http::get_bytes(&self.downloads, &info.bundle_url, None, slug).await?;
        let sha = http::check_sha256(&format!("{slug} bundle"), expected, &bytes)?;

        let doc = match trust.keys {
            Some(k) => Some(k.clone()),
            None => match self.public_keys().await {
                Ok(d) => Some(d),
                // A server that predates signing has no key document. That is
                // only acceptable when nothing else demands a signature.
                Err(RegistryError::NotFound(_)) => None,
                Err(e) => return Err(e),
            },
        };
        let server_signs = doc.as_ref().is_some_and(|d| !d.keys.is_empty());
        let must_sign = trust.require_signature || trust.keys.is_some() || server_signs;
        let mut signed = false;
        match (&info.signature, &info.key_id) {
            (Some(sig), Some(key_id)) => {
                let doc = doc.as_ref().ok_or_else(|| {
                    RegistryError::Signature(
                        "signed bundle but the registry publishes no keys".into(),
                    )
                })?;
                verify::verify_bundle(doc, key_id, &info.slug, &info.version, &sha, sig)?;
                signed = true;
            }
            _ if must_sign => {
                return Err(RegistryError::Signature(format!(
                    "'{slug}' arrived unsigned from a registry that signs its bundles; refusing (possible downgrade or tampering)"
                )));
            }
            _ => {}
        }

        let tempdir = tempfile::Builder::new()
            .prefix("skillterm-pro-")
            .tempdir()?;
        bundle::unpack(&bytes, tempdir.path())?;
        let root = bundle::find_skill_root(tempdir.path())?;
        Ok(Staged {
            tempdir,
            root,
            origin: Origin {
                kind: "pro".into(),
                location: self.base_url.clone(),
                id: Some(info.slug),
                version: Some(info.version),
                reference: None,
                sha256: Some(sha),
                signed,
            },
        })
    }

    /// Ask which of `installed` (slug, version) pairs have newer versions.
    pub async fn check_updates(
        &self,
        installed: &[(String, String)],
    ) -> Result<Vec<UpdateRow>, RegistryError> {
        #[derive(Deserialize)]
        struct Resp {
            updates: Vec<UpdateRow>,
        }
        let url = format!("{}/v1/skills/check-updates", self.base_url);
        let mut out = Vec::new();
        for chunk in installed.chunks(200) {
            let body = json!({
                "skills": chunk.iter().map(|(s, v)| json!({"slug": s, "version": v})).collect::<Vec<_>>()
            });
            let resp: Resp = self
                .json(self.post(&url).json(&body), &url, "check-updates")
                .await?;
            out.extend(resp.updates);
        }
        Ok(out)
    }

    /// Begin a device login.
    pub async fn device_start(&self) -> Result<DeviceStart, RegistryError> {
        let url = format!("{}/v1/auth/device/start", self.base_url);
        self.json(self.http.post(&url), &url, "device login").await
    }

    /// Poll a device login.
    pub async fn device_poll(&self, device_code: &str) -> Result<DevicePoll, RegistryError> {
        let url = format!("{}/v1/auth/device/poll", self.base_url);
        let resp = self
            .http
            .post(&url)
            .json(&json!({ "device_code": device_code }))
            .send()
            .await
            .map_err(|e| RegistryError::network(&url, e))?;
        let status = resp.status().as_u16();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        Ok(match status {
            200 => DevicePoll::Granted {
                token: body
                    .get("token")
                    .and_then(Value::as_str)
                    .ok_or_else(|| RegistryError::Decode {
                        url: url.clone(),
                        message: "missing token".into(),
                    })?
                    .to_string(),
                workspace_id: body
                    .get("workspace_id")
                    .and_then(Value::as_str)
                    .map(String::from),
            },
            428 => DevicePoll::Pending,
            429 => DevicePoll::SlowDown(body.get("interval").and_then(Value::as_u64).unwrap_or(5)),
            403 => DevicePoll::Denied,
            410 => DevicePoll::Expired,
            other => return Err(status_error(other, &url, &body.to_string())),
        })
    }

    /// Publish (or update the bundle of) a listing. Requires login.
    ///
    /// Creates the listing (an existing listing you own is reused), uploads the
    /// `.tar.zst` bundle to the presigned URL, then asks the server to hash,
    /// scan and record it.
    pub async fn publish(
        &self,
        listing: &Listing,
        bundle_bytes: Vec<u8>,
    ) -> Result<Published, RegistryError> {
        if self.token.is_none() {
            return Err(RegistryError::Unauthorized(
                "publishing needs an AgentSkillsPro account. Run `skillterm auth login` first."
                    .into(),
            ));
        }
        validate_slug(&listing.slug)?;
        let url = format!("{}/v1/marketplace/listings", self.base_url);
        let resp = self
            .post(&url)
            .json(listing)
            .send()
            .await
            .map_err(|e| RegistryError::network(&url, e))?;
        match resp.status().as_u16() {
            200..=299 | 409 => {}
            // Logged in (the token was accepted), but the plan doesn't allow it.
            403 => {
                return Err(RegistryError::Unauthorized(if listing.private {
                    "private listings are part of the AgentSkillsPro Enterprise plan; publish without --private, or ask your workspace admin".into()
                } else {
                    "your AgentSkillsPro plan doesn't include publishing".into()
                }));
            }
            402 => {
                return Err(RegistryError::Unauthorized(
                    "paid listings need a connected payout account; set one up in the AgentSkillsPro console".into(),
                ));
            }
            s => {
                return Err(status_error(
                    s,
                    &url,
                    &resp.text().await.unwrap_or_default(),
                ));
            }
        }

        #[derive(Deserialize)]
        struct Upload {
            upload_url: String,
            #[serde(default)]
            max_bytes: Option<usize>,
        }
        // Name the version on both bundle calls, so a new release gets its own
        // bundle instead of replacing the current one. Servers that predate
        // this ignore the body.
        let version = json!({ "version": listing.version });
        let slug = encode(&listing.slug);
        let url = format!("{}/v1/marketplace/listings/{slug}/bundle", self.base_url);
        let resp = self
            .post(&url)
            .json(&version)
            .send()
            .await
            .map_err(|e| RegistryError::network(&url, e))?;
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        if let Some(e) = publish_refusal(status, &listing.slug, &listing.version, &url, &body) {
            return Err(e);
        }
        let upload: Upload = serde_json::from_str(&body).map_err(|e| RegistryError::Decode {
            url: url.clone(),
            message: e.to_string(),
        })?;
        if let Some(max) = upload.max_bytes
            && bundle_bytes.len() > max
        {
            return Err(RegistryError::Bundle(format!(
                "bundle is {} bytes; the registry accepts at most {max}",
                bundle_bytes.len()
            )));
        }
        let put = self
            .downloads
            .put(&upload.upload_url)
            .header("content-type", "application/zstd")
            .body(bundle_bytes)
            .send()
            .await
            .map_err(|e| RegistryError::network("bundle upload", e))?;
        if !put.status().is_success() {
            let s = put.status().as_u16();
            return Err(status_error(
                s,
                "bundle upload",
                &put.text().await.unwrap_or_default(),
            ));
        }

        let url = format!(
            "{}/v1/marketplace/listings/{slug}/bundle/confirm",
            self.base_url
        );
        let resp = self
            .post(&url)
            .json(&version)
            .send()
            .await
            .map_err(|e| RegistryError::network(&url, e))?;
        match resp.status().as_u16() {
            s @ (403 | 409) => Err(publish_refusal(
                s,
                &listing.slug,
                &listing.version,
                &url,
                &resp.text().await.unwrap_or_default(),
            )
            .expect("403 and 409 are refusals")),
            422 => Err(RegistryError::Bundle(
                "the registry's security scan rejected this skill (critical finding)".into(),
            )),
            400 => Err(RegistryError::Bundle(
                "the registry could not find SKILL.md at the bundle root".into(),
            )),
            413 => Err(RegistryError::Bundle(
                "bundle exceeds the registry size limit".into(),
            )),
            200..=299 => resp.json().await.map_err(|e| RegistryError::Decode {
                url,
                message: e.to_string(),
            }),
            s => Err(status_error(
                s,
                &url,
                &resp.text().await.unwrap_or_default(),
            )),
        }
    }
}

/// Why the registry refused a bundle upload, in publishing terms. `None` for
/// a success status.
fn publish_refusal(
    status: u16,
    slug: &str,
    version: &str,
    url: &str,
    body: &str,
) -> Option<RegistryError> {
    match status {
        200..=299 => None,
        // The server says which: already published, or not newer.
        409 => {
            let detail = match status_error(status, url, body) {
                RegistryError::Status { message, .. } if !message.is_empty() => message,
                _ => format!("{slug} {version} is already published"),
            };
            Some(RegistryError::Bundle(format!(
                "{detail}. Raise metadata.version in SKILL.md (or pass --skill-version) and publish again"
            )))
        }
        403 => Some(RegistryError::Unauthorized(format!(
            "you can't publish '{slug}': another publisher owns that name, or your plan doesn't include publishing. Pick a different name with --slug"
        ))),
        _ => Some(status_error(status, url, body)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;
    use ed25519_dalek::{Signer, SigningKey};
    use wiremock::matchers::{body_json, header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const ROW: &str = r#"{"slug":"stripe-refunds","name":"Stripe Refunds","description":"d","vertical":"payments","category":"billing","price_cents":1999,"version":"1.2.0","verified":true,"quality":92,"private":false,"eval_score":88,"tarball_s3_key":"x","bundle_sha256":"y"}"#;

    fn bundle() -> Vec<u8> {
        let src = tempfile::tempdir().unwrap();
        std::fs::write(
            src.path().join("SKILL.md"),
            "---\nname: jq\ndescription: d\n---\n# jq\n",
        )
        .unwrap();
        bundle::pack_tar_zst(src.path()).unwrap()
    }

    #[test]
    fn row_ignores_extra_fields_and_formats_price() {
        let row: SkillRow = serde_json::from_str(ROW).unwrap();
        assert_eq!(row.price_display(), "$19.99");
        assert_eq!(
            row.marketplace_url(),
            format!("{MARKETPLACE_URL}/stripe-refunds")
        );
    }

    #[tokio::test]
    async fn search_encodes_query() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/marketplace/search"))
            .and(query_param("q", "stripe refunds"))
            .respond_with(
                ResponseTemplate::new(200).set_body_raw(format!("[{ROW}]"), "application/json"),
            )
            .mount(&server)
            .await;
        let rows = ProClient::new(server.uri(), None)
            .search("stripe refunds", None)
            .await
            .unwrap();
        assert_eq!(rows[0].slug, "stripe-refunds");
    }

    #[tokio::test]
    async fn fetch_verifies_sha_and_signature() {
        let server = MockServer::start().await;
        let bytes = bundle();
        let sha = http::sha256_hex(&bytes);
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let b64 = base64::engine::general_purpose::STANDARD;
        let sig = b64.encode(
            sk.sign(&verify::bundle_message("jq", "1.0.0", &sha))
                .to_bytes(),
        );
        Mock::given(method("GET"))
            .and(path("/v1/skills/jq/download"))
            .and(header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "slug": "jq", "version": "1.0.0",
                "bundle_url": format!("{}/b/jq.tar.zst", server.uri()),
                "sha256": sha, "expires_in": 300, "signature": sig, "key_id": "k1"
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/b/jq.tar.zst"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes.clone()))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/.well-known/asp-pubkey.json"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "keys": [{"key_id": "k1", "alg": "ed25519", "public_key": b64.encode(sk.verifying_key().as_bytes()), "status": "current"}]
            })))
            .mount(&server)
            .await;
        let staged = ProClient::new(server.uri(), Some("tok".into()))
            .fetch("jq", None, Trust::default())
            .await
            .unwrap();
        assert!(staged.root.join("SKILL.md").is_file());
        assert!(staged.origin.signed);
        assert_eq!(staged.origin.sha256.as_deref(), Some(sha.as_str()));
    }

    #[tokio::test]
    async fn public_keys_fetches_asp_pubkey() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/.well-known/asp-pubkey.json"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "keys": [{"key_id": "k1", "alg": "ed25519", "public_key": "AAAA", "status": "current"}]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let doc = ProClient::new(server.uri(), None)
            .public_keys()
            .await
            .unwrap();
        assert_eq!(doc.keys[0].key_id, "k1");

        let missing = MockServer::start().await;
        let err = ProClient::new(missing.uri(), None)
            .public_keys()
            .await
            .unwrap_err();
        assert!(matches!(err, RegistryError::NotFound(_)));
    }

    #[tokio::test]
    async fn fetch_rejects_tampered_bundle() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/skills/jq/download"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "slug": "jq", "version": "1.0.0",
                "bundle_url": format!("{}/b", server.uri()), "sha256": "0".repeat(64)
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/b"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bundle()))
            .mount(&server)
            .await;
        let err = ProClient::new(server.uri(), None)
            .fetch("jq", None, Trust::default())
            .await
            .unwrap_err();
        assert!(matches!(err, RegistryError::Integrity { .. }));
    }

    /// Serve a download response built from `fields` plus the bundle, and
    /// optionally a signing-key document.
    async fn serve(
        fields: serde_json::Value,
        keys: Option<serde_json::Value>,
    ) -> (MockServer, Vec<u8>) {
        let server = MockServer::start().await;
        let bytes = bundle();
        let mut body = json!({
            "slug": "jq", "version": "1.0.0",
            "bundle_url": format!("{}/b", server.uri()),
            "sha256": http::sha256_hex(&bytes),
        });
        for (k, v) in fields.as_object().unwrap() {
            if v.is_null() {
                body.as_object_mut().unwrap().remove(k);
            } else {
                body[k] = v.clone();
            }
        }
        Mock::given(method("GET"))
            .and(path("/v1/skills/jq/download"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/b"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes.clone()))
            .mount(&server)
            .await;
        if let Some(k) = keys {
            Mock::given(method("GET"))
                .and(path("/.well-known/asp-pubkey.json"))
                .respond_with(ResponseTemplate::new(200).set_body_json(k))
                .mount(&server)
                .await;
        }
        (server, bytes)
    }

    fn signing() -> (SigningKey, serde_json::Value) {
        let sk = SigningKey::from_bytes(&[9u8; 32]);
        let b64 = base64::engine::general_purpose::STANDARD;
        let doc = json!({"keys": [{"key_id": "k1", "alg": "ed25519",
            "public_key": b64.encode(sk.verifying_key().as_bytes()), "status": "current"}]});
        (sk, doc)
    }

    fn sign(sk: &SigningKey, slug: &str, version: &str, bytes: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(
            sk.sign(&verify::bundle_message(
                slug,
                version,
                &http::sha256_hex(bytes),
            ))
            .to_bytes(),
        )
    }

    #[tokio::test]
    async fn missing_sha256_is_refused() {
        let (server, _) = serve(json!({"sha256": null}), None).await;
        let err = ProClient::new(server.uri(), None)
            .fetch("jq", None, Trust::default())
            .await
            .unwrap_err();
        assert!(err.to_string().contains("no sha256"), "{err}");
    }

    #[tokio::test]
    async fn unsigned_from_a_signing_server_is_refused() {
        let (_, doc) = signing();
        let (server, _) = serve(json!({}), Some(doc)).await;
        let err = ProClient::new(server.uri(), None)
            .fetch("jq", None, Trust::default())
            .await
            .unwrap_err();
        assert!(err.to_string().contains("arrived unsigned"), "{err}");
        // Only the signature is missing: a key id alone is still refused.
        let (_, doc) = signing();
        let (server, _) = serve(json!({"key_id": "k1"}), Some(doc)).await;
        assert!(
            ProClient::new(server.uri(), None)
                .fetch("jq", None, Trust::default())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn unsigned_from_a_server_without_signing_is_allowed_unless_required() {
        let (server, _) = serve(json!({}), None).await; // pubkey endpoint 404s
        let ok = ProClient::new(server.uri(), None)
            .fetch("jq", None, Trust::default())
            .await
            .unwrap();
        assert!(!ok.origin.signed);
        let strict = Trust {
            keys: None,
            require_signature: true,
        };
        let err = ProClient::new(server.uri(), None)
            .fetch("jq", None, strict)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("arrived unsigned"), "{err}");
    }

    #[tokio::test]
    async fn substituted_skill_or_version_is_refused() {
        let (sk, doc) = signing();
        let other = bundle();
        // A valid signature, but for a different skill.
        let sig = sign(&sk, "evil", "1.0.0", &other);
        let (server, _) = serve(
            json!({"slug": "evil", "signature": sig, "key_id": "k1"}),
            Some(doc.clone()),
        )
        .await;
        let err = ProClient::new(server.uri(), None)
            .fetch("jq", None, Trust::default())
            .await
            .unwrap_err();
        assert!(err.to_string().contains("answered with 'evil'"), "{err}");
        // A pinned version must match exactly.
        let sig = sign(&sk, "jq", "0.9.0", &other);
        let (server, _) = serve(
            json!({"version": "0.9.0", "signature": sig, "key_id": "k1"}),
            Some(doc),
        )
        .await;
        let err = ProClient::new(server.uri(), None)
            .fetch("jq", Some("1.0.0"), Trust::default())
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("answered with version 0.9.0"),
            "{err}"
        );
    }

    #[tokio::test]
    async fn trusted_keys_are_authoritative() {
        let (sk, server_doc) = signing();
        let bytes = bundle();
        let sig = sign(&sk, "jq", "1.0.0", &bytes);
        // The server would vouch for k1, but the caller trusts only k2.
        let (server, _) = serve(json!({"signature": sig, "key_id": "k1"}), Some(server_doc)).await;
        let only_k2: KeyDocument = serde_json::from_value(json!({"keys": [{"key_id": "k2", "alg": "ed25519",
            "public_key": base64::engine::general_purpose::STANDARD.encode([1u8; 32]), "status": "current"}]})).unwrap();
        let trust = Trust {
            keys: Some(&only_k2),
            require_signature: false,
        };
        let err = ProClient::new(server.uri(), None)
            .fetch("jq", None, trust)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("unknown signing key"), "{err}");
        let pubkey_calls = server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|r| r.url.path().contains("pubkey"))
            .count();
        assert_eq!(
            pubkey_calls, 0,
            "trusted keys must not fall back to the server's keys"
        );
    }

    #[tokio::test]
    async fn paid_skill_is_payment_required() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(402))
            .mount(&server)
            .await;
        let err = ProClient::new(server.uri(), None)
            .download_info("pro", None)
            .await
            .unwrap_err();
        assert!(err.is_auth());
        assert!(err.to_string().contains("skillterm auth login"));
    }

    #[tokio::test]
    async fn unreachable_is_network_error() {
        let err = ProClient::new("http://127.0.0.1:9", None)
            .search("x", None)
            .await
            .unwrap_err();
        assert!(err.is_network(), "{err:?}");
    }

    #[tokio::test]
    async fn device_poll_statuses() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(428)
                    .set_body_json(json!({"status": "authorization_pending"})),
            )
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({"status":"granted","token":"t","token_type":"bearer","workspace_id":"ws"}),
            ))
            .mount(&server)
            .await;
        let c = ProClient::new(server.uri(), None);
        assert_eq!(c.device_poll("d").await.unwrap(), DevicePoll::Pending);
        assert_eq!(
            c.device_poll("d").await.unwrap(),
            DevicePoll::Granted {
                token: "t".into(),
                workspace_id: Some("ws".into())
            }
        );
    }

    #[tokio::test]
    async fn publish_flow() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/marketplace/listings"))
            .respond_with(ResponseTemplate::new(409))
            .mount(&server)
            .await;
        // Both bundle calls name the version being published.
        Mock::given(method("POST"))
            .and(path("/v1/marketplace/listings/jq/bundle"))
            .and(body_json(json!({"version": "1.0.0"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "upload_url": format!("{}/upload", server.uri()), "key": "k", "version": "1.0.0", "expires_in": 900, "max_bytes": 10485760
            })))
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/upload"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/marketplace/listings/jq/bundle/confirm"))
            .and(body_json(json!({"version": "1.0.0"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "slug": "jq", "version": "1.0.0", "sha256": "ab", "bytes": 10, "scan": "clean"
            })))
            .mount(&server)
            .await;
        let listing = Listing {
            slug: "jq".into(),
            name: "jq".into(),
            description: "d".into(),
            vertical: "general".into(),
            category: "general".into(),
            price_cents: 0,
            version: "1.0.0".into(),
            private: false,
        };
        let out = ProClient::new(server.uri(), Some("t".into()))
            .publish(&listing, bundle())
            .await
            .unwrap();
        assert_eq!(out.scan, "clean");
        let anon = ProClient::new(server.uri(), None)
            .publish(&listing, bundle())
            .await
            .unwrap_err();
        assert!(anon.is_auth());
    }

    #[tokio::test]
    async fn publish_refusals_say_what_to_do() {
        let listing = |slug: &str| Listing {
            slug: slug.into(),
            name: slug.into(),
            description: "d".into(),
            vertical: "general".into(),
            category: "general".into(),
            price_cents: 0,
            version: "1.0.0".into(),
            private: false,
        };
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/marketplace/listings"))
            .respond_with(ResponseTemplate::new(409))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/marketplace/listings/jq/bundle"))
            .respond_with(
                ResponseTemplate::new(409).set_body_json(
                    json!({"error": "jq 1.0.0 is already published; bump the version"}),
                ),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/marketplace/listings/theirs/bundle"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;
        let c = ProClient::new(server.uri(), Some("t".into()));
        let err = c
            .publish(&listing("jq"), bundle())
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("jq 1.0.0 is already published"), "{err}");
        assert!(err.contains("--skill-version"), "{err}");
        let err = c.publish(&listing("theirs"), bundle()).await.unwrap_err();
        assert!(
            err.to_string().contains("another publisher owns that name"),
            "{err}"
        );

        // Logged in, but private listings need Enterprise.
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/marketplace/listings"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;
        let private = Listing {
            private: true,
            ..listing("jq")
        };
        let err = ProClient::new(server.uri(), Some("t".into()))
            .publish(&private, bundle())
            .await
            .unwrap_err();
        assert!(err.is_auth());
        assert!(err.to_string().contains("Enterprise plan"), "{err}");
        assert!(!err.to_string().contains("auth login"), "{err}");
    }
}
