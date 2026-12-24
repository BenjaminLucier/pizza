//! The order flow against a made-up chain: what any new chain gets for free, and the guarantees
//! it can rely on (nothing is placed without `--place`, and what's placed is what was priced).
#![expect(
    clippy::unused_async_trait_impl,
    reason = "the fake chain answers at once, where a real one awaits its API"
)]

use std::cell::RefCell;

use super::{left_out_tip, run};
use crate::Ctx;
use crate::chain::{Chain, ChainId, ChainInfo, Menus, Orders, Quote, Stores, Tracker};
use crate::cli::{OrderArgs, Pay};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::model::{
    Address, Country, Menu, Money, Order, Payment, Placed, Receipt, ServiceMethod, Store,
    StoreSearch,
};

/// The smallest possible chain: one store, prices everything at 10.00, and remembers what it
/// was asked.
#[derive(Default)]
struct FakeChain {
    priced: RefCell<Vec<Order>>,
    placed: RefCell<Vec<(u32, Money)>>,
    /// What placing an order fails with, if it does.
    refusal: RefCell<Option<Error>>,
    /// Whether the nearest store is closed, with an open one further away.
    closed_nearest: bool,
}

struct FakeQuote {
    id: u32,
    receipt: Receipt,
}

impl Quote for FakeQuote {
    fn receipt(&self) -> &Receipt {
        &self.receipt
    }
}

impl Chain for FakeChain {
    fn info(&self) -> ChainInfo {
        ChainInfo {
            name: "Fake Pizza",
            countries: &[Country::UnitedStates],
        }
    }

    fn country(&self) -> Country {
        Country::UnitedStates
    }
}

impl Stores for FakeChain {
    async fn find_stores(&self, near: &Address, _method: ServiceMethod) -> Result<StoreSearch> {
        let store = |id: &str, open| Store {
            id: id.into(),
            address: format!("{id} Main St"),
            phone: String::new(),
            open,
            distance: Some(0.5),
            wait: None,
        };
        let mut stores = vec![store("1", true)];
        if self.closed_nearest {
            stores.insert(0, store("0", false));
        }
        Ok(StoreSearch {
            address: near.clone(),
            stores,
        })
    }
}

impl Menus for FakeChain {
    async fn menu(&self, _store_id: &str) -> Result<Menu> {
        Ok(Menu::default())
    }
}

impl Orders for FakeChain {
    type Quote = FakeQuote;

    async fn price(&self, order: &Order) -> Result<FakeQuote> {
        order.check()?;
        self.priced.borrow_mut().push(order.clone());
        let receipt = Receipt {
            total: Money::from_cents(1000),
            currency: "USD",
            ..Receipt::default()
        };
        Ok(FakeQuote { id: 42, receipt })
    }

    async fn place(&self, quote: &FakeQuote, payment: &Payment) -> Result<Placed> {
        if let Some(error) = self.refusal.take() {
            return Err(error);
        }
        let total = payment.total(quote.receipt.total);
        self.placed.borrow_mut().push((quote.id, total));
        Ok(Placed {
            order_id: "fake-1".into(),
            total,
            currency: "USD",
            estimated_wait_minutes: None,
        })
    }
}

impl Tracker for FakeChain {}

fn ctx() -> Ctx {
    let config = Config {
        name: Some("Ada Lovelace".into()),
        email: Some("ada@example.com".into()),
        phone: Some("415-555-0100".into()),
        address: Some("222 2nd St, San Francisco, CA 94105".into()),
        ..Config::default()
    };
    Ctx {
        config,
        chain: ChainId::default(),
        json: true,
    }
}

fn args(place: bool) -> OrderArgs {
    OrderArgs {
        items: vec!["PIE*2,P=extra".parse().unwrap()],
        coupons: Vec::new(),
        store: None,
        carryout: false,
        address: None,
        name: None,
        email: None,
        phone: None,
        notes: None,
        at: None,
        place,
        pay: place.then_some(Pay::Cash),
        tip: None,
        yes: place,
    }
}

