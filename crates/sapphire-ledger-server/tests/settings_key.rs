use sapphire_ledger_core::Config;
use sapphire_ledger_server::BASE_CURRENCY;

/// The key the Settings page edits must be the key the ledger config reads,
/// or editing it would change nothing the ledger looks at. The framework's
/// settings store splits a key on `.` and writes the tables on its path, so
/// the declared key is the dotted path, and the section it names is the one
/// `Config::base_currency_setting` reads back.
#[test]
fn the_settings_key_is_the_key_the_config_reads() {
    assert_eq!(
        BASE_CURRENCY,
        sapphire_ledger_core::BASE_CURRENCY_SETTING_KEY
    );
    assert_eq!(BASE_CURRENCY, "sapphire-ledger.base_currency");
    let (section, key) = BASE_CURRENCY
        .split_once('.')
        .expect("the declared key names a section and a key");
    assert_eq!(section, sapphire_ledger_core::BASE_CURRENCY_SECTION);
    assert_eq!(key, sapphire_ledger_core::BASE_CURRENCY_KEY);
    // The declared key must be the one the ledger's own reader looks under.
    // Both spellings land on the same value: the table form the file holds,
    // and the top-level form an older ledger carries.
    let table = format!("schema_version = 2\n[{section}]\n{key} = \"USD\"\n");
    let c: Config = toml::from_str(&table).expect("the declared form must parse");
    assert_eq!(c.base_currency(), "USD");
    let legacy = "schema_version = 2\nbase_currency = \"USD\"\n";
    let c: Config = toml::from_str(legacy).expect("an older ledger must parse");
    assert_eq!(c.base_currency(), "USD");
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
