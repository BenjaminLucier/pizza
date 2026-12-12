# Contributing

Thanks for helping out! Bug reports, ideas and pull requests are welcome.

Two crates live here: [`pizza`](crates/pizza), the library that talks to Domino's, and
[`pizza-cli`](crates/pizza-cli), the `pizza` command built on it. Behaviour belongs in the
library; the CLI should stay a thin layer of argument parsing and printing.

## Before you start

- **Bugs and small fixes:** a PR is welcome, ideally with a failing test.
- **Features and larger changes:** please open an issue first so we can agree
  on the approach before you spend time on it.
- Keep PRs small and focused, and justify every new dependency.
- By taking part you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Building

Any stable Rust from 1.88 on (the `rust-version` in `Cargo.toml`) builds the crates; the tests
and lints use the latest stable. Install [just](https://just.systems) and
[cargo-nextest](https://nexte.st), then:

```sh
just check                           # everything CI fails on
cargo run -p pizza-cli -- --help     # the CLI
cargo run -p pizza-cli -- stores 10001
```

### Testing without ordering pizza

The tests never touch Domino's. They run against [wiremock](https://docs.rs/wiremock) servers
replaying real responses saved in [`crates/pizza/tests/fixtures`](crates/pizza/tests/fixtures).
When Domino's changes a response, refresh the fixture by hand from a live **read-only** call
(store locator, profile, menu, `price-order`), and scrub anything personal from it (IP addresses,
user agents, order IDs). **Never call `place-order` while developing**: it orders real food.

`just smoke` prices an order against live Domino's without placing it.

## Checks

CI runs the following, and all must pass:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo nextest run --workspace --all-features --locked
cargo test --doc --workspace --all-features --locked
cargo doc --no-deps --all-features --locked   # with RUSTDOCFLAGS="--cfg docsrs -D warnings"
cargo deny --locked check
cargo semver-checks check-release              # once a version is on crates.io
cargo publish --dry-run --locked
zizmor .github/workflows
```

## Commit messages and PR titles

Commits follow [Conventional Commits](https://www.conventionalcommits.org/),
since the changelog is generated from them: `feat:` for new behaviour, `fix:`
for bugs, and `docs`, `refactor`, `test`, `perf`, `ci` or `chore` for the
rest. Mark breaking changes with `!`, as in `feat!: ...`.

PRs are squash-merged, so the **PR title** becomes the commit message, and CI
checks that it is a Conventional Commit.

## Who decides

This project is maintained by one person, who reviews every change and makes
the final call on direction. That's a matter of scale, not a closed door: if
you contribute regularly and want a bigger role, such as reviewing, owning a
part of the code or helping steer it, say so in an issue. This section will
change as the project gains maintainers.

## Releasing

For the maintainer. Versions follow [Semantic Versioning](https://semver.org),
and releases are automated with [release-plz](https://release-plz.dev) from
the commit messages on `main`.

1. Each push to `main` that includes a `feat`, `fix` or `perf` commit opens
   or updates a release PR. It bumps the versions in `Cargo.toml` and
   `Cargo.lock` and adds each crate's new `CHANGELOG.md` section. The PR is
   regenerated on every push, so make any edits to its changelog just
   before merging.
2. Merge the release PR.

The [release workflow](.github/workflows/release.yml) takes it from there.
It publishes `pizza` and then `pizza-cli` to crates.io, tags each
(`pizza-vX.Y.Z`, `pizza-cli-vX.Y.Z`) and creates their GitHub Releases. The
`pizza-cli` release starts as a draft, the binaries build into it, and it is
published once they are all up. The crates are published before the binaries
build, so if a build fails, re-run the failed jobs; if the code itself is
broken, fix it in a patch release and delete the stale draft.

## License

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this project by you shall be licensed under the
project's license (`MIT OR Apache-2.0`), as defined in the Apache-2.0
license, without any additional terms or conditions.
There is no CLA and no sign-off requirement.
