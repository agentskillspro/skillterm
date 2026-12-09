use thiserror::Error;

/// Errors from fetching, verifying or unpacking skills.
#[derive(Debug, Error)]
pub enum RegistryError {
    /// Could not reach the server (DNS, connect, timeout).
    #[error("could not reach {url}: {message}")]
    Network {
        /// The URL being fetched.
        url: String,
        /// Transport error.
        message: String,
    },

    /// The skill does not exist in this source.
    #[error("'{0}' was not found")]
    NotFound(String),

    /// A paid skill without an entitlement (HTTP 402).
    #[error(
        "'{slug}' is a paid skill. Buy it at {url}, then run `skillterm auth login` and install again"
    )]
    PaymentRequired {
        /// The skill slug.
        slug: String,
        /// Where to buy it.
        url: String,
    },

    /// The request needs a login, or the token is invalid (HTTP 401/403).
    #[error("{0}")]
    Unauthorized(String),

    /// Any other unexpected HTTP status.
    #[error("{url} returned HTTP {status}{}", if .message.is_empty() { String::new() } else { format!(": {}", .message) })]
    Status {
        /// HTTP status code.
        status: u16,
        /// The URL.
        url: String,
        /// Server message, if any.
        message: String,
    },

    /// A response body could not be decoded.
    #[error("unexpected response from {url}: {message}")]
    Decode {
        /// The URL.
        url: String,
        /// What went wrong.
        message: String,
    },

    /// Downloaded bytes did not match the expected hash.
    #[error("integrity check failed for {what}: expected sha256 {expected}, got {actual}")]
    Integrity {
        /// What was checked.
        what: String,
        /// Expected digest.
        expected: String,
        /// Actual digest.
        actual: String,
    },

    /// A signature was present but did not verify.
    #[error("signature check failed: {0}")]
    Signature(String),

    /// The archive or directory is not a valid skill bundle.
    #[error("invalid skill bundle: {0}")]
    Bundle(String),

    /// A name or slug contains characters that are not allowed.
    #[error("'{0}' is not a valid skill name (use lowercase letters, digits, '-', '_' or '.')")]
    InvalidName(String),

    /// What the user typed could not be understood as a source.
    #[error("{0}")]
    InvalidSource(String),

    /// A required external program is missing.
    #[error("'{program}' is required for this source but was not found on PATH")]
    MissingProgram {
        /// Program name.
        program: String,
    },

    /// A subprocess failed.
    #[error("{program} failed: {message}")]
    Command {
        /// Program name.
        program: String,
        /// Error output.
        message: String,
    },

    /// Local filesystem error.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl RegistryError {
    /// True when the failure is about connectivity rather than content.
    pub fn is_network(&self) -> bool {
        matches!(self, RegistryError::Network { .. })
            || matches!(self, RegistryError::Status { status, .. } if *status >= 500)
    }

    /// True for login or payment problems.
    pub fn is_auth(&self) -> bool {
        matches!(
            self,
            RegistryError::Unauthorized(_) | RegistryError::PaymentRequired { .. }
        )
    }

    pub(crate) fn network(url: &str, e: reqwest::Error) -> Self {
        RegistryError::Network {
            url: url.to_string(),
            message: if e.is_timeout() {
                "timed out".to_string()
            } else {
                // reqwest's top-level message is generic; the source is useful.
                let mut msg = e.to_string();
                let mut src = std::error::Error::source(&e);
                while let Some(s) = src {
                    msg = s.to_string();
                    src = s.source();
                }
                msg
            },
        }
    }
}
