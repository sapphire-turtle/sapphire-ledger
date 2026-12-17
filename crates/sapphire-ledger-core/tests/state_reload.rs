use sapphire_ledger_core::{AccountType, LedgerState, ops};

#[test]
fn reload_picks_up_a_record_written_after_open() {
    let dir = tempfile::tempdir().expect("tempdir");
    sapphire_ledger_core::init_workspace(dir.path(), "JPY").expect("init");

    let mut state = LedgerState::open(dir.path()).expect("open");
    assert_eq!(state.workspace().accounts.len(), 0);

    ops::create_account(
        dir.path(),
        "Assets:Cash:JPY".into(),
        AccountType::Asset,
        vec![],
        "2026-01-01".parse().unwrap(),
        None,
        vec![],
    )
    .expect("create");

    assert_eq!(
        state.workspace().accounts.len(),
        0,
        "open() takes a snapshot"
    );
    state.reload().expect("reload");
    assert_eq!(
        state.workspace().accounts.len(),
        1,
        "reload() must see the new file"
    );
}

#[test]
fn find_walks_upward_to_the_workspace_root() {
    let dir = tempfile::tempdir().expect("tempdir");
    sapphire_ledger_core::init_workspace(dir.path(), "JPY").expect("init");
    let nested = dir.path().join("transactions/2026/05");
    std::fs::create_dir_all(&nested).expect("mkdir");

    let state = LedgerState::find(&nested).expect("find");
    assert_eq!(
        state.root().canonicalize().unwrap(),
        dir.path().canonicalize().unwrap()
    );
}

/// `load_workspace` is fail-fast across four sweeps, so one malformed file
/// aborts the whole load. The MCP write tools reload before writing and the
/// `validate_workspace` tool reloads to report -- so this error string is what
/// an agent has to act on, and it is useless without the filename.
#[test]
fn a_malformed_record_names_its_file_in_the_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    sapphire_ledger_core::init_workspace(dir.path(), "JPY").expect("init");

    let broken = dir.path().join("assertions/2026/05/broken.toml");
    std::fs::create_dir_all(broken.parent().unwrap()).expect("mkdir");
    std::fs::write(&broken, "id = \"broken\"\nthis is not toml\n").expect("write");

    let err = sapphire_ledger_core::load_workspace(dir.path())
        .expect_err("a malformed record must fail the load");
    assert!(
        err.to_string().contains("broken.toml"),
        "the error must name the offending file, got: {err}"
    );
    let chain = chain(&err);
    assert!(
        chain.contains("TOML parse error"),
        "the chain must keep saying what went wrong, got: {chain}"
    );
    assert_eq!(
        chain.matches("TOML parse error").count(),
        1,
        "the reason must appear exactly once, got: {chain}"
    );
}

/// The I/O half did the same doubling as the parse half did: the variant's
/// own message embedded the OS error while `source()` repeated it. Both
/// variants are transparent now, so a chain prints each layer once.
#[test]
fn an_io_error_states_its_reason_once() {
    let err = sapphire_ledger_core::Error::Io(std::io::Error::other("boom"));
    let chain = chain(&err);
    assert_eq!(
        chain.matches("boom").count(),
        1,
        "the OS message must appear once, got: {chain}"
    );
}

/// The same for a Markdown record: a front matter block that never closes.
#[test]
fn a_malformed_markdown_record_names_its_file_in_the_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    sapphire_ledger_core::init_workspace(dir.path(), "JPY").expect("init");

    let broken = dir.path().join("transactions/2026/05/broken.md");
    std::fs::create_dir_all(broken.parent().unwrap()).expect("mkdir");
    std::fs::write(&broken, "---\nid: broken\n").expect("write");

    let err = sapphire_ledger_core::load_workspace(dir.path())
        .expect_err("a malformed record must fail the load");
    assert!(
        err.to_string().contains("broken.md"),
        "the error must name the offending file, got: {err}"
    );
    let chain = chain(&err);
    assert!(
        chain.contains("front matter is not closed"),
        "the chain must keep saying what went wrong, got: {chain}"
    );
}

/// Render an error the way a chain-aware caller does -- `{:#}` on an
/// `anyhow::Error`, or `Debug` on one. `sapphire-ledger-core` has no anyhow
/// dependency, so the walk is spelled out here.
fn chain(err: &dyn std::error::Error) -> String {
    let mut out = err.to_string();
    let mut cursor = err.source();
    while let Some(next) = cursor {
        out.push_str(&format!(": {next}"));
        cursor = next.source();
    }
    out
}

#[test]
fn a_missing_config_names_the_file_in_the_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(dir.path().join(".sapphire-ledger")).expect("mkdir");

    let err = sapphire_ledger_core::load_workspace(dir.path())
        .expect_err("a workspace with no config must fail the load");
    let msg = err.to_string();
    assert!(
        msg.contains("config.toml"),
        "the error must name the missing file, got: {msg}"
    );
}

