use serde::{Deserialize, Serialize};

/// The on-disk layout this build reads and writes.
///
/// 1. Every record is TOML.
/// 2. Accounts and transactions are Markdown with YAML front matter; their
///    description / comment is the body. `sapphire-ledger migrate` upgrades
///    a version-1 ledger.
///
/// Version 3 removes the vestigial `[cache]` table older builds wrote:
/// `sapphire-ledger migrate` sweeps it out of `config.toml` (#99).
pub const CURRENT_SCHEMA_VERSION: u32 = 3;

/// [`Config::legacy_cache`]'s TOML key — the reserved `[cache]` table older
/// builds wrote (`scan_interval`, which nothing ever read).
pub(crate) const LEGACY_CACHE_KEY: &str = "cache";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub schema_version: u32,
    pub base_currency: String,
    /// A `[cache]` table written by older builds (it held a reserved
    /// `scan_interval` nothing ever read). Nothing reads it and nothing new
    /// writes it; the alias keeps pre-sweep files parsing, and
    /// `migrate_workspace` sweeps the table out of `config.toml` so the next
    /// run of this build simply never sees it.
    #[serde(default, skip_serializing, alias = "cache")]
    pub legacy_cache: Option<toml::Table>,
}
