//! The HTTP client that talks to Domino's.

use std::time::Duration;

use reqwest::header::{ACCEPT, HeaderMap, HeaderValue, REFERER};
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

use crate::order::{Amounts, PricedLine, PricedOrder};
use crate::tracker::TrackerHit;
use crate::{
    Address, Error, Market, Menu, Order, Payment, PlacedOrder, Result, ServiceMethod, StoreProfile,
    StoreSearch, Tracking,
};

const TRACKER: &str = "https://tracker.dominos.com/tracker-presentation-service/";

/// Talks to Domino's for one market.
///
/// ```no_run
/// # async fn run() -> pizza::Result<()> {
/// use pizza::{Client, ServiceMethod};
///
/// let client = Client::new();
/// let search = client
///     .find_stores(&"222 2nd St, San Francisco, CA 94105".parse()?, ServiceMethod::Delivery)
///     .await?;
/// let store = &search.stores[0];
/// let menu = client.menu(&store.id).await?;
/// println!("{} has {} things on the menu", store.id, menu.variants.len());
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    market: Market,
    base: Url,
    tracker: Url,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    /// A client for the United States.
    pub fn new() -> Self {
        Self::builder().build()
    }

    /// A builder for a client with a different market or endpoints.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// The market this client orders from.
    pub fn market(&self) -> Market {
        self.market
    }

    /// Finds stores near an address that serve it by this method, nearest first.
    ///
    /// # Errors
    ///
    /// [`Error::Http`], [`Error::Status`] or [`Error::Decode`] when the request fails, and
    /// [`Error::Rejected`] when Domino's can't make sense of the address.
    pub async fn find_stores(
        &self,
        address: &Address,
        method: ServiceMethod,
    ) -> Result<StoreSearch> {
        let mut url = self.endpoint("power/store-locator");
        url.query_pairs_mut()
            .append_pair("s", &address.line1())
            .append_pair("c", &address.line2())
            .append_pair("type", method.as_str());
        let body: Value = self.get(url).await?;
        check_status(&body)?;
        decode(body, "store locator")
    }

    /// A store's full profile.
    ///
    /// # Errors
    ///
    /// When the request fails or the store doesn't exist.
    pub async fn store(&self, store_id: &str) -> Result<StoreProfile> {
        let url = self.endpoint(&format!("power/store/{}/profile", path_segment(store_id)?));
        let body: Value = self.get(url).await?;
        check_status(&body)?;
        decode(body, "store profile")
    }

    /// A store's menu.
    ///
    /// # Errors
    ///
    /// When the request fails or the store doesn't exist.
    pub async fn menu(&self, store_id: &str) -> Result<Menu> {
        let mut url = self.endpoint(&format!("power/store/{}/menu", path_segment(store_id)?));
        url.query_pairs_mut()
            .append_pair("lang", "en")
            .append_pair("structured", "true");
        self.get(url).await
    }

    /// Asks Domino's to check an order without pricing it.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] when the order is incomplete, [`Error::Rejected`] when Domino's
    /// refuses it, and the request errors.
    pub async fn validate(&self, order: &Order) -> Result<Vec<String>> {
        order.check()?;
        let body = self
            .post("power/validate-order", &order.to_json(self.market))
            .await?;
        check_status(&body)?;
        Ok(warnings(&body))
    }

    /// Prices an order. Nothing is ordered or charged.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] when the order is incomplete, [`Error::Rejected`] when Domino's
    /// refuses it (a closed store, an unknown item, an address it doesn't deliver to), and the
    /// request errors.
    pub async fn price(&self, order: &Order) -> Result<PricedOrder> {
        order.check()?;
        let body = self
            .post("power/price-order", &order.to_json(self.market))
            .await?;
        check_status(&body)?;
        let raw = body.get("Order").cloned().unwrap_or(Value::Null);
        let amounts: Amounts = decode(
            raw.get("Amounts").cloned().unwrap_or_default(),
            "order amounts",
        )?;
        let lines: Vec<PricedLine> = decode(
            raw.get("Products").cloned().unwrap_or_default(),
            "order products",
        )?;
        let estimated_wait_minutes = raw
            .get("EstimatedWaitMinutes")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        Ok(PricedOrder {
            amounts,
            lines,
            estimated_wait_minutes,
            warnings: warnings(&body),
            service_method: order.service_method,
            raw,
        })
    }

    /// Places a priced order. **This orders real food and, with a card, charges it.**
    ///
    /// The card's tip is added to the charge.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] when the priced order has no customer name or phone, which Domino's
    /// needs, [`Error::Rejected`] when Domino's refuses it (a declined card, a closed store),
    /// and the request errors. When the request fails after it was sent, the order may still
    /// have gone through: check with [`Client::track`] before trying again.
    pub async fn place(&self, priced: &PricedOrder, payment: &Payment) -> Result<PlacedOrder> {
        for field in ["FirstName", "LastName", "Phone"] {
            let empty = priced
                .raw
                .get(field)
                .and_then(Value::as_str)
                .is_none_or(str::is_empty);
            if empty {
                return Err(Error::Invalid(format!(
                    "Domino's needs the customer's {} to place an order",
                    match field {
                        "FirstName" => "first name",
                        "LastName" => "last name",
                        _ => "phone number",
                    }
                )));
            }
        }
        let total = match payment {
            Payment::Card(card) => priced.amounts.customer + card.tip_amount(),
            Payment::Cash => priced.amounts.customer,
        };
        let mut order = priced.raw.clone();
        if let Value::Object(fields) = &mut order {
            fields.insert(
                "Payments".into(),
                Value::Array(vec![payment.to_json(total)]),
            );
        }
        let body = self
            .post("power/place-order", &serde_json::json!({ "Order": order }))
            .await?;
        check_status(&body)?;
        let placed = body.get("Order").cloned().unwrap_or(Value::Null);
        let text = |key: &str| {
            placed
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        Ok(PlacedOrder {
            order_id: text("OrderID"),
            estimated_wait_minutes: text("EstimatedWaitMinutes"),
            total,
            raw: body,
        })
    }

    /// The orders placed with this phone number that the tracker knows about, newest first.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] when there are none, and the request errors.
    pub async fn track(&self, phone: &str) -> Result<Vec<Tracking>> {
        let mut url = self.tracker_endpoint("v2/orders")?;
        url.query_pairs_mut()
            .append_pair("phonenumber", &crate::order::digits(phone));
        let hits: Vec<TrackerHit> = self.get_tracker(url).await?;
        if hits.is_empty() {
            return Err(Error::NotFound);
        }
        let mut orders = Vec::with_capacity(hits.len());
        for hit in hits {
            let url = self.tracker_endpoint(hit.actions.track.trim_start_matches('/'))?;
            orders.push(self.get_tracker(url).await?);
        }
        Ok(orders)
    }

    fn endpoint(&self, path: &str) -> Url {
        self.base
            .join(path)
            .expect("the base URL ends in a slash and paths are relative")
    }

    fn tracker_endpoint(&self, path: &str) -> Result<Url> {
        self.tracker
            .join(path)
            .map_err(|e| Error::Invalid(format!("bad tracker path {path:?}: {e}")))
    }

    async fn get<T: DeserializeOwned>(&self, url: Url) -> Result<T> {
        let response = self.http.get(url.clone()).send().await?;
        read(response, &url).await
    }

    async fn get_tracker<T: DeserializeOwned>(&self, url: Url) -> Result<T> {
        let response = self
            .http
            .get(url.clone())
            .header("dpz-language", "en")
            .header("dpz-market", self.market.code())
            .send()
            .await?;
        read(response, &url).await
    }

    async fn post(&self, path: &str, body: &Value) -> Result<Value> {
        let url = self.endpoint(path);
        let response = self.http.post(url.clone()).json(body).send().await?;
        read(response, &url).await
    }
}