#[tokio::test]
async fn without_place_an_order_is_only_priced() {
    let chain = FakeChain::default();
    run(&chain, &ctx(), args(false)).await.unwrap();
    assert_eq!(chain.priced.borrow().len(), 1);
    assert!(chain.placed.borrow().is_empty());
}

#[tokio::test]
async fn the_nearest_open_store_and_the_config_details_fill_in_the_order() {
    let chain = FakeChain::default();
    run(&chain, &ctx(), args(false)).await.unwrap();
    let order = &chain.priced.borrow()[0];
    assert_eq!(order.store_id, "1");
    assert_eq!(order.address.city, "San Francisco");
    assert_eq!(order.customer.last_name, "Lovelace");
    assert_eq!(order.items[0].quantity, 2);
}

#[tokio::test]
async fn now_skips_a_closed_store_and_later_takes_the_nearest() {
    let chain = FakeChain {
        closed_nearest: true,
        ..FakeChain::default()
    };
    run(&chain, &ctx(), args(false)).await.unwrap();
    let mut later = args(false);
    later.at = Some(jiff::civil::date(2026, 12, 24).at(18, 30, 0, 0));
    run(&chain, &ctx(), later).await.unwrap();

    let priced = chain.priced.borrow();
    assert_eq!((priced[0].store_id.as_str(), priced[0].at), ("1", None));
    assert_eq!(priced[1].store_id, "0");
    assert!(priced[1].at.is_some());
}

#[tokio::test]
async fn placing_sends_back_the_quote_that_was_priced() {
    let chain = FakeChain::default();
    run(&chain, &ctx(), args(true)).await.unwrap();
    assert_eq!(*chain.placed.borrow(), [(42, Money::from_cents(1000))]);
}

#[test]
fn a_tip_is_only_left_out_of_a_cash_order_with_a_warning() {
    let tip = Some(Money::from_cents(500));
    let warning = left_out_tip(Some(Pay::Cash), tip).unwrap();
    assert!(warning.contains("5.00"), "{warning}");
    assert!(warning.contains("at the door"), "{warning}");

    assert_eq!(left_out_tip(Some(Pay::Cash), None), None);
    assert_eq!(left_out_tip(Some(Pay::Cash), Some(Money::ZERO)), None);
    assert_eq!(left_out_tip(Some(Pay::Card), tip), None);
}

#[tokio::test]
async fn a_cash_order_with_a_tip_is_placed_without_it() {
    let chain = FakeChain::default();
    let mut args = args(true);
    args.tip = Some(Money::from_cents(500));
    run(&chain, &ctx(), args).await.unwrap();
    assert_eq!(*chain.placed.borrow(), [(42, Money::from_cents(1000))]);
}

#[tokio::test]
async fn a_failure_after_the_order_was_sent_says_it_may_have_gone_through() {
    let failed_with = async |error| {
        let chain = FakeChain::default();
        chain.refusal.replace(Some(error));
        let error = run(&chain, &ctx(), args(true)).await.unwrap_err();
        format!("{error:#}")
    };
    let status = |status| Error::Status {
        chain: "Fake Pizza",
        status,
        url: "https://example.com".into(),
    };
    let unknown = failed_with(status(502)).await;
    assert!(unknown.contains("may have gone through"), "{unknown}");
    assert!(unknown.contains("502"), "{unknown}");

    let refused = Error::Rejected {
        chain: "Fake Pizza",
        codes: vec!["CardDeclined".into()],
    };
    for error in [refused, status(400)] {
        let certain = failed_with(error).await;
        assert!(!certain.contains("may have gone through"), "{certain}");
    }
}

#[tokio::test]
async fn placing_without_customer_details_is_refused_before_the_chain_hears_of_it() {
    let chain = FakeChain::default();
    let mut ctx = ctx();
    ctx.config.email = None;
    let error = run(&chain, &ctx, args(true)).await.unwrap_err();
    assert!(error.to_string().contains("email"), "{error}");
    assert!(chain.placed.borrow().is_empty());
}

#[tokio::test]
async fn a_chain_without_a_tracker_says_so() {
    let error = FakeChain::default().track("4155550100").await.unwrap_err();
    assert_eq!(
        error.to_string(),
        "this chain doesn't support tracking orders"
    );
}
