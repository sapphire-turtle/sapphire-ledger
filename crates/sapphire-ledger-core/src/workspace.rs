use std::fs;
use std::path::{Path, PathBuf};

use jiff::civil::Date;

use crate::account::account_name_segments;
use crate::config::{
    BASE_CURRENCY_KEY, BASE_CURRENCY_SECTION, CURRENT_SCHEMA_VERSION, CacheConfig, Config,
};
use crate::error::{Error, Result};
use crate::repository::at;

pub const WORKSPACE_DIR: &str = ".sapphire-ledger";
pub const CONFIG_FILE: &str = "config.toml";
pub const CACHE_FILE: &str = "cache.sqlite";

pub const TRANSACTIONS_DIR: &str = "transactions";
pub const ACCOUNTS_DIR: &str = "accounts";
pub const ASSERTIONS_DIR: &str = "assertions";
pub const PRICES_DIR: &str = "prices";
pub const BUDGETS_DIR: &str = "budgets";
pub const PANELS_DIR: &str = "panels";

pub const TOML_EXTENSION: &str = "toml";
pub const MARKDOWN_EXTENSION: &str = "md";

/// Walk upward from `start` looking for a directory containing `.sapphire-ledger/`.
/// Returns the workspace root (the directory containing `.sapphire-ledger/`, not
/// `.sapphire-ledger/` itself).
pub fn find_workspace_root(start: &Path) -> Result<PathBuf> {
    // A canonicalize failure (a nonexistent or unreadable start) is I/O,
    // not "no workspace here": name the path it failed on (#101).
    let start_canonical = start.canonicalize().map_err(|e| at(start)(e.into()))?;
    let mut current: &Path = &start_canonical;
    loop {
        if current.join(WORKSPACE_DIR).is_dir() {
            return Ok(current.to_path_buf());
        }
        match current.parent() {
            Some(parent) => current = parent,
            None => return Err(Error::NotAWorkspace(start.to_path_buf())),
        }
    }
}

/// Convert an account name (e.g. `"Assets:Cash:USD"`) into its relative path
/// under `accounts/` (e.g. `accounts/Assets/Cash/USD.md`).
pub fn account_relative_path(name: &str) -> Result<PathBuf> {
    let segments = account_name_segments(name)?;
    let mut path = PathBuf::from(ACCOUNTS_DIR);
    for (i, seg) in segments.iter().enumerate() {
        if i + 1 == segments.len() {
            path.push(format!("{seg}.{MARKDOWN_EXTENSION}"));
        } else {
            path.push(seg);
        }
    }
    Ok(path)
}

/// Inverse of [`account_relative_path`]: given a path relative to the
/// workspace root (e.g. `accounts/Assets/Cash/USD.md`), reconstruct the
/// account name `"Assets:Cash:USD"`.
pub fn account_name_from_relative_path(rel: &Path) -> Result<String> {
    let stripped = rel.strip_prefix(ACCOUNTS_DIR).map_err(|_| {
        Error::Validation(format!(
            "path is not under {ACCOUNTS_DIR}/: {}",
            rel.display()
        ))
    })?;
    let mut segments: Vec<String> = Vec::new();
    let components: Vec<_> = stripped.components().collect();
    if components.is_empty() {
        return Err(Error::Validation(format!(
            "account path has no segments: {}",
            rel.display()
        )));
    }
    for (i, component) in components.iter().enumerate() {
        let part = component
            .as_os_str()
            .to_str()
            .ok_or_else(|| Error::Validation(format!("non-UTF-8 path: {}", rel.display())))?;
        if i + 1 == components.len() {
            let trimmed = part
                .strip_suffix(&format!(".{MARKDOWN_EXTENSION}"))
                .ok_or_else(|| {
                    Error::Validation(format!(
                        "account file does not end with .{MARKDOWN_EXTENSION}: {}",
                        rel.display()
                    ))
                })?;
            segments.push(trimmed.to_string());
        } else {
            segments.push(part.to_string());
        }
    }
    Ok(segments.join(&crate::account::ACCOUNT_NAME_SEPARATOR.to_string()))
}

/// Relative path for a transaction file: `transactions/{year}/{MM}/{id}.md`.
pub fn transaction_relative_path(date: Date, id: &str) -> PathBuf {
    PathBuf::from(TRANSACTIONS_DIR)
        .join(format!("{:04}", date.year()))
        .join(format!("{:02}", date.month()))
        .join(format!("{id}.{MARKDOWN_EXTENSION}"))
}

/// Relative path for an assertion file: `assertions/{year}/{MM}/{id}.toml`.
pub fn assertion_relative_path(date: Date, id: &str) -> PathBuf {
    PathBuf::from(ASSERTIONS_DIR)
        .join(format!("{:04}", date.year()))
        .join(format!("{:02}", date.month()))
        .join(format!("{id}.{TOML_EXTENSION}"))
}

/// Relative path for a price-log entry: `prices/{year}/{MM}/{id}.toml`.
pub fn price_relative_path(date: Date, id: &str) -> PathBuf {
    PathBuf::from(PRICES_DIR)
        .join(format!("{:04}", date.year()))
        .join(format!("{:02}", date.month()))
        .join(format!("{id}.{TOML_EXTENSION}"))
}