/// Builds a [`Client`].
#[derive(Debug, Clone, Default)]
pub struct ClientBuilder {
    market: Market,
    base: Option<Url>,
    tracker: Option<Url>,
    timeout: Option<Duration>,
}

impl ClientBuilder {
    /// The market to order from. Defaults to the United States.
    #[must_use]
    pub fn market(mut self, market: Market) -> Self {
        self.market = market;
        self
    }

    /// Sends ordering requests here in place of the market's site, for tests and proxies.
    #[must_use]
    pub fn base_url(mut self, url: Url) -> Self {
        self.base = Some(with_slash(url));
        self
    }

    /// Sends tracking requests here in place of Domino's tracker.
    #[must_use]
    pub fn tracker_url(mut self, url: Url) -> Self {
        self.tracker = Some(with_slash(url));
        self
    }

    /// How long to wait for each request. Defaults to 30 seconds.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// The client.
    pub fn build(self) -> Client {
        let base = self.base.unwrap_or_else(|| market_base(self.market));
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        let referer = format!("https://{}/en/pages/order/", self.market.host());
        if let Ok(value) = HeaderValue::from_str(&referer) {
            headers.insert(REFERER, value);
        }
        let http = reqwest::Client::builder()
            .user_agent(concat!("pizza-rs/", env!("CARGO_PKG_VERSION")))
            .default_headers(headers)
            .timeout(self.timeout.unwrap_or(Duration::from_secs(30)))
            .build()
            .unwrap_or_default();
        Client {
            http,
            market: self.market,
            base,
            tracker: self.tracker.unwrap_or_else(default_tracker),
        }
    }
}

