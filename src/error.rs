//! The errors a chain can return. Commands add context with `anyhow`.

/// Something went wrong talking to a chain, or with what was asked of it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    /// The request never got a usable HTTP response (DNS, TLS, timeout, connection reset).
    #[error("couldn't reach {chain}: {source}")]
    Http {
        chain: &'static str,
        source: reqwest::Error,
    },

    /// The chain answered with an HTTP error status.
    #[error("{chain} answered {status} for {url}")]
    Status {
        chain: &'static str,
        status: u16,
        url: String,
    },

    /// The response wasn't what `pizza` expects. The APIs are unofficial, so this usually means
    /// the chain changed one.
    #[error("{chain} sent a response pizza doesn't understand ({context}): {source}")]
    Decode {
        chain: &'static str,
        context: &'static str,
        source: serde_json::Error,
    },

    /// The chain understood the request and refused it, with its own reason codes, such as
    /// `StoreClosed` or `CardDeclined`.
    #[error("{chain} refused: {}", codes.join(", "))]
    Rejected {
        chain: &'static str,
        codes: Vec<String>,
    },

    /// The store isn't taking orders for now. Ordering for later may still work.
    #[error("the {chain} store is closed right now: order for later with --at, like --at 18:30")]
    StoreClosed { chain: &'static str },

    /// The chain couldn't reach the store's own system, as happens while it's closed for the
    /// night. Ordering for later doesn't help: the store prices the order itself.
    #[error(
        "{chain} couldn't reach the store's own system, which usually means it's closed: try again once it opens"
    )]
    StoreUnreachable { chain: &'static str },

    /// An address, item, card or order was refused before anything was sent.
    #[error("{0}")]
    Invalid(String),

    /// Nothing was found, such as no orders for a phone number.
    #[error("{0}")]
    NotFound(&'static str),

    /// The chain can't do this.
    #[error("this chain doesn't support {0}")]
    Unsupported(&'static str),
}

/// Shorthand for results whose error is [`Error`].
pub(crate) type Result<T, E = Error> = std::result::Result<T, E>;
