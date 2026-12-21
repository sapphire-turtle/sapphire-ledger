use std::error::Error as _;
use std::fs;
use std::path::Path;

use sapphire_ledger_core::{
    Workspace, account_name_from_relative_path, account_name_segments, account_relative_path,
    assertion_relative_path, init_workspace, load_workspace, transaction_relative_path,
    walk_toml_files,
};

#[test]
fn account_name_to_path_roundtrip() {
    let name = "Assets:Cash:USD";
    let rel = account_relative_path(name).unwrap();
    assert_eq!(rel, Path::new("accounts/Assets/Cash/USD.md"));
    let back = account_name_from_relative_path(&rel).unwrap();
    assert_eq!(back, name);
}

#[test]
fn account_name_single_segment() {
    let name = "Equity";
    let rel = account_relative_path(name).unwrap();
    assert_eq!(rel, Path::new("accounts/Equity.md"));
    assert_eq!(account_name_from_relative_path(&rel).unwrap(), name);
}

#[test]
fn account_name_rejects_empty_and_traversal() {
    assert!(account_name_segments("").is_err());
    assert!(account_name_segments("Assets::Cash").is_err());
    assert!(account_name_segments("Assets:..").is_err());
    assert!(account_name_segments("Assets:.").is_err());
    assert!(account_name_segments("Assets:/etc/passwd").is_err());
    assert!(account_name_segments(r"Assets:C:\Windows").is_err());
}

#[test]
fn transaction_path_format() {
    let date = jiff::civil::date(2026, 5, 21);
    let path = transaction_relative_path(date, "0a1b2c3");
    assert_eq!(path, Path::new("transactions/2026/05/0a1b2c3.md"));
}

#[test]
fn assertion_path_format() {
    let date = jiff::civil::date(2026, 1, 7);
    let path = assertion_relative_path(date, "as0001");
    assert_eq!(path, Path::new("assertions/2026/01/as0001.toml"));
}

#[test]
fn walk_finds_nested_toml_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::create_dir_all(root.join("a/b/c")).unwrap();
    fs::write(root.join("one.toml"), "x = 1").unwrap();
    fs::write(root.join("a/two.toml"), "x = 2").unwrap();
    fs::write(root.join("a/b/c/three.toml"), "x = 3").unwrap();
    fs::write(root.join("a/skip.md"), "not toml").unwrap();

    let files = walk_toml_files(root).unwrap();
    let mut names: Vec<_> = files
        .iter()
        .map(|p| p.file_name().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names, vec!["one.toml", "three.toml", "two.toml"]);
    assert_eq!(files.len(), 3);
}

#[test]
fn walk_missing_dir_returns_empty() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("does-not-exist");
    let files = walk_toml_files(&root).unwrap();
    assert!(files.is_empty());
}

#[test]
fn init_creates_expected_layout() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    init_workspace(root, "JPY").unwrap();

    assert!(root.join(".sapphire-ledger").is_dir());
    assert!(root.join(".sapphire-ledger/config.toml").is_file());
    assert!(root.join(".sapphire-ledger/.gitignore").is_file());
    assert!(root.join("transactions").is_dir());
    assert!(root.join("accounts").is_dir());
    assert!(root.join("assertions").is_dir());

    let gitignore = fs::read_to_string(root.join(".sapphire-ledger/.gitignore")).unwrap();
    assert!(gitignore.contains("cache.sqlite"));

    let workspace: Workspace = load_workspace(root).unwrap();
    assert_eq!(workspace.config.base_currency(), "JPY");
    assert!(workspace.accounts.is_empty());
    assert!(workspace.transactions.is_empty());
    assert!(workspace.assertions.is_empty());
}

