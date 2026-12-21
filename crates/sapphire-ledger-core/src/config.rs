use serde::{Deserialize, Serialize};

/// The on-disk layout this build reads and writes.
///
/// 1. Every record is TOML.
/// 2. Accounts and transactions are Markdown with YAML front matter; their
///    description / comment is the body. `sapphire-ledger migrate` upgrades
///    a version-1 ledger.
pub const CURRENT_SCHEMA_VERSION: u32 = 2;

/// The key this setting is declared under: the same one the server's
/// `AppSettings::defs()` declares, so the Settings page edits the key the
/// ledger reads.
pub const BASE_CURRENCY_KEY: &str = "base_currency";

/// The table that spelling lives under, and the file it lives in.
pub const BASE_CURRENCY_SECTION: &str = "sapphire-ledger";

/// The table key the server's `AppSettings::defs()` declares for the base
/// currency, in the form the framework's settings store writes it: a dotted
/// path whose segments are the section and the key. `config.set` splits the
/// key on `.` and writes the tables on its path, so this is the spelling the
/// Settings page's write lands as — the one [`Config::base_currency_setting`]
/// reads back.
pub const BASE_CURRENCY_SETTING_KEY: &str = "sapphire-ledger.base_currency";

/// The currency the ledger is reported in when a query names no other.
///
/// It has two spellings in `.sapphire-ledger/config.toml`, and both are read:
/// the required top-level `base_currency` that `init_workspace` has always
/// written, and `[sapphire-ledger] base_currency`, which is the key the
/// server declares and the Settings page writes. [`Config::base_currency`]
/// is where the two meet — the table's spelling wins when both are present,
/// because that is the one a person edited last.
///
/// A write emits both spellings with the same value ([`Config::to_table`]), so
/// a ledger stays readable by a build from before the key was declared; the
/// top-level copy is dropped for good once every build reads the table's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Config {
    pub schema_version: u32,
    /// The top-level spelling, the one every ledger written before this key was
    /// declared has. Defaulted, so a hand-edited file that omits it still
    /// loads; a write emits it alongside the table's, never instead of it.
    #[serde(default = "default_base_currency")]
    pub base_currency: String,
    /// The same key under its own table, as the Settings page writes it.
    ///
    /// Deserialized but never serialized: [`Config::to_table`] emits one
    /// spelling, and that is this one when it is set. Read through the
    /// section's own table rather than a top-level field, which is where the
    /// key lives once it is declared.
    #[serde(default, skip_serializing)]
    pub base_currency_setting: Option<String>,
    #[serde(default)]
    pub cache: CacheConfig,
}

/// The ledger as it is read: the derived shape, plus the table's own spelling
/// of the base currency, which lives in its own section.
#[derive(Deserialize)]
struct ConfigTable {
    schema_version: u32,
    #[serde(default = "default_base_currency")]
    base_currency: String,
    #[serde(default)]
    cache: CacheConfig,
}

impl From<ConfigTable> for Config {
    fn from(t: ConfigTable) -> Self {
        Self {
            schema_version: t.schema_version,
            base_currency: t.base_currency,
            base_currency_setting: None,
            cache: t.cache,
        }
    }
}

impl<'de> Deserialize<'de> for Config {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let table = toml::Table::deserialize(deserializer)?;
        let mut config: Config = ConfigTable::deserialize(toml::Value::Table(table.clone()))
            .map_err(serde::de::Error::custom)?
            .into();
        if let Some(value) = table
            .get(BASE_CURRENCY_SECTION)
            .and_then(toml::Value::as_table)
            .and_then(|t| t.get(BASE_CURRENCY_KEY))
        {
            let currency = value.as_str().ok_or_else(|| {
                serde::de::Error::custom(format!(
                    "`{BASE_CURRENCY_KEY}` in `[{BASE_CURRENCY_SECTION}]` is not a string"
                ))
            })?;
            config.base_currency_setting = Some(currency.to_owned());
        }
        Ok(config)
    }
}

impl Config {
    /// The currency in effect: the table's spelling if there is one, else the
    /// top-level one every ledger written before this key was declared has.
    pub fn base_currency(&self) -> &str {
        self.base_currency_setting
            .as_deref()
            .filter(|c| !c.trim().is_empty())
            .unwrap_or(&self.base_currency)
    }

