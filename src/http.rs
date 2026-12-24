//! The HTTP plumbing chains share: one client per chain, and turning responses into errors that
//! name the chain.

use std::time::Duration;

use reqwest::header::HeaderMap;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::{Error, Result};

/// An HTTP client that talks to one chain.
#[derive(Debug, Clone)]
pub(crate) struct Http {
    client: reqwest::Client,
    chain: &'static str,
}

impl Http {
    /// A client sending these headers with every request, giving up on a request after 30
    /// seconds.
    pub(crate) fn new(chain: &'static str, headers: HeaderMap) -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("pizza/", env!("CARGO_PKG_VERSION")))
            .default_headers(headers)
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|source| Error::Http { chain, source })?;
        Ok(Self { client, chain })
    }

    pub(crate) fn client(&self) -> &reqwest::Client {
        &self.client
    }

    /// Sends a request and reads its JSON body.
    pub(crate) async fn json<T: DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<T> {
        let chain = self.chain;
        // The query holds an address or a phone number, which people paste with the error.
        let unreachable = |source: reqwest::Error| Error::Http {
            chain,
            source: source.without_url(),
        };
        let response = request.send().await.map_err(unreachable)?;
        let status = response.status();
        if !status.is_success() {
            let mut url = response.url().clone();
            url.set_query(None);
            return Err(Error::Status {
                chain,
                status: status.as_u16(),
                url: url.into(),
            });
        }
        let bytes = response.bytes().await.map_err(unreachable)?;
        serde_json::from_slice(&bytes).map_err(|source| Error::Decode {
            chain,
            context: "response",
            source,
        })
    }

    /// Reads part of a response into a type.
    pub(crate) fn decode<T: DeserializeOwned>(
        &self,
        value: Value,
        context: &'static str,
    ) -> Result<T> {
        serde_json::from_value(value).map_err(|source| Error::Decode {
            chain: self.chain,
            context,
            source,
        })
    }
}
