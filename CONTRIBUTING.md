# Contributing

Thanks for helping out! Bug reports, ideas and pull requests are welcome.

`pizza` is one binary. The commands (`src/commands.rs`) are written once against the traits in
`src/chain.rs`, using the shared types in `src/model/`; each chain (`src/dominos.rs`, so far)
implements those traits over its own API. Keep chain-specific knowledge inside the chain's
module, and everything a user sees in the commands and `src/output.rs`, styled with the named
roles in `src/theme.rs` (never a colour picked by hand). Results go to stdout and everything else
(headings, hints, spinners, prompts) to stderr, and `--json` output keeps its shape.

## Before you start

- **Bugs and small fixes:** a PR is welcome, ideally with a failing test.
- **Features and larger changes:** please open an issue first so we can agree
  on the approach before you spend time on it.
- Keep PRs small and focused, and justify every new dependency.
- By taking part you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Building

Any stable Rust from 1.88 on (the `rust-version` in `Cargo.toml`) builds the crates; the tests
and lints use the latest stable. Install [just](https://just.systems),
[cargo-nextest](https://nexte.st) and
[cargo-deny](https://embarkstudios.github.io/cargo-deny/), then:

```sh
just check                           # what CI runs, but for the MSRV build and zizmor
cargo run -- --help
cargo run -- stores 10001
```

### Testing without ordering pizza

The tests never touch a real chain. They run against [wiremock](https://docs.rs/wiremock)
servers replaying real responses saved in [`tests/fixtures`](tests/fixtures), one folder per
chain. When a chain changes a response, refresh the fixture by hand from a live **read-only**
call (store locator, menu, pricing), and scrub anything personal from it (IP addresses, user
agents, order IDs). **Never call a place-order endpoint while developing**: it orders real food.

`just smoke` prices an order against live Domino's without placing it.

### The README's images

The demo GIF and screenshots in `docs/images/` are recorded with VHS against the same fixtures,
through a stand-in server, so they never call a real chain. When what `pizza` prints changes, run
`demo/record.sh` and commit the new images; [`demo/README.md`](demo/README.md) has the details.

## Checks

CI runs the following, and all must pass:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo nextest run --workspace --all-features --locked
cargo check --locked        # with the rust-version toolchain (1.88)
cargo deny --locked check
zizmor .github/workflows
```

## Adding a chain

New chains are the most welcome contribution. Please open an issue first naming the chain and
the countries, so two people don't build the same one. Then:

1. **Find the API.** Most chains' ordering websites run on a JSON API. Map it from the browser's
   network tab: store search, menu, pricing, placing and, if there is one, tracking. Never place
   a real order to find out how placing works; work it out from the site's own requests and from
   prior art, and say in the PR how you know.
2. **Write the module**, `src/<chain>.rs`, with its wire types in `src/<chain>/wire.rs`. A type
   for the chain implements, from `src/chain.rs`:
   - `Stores::find_stores`, `Menus::menu`, `Orders::price` and `Orders::place`, mapping to and
     from the shared types in `src/model/`. Read `Orders::Quote`: placing must send exactly what
     was priced, so the quote carries whatever the chain needs for that.
   - `Tracker`: `impl Tracker for YourChain {}` if the chain has no tracker; the default says so.
   - `Chain::info` with its name and countries.

   Check anything that ends up in a URL (store IDs, paths a response hands back), as
   `src/dominos.rs` does, and never put card details anywhere but the place-order request.
3. **Register it**: a variant in `ChainId` (`src/chain.rs`) and its arm in `run` (`src/main.rs`).
   The compiler points at both.
4. **Test it** the way `src/dominos/tests.rs` does: recorded, scrubbed responses in
   `tests/fixtures/<chain>/`, the request payloads the chain expects, its refusals, and that
   placing sends the priced order. `src/commands/order/tests.rs` shows the guarantees every chain
   gets from the shared order flow.
5. **Document it**: the README's introduction, and the bug template's chain list.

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
   or updates a release PR. It bumps `version` in `Cargo.toml` and
   `Cargo.lock` and adds the new `CHANGELOG.md` section. The PR is
   regenerated on every push, so make any edits to its changelog just
   before merging.
2. Merge the release PR.

The [release workflow](.github/workflows/release.yml) takes it from there.
It publishes the crate to crates.io, tags the commit (`vX.Y.Z`) and creates
a draft GitHub Release, builds the binaries into it, publishes the release,
updates the [Homebrew tap](https://github.com/BenjaminLucier/homebrew-tap),
and installs the result through Homebrew and the Windows script to check
it. A pre-release version, such as `1.2.0-rc.1`, skips Homebrew. The crate
is published before the binaries build, so if a build fails, re-run the
failed jobs; if the code itself is broken, fix it in a patch release and
delete the stale draft.

## License

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this project by you shall be licensed under the
project's license (`MIT OR Apache-2.0`), as defined in the Apache-2.0
license, without any additional terms or conditions.
There is no CLA and no sign-off requirement.
