# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]
## [0.1.4](https://github.com/BenjaminLucier/pizza/compare/v0.1.3...v0.1.4) - 2026-12-24

### Fixed

- Keep what was typed as a card's expiry out of errors ([#16](https://github.com/BenjaminLucier/pizza/pull/16))
- Fail when the chain drops the connection ([#17](https://github.com/BenjaminLucier/pizza/pull/17))
- Say when a failed order may have gone through ([#18](https://github.com/BenjaminLucier/pizza/pull/18))
- Refuse a price without a total ([#19](https://github.com/BenjaminLucier/pizza/pull/19))
- Refuse negative and overflowing tips ([#20](https://github.com/BenjaminLucier/pizza/pull/20))
- Refuse a topping given twice in different ways ([#21](https://github.com/BenjaminLucier/pizza/pull/21))
- Read an apartment in an address ([#22](https://github.com/BenjaminLucier/pizza/pull/22))
- Keep the address and country in the cart's command ([#23](https://github.com/BenjaminLucier/pizza/pull/23))
- Keep coupons the menu doesn't list in the cart ([#24](https://github.com/BenjaminLucier/pizza/pull/24))
- Go back to the cart when not leaving it ([#25](https://github.com/BenjaminLucier/pizza/pull/25))
- Print each error once, without the phone number or address ([#26](https://github.com/BenjaminLucier/pizza/pull/26))
- Warn when the config file asked for isn't there ([#29](https://github.com/BenjaminLucier/pizza/pull/29))
- Refuse an expired card ([#30](https://github.com/BenjaminLucier/pizza/pull/30))
- Refuse redirects to another server ([#31](https://github.com/BenjaminLucier/pizza/pull/31))
- Warn that a cash tip isn't part of the order ([#32](https://github.com/BenjaminLucier/pizza/pull/32))

### Documentation

- Match the docs and just check to what they do ([#27](https://github.com/BenjaminLucier/pizza/pull/27))
- Say that --json --place prints two documents ([#33](https://github.com/BenjaminLucier/pizza/pull/33))


## [0.1.3](https://github.com/BenjaminLucier/pizza/compare/v0.1.2...v0.1.3) - 2026-12-13

### Fixed

- Say plainly what the topping adjustment question asks ([#12](https://github.com/BenjaminLucier/pizza/pull/12))

## [0.1.2](https://github.com/BenjaminLucier/pizza/compare/v0.1.1...v0.1.2) - 2026-12-13

The first release with prebuilt binaries: install with Homebrew, the Windows install script or
`cargo binstall`.

### Added

- Build an order in a cart, choosing from the menu ([#10](https://github.com/BenjaminLucier/pizza/pull/10))

### Fixed

- Build the Linux release binaries with musl-gcc ([#9](https://github.com/BenjaminLucier/pizza/pull/9))

## [0.1.1](https://crates.io/crates/pizza/0.1.1) - 2026-12-13

Published to crates.io only: its Linux binaries failed to build, so it has no binary release. The
code is the same as 0.1.0.

## [0.1.0](https://crates.io/crates/pizza/0.1.0) - 2026-12-13

The first version, published to crates.io only.

### Added

- Find a chain's stores near an address, read a store's menu, toppings and coupons, price an order
  and place it with cash or a card, and track it by phone number
- Domino's in the United States and Canada
