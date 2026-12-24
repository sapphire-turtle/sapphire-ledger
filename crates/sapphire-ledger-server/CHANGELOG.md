# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.2](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-server-v0.6.1...sapphire-ledger-server-v0.6.2) - 2026-12-24

### Added

- *(server)* base_currency in AppSettings, editable from the Settings page ([#60](https://github.com/sapphire-turtle/sapphire-ledger/pull/60))

### Fixed

- *(ledger)* a failed query reports the query's fault, not the ledger's
- *(ledger)* a real shape assertion, and honest Live/default docs
- *(config)* the ledger reads the key its Settings page declares
- *(config)* the table key is bare base_currency, not the dotted name

### Other

- origin/main into #122
- Merge pull request #120 from sapphire-turtle/maintain/sapphire-ledger-111-500-on-io
- origin/main into pr107
- *(ledger)* the 500 case breaks the read, not the query's reference
- *(ledger)* bind a free port in mcp_tools instead of the real 3173
- origin/main into feat/grafana-series
- origin/main; resolve the workspace re-export list against main's new dir constants
- *(config)* the key test drives its TOML from the declared section
- origin/main into feat/grafana-series
- *(server)* the Settings key is the key the config reads; hand-written form parses

## [0.6.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-server-v0.5.1...sapphire-ledger-server-v0.6.0) - 2026-12-06

### Added

- [**breaking**] sync without the Sapphire Bridge

## [0.5.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-server-v0.5.0...sapphire-ledger-server-v0.5.1) - 2026-11-21

### Other

- update Cargo.toml dependencies

## [0.5.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-server-v0.4.0...sapphire-ledger-server-v0.5.0) - 2026-11-20

### Other

- update Cargo.toml dependencies

## [0.4.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-server-v0.3.1...sapphire-ledger-server-v0.4.0) - 2026-11-06

### Changed

- sapphire-framework 0.28 (sapphire-turtle/sapphire-framework#402).

## [0.3.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-server-v0.3.0...sapphire-ledger-server-v0.3.1) - 2026-11-04

### Other

- update Cargo.toml dependencies

## [0.3.0](https://github.com/sapphire-turtle/sapphire-ledger/releases/tag/sapphire-ledger-server-v0.3.0) - 2026-11-03

### Added

- **Breaking:** one desktop binary that runs the CLI too; headless, cli and server crates

### Changed

- **Breaking:** sapphire-ledger-api 3.0.0, for sapphire-framework-server-api 6
- **Breaking:** sapphire-framework 0.26

### Fixed

- name each edition's releases, so update installs them