/// A write into a directory that refuses it must name the file it failed
/// on: a bare `Permission denied (os error 13)` says nothing an agent can
/// act on (#101).
///
/// Only meaningful where `EACCES` is enforced -- an unprivileged write into
/// a mode-`0o555` directory succeeds for root, which CI does not run as.
#[cfg(unix)]
#[test]
fn a_write_into_a_read_only_directory_names_the_file() {
    use sapphire_ledger_core::Account;
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    sapphire_ledger_core::init_workspace(root, "JPY").expect("init");

    let accounts = root.join(sapphire_ledger_core::ACCOUNTS_DIR);
    let target = accounts.join("read-only-test.md");
    std::fs::set_permissions(&accounts, std::fs::Permissions::from_mode(0o555))
        .expect("chmod a+rx");

    // Root ignores the mode bits, so the test would assert nothing. Probe
    // first: if the refused write would succeed, skip instead of failing.
    let probe = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(accounts.join(".probe"));
    if probe.is_ok() {
        std::fs::remove_file(accounts.join(".probe")).expect("remove probe");
        std::fs::set_permissions(&accounts, std::fs::Permissions::from_mode(0o755))
            .expect("chmod back");
        return;
    }

    // Restore before the assert so a failure does not leave the tempdir
    // read-only for the next run's cleanup.
    let result = sapphire_ledger_core::save_markdown(
        &target,
        &Account {
            id: "rt".into(),
            name: "Assets:Test:JPY".into(),
            account_type: AccountType::Asset,
            currencies: vec![],
            opened_at: "2026-01-01".parse().unwrap(),
            closed_at: None,
            default_tags: vec![],
            description: None,
        },
    );
    std::fs::set_permissions(&accounts, std::fs::Permissions::from_mode(0o755))
        .expect("chmod back");

    let err = result.expect_err("a refused write must fail");
    let msg = err.to_string();
    assert!(
        msg.contains("read-only-test.md"),
        "the error must name the file it failed on, got: {msg}"
    );
    let rendered = chain(&err);
    assert!(
        rendered.to_lowercase().contains("permission denied"),
        "the chain must keep the OS reason, got: {rendered}"
    );
    let occurrences = rendered.to_lowercase().matches("permission denied").count();
    assert_eq!(
        occurrences, 1,
        "the reason must appear exactly once in the chain, got: {rendered}"
    );
}

/// A refused `create_dir_all` inside `write_creating_parents` names the
/// directory it could not create, not just the file (#101, the wrap at
/// repository.rs's `create_dir_all` site).
#[cfg(unix)]
#[test]
fn a_refused_parent_directory_is_named() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    sapphire_ledger_core::init_workspace(root, "JPY").expect("init");

    let accounts = root.join(sapphire_ledger_core::ACCOUNTS_DIR);
    let parent = accounts.join("locked");
    std::fs::create_dir_all(&parent).expect("mkdir");
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555)).expect("chmod a+rx");

    let probe = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(parent.join(".probe"));
    if probe.is_ok() {
        std::fs::remove_file(parent.join(".probe")).expect("remove probe");
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755))
            .expect("chmod back");
        return;
    }

    let target = parent.join("nested").join("refused.md");
    let result = sapphire_ledger_core::save_markdown(
        &target,
        &sapphire_ledger_core::Account {
            id: "rt".into(),
            name: "Assets:Test:JPY".into(),
            account_type: AccountType::Asset,
            currencies: vec![],
            opened_at: "2026-01-01".parse().unwrap(),
            closed_at: None,
            default_tags: vec![],
            description: None,
        },
    );
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755)).expect("chmod back");

    let err = result.expect_err("a refused mkdir must fail");
    let msg = err.to_string();
    // Name the directory the mkdir failed on (`locked`), not the target
    // inside it: `locked` is the refused parent, `refused.md` is the file
    // that was never reached.
    assert!(
        msg.contains("locked"),
        "the error must name the directory it failed to create, got: {msg}"
    );
    assert!(
        !msg.contains("refused.md"),
        "the error must name the refused parent, not the target file, got: {msg}"
    );
    let rendered = chain(&err);
    assert!(
        rendered.to_lowercase().contains("permission denied"),
        "the chain must keep the OS reason, got: {rendered}"
    );
    let occurrences = rendered.to_lowercase().matches("permission denied").count();
    assert_eq!(
        occurrences, 1,
        "the reason must appear exactly once in the chain, got: {rendered}"
    );
}

/// A refused `read_dir` during the walk names the directory it was reading
/// (#101, the wrap at `walk_files`): the read paths reach `walk_files`
/// through `load_workspace`, which is fail-fast across the whole ledger, so
/// an unreadable directory must not abort the load with a bare
/// `Permission denied`.
#[cfg(unix)]
#[test]
fn an_unreadable_directory_in_the_walk_names_it() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    sapphire_ledger_core::init_workspace(root, "JPY").expect("init");

    let accounts = root.join(sapphire_ledger_core::ACCOUNTS_DIR);
    let locked = accounts.join("locked-walk");
    std::fs::create_dir_all(&locked).expect("mkdir");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).expect("chmod 000");

    // Root ignores the mode bits, so the test would assert nothing. Probe
    // first: if the refused read would succeed, skip instead of failing.
    let probe = std::fs::read_dir(&locked);
    if probe.is_ok() {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755))
            .expect("chmod back");
        return;
    }

    let result = sapphire_ledger_core::walk_files(&accounts, "md");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).expect("chmod back");

    let err = result.expect_err("an unreadable directory must fail the walk");
    let msg = err.to_string();
    assert!(
        msg.contains("locked-walk"),
        "the error must name the directory it failed to read, got: {msg}"
    );
    let rendered = chain(&err);
    assert!(
        rendered.to_lowercase().contains("permission denied"),
        "the chain must keep the OS reason, got: {rendered}"
    );
    let occurrences = rendered.to_lowercase().matches("permission denied").count();
    assert_eq!(
        occurrences, 1,
        "the reason must appear exactly once in the chain, got: {rendered}"
    );
}
