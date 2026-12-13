# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