    /// The config as one table, for writing back.
    ///
    /// Emits both spellings, with the same value. The top-level one is what
    /// every build before this key was declared reads, and it is a required
    /// field there, so a ledger written without it cannot be opened by an old
    /// build at all; the table's is the key the Settings page writes. Writing
    /// both at init keeps a new ledger readable by an old build, and reading
    /// still prefers the table's, so the two cannot disagree about what is in
    /// effect. Every write through this function emits both, so the top-level
    /// copy never goes stale into a wrong currency; removing it is a separate
    /// change, for once every build reads the table's.
    ///
    /// [`Config::set_base_currency`] is the exception: it edits the section
    /// only, leaving the top-level copy at the currency init wrote. That copy
    /// is then stale, but never in effect, since reads prefer the table's.
    pub fn to_table(&self) -> toml::Table {
        let written = self
            .base_currency_setting
            .as_deref()
            .unwrap_or(&self.base_currency);
        let mut table = toml::Table::new();
        // The section's table, keyed by the bare name: a section is a table in
        // the file, not a literal dotted key.
        let mut section = toml::map::Map::new();
        section.insert(
            BASE_CURRENCY_KEY.into(),
            toml::Value::String(written.to_owned()),
        );
        table.insert(
            "schema_version".into(),
            toml::Value::Integer(self.schema_version as i64),
        );
        table.insert(
            BASE_CURRENCY_KEY.into(),
            toml::Value::String(written.to_owned()),
        );
        table.insert(BASE_CURRENCY_SECTION.into(), toml::Value::Table(section));
        if self.cache != CacheConfig::default() {
            table.insert(
                "cache".into(),
                toml::Value::Table(toml::map::Map::from_iter([(
                    "scan_interval".into(),
                    toml::Value::Integer(self.cache.scan_interval as i64),
                )])),
            );
        }
        table
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheConfig {
    #[serde(default = "default_scan_interval")]
    pub scan_interval: u64,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            scan_interval: default_scan_interval(),
        }
    }
}

/// What a ledger with neither spelling says its base currency is.
const DEFAULT_BASE_CURRENCY: &str = "JPY";

fn default_base_currency() -> String {
    DEFAULT_BASE_CURRENCY.to_owned()
}

fn default_scan_interval() -> u64 {
    60
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(base: &str, table: Option<&str>) -> Config {
        Config {
            schema_version: CURRENT_SCHEMA_VERSION,
            base_currency: base.into(),
            base_currency_setting: table.map(str::to_owned),
            cache: CacheConfig::default(),
        }
    }

    #[test]
    fn the_table_spelling_wins_when_both_are_present() {
        let c = config("JPY", Some("USD"));
        assert_eq!(c.base_currency(), "USD");
    }

    #[test]
    fn the_top_level_spelling_is_the_fallback() {
        assert_eq!(config("JPY", None).base_currency(), "JPY");
        // A blank table entry is not a currency; it is an empty field left behind.
        assert_eq!(config("JPY", Some("  ")).base_currency(), "JPY");
    }

    /// The value the table spelling holds, as it goes to disk.
    fn written(table: &toml::Table) -> Option<String> {
        table
            .get(BASE_CURRENCY_SECTION)
            .and_then(toml::Value::as_table)
            .and_then(|t| t.get(BASE_CURRENCY_KEY))
            .and_then(|v| v.as_str())
            .map(str::to_owned)
    }

    /// A write emits both spellings, with the same value: the top-level one so
    /// an old build — which requires it — can still open the ledger, the table's
    /// because that is the key the Settings page shows.
    #[test]
    fn a_write_emits_both_spellings_with_the_same_value() {
        let table = config("JPY", Some("USD")).to_table();
        assert_eq!(
            table.get("base_currency").and_then(|v| v.as_str()),
            Some("USD"),
            "an old build reads the top-level spelling and requires it: {table:?}"
        );
        assert_eq!(
            written(&table).as_deref(),
            Some("USD"),
            "the table's spelling is the one a person edited: {table:?}"
        );

        let rendered = toml::to_string(&table).unwrap();
        assert!(
            rendered.contains("[sapphire-ledger]"),
            "the declared spelling must be written: {rendered}"
        );
        // And it reads back as the same ledger: the table value is the one in
        // effect, and the top-level field falls back to it.
        let back: Config = toml::from_str(&rendered).unwrap();
        assert_eq!(
            back.base_currency_setting.as_deref(),
            Some("USD"),
            "the table's spelling must come back: {rendered}"
        );
        assert_eq!(back.base_currency(), "USD");
        assert_eq!(back.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn a_hand_written_table_spelling_is_read() {
        // The form docs/design.md shows, written by hand rather than by a
        // previous write of this build.
        let text = "schema_version = 2\nbase_currency = \"JPY\"\n\n[sapphire-ledger]\nbase_currency = \"USD\"\n";
        let c: Config = toml::from_str(text).expect("the documented form must parse");
        assert_eq!(c.base_currency(), "USD");
        assert_eq!(c.base_currency_setting.as_deref(), Some("USD"));
    }

    #[test]
    fn a_ledger_with_only_the_top_level_spelling_still_reads() {
        let text = "schema_version = 2\nbase_currency = \"JPY\"\n";
        let c: Config = toml::from_str(text).expect("an old ledger must still parse");
        assert_eq!(c.base_currency(), "JPY");
        assert_eq!(c.base_currency_setting, None);
    }
}
