# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.2](https://github.com/sapphire-turtle/sapphire-ledger/compare/v0.6.1...v0.6.2) - 2026-12-30

### Other

- release ([#113](https://github.com/sapphire-turtle/sapphire-ledger/pull/113))

## [0.6.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/v0.6.0...v0.6.1) - 2026-12-17

### Other

- update Cargo.lock dependencies

## [0.6.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/v0.5.1...v0.6.0) - 2026-12-06

### Added

- [**breaking**] sync without the Sapphire Bridge

## [0.5.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/v0.5.0...v0.5.1) - 2026-11-21

### Other

- update Cargo.lock dependencies

## [0.5.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/v0.4.0...v0.5.0) - 2026-11-20

### Added

- An install script in this repository, `install/install.sh` (`install/install.ps1` on Windows), installs the CLI from the latest release. It checks each download against the SHA-256 GitHub records for it and, when minisign is on the PATH, against its signature by sapphire-turtle's key; `--require-signature` (`-RequireSignature`) fails instead of warning when minisign is missing. It no longer installs sapphire-bridge along with it.

### Changed

- **Breaking:** sapphire-framework 0.29.1 and corundum-framework 0.13. The IPC handshake's API version is 7, so this release's CLI and MCP server talk only to an app server of this release. Times are jiff's, not chrono's, which is unmaintained (RUSTSEC-2026-0543).

## [0.4.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/v0.3.1...v0.4.0) - 2026-11-06

### Changed

- **Breaking:** sapphire-framework 0.28 and corundum-framework 0.11. `update` installs only a release file signed with sapphire-turtle's key: it fetches the file's `<file>.sig` from the same release and refuses a file without one, or whose signature does not match (sapphire-turtle/sapphire-framework#402).
- Each release file — the bare binaries for servers, the install script and `cargo binstall` — comes with its `<file>.sig`, made with sapphire-turtle's minisign key, which `update` checks (sapphire-turtle/sapphire-framework#402).

## [0.3.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/v0.3.0...v0.3.1) - 2026-11-04

### Fixed

- On Windows, `service install` no longer fails with "access is denied": the service is now a logon task for the installing user, which needs no administrator (sapphire-framework 0.27.1, corundum 0.9.1, sapphire-turtle/corundum-framework#105) ([#74](https://github.com/sapphire-turtle/sapphire-ledger/pull/74))

## [0.3.0](https://github.com/sapphire-turtle/sapphire-ledger/releases/tag/v0.3.0) - 2026-11-03

### Added

- **Breaking:** one desktop binary that runs the CLI too; headless, cli and server crates

### Changed

- **Breaking:** sapphire-framework 0.24. HTTP clients (`/mcp`) authenticate with API keys kept in the workspace (`<root>/.sapphire-ledger/api_keys/`), managed with `sapphire-ledger api-key list|add|retire|restore|rotate` (`external-device` is a hidden alias for this release). Every key has a profile: the workgroup's existing external-device tokens keep working but become **read-only**, so they may call only the reading tools (`list_accounts`, `query_postings`, `run_panel`, …); an agent that records entries needs a new key, `sapphire-ledger api-key add <name> --profile read-write`. Update `sapphire-bridge` together with the ledger.
- **Breaking:** the `workgroup`, `device` and `embedding` subcommands are gone: use `sapphire-bridge workgroup|device|embedding`.
- **Breaking:** sapphire-framework 0.26: `workspace init` and `select` without a directory use the app's default workspace, `<data dir>/workspaces/default`, not the current directory; pass `.` for the old behaviour.

### Fixed

- name each edition's releases, so update installs them

## [0.2.1](https://github.com/sapphire-turtle/sapphire-ledger/compare/v0.2.0...v0.2.1) - 2026-10-25

### Other

- updated the following local packages: sapphire-ledger-api, sapphire-ledger-core, sapphire-ledger-mcp

## [0.2.0](https://github.com/sapphire-turtle/sapphire-ledger/compare/v0.1.0...v0.2.0) - 2026-10-25

### Added

- let cargo binstall install the release binaries
- *(cli)* [**breaking**] panel list and panel run in place of budget report
- *(mcp)* query_series and panels as query presets, in place of budget_report
- *(api)* series query and panel types, and the panel templates
- *(cli)* budget report
- *(mcp)* budget tools and update_account for agents
- *(api)* [**breaking**] default tags and budgets in the ledger's API, version 2
- *(core)* copy accounts' default tags into new transactions

### Fixed

- budget edits carry template panels along; budget opening counts sub-accounts

### Other

- update to sapphire-framework 0.22
- note that any MCP client works, not only sapphire-agent
- Merge pull request #46 from sapphire-turtle/feat/binstall
- the series query, panels and the Charts screen

### Changed

- [**breaking**] sapphire-framework 0.22: the server's settings move from `server.toml` to `config.toml` (migrated on first start), `[mcp] http` is now `[http.mcp] enabled`, and `serve` restarts in place on `config set --restart`. New framework verb `config` reads and writes those settings by key. Upgrade `sapphire-bridge` together with the ledger.

## [0.1.0](https://github.com/sapphire-turtle/sapphire-ledger/releases/tag/v0.1.0) - 2026-10-15

### Added

- *(cli)* [**breaking**] print the help on a bare invocation instead of starting the server
- [**breaking**] accounts and transactions as Markdown with YAML front matter
- *(desktop)* the books and sync, as a client of the app server
- *(mcp)* move onto sapphire-framework's MCP (sapphire-framework#233)
- fold the CLI and the server into one sapphire-ledger binary ([#19](https://github.com/sapphire-turtle/sapphire-ledger/pull/19))
- *(cli)* add the write commands, so a person can record without an MCP client ([#15](https://github.com/sapphire-turtle/sapphire-ledger/pull/15))

### Other

- release with release-plz
- split the IPC API into sapphire-ledger-api
- *(license)* desktop under GPL-3.0-or-later; no license at the root
- *(deps)* sapphire-framework 0.19.0; reconnect to the bridge on its own
- Merge pull request #21 from sapphire-turtle/chore/framework-0.16
- unify the tagline — built on sapphire-framework, human-agent collaboration
- adopt repo-layout and language conventions; add CONTRIBUTING and README.ja
- /mcp over HTTP, authenticated per device ([#14](https://github.com/sapphire-turtle/sapphire-ledger/pull/14))
- Phase 1: record ids, the core write path, and an MCP server ([#9](https://github.com/sapphire-turtle/sapphire-ledger/pull/9))
- *(cli)* rename binary from `sale` to `sapphire-ledger`
- scaffold Cargo workspace with core/mcp/cli/desktop crates
