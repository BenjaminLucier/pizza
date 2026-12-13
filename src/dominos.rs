//! Domino's, through the unofficial API behind its ordering website.
//!
//! Endpoints (all JSON):
//!
//! - `GET  /power/store-locator?s=<line 1>&c=<line 2>&type=Delivery|Carryout`
//! - `GET  /power/store/<id>/menu?lang=en&structured=true`
//! - `POST /power/price-order` and `/power/place-order`, with `{"Order": {...}}`
//! - the tracker: `GET <tracker>/v2/orders?phonenumber=<digits>`, then each hit's
//!   `Actions.Track` path
//!
//! Prior art that mapped this API: node-dominos-pizza-api and pizzapi (both MIT).

mod wire;

#[cfg(test)]
mod tests;

use reqwest::header::{ACCEPT, HeaderMap, HeaderValue, REFERER};
use serde_json::Value;
use url::Url;

use crate::chain::{Chain, ChainInfo, Endpoints, Menus, Orders, Quote, Stores, Tracker};
use crate::error::{Error, Result};
use crate::http::Http;
use crate::model::{
    Address, Country, Menu, Money, Order, Payment, Placed, Receipt, ServiceMethod, StoreSearch,
    Tracking, digits,
};
use wire::{StoreLocator, TrackerHit, WireAmounts, WireLine, WireMenu, WireTracking};

const NAME: &str = "Domino's";

/// A Domino's client for one country.
#[derive(Debug, Clone)]
pub(crate) struct Dominos {
    http: Http,
    country: Country,
    base: Url,
    tracker: Url,
}

/// An order Domino's priced: the receipt to show, and the priced order to send back to place it.
#[derive(Debug, Clone)]
pub(crate) struct DominosQuote {
    receipt: Receipt,
    order: Value,
}

impl Quote for DominosQuote {
    fn receipt(&self) -> &Receipt {
        &self.receipt
    }
}

impl Dominos {
    pub(crate) fn new(country: Country, endpoints: &Endpoints) -> Result<Self> {
        let host = wire::host(country);
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        let referer = HeaderValue::from_str(&format!("https://{host}/en/pages/order/"))
            .expect("hosts are valid header values");
        headers.insert(REFERER, referer);
        // Domino's routes an order to the store's own system by market; without this, every
        // Canadian order fails with StoreConnectionError.
        headers.insert(
            "dpz-market",
            HeaderValue::from_static(wire::market(country)),
        );
        headers.insert("dpz-language", HeaderValue::from_static("en"));
        let default_base = Url::parse(&format!("https://{host}/")).expect("hosts are valid");
        Ok(Self {
            http: Http::new(NAME, headers)?,
            country,
            base: endpoints.api.clone().unwrap_or(default_base),
            tracker: endpoints.tracker.clone().unwrap_or_else(|| {
                Url::parse(wire::tracker(country)).expect("the tracker URLs are valid")
            }),
        })
    }

    fn url(&self, path: &str) -> Url {
        self.base.join(path).expect("paths are relative and valid")
    }

    async fn post(&self, path: &str, body: &Value) -> Result<Value> {
        self.http
            .json(self.http.client().post(self.url(path)).json(body))
            .await
    }

    async fn get_tracker<T: serde::de::DeserializeOwned>(&self, url: Url) -> Result<T> {
        let request = self.http.client().get(url);
        self.http.json(request).await
    }
}

impl Chain for Dominos {
    fn info(&self) -> ChainInfo {
        ChainInfo {
            name: NAME,
            countries: &[Country::UnitedStates, Country::Canada],
        }
    }

    fn country(&self) -> Country {
        self.country
    }
}

impl Stores for Dominos {
    async fn find_stores(&self, near: &Address, method: ServiceMethod) -> Result<StoreSearch> {
        let mut url = self.url("power/store-locator");
        url.query_pairs_mut()
            .append_pair("s", &near.line1())
            .append_pair("c", &near.line2())
            .append_pair("type", wire::method_name(method));
        let body: Value = self.http.json(self.http.client().get(url)).await?;
        wire::check_status(&body)?;
        let found: StoreLocator = self.http.decode(body, "store locator")?;
        Ok(StoreSearch {
            address: found.address.into(),
            stores: found
                .stores
                .into_iter()
                .map(|s| s.into_store(method))
                .collect(),
        })
    }
}

impl Menus for Dominos {
    async fn menu(&self, store_id: &str) -> Result<Menu> {
        let mut url = self.url(&format!("power/store/{}/menu", store_segment(store_id)?));
        url.query_pairs_mut()
            .append_pair("lang", "en")
            .append_pair("structured", "true");
        let menu: WireMenu = self.http.json(self.http.client().get(url)).await?;
        Ok(menu.into())
    }
}

