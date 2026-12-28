# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-core-v0.4.3...sapphire-ledger-core-v0.5.0) - 2026-12-24

### Added

- *(server)* base_currency in AppSettings, editable from the Settings page ([#60](https://github.com/sapphire-turtle/sapphire-ledger/pull/60))

### Fixed

- *(ledger)* init writes both base_currency spellings
- *(ledger)* a failed query reports the query's fault, not the ledger's
- *(ledger)* a real shape assertion, and honest Live/default docs
- *(config)* the ledger reads the key its Settings page declares
- *(config)* the table key is bare base_currency, not the dotted name
- *(core)* emit the section as a table, not a dotted literal key (review of #107)

### Other

- origin/main into #122
- *(ledger)* qualify 'every write' — set_base_currency writes the section only
- *(ledger)* the two base_currency spellings, in every place that still says one
- *(ledger)* the two base_currency spellings, as init now writes them
- *(ledger)* the 500 case breaks the read, not the query's reference
- origin/main; resolve the workspace re-export list against main's new dir constants
- cargo fmt on account_refs
- *(server)* the Settings key is the key the config reads; hand-written form parses

## [0.4.3](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-core-v0.4.2...sapphire-ledger-core-v0.4.3) - 2026-12-17

### Fixed

- *(core)* the walk and the root search name the path they failed on ([#101](https://github.com/sapphire-turtle/sapphire-ledger/pull/101))
- *(core)* review round 1 on the I/O-error paths
- *(core)* I/O errors name the path they failed on
- *(core)* record load errors state the reason once ([#11](https://github.com/sapphire-turtle/sapphire-ledger/pull/11))

### Other

- *(core)* blank line between the last two test items (re-review nit)
- *(core)* tidy the error-rendering tests
- *(core)* drop the unused workspace setup from the I/O-error test

## [0.4.2](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-core-v0.4.1...sapphire-ledger-core-v0.4.2) - 2026-12-06

### Other

- update Cargo.toml dependencies

## [0.4.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-core-v0.4.0...sapphire-ledger-core-v0.4.1) - 2026-11-21

### Other

- update Cargo.toml dependencies

## [0.4.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-core-v0.3.3...sapphire-ledger-core-v0.4.0) - 2026-11-20

### Breaking

- Dates are `jiff::civil::Date` and `created_at` / `updated_at` `jiff::Timestamp`, not chrono's: chrono is unmaintained (RUSTSEC-2026-0543).

### Changed

- Records are written as before (`created_at = "2026-05-21T18:30:00+09:00"`), and releases on chrono still read them. A `created_at` or `updated_at` without an offset is read in this host's time zone, where it made the ledger fail to load before.
- sapphire-framework 0.29, corundum-framework 0.13.

## [0.3.3](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-core-v0.3.2...sapphire-ledger-core-v0.3.3) - 2026-11-06

### Changed

- sapphire-framework 0.28 (sapphire-turtle/sapphire-framework#402).

## [0.3.2](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-core-v0.3.1...sapphire-ledger-core-v0.3.2) - 2026-11-04

### Other

- update Cargo.toml dependencies

## [0.3.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-core-v0.3.0...sapphire-ledger-core-v0.3.1) - 2026-11-03

### Changed

- sapphire-framework 0.26

## [0.3.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-core-v0.2.0...sapphire-ledger-core-v0.3.0) - 2026-10-25

### Added

- *(mcp)* add_transactions, many transactions in one call, all or none

### Other

- Merge pull request #41 from sapphire-turtle/release-plz/2026-10-16T04-45-46Z

## [0.2.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/sapphire-ledger-core-v0.1.0...sapphire-ledger-core-v0.2.0) - 2026-10-25

### Added

- *(cli)* [**breaking**] panel list and panel run in place of budget report
- *(core)* panels — saved charts of series queries, with their ops and checks
- *(core)* a generic series query — flow, balance and budget lines
- *(core)* a budget's month as a day-by-day report
- *(core)* budget records, their writes and their validation
- *(core)* update an account's default tags
- *(core)* copy accounts' default tags into new transactions

### Fixed

- budget edits carry template panels along; budget opening counts sub-accounts
- final review — balance plot scale, aligned axes, month overflow, ops order

## [0.1.0](https://github.com/sapphire-turtle/sapphire-ledger/releases/tag/sapphire-ledger-core-v0.1.0) - 2026-10-15

### Added

- [**breaking**] accounts and transactions as Markdown with YAML front matter
- *(desktop)* the books and sync, as a client of the app server
- fold the CLI and the server into one sapphire-ledger binary ([#19](https://github.com/sapphire-turtle/sapphire-ledger/pull/19))

### Other

- *(core)* give init_completes_a_bare_marker a tempfile directory
- Merge pull request #31 from sapphire-turtle/chore/framework-0.20
- *(core)* make each test's directory with tempfile
- *(deps)* sapphire-framework 0.20.0; init completes a bare marker
- *(deps)* move to sapphire-framework 0.16.0
- adopt repo-layout and language conventions; add CONTRIBUTING and README.ja
