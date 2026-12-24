//! The `pizza` binary against a mock Domino's: what a user types and sees.

use std::process::Command;

use assert_cmd::assert::OutputAssertExt;
use predicates::prelude::*;
use predicates::str::contains;
use serde_json::Value;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/tests/fixtures/dominos/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// `pizza` pointed at the mock, with no config file and no `PIZZA_*` settings leaking in.
fn pizza(server: &MockServer, config: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pizza"));
    for (key, _) in std::env::vars() {
        if key.starts_with("PIZZA_") {
            command.env_remove(key);
        }
    }
    command
        .env("PIZZA_API_URL", server.uri())
        .env("PIZZA_TRACKER_URL", format!("{}/tracker/", server.uri()))
        .env("PIZZA_CONFIG", config);
    command
}

async fn server() -> MockServer {
    let server = MockServer::start().await;
    for (route, file) in [
        ("/power/store-locator", "store-locator.json"),
        ("/power/store/7764/menu", "menu.json"),
        ("/power/price-order", "price-order.json"),
    ] {
        Mock::given(path(route))
            .respond_with(ResponseTemplate::new(200).set_body_json(fixture(file)))
            .mount(&server)
            .await;
    }
    server
}

async fn run(mut command: Command) -> std::process::Output {
    tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn stores_lists_the_nearest_first() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let mut command = pizza(&server, &dir.path().join("config.toml"));
    command.args(["stores", "222 2nd St, San Francisco, CA 94105"]);
    run(command)
        .await
        .assert()
        .success()
        .stdout(contains("7764"))
        .stdout(contains("728 Geary St."));
}

#[tokio::test]
async fn menu_searches_by_words() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let mut command = pizza(&server, &dir.path().join("config.toml"));
    command.args(["menu", "--store", "7764", "large", "hand", "tossed"]);
    run(command)
        .await
        .assert()
        .success()
        .stdout(contains("14SCREEN"));
}

#[tokio::test]
async fn order_without_place_only_prices() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let mut command = pizza(&server, &dir.path().join("config.toml"));
    command.args([
        "order",
        "--store",
        "7764",
        "--carryout",
        "--item",
        "14SCREEN,P",
    ]);
    run(command)
        .await
        .assert()
        .success()
        .stdout(contains("21.71"))
        .stderr(contains("Nothing was ordered"));
    let placed = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .any(|r| r.url.path().contains("place-order"));
    assert!(!placed);
}

#[tokio::test]
async fn placing_from_a_script_needs_yes() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let mut command = pizza(&server, &dir.path().join("config.toml"));
    command.args([
        "order",
        "--store",
        "7764",
        "--carryout",
        "--item",
        "14SCREEN",
        "--place",
        "--pay",
        "cash",
        "--name",
        "Ada Lovelace",
        "--email",
        "ada@example.com",
        "--phone",
        "4155550100",
    ]);
    run(command)
        .await
        .assert()
        .failure()
        .stderr(contains("--yes"));
}

#[tokio::test]
async fn cards_are_never_read_from_a_pipe() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let mut command = pizza(&server, &dir.path().join("config.toml"));
    command.args([
        "order",
        "--store",
        "7764",
        "--carryout",
        "--item",
        "14SCREEN",
        "--place",
        "--pay",
        "card",
        "--yes",
        "--name",
        "Ada Lovelace",
        "--email",
        "ada@example.com",
        "--phone",
        "4155550100",
    ]);
    run(command)
        .await
        .assert()
        .failure()
        .stderr(contains("terminal prompt"));
}

#[tokio::test]
async fn placing_needs_the_customer_details() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let mut command = pizza(&server, &dir.path().join("config.toml"));
    command.args([
        "order",
        "--store",
        "7764",
        "--carryout",
        "--item",
        "14SCREEN",
        "--place",
        "--pay",
        "cash",
        "--yes",
    ]);
    run(command)
        .await
        .assert()
        .failure()
        .stderr(contains("first name"));
}

