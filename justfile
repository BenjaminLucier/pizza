# List the recipes.
default:
    @just --list

# The full gate: everything CI fails on, but for the oldest-Rust build and the workflow audit.
check: lint test deny
    cargo fmt --all --check

# Format everything.
fmt:
    cargo fmt --all

# Lint without running tests.
lint:
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

# Unit and integration tests. (A binary has no doc tests.)
test:
    cargo nextest run --workspace --all-features --locked

# Supply-chain checks: advisories, licenses, bans and sources.
deny:
    cargo deny --locked check

# Price a real order against live Domino's (orders nothing).
smoke:
    cargo run -q -- stores "222 2nd St, San Francisco, CA 94105"
    cargo run -q -- order --carryout --address "222 2nd St, San Francisco, CA 94105" --item 14SCREEN,P