/// A ledger a new build inits must still open in an old one. An old build's
/// `Config` requires a top-level `base_currency`, so a marker carrying only the
/// `[sapphire-ledger]` spelling fails to load there — and on a sync peer that
/// still runs the old build, that is a load error, not a quiet fallback.
#[test]
fn init_writes_both_base_currency_spellings() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    init_workspace(root, "JPY").unwrap();

    let raw = fs::read_to_string(root.join(".sapphire-ledger/config.toml")).unwrap();
    let parsed: toml::Table = raw.parse().expect("the marker must parse");
    assert_eq!(
        parsed.get("base_currency").and_then(|v| v.as_str()),
        Some("JPY"),
        "an old build requires the top-level spelling: {raw}"
    );
    let section = parsed
        .get("sapphire-ledger")
        .and_then(|v| v.as_table())
        .expect("the declared spelling must be written");
    assert_eq!(
        section.get("base_currency").and_then(|v| v.as_str()),
        Some("JPY"),
        "the key the Settings page writes must be there too: {raw}"
    );
    assert_eq!(base_after_write(root), "JPY");
}

#[test]
fn init_refuses_existing_workspace() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    init_workspace(root, "JPY").unwrap();
    let err = init_workspace(root, "JPY").unwrap_err();
    assert!(format!("{err}").contains("already contains"));
}

/// `sapphire-ledger workspace init` makes the marker and writes only the
/// framework's registry into `config.toml`; `init` turns that into a ledger
/// and keeps the registry.
#[test]
fn init_completes_a_marker_the_framework_made() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::create_dir_all(root.join(".sapphire-ledger")).unwrap();
    fs::write(
        root.join(".sapphire-ledger/config.toml"),
        "[workspace.home]\nroot = \"/somewhere\"\n",
    )
    .unwrap();

    init_workspace(root, "USD").unwrap();

    let workspace: Workspace = load_workspace(root).unwrap();
    assert_eq!(workspace.config.base_currency(), "USD");
    assert!(root.join("transactions").is_dir());
    let text = fs::read_to_string(root.join(".sapphire-ledger/config.toml")).unwrap();
    assert!(
        text.contains("[workspace.home]"),
        "the registry must survive: {text}"
    );

    let err = init_workspace(root, "USD").unwrap_err();
    assert!(format!("{err}").contains("already contains"));
}

/// Since sapphire-framework 0.20, `workspace init` makes the marker and no
/// `config.toml`; `init` turns that into a ledger too.
#[test]
fn init_completes_a_bare_marker() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::create_dir_all(root.join(".sapphire-ledger")).unwrap();

    init_workspace(root, "USD").unwrap();

    let workspace: Workspace = load_workspace(root).unwrap();
    assert_eq!(workspace.config.base_currency(), "USD");
    assert!(root.join("transactions").is_dir());

    let err = init_workspace(root, "USD").unwrap_err();
    assert!(format!("{err}").contains("already contains"));
}

#[test]
fn load_workspace_reads_records() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    init_workspace(root, "JPY").unwrap();

    fs::create_dir_all(root.join("accounts/Assets/Cash")).unwrap();
    fs::write(
        root.join("accounts/Assets/Cash/JPY.md"),
        r#"---
id: acct001
name: Assets:Cash:JPY
type: Asset
opened_at: 2026-05-21
---

The wallet.
"#,
    )
    .unwrap();

    fs::create_dir_all(root.join("accounts/Expenses")).unwrap();
    fs::write(
        root.join("accounts/Expenses/Food.md"),
        r#"---
id: acct002
name: Expenses:Food
type: Expense
opened_at: 2026-05-21
---
"#,
    )
    .unwrap();

    fs::create_dir_all(root.join("transactions/2026/05")).unwrap();
    fs::write(
        root.join("transactions/2026/05/tx0001.md"),
        r#"---
id: tx0001
date: 2026-05-21
narration: lunch
created_at: 2026-05-21T12:00:00+09:00
updated_at: 2026-05-21T12:00:00+09:00
postings:
- account_name: Expenses:Food
  amount: 1000
  currency: JPY
- account_name: Assets:Cash:JPY
  amount: -1000
  currency: JPY
---

Split with a colleague.

- paid in cash
"#,
    )
    .unwrap();

    let workspace = load_workspace(root).unwrap();
    assert_eq!(workspace.accounts.len(), 2);
    assert_eq!(workspace.transactions.len(), 1);
    assert_eq!(workspace.transactions[0].narration, "lunch");
    assert_eq!(
        workspace.transactions[0].comment.as_deref(),
        Some("Split with a colleague.\n\n- paid in cash")
    );
    let wallet = workspace
        .accounts
        .iter()
        .find(|a| a.id == "acct001")
        .unwrap();
    assert_eq!(wallet.description.as_deref(), Some("The wallet."));
    let food = workspace
        .accounts
        .iter()
        .find(|a| a.id == "acct002")
        .unwrap();
    assert_eq!(food.description, None, "an empty body is no description");
}