#[tokio::test]
async fn config_init_writes_a_template_once() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("nested").join("config.toml");
    let mut first = pizza(&server, &file);
    first.args(["config", "init"]);
    run(first).await.assert().success();
    assert!(std::fs::read_to_string(&file).unwrap().contains("# name ="));

    let mut second = pizza(&server, &file);
    second.args(["config", "init"]);
    run(second)
        .await
        .assert()
        .failure()
        .stderr(contains("already exists"));
}

#[tokio::test]
async fn a_config_file_that_was_named_but_is_not_there_gets_a_warning() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("typo.toml");
    let named = || contains("warning: ").and(contains(missing.display().to_string()));

    let mut from_env = pizza(&server, &missing);
    from_env.args(["stores", "94105", "--json"]);
    let output = run(from_env).await;
    serde_json::from_slice::<Value>(&output.stdout).unwrap();
    output.assert().success().stderr(named());

    let mut from_flag = pizza(&server, &missing);
    from_flag.env_remove("PIZZA_CONFIG");
    from_flag.arg("--config").arg(&missing);
    from_flag.args(["config", "show"]);
    run(from_flag).await.assert().success().stderr(named());
}

#[tokio::test]
async fn a_missing_config_file_is_only_warned_about_when_it_was_asked_for() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("config.toml");
    let quiet = || contains("warning").not();

    let mut default = pizza(&server, &missing);
    default.env_remove("PIZZA_CONFIG");
    for home in ["HOME", "XDG_CONFIG_HOME", "USERPROFILE", "APPDATA"] {
        default.env(home, dir.path());
    }
    default.args(["stores", "94105"]);
    run(default).await.assert().success().stderr(quiet());

    for action in ["path", "init"] {
        let mut command = pizza(&server, &missing);
        command.args(["config", action]);
        run(command).await.assert().success().stderr(quiet());
    }
}

#[tokio::test]
async fn the_config_file_fills_in_the_store() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    std::fs::write(&file, "store = \"7764\"\n").unwrap();
    let mut command = pizza(&server, &file);
    command.args(["menu", "pepperoni"]);
    run(command).await.assert().success();
}

#[tokio::test]
async fn the_config_store_is_only_used_for_its_own_chain() {
    let server = server().await;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    std::fs::write(
        &file,
        "chain = \"dominos\"\nstore = \"7764\"\ncountry = \"us\"\n",
    )
    .unwrap();
    let mut command = pizza(&server, &file);
    command.args(["--chain", "dominos", "menu", "--json", "pepperoni"]);
    run(command)
        .await
        .assert()
        .success()
        .stdout(contains("\"code\""));
}

#[test]
fn unknown_chains_are_refused_with_the_list_of_known_ones() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pizza"));
    command.args(["--chain", "pizza-planet", "stores", "94105"]);
    command.assert().failure().stderr(contains("dominos"));
}

#[test]
fn bad_items_fail_before_any_request() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pizza"));
    command.args(["order", "--store", "7764", "--item", "14SCREEN,P=lots"]);
    command.assert().failure().stderr(contains("lots"));
}

#[test]
fn an_order_without_items_needs_a_terminal_to_build_it_in() {
    // assert_cmd gives the command no terminal, as a script would.
    let mut command = Command::new(env!("CARGO_BIN_EXE_pizza"));
    command.args(["order", "--store", "7764"]);
    command
        .assert()
        .failure()
        .stderr(contains("give at least one --item"))
        .stderr(contains("at a terminal"));
}

#[test]
fn a_closed_pipe_ends_the_command_quietly() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_pizza"))
        .env("PIZZA_CONFIG", dir.path().join("config.toml"))
        .args(["config", "path"])
        .stdout(writer)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn errors_start_with_error() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pizza"));
    command.args(["order", "--store", "7764", "--item", "14SCREEN,P=lots"]);
    command
        .assert()
        .failure()
        .stderr(predicates::str::starts_with("error: "));
}
