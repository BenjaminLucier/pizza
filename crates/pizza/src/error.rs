//! The one error type every fallible call in this crate returns.

/// Something went wrong talking to Domino's, or with what was asked of it.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The request never got a usable HTTP response (DNS, TLS, timeout, connection reset).
    #[error("couldn't reach Domino's: {0}")]
    Http(#[from] reqwest::Error),

    /// Domino's answered with an HTTP error status.
    #[error("Domino's answered {status} for {url}")]
    Status {
        /// The HTTP status code.
        status: u16,
        /// The URL that was requested.
        url: String,
    },

    /// The response body wasn't the JSON this crate expects. The API is unofficial, so this
    /// usually means Domino's changed it.
    #[error("Domino's sent a response this crate doesn't understand ({context}): {source}")]
    Decode {
        /// What was being read.
        context: &'static str,
        /// The JSON error.
        source: serde_json::Error,
    },

    /// Domino's understood the request and refused it. `codes` are its status codes, such as
    /// `StoreClosed`, `PosOrderIncomplete` or `CardDeclined`.
    #[error("Domino's refused the order: {}", codes.join(", "))]
    Rejected {
        /// Domino's status item codes, in the order it sent them.
        codes: Vec<String>,
    },

    /// An address, item or card was malformed before anything was sent.
    #[error("{0}")]
    Invalid(String),

    /// No order was found for that phone number.
    #[error("no orders found for that phone number")]
    NotFound,
}

/// Shorthand for results whose error is [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;