/// Relative path for a budget: `budgets/{id}.toml`. A budget is not dated,
/// so there is no `{year}/{MM}/`.
pub fn budget_relative_path(id: &str) -> PathBuf {
    PathBuf::from(BUDGETS_DIR).join(format!("{id}.{TOML_EXTENSION}"))
}

/// Relative path for a panel: `panels/{id}.toml`.
pub fn panel_relative_path(id: &str) -> PathBuf {
    PathBuf::from(PANELS_DIR).join(format!("{id}.{TOML_EXTENSION}"))
}

/// Create a new sapphire-ledger workspace at `target`. Creates the directory
/// if missing. Errors if `target` already holds a ledger.
///
/// A `.sapphire-ledger/` the framework made first (`sapphire-ledger workspace
/// init`) is not a ledger yet: since sapphire-framework 0.20 it holds no
/// `config.toml`, and an older one wrote only its own `[workspace.*]` tables
/// there. The ledger's settings are added beside whatever is there, and the
/// record directories are created. Only `schema_version` marks a ledger.
pub fn init_workspace(target: &Path, base_currency: &str) -> Result<()> {
    // Every file system call below touches a named path; a failure that
    // carries no path ("Permission denied (os error 13)") is nothing an
    // agent can act on, so each one is wrapped with `at` the way the read
    // paths in `repository` are (#101).
    fs::create_dir_all(target).map_err(|e| at(target)(e.into()))?;
    let workspace_dir = target.join(WORKSPACE_DIR);
    let config_path = workspace_dir.join(CONFIG_FILE);

    // What a marker someone else made already holds, kept as-is.
    let mut document = match fs::read_to_string(&config_path) {
        Ok(text) => text
            .parse::<toml::Table>()
            .map_err(|e| Error::Validation(format!("{}: {e}", config_path.display())))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml::Table::new(),
        Err(e) => return Err(at(&config_path)(e.into())),
    };
    if document.contains_key("schema_version") {
        return Err(Error::Validation(format!(
            "{} already contains a sapphire-ledger workspace",
            target.display()
        )));
    }

    let record_dirs = vec![
        workspace_dir.clone(),
        target.join(TRANSACTIONS_DIR),
        target.join(ACCOUNTS_DIR),
        target.join(ASSERTIONS_DIR),
        target.join(PRICES_DIR),
    ];
    for dir in &record_dirs {
        fs::create_dir_all(dir).map_err(|e| at(dir)(e.into()))?;
    }

    // Written in both spellings, with the same value: the table's is the key
    // the server declares and the Settings page writes, the top-level one is
    // what a build from before that key was declared requires. Reading prefers
    // the table's, so the two cannot disagree about what is in effect.
    let config = Config {
        schema_version: CURRENT_SCHEMA_VERSION,
        base_currency: base_currency.to_string(),
        base_currency_setting: None,
        cache: CacheConfig::default(),
    };
    let toml::Value::Table(ours) = toml::Value::try_from(config.to_table())? else {
        unreachable!("a struct serializes to a table");
    };
    document.extend(ours);
    fs::write(&config_path, toml::to_string_pretty(&document)?)
        .map_err(|e| at(&config_path)(e.into()))?;
    let gitignore = workspace_dir.join(".gitignore");
    if !gitignore.exists() {
        fs::write(&gitignore, format!("{CACHE_FILE}\n")).map_err(|e| at(&gitignore)(e.into()))?;
    }

    Ok(())
}

/// Write the base currency under the key the server declares, in the
/// selected workspace's `config.toml` — the file the Settings page writes.
///
/// The framework's `config set` writes that file and refreshes its own
/// in-memory values; nothing else in the ledger reads those, so without
/// this the Settings page would edit a key the ledger never looks at. The
/// write goes through the document, not through `Config::to_table`, so the
/// rest of the file — and the top-level `base_currency` every older ledger
/// carries — is left exactly as it is.
///
/// No CLI command calls this yet — the Settings page and the tests do. It is
/// exported so a future `base-currency` subcommand does not have to repeat the
/// document surgery.
///
/// Returns the text now on disk, so a caller can log or show it.
pub fn set_base_currency(root: &Path, currency: &str) -> Result<String> {
    let path = root.join(WORKSPACE_DIR).join(CONFIG_FILE);
    let document = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let mut table = document
        .parse::<toml::Table>()
        .map_err(|e| Error::Validation(format!("{}: {e}", path.display())))?;
    let section = table
        .entry(BASE_CURRENCY_SECTION)
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
    let toml::Value::Table(section) = section else {
        return Err(Error::Validation(format!(
            "`{BASE_CURRENCY_SECTION}` in {} is not a table",
            path.display()
        )));
    };
    section.insert(
        BASE_CURRENCY_KEY.into(),
        toml::Value::String(currency.to_owned()),
    );
    let text = toml::to_string_pretty(&table)
        .map_err(|e| Error::Validation(format!("{}: {e}", path.display())))?;
    fs::write(&path, &text)?;
    Ok(text)
}
