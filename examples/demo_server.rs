//! A stand-in Domino's for the README's recordings (`demo/record.sh`): it answers with the
//! responses recorded in `tests/fixtures/dominos/`, so the demo shows the same stores, menu and
//! prices every time, open or closed, and can't order anything.
//!
//! `cargo run --example demo_server -- 127.0.0.1:8765`, then point `pizza` at it with
//! `PIZZA_API_URL=http://127.0.0.1:8765`. It runs until it's stopped.

use std::net::{SocketAddr, TcpListener};

use clap::Parser;

use serde_json::Value;
use wiremock::matchers::{method, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/tests/fixtures/dominos/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("parsing {path}: {e}"))
}

/// A stand-in Domino's that replays the recorded responses.
#[derive(Parser)]
struct Args {
    /// Where to listen.
    #[arg(default_value = "127.0.0.1:8765")]
    address: SocketAddr,
}

#[tokio::main]
async fn main() {
    let address = Args::parse().address;
    let listener =
        TcpListener::bind(address).unwrap_or_else(|e| panic!("listening on {address}: {e}"));
    let server = MockServer::builder().listener(listener).start().await;
    let routes = [
        ("GET", "^/power/store-locator$", "store-locator.json"),
        ("GET", r"^/power/store/\w+/menu$", "menu.json"),
        ("POST", "^/power/price-order$", "price-order.json"),
    ];
    for (verb, route, file) in routes {
        let mut body = fixture(file);
        // The five nearest stores fit on one screen with the heading.
        if let Some(stores) = body.get_mut("Stores").and_then(Value::as_array_mut) {
            stores.truncate(5);
        }
        Mock::given(method(verb))
            .and(path_regex(route))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
    }
    println!("{}", server.uri());
    std::future::pending::<()>().await;
}
