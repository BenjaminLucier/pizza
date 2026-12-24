//! The HTTP plumbing chains share: one client per chain, and turning responses into errors that
//! name the chain.

use std::time::Duration;

use reqwest::header::HeaderMap;
use reqwest::redirect::{Action, Attempt, Policy};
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
            .redirect(Policy::custom(within_origin))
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
        let unreachable = |source: reqwest::Error| match foreign_redirect(&source) {
            Some(ForeignRedirect(origin)) => Error::Redirected {
                chain,
                origin: origin.clone(),
            },
            None => Error::Http {
                chain,
                source: source.without_url(),
            },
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

/// A redirect to this origin, which isn't the one the request was for.
#[derive(Debug, thiserror::Error)]
#[error("redirected to {0}")]
struct ForeignRedirect(String);

/// Follows redirects within the origin (scheme, host and port) only: a 307 or 308 sends the body
/// again, and an order's holds card details.
fn within_origin(attempt: Attempt) -> Action {
    let next = attempt.url().origin();
    if attempt.previous().iter().all(|url| url.origin() == next) {
        Policy::default().redirect(attempt)
    } else {
        attempt.error(ForeignRedirect(next.ascii_serialization()))
    }
}

fn foreign_redirect(error: &reqwest::Error) -> Option<&ForeignRedirect> {
    std::error::Error::source(error)?.downcast_ref()
}

#[cfg(test)]
mod tests {
    use reqwest::header::HeaderMap;
    use serde_json::{Value, json};
    use wiremock::matchers::{body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::Http;
    use crate::error::{Error, Result};

    async fn redirect(from: &MockServer, status: u16, to: String) {
        Mock::given(path("/order"))
            .respond_with(ResponseTemplate::new(status).insert_header("Location", to))
            .mount(from)
            .await;
    }

    async fn post(server: &MockServer) -> Result<Value> {
        let http = Http::new("Fake Pizza", HeaderMap::new()).unwrap();
        let url = format!("{}/order", server.uri());
        http.json(http.client().post(url).json(&json!({ "secret": 1 })))
            .await
    }

    #[tokio::test]
    async fn a_redirect_to_another_origin_is_refused_and_sends_nothing_there() {
        for status in [301, 302, 303, 307, 308] {
            let (chain, elsewhere) = (MockServer::start().await, MockServer::start().await);
            Mock::given(path("/taken"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
                .mount(&elsewhere)
                .await;
            let to = format!("{}/taken?phone=4155550100", elsewhere.uri());
            redirect(&chain, status, to).await;

            let answer = post(&chain).await;

            let received = elsewhere.received_requests().await.unwrap();
            assert!(received.is_empty(), "{status}: {received:?}");
            let error = answer.unwrap_err();
            assert!(error.may_have_ordered(), "{status}: {error:?}");
            let text = format!("{:#}", anyhow::Error::from(error));
            assert_eq!(
                text,
                format!(
                    "Fake Pizza redirected the request to another server, {}: not following it",
                    elsewhere.uri()
                ),
            );
        }
    }

    #[tokio::test]
    async fn a_redirect_within_the_origin_is_followed_with_the_body() {
        let chain = MockServer::start().await;
        redirect(&chain, 307, "/moved".into()).await;
        Mock::given(method("POST"))
            .and(path("/moved"))
            .and(body_json(json!({ "secret": 1 })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "ok": true })))
            .mount(&chain)
            .await;
        assert_eq!(post(&chain).await.unwrap(), json!({ "ok": true }));
    }

    #[tokio::test]
    async fn endless_redirects_are_given_up_on() {
        let chain = MockServer::start().await;
        redirect(&chain, 307, "/order".into()).await;
        let error = post(&chain).await.unwrap_err();
        assert!(matches!(error, Error::Http { .. }), "{error:?}");
        assert_eq!(chain.received_requests().await.unwrap().len(), 11);
    }
}