fn market_base(market: Market) -> Url {
    Url::parse(&format!("https://{}/", market.host())).expect("market hosts are valid URLs")
}

fn default_tracker() -> Url {
    Url::parse(TRACKER).expect("the tracker URL is valid")
}

fn with_slash(mut url: Url) -> Url {
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    url
}

fn path_segment(id: &str) -> Result<&str> {
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()) {
        Ok(id)
    } else {
        Err(Error::Invalid(format!("{id:?} isn't a store ID")))
    }
}

async fn read<T: DeserializeOwned>(response: reqwest::Response, url: &Url) -> Result<T> {
    let status = response.status();
    if !status.is_success() {
        return Err(Error::Status {
            status: status.as_u16(),
            url: url.to_string(),
        });
    }
    let bytes = response.bytes().await?;
    serde_json::from_slice(&bytes).map_err(|source| Error::Decode {
        context: "response",
        source,
    })
}

fn decode<T: DeserializeOwned>(value: Value, context: &'static str) -> Result<T> {
    serde_json::from_value(value).map_err(|source| Error::Decode { context, source })
}

/// Domino's answers 200 with `Status: -1` and a list of codes when it refuses something.
fn check_status(body: &Value) -> Result<()> {
    let failed = |v: &Value| v.get("Status").and_then(Value::as_i64) == Some(-1);
    let order = body.get("Order").unwrap_or(&Value::Null);
    if !failed(body) && !failed(order) {
        return Ok(());
    }
    let mut codes = codes_in(body);
    codes.extend(codes_in(order));
    codes.retain(|c| c != "Failure" && c != "Warning");
    if codes.is_empty() {
        codes.push("Failure".into());
    }
    codes.dedup();
    Err(Error::Rejected { codes })
}

fn warnings(body: &Value) -> Vec<String> {
    let mut found = codes_in(body);
    if let Some(order) = body.get("Order") {
        found.extend(codes_in(order));
    }
    found.retain(|c| c != "Warning" && c != "AutoAddedOrderId");
    found.dedup();
    found
}

fn codes_in(value: &Value) -> Vec<String> {
    let mut found: Vec<String> = value
        .get("StatusItems")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.get("Code").and_then(Value::as_str).map(str::to_owned))
        .collect();
    // Products and coupons carry their own codes, such as an unknown item or an expired coupon.
    for list in ["Products", "Coupons"] {
        for entry in value
            .get(list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if entry.get("Status").and_then(Value::as_i64) == Some(-1) {
                let code = entry.get("Code").and_then(Value::as_str).unwrap_or("?");
                found.push(format!("{list}:{code}"));
            }
            found.extend(
                entry
                    .get("StatusItems")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|i| i.get("Code").and_then(Value::as_str).map(str::to_owned)),
            );
        }
    }
    found
}