// ── set_base_currency (#107, Fumito's finding) ───────────────────────────────

/// The base currency the settings page's key now holds, read back the way
/// the ledger reads it: through `Config::base_currency`.
fn base_after_write(dir: &Path) -> String {
    let ws = sapphire_ledger_core::load_workspace(dir).expect("load");
    ws.config.base_currency().to_owned()
}

#[test]
fn set_base_currency_writes_the_key_the_ledger_reads() {
    let dir = tempfile::tempdir().expect("tempdir");
    sapphire_ledger_core::init_workspace(dir.path(), "JPY").expect("init");
    assert_eq!(base_after_write(dir.path()), "JPY");

    let text = sapphire_ledger_core::set_base_currency(dir.path(), "USD").expect("set");

    // The file holds the table spelling, the key the Settings page writes.
    assert!(
        text.contains("[sapphire-ledger]"),
        "the write must emit the section: {text}"
    );
    assert!(
        text.contains("base_currency = \"USD\""),
        "the section must hold the key: {text}"
    );
    // And the ledger reads it back as the currency in effect.
    assert_eq!(base_after_write(dir.path()), "USD");
    let raw = std::fs::read_to_string(dir.path().join(".sapphire-ledger/config.toml")).unwrap();
    let parsed: toml::Table = raw.parse().expect("the file must still parse");
    // The top-level spelling is left exactly as init wrote it. It stays "JPY"
    // on purpose: set_base_currency does no document surgery beyond the
    // section, and the table's spelling is the one in effect, so the stale
    // top-level copy cannot be what a query is reported in.
    assert_eq!(
        parsed.get("base_currency").and_then(|v| v.as_str()),
        Some("JPY"),
        "the top-level spelling must not be rewritten: {raw}"
    );
}

#[test]
fn set_base_currency_keeps_the_rest_of_the_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    sapphire_ledger_core::init_workspace(dir.path(), "JPY").expect("init");
    let path = dir.path().join(".sapphire-ledger/config.toml");
    let mut table: toml::Table = std::fs::read_to_string(&path)
        .unwrap()
        .parse()
        .expect("parse");
    table.insert(
        "cache".into(),
        toml::Value::Table(toml::map::Map::from_iter([(
            "scan_interval".into(),
            toml::Value::Integer(120),
        )])),
    );
    std::fs::write(&path, toml::to_string_pretty(&table).unwrap()).unwrap();

    sapphire_ledger_core::set_base_currency(dir.path(), "EUR").expect("set");

    let ws = sapphire_ledger_core::load_workspace(dir.path()).expect("load");
    assert_eq!(ws.config.base_currency(), "EUR");
    assert_eq!(
        ws.config.cache.scan_interval, 120,
        "the other keys must survive"
    );
    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(raw.contains("schema_version"), "{raw}");
}

#[test]
fn set_base_currency_on_a_ledger_with_no_config_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    sapphire_ledger_core::init_workspace(dir.path(), "JPY").expect("init");
    let path = dir.path().join(".sapphire-ledger/config.toml");
    std::fs::remove_file(&path).unwrap();

    sapphire_ledger_core::set_base_currency(dir.path(), "USD").expect("set");

    let raw = std::fs::read_to_string(&path).expect("the file must be created");
    assert!(raw.contains("base_currency"), "{raw}");
    // A file written from nothing carries no schema_version, so the ledger
    // refuses it rather than reading it: that is the marker that says a
    // directory is a ledger, and set_base_currency must not invent one.
    let err = sapphire_ledger_core::load_workspace(dir.path()).expect_err("no schema_version");
    let mut chain = format!("{err}");
    let mut source = err.source();
    while let Some(e) = source {
        chain.push_str(": ");
        chain.push_str(&e.to_string());
        source = e.source();
    }
    assert!(
        chain.contains("schema_version"),
        "the failure must name the missing marker: {chain}"
    );
}
