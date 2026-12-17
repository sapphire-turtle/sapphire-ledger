use sapphire_ledger_core::Config;
use sapphire_ledger_server::BASE_CURRENCY;

/// The key the Settings page edits must be the key the ledger config reads,
/// or editing it would change nothing the ledger looks at.
#[test]
fn the_settings_key_is_the_key_the_config_reads() {
    assert_eq!(BASE_CURRENCY, "base_currency");
}

/// The form docs/design.md shows, written by hand rather than by a previous
/// write of this build, must parse and win over the top-level spelling.
#[test]
fn a_hand_written_table_spelling_is_read() {
    let text = "schema_version = 2\nbase_currency = \"JPY\"\n\n[sapphire-ledger]\nbase_currency = \"USD\"\n";
    let c: Config = toml::from_str(text).expect("the documented form must parse");
    assert_eq!(c.base_currency(), "USD");
    assert_eq!(c.base_currency_setting.as_deref(), Some("USD"));
}
