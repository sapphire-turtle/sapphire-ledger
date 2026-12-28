# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.2](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-mcp-v0.5.1...sapphire-ledger-mcp-v0.5.2) - 2026-12-24

### Fixed

- *(ledger)* a load-time refusal is 500, not 400
- *(ledger)* a failed query reports the query's fault, not the ledger's

### Other

- *(deps)* bump the cargo group across 1 directory with 2 updates
- *(ledger)* say how query_status tells the two failures apart
- *(ledger)* the 500 case breaks the read, not the query's reference
- origin/main into feat/grafana-series
- origin/main into feat/grafana-series
- *(mcp)* run_query_series, shared by the method and other callers

## [0.5.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-mcp-v0.5.0...sapphire-ledger-mcp-v0.5.1) - 2026-12-17

### Other

- updated the following local packages: sapphire-ledger-core

## [0.5.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-mcp-v0.4.1...sapphire-ledger-mcp-v0.5.0) - 2026-12-06

### Added

- [**breaking**] sync without the Sapphire Bridge

## [0.4.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-mcp-v0.4.0...sapphire-ledger-mcp-v0.4.1) - 2026-11-21

### Other

- update Cargo.toml dependencies

## [0.4.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-mcp-v0.3.2...sapphire-ledger-mcp-v0.4.0) - 2026-11-20

### Other

- [**breaking**] dates and timestamps are jiff's, not chrono's (RUSTSEC-2026-0543)

## [0.3.2](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-mcp-v0.3.1...sapphire-ledger-mcp-v0.3.2) - 2026-11-06

### Changed

- sapphire-framework 0.28 (sapphire-turtle/sapphire-framework#402).

## [0.3.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-mcp-v0.3.0...sapphire-ledger-mcp-v0.3.1) - 2026-11-04

### Other

- update Cargo.toml dependencies

## [0.3.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-mcp-v0.2.1...sapphire-ledger-mcp-v0.3.0) - 2026-11-03

### Changed

- **Breaking:** sapphire-ledger-api 3.0.0, for sapphire-framework-server-api 6
- **Breaking:** sapphire-framework 0.26

## [0.2.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-mcp-v0.2.0...sapphire-ledger-mcp-v0.2.1) - 2026-10-25

### Added

- *(mcp)* add_transactions, many transactions in one call, all or none

### Other

- Merge pull request #41 from sapphire-turtle/release-plz/2026-10-16T04-45-46Z

## [0.2.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-mcp-v0.1.0...sapphire-ledger-mcp-v0.2.0) - 2026-10-25

### Added

- *(mcp)* query_series and panels as query presets, in place of budget_report
- *(api)* series query and panel types, and the panel templates
- *(mcp)* budget tools and update_account for agents
- *(mcp)* budget and account-update methods on the app server
- *(api)* [**breaking**] default tags and budgets in the ledger's API, version 2
- *(core)* copy accounts' default tags into new transactions

### Fixed

- budget edits carry template panels along; budget opening counts sub-accounts

### Other

- say update ops rewrite from known fields

## [0.1.0](https://github.com/sapphire-turtle/sapphire-ledger/releases/tag/sapphire-ledger-mcp-v0.1.0) - 2026-10-15

### Added

- [**breaking**] accounts and transactions as Markdown with YAML front matter
- *(desktop)* the books and sync, as a client of the app server
- *(mcp)* move onto sapphire-framework's MCP (sapphire-framework#233)
- fold the CLI and the server into one sapphire-ledger binary ([#19](https://github.com/sapphire-turtle/sapphire-ledger/pull/19))

### Other

- split the IPC API into sapphire-ledger-api
- *(deps)* sapphire-framework 0.18.0, rmcp 3.5
- adopt repo-layout and language conventions; add CONTRIBUTING and README.ja
