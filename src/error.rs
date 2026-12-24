//! The errors a chain can return. Commands add context with `anyhow`, which prints each error's
//! source after it.

/// Something went wrong talking to a chain, or with what was asked of it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    /// The request never got a usable HTTP response (DNS, TLS, timeout, connection reset).
    #[error("couldn't reach {chain}")]
    Http {
        chain: &'static str,
        source: reqwest::Error,
    },

    /// The chain redirected the request to another origin, which was sent nothing.
    #[error("{chain} redirected the request to another server, {origin}: not following it")]
    Redirected { chain: &'static str, origin: String },

    /// The chain answered with an HTTP error status.
    #[error("{chain} answered {status} for {url}")]
    Status {
        chain: &'static str,
        status: u16,
        url: String,
    },

    /// The response wasn't what `pizza` expects. The APIs are unofficial, so this usually means
    /// the chain changed one.
    #[error("{chain} sent a response pizza doesn't understand ({context})")]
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

    /// The store isn't taking orders right now. Ordering for later may still work.
    #[error("the {chain} store is closed right now: order for later with --at, like --at 18:30")]
    StoreClosed { chain: &'static str },

    /// The chain couldn't reach the store's own system, which prices and takes the order.
    #[error("{chain} couldn't reach the store's own system: try again soon, or another store")]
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

impl Error {
    /// Whether an order being placed when this happened may have gone through all the same.
    pub(crate) fn may_have_ordered(&self) -> bool {
        match self {
            Self::Http { source, .. } => !source.is_connect(),
            Self::Status { status, .. } => *status >= 500,
            Self::Redirected { .. } | Self::Decode { .. } => true,
            Self::Rejected { .. }
            | Self::StoreClosed { .. }
            | Self::StoreUnreachable { .. }
            | Self::Invalid(_)
            | Self::NotFound(_)
            | Self::Unsupported(_) => false,
        }
    }
}

/// Shorthand for results whose error is [`Error`].
pub(crate) type Result<T, E = Error> = std::result::Result<T, E>;
