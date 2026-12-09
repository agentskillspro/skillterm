//! Shared HTTP plumbing: timeouts, user agent, size limits and status mapping.

use std::time::Duration;

use crate::error::RegistryError;

/// User-Agent sent on every request.
pub const USER_AGENT: &str = concat!("skillterm/", env!("CARGO_PKG_VERSION"));

/// Largest download accepted (bundles, index files, raw skill files).
pub const MAX_DOWNLOAD_BYTES: usize = 20 * 1024 * 1024;

/// A client for small API calls: 5s to connect, 30s overall.
pub fn api_client() -> reqwest::Client {
    build(Duration::from_secs(30))
}

/// A client for downloads: 5s to connect, 120s overall.
pub fn download_client() -> reqwest::Client {
    build(Duration::from_secs(120))
}

fn build(timeout: Duration) -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(5))
        .timeout(timeout)
        .build()
        .expect("reqwest client with static configuration")
}

/// GET `url` and return the body bytes, enforcing [`MAX_DOWNLOAD_BYTES`].
/// 404 maps to [`RegistryError::NotFound`] using `what` as the name.
pub async fn get_bytes(
    client: &reqwest::Client,
    url: &str,
    bearer: Option<&str>,
    what: &str,
) -> Result<Vec<u8>, RegistryError> {
    let mut rb = client.get(url);
    if let Some(t) = bearer {
        rb = rb.bearer_auth(t);
    }
    let mut resp = rb
        .send()
        .await
        .map_err(|e| RegistryError::network(url, e))?;
    let status = resp.status().as_u16();
    if status == 404 {
        return Err(RegistryError::NotFound(what.to_string()));
    }
    if !(200..300).contains(&status) {
        let message = resp.text().await.unwrap_or_default();
        return Err(status_error(status, url, &message));
    }
    if resp
        .content_length()
        .is_some_and(|n| n as usize > MAX_DOWNLOAD_BYTES)
    {
        return Err(RegistryError::Bundle(format!(
            "{url} is larger than the {} MB limit",
            MAX_DOWNLOAD_BYTES / 1024 / 1024
        )));
    }
    let mut out = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| RegistryError::network(url, e))?
    {
        out.extend_from_slice(&chunk);
        if out.len() > MAX_DOWNLOAD_BYTES {
            return Err(RegistryError::Bundle(format!(
                "{url} is larger than the {} MB limit",
                MAX_DOWNLOAD_BYTES / 1024 / 1024
            )));
        }
    }
    Ok(out)
}

/// Map an unexpected status to an error, extracting a short message from JSON
/// bodies of the form `{"error": "..."}` or `{"error": {"message": "..."}}`.
pub fn status_error(status: u16, url: &str, body: &str) -> RegistryError {
    let message = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.get("error"))
                .or_else(|| v.get("message"))
                .and_then(|m| m.as_str())
                .map(String::from)
        })
        .unwrap_or_else(|| {
            body.chars()
                .take(200)
                .collect::<String>()
                .trim()
                .to_string()
        });
    if status == 401 || status == 403 {
        return RegistryError::Unauthorized(if message.is_empty() {
            format!(
                "{url} requires an AgentSkillsPro login (HTTP {status}). Run `skillterm auth login`."
            )
        } else {
            format!("{message} (HTTP {status}). Run `skillterm auth login` if you have an account.")
        });
    }
    RegistryError::Status {
        status,
        url: url.to_string(),
        message,
    }
}

/// Lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(bytes))
}

/// Compare a digest against `bytes`, accepting an optional `sha256:` prefix and
/// any letter case.
pub fn check_sha256(what: &str, expected: &str, bytes: &[u8]) -> Result<String, RegistryError> {
    let expected = expected
        .trim()
        .trim_start_matches("sha256:")
        .to_ascii_lowercase();
    let actual = sha256_hex(bytes);
    if expected != actual {
        return Err(RegistryError::Integrity {
            what: what.to_string(),
            expected,
            actual,
        });
    }
    Ok(actual)
}

/// Minimal percent-encoding for one URL path segment or query value.
pub fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha_checks() {
        let d = sha256_hex(b"abc");
        assert_eq!(
            d,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(check_sha256("x", &format!("sha256:{}", d.to_uppercase()), b"abc").is_ok());
        assert!(matches!(
            check_sha256("x", &d, b"abd"),
            Err(RegistryError::Integrity { .. })
        ));
    }

    #[test]
    fn encoding() {
        assert_eq!(encode("a b/c?"), "a%20b%2Fc%3F");
        assert_eq!(encode("stripe-refunds"), "stripe-refunds");
    }

    #[test]
    fn status_messages() {
        let e = status_error(500, "u", r#"{"error":{"message":"boom"}}"#);
        assert_eq!(e.to_string(), "u returned HTTP 500: boom");
        assert!(status_error(401, "u", "").is_auth());
    }
}