impl Orders for Dominos {
    type Quote = DominosQuote;

    async fn price(&self, order: &Order) -> Result<DominosQuote> {
        order.check()?;
        store_segment(&order.store_id)?;
        let body = self
            .post(
                "power/price-order",
                &wire::order(order, wire::host(self.country)),
            )
            .await?;
        wire::check_status(&body)?;
        let priced = body.get("Order").cloned().unwrap_or(Value::Null);
        let field = |key| priced.get(key).cloned().unwrap_or_default();
        let amounts: WireAmounts = self.http.decode(field("Amounts"), "order amounts")?;
        let lines: Vec<WireLine> = self.http.decode(field("Products"), "order products")?;
        let receipt = Receipt {
            lines: lines
                .into_iter()
                .filter(WireLine::is_item)
                .map(Into::into)
                .collect(),
            discount: amounts.discount.abs(),
            delivery_fee: amounts.delivery_fee,
            // Domino's counts the delivery fee in its surcharge; show only what's beyond it.
            surcharge: Money::from_cents(
                (amounts.surcharge.cents() - amounts.delivery_fee.cents()).max(0),
            ),
            tax: amounts.tax,
            total: amounts.customer,
            currency: self.country.currency(),
            // A wait only means something for an order wanted now.
            estimated_wait_minutes: priced
                .get("EstimatedWaitMinutes")
                .filter(|_| order.at.is_none())
                .and_then(Value::as_str)
                .filter(|w| !w.is_empty())
                .map(str::to_owned),
            coupons: wire::coupon_outcomes(&priced),
            notes: wire::notes(&body),
        };
        // Domino's prices an order for a closed store, then refuses to place it.
        if order.at.is_none() && receipt.notes.iter().any(|n| n == wire::STORE_CLOSED) {
            return Err(Error::StoreClosed { chain: NAME });
        }
        Ok(DominosQuote {
            receipt,
            order: priced,
        })
    }

    async fn place(&self, quote: &DominosQuote, payment: &Payment) -> Result<Placed> {
        for (field, name) in [
            ("FirstName", "first name"),
            ("LastName", "last name"),
            ("Phone", "phone number"),
        ] {
            if quote
                .order
                .get(field)
                .and_then(Value::as_str)
                .is_none_or(str::is_empty)
            {
                return Err(Error::Invalid(format!(
                    "Domino's needs the customer's {name} to place an order"
                )));
            }
        }
        let total = payment.total(quote.receipt.total);
        let mut order = quote.order.clone();
        order["Payments"] = Value::Array(vec![wire::payment(payment, total)]);
        let body = self
            .post("power/place-order", &serde_json::json!({ "Order": order }))
            .await?;
        wire::check_status(&body)?;
        let placed = body.get("Order").unwrap_or(&Value::Null);
        let text = |key| {
            placed
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        Ok(Placed {
            order_id: text("OrderID"),
            total,
            currency: self.country.currency(),
            estimated_wait_minutes: Some(text("EstimatedWaitMinutes")).filter(|w| !w.is_empty()),
        })
    }
}

impl Tracker for Dominos {
    async fn track(&self, phone: &str) -> Result<Vec<Tracking>> {
        let mut url = self.tracker.join("v2/orders").expect("the path is valid");
        url.query_pairs_mut()
            .append_pair("phonenumber", &digits(phone));
        let hits: Vec<TrackerHit> = self.get_tracker(url).await?;
        if hits.is_empty() {
            return Err(Error::NotFound("no orders found for that phone number"));
        }
        let mut orders = Vec::with_capacity(hits.len());
        for hit in hits {
            let path = hit.actions.track.trim_start_matches('/');
            let url = self.tracker.join(path).map_err(|e| {
                Error::Invalid(format!("Domino's tracker sent a bad path {path:?}: {e}"))
            })?;
            if url.origin() != self.tracker.origin() {
                return Err(Error::Invalid(format!(
                    "Domino's tracker sent a foreign URL {url}"
                )));
            }
            let tracking: WireTracking = self.get_tracker(url).await?;
            orders.push(tracking.into());
        }
        Ok(orders)
    }
}

/// A store ID, checked so it can't change the request's path.
fn store_segment(id: &str) -> Result<&str> {
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()) {
        Ok(id)
    } else {
        Err(Error::Invalid(format!("{id:?} isn't a Domino's store ID")))
    }
}
