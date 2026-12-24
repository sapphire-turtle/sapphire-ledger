//! sapphire-ledger's app server: what `sapphire-ledger serve` runs, in either
//! edition. A library, not a binary of its own: the server is set up with the
//! same `sapphire-ledger` command that runs it (`sapphire-ledger-cli`), so
//! there is no separate server command to tell from the client's.
//!
//! The framework's [`AppServer`] owns the IPC socket, the current workspace
//! (`workspace init|select|show|move|remove`), signals and the log file.
//! This crate adds what is the ledger's own:
//!
//! - **sync**, over the app's own endpoint: the server is this device's sync
//!   node for its workspace, with the workspace's other devices.
//! - **the ledger's methods** (`sapphire-ledger.*`), which its MCP tools call:
//!   the framework serves those tools on stdio (`sapphire-ledger mcp`) and, when
//!   `config.toml`'s `[http.mcp]` turns it on, at `/mcp` on the server's HTTP
//!   listener.
//! - **the duplicate-id watch** ([`crate::watch`]) over that same workspace.
//!
//! The server restarts in place on `server.restart` (`config set --restart`):
//! [`run`] hands the framework [`build_serving`], which it calls again for each
//! round with the settings read afresh.

pub mod watch;

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use sapphire_framework::server::{
    AppFiles, AppServer, AppSettings, Apply, FieldError, HttpConfig, Kind, Process, ReleaseSource,
    SERVER_CONFIG_FILE, Scope, ServerConfig, SettingDef, Settings, Staged, StatusRow,
    WorkspaceHost, serve_restarting,
};

/// The ledger's own settings key: the base currency, in the table the Settings
/// page shows. A dotted path — section, then key — because that is the form
/// the framework's settings store writes: `config.set` splits it on `.` and
/// creates the tables on the path, so the write lands as
/// `[sapphire-ledger] base_currency`. `core` reads that spelling back through
/// [`sapphire_ledger_core::Config::base_currency_setting`], and
/// [`sapphire_ledger_core::set_base_currency`] writes the same place; it is
/// the seam the tests drive, and a CLI command would call it the same way.
pub const BASE_CURRENCY: &str = sapphire_ledger_core::BASE_CURRENCY_SETTING_KEY;
use sapphire_ledger_core::{LEDGER_CTX, LedgerState};

/// The editions' version, which this crate shares, reported in every handshake.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where the HTTP listener binds unless `config.toml`'s `[http] listen` says
/// otherwise: loopback, on the port this app has used since #16.
pub const DEFAULT_HTTP_ADDR: &str = "127.0.0.1:3173";

/// Which edition runs the server: the release file `update` installs is the
/// edition's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    /// `sapphire-ledger-headless`, the command line alone.
    Headless,
    /// `sapphire-ledger-desktop`, the desktop app.
    Desktop,
}

impl Edition {
    /// Where the edition's releases are published: what `update` installs
    /// from, and where the server looks once a day for a newer one. Both are
    /// in the shared `v{version}` release (release-binaries.yml), as
    /// `<crate>-<os>-<arch>`; only the headless edition is on crates.io.
    pub fn releases(self) -> ReleaseSource {
        let source = ReleaseSource::github("sapphire-turtle", "sapphire-ledger");
        match self {
            Edition::Headless => source
                .asset("sapphire-ledger-headless")
                .cargo_crate("sapphire-ledger-headless"),
            Edition::Desktop => source.asset("sapphire-ledger-desktop"),
        }
    }
}

/// The server the framework's one-shot verbs dispatch against: the ledger's
/// MCP tools, API version and `edition`'s releases, nothing mounted.
///
/// Of the framework's verbs only `service`, `update` and `mcp` build one:
/// `service` reads the service spec from it, `update` the release source, and
/// `mcp` serves the ledger's tools on stdio, dialling the *running* server.
/// The rest talk to that server over IPC without building anything.
pub fn build_oneshot(edition: Edition) -> AppServer {
    AppServer::new(&LEDGER_CTX, VERSION)
        .releases(edition.releases())
        .app_api(sapphire_ledger_api::API_VERSION)
        .mcp(sapphire_ledger_mcp::service())
}

/// The ledger's server, without sync: the framework's server with the
/// ledger's methods, its MCP tools, and its HTTP port.
///
/// [`run`] adds sync; a test runs this as it is.
pub fn build(edition: Edition) -> AppServer {
    let server = build_oneshot(edition).http_listen(default_http_addr());
    let ledger = Arc::new(CurrentLedger::new(Arc::clone(server.host())));
    let mcp_ledger = Arc::clone(&ledger);
    let http_ledger = Arc::clone(&ledger);
    server
        .extend(move |router| {
            sapphire_ledger_mcp::register(router, Arc::new(move || mcp_ledger.get()))
        })
        .http(sapphire_ledger_mcp::http::routes(Arc::new(move || {
            http_ledger.get()
        })))
}

fn default_http_addr() -> SocketAddr {
    DEFAULT_HTTP_ADDR
        .parse()
        .expect("the default address parses")
}

/// Refuse a configuration that would serve 403 to every `/mcp` client.
///
/// rmcp's `Host` allowlist is loopback-only unless widened. Binding beyond
/// loopback without naming a host is not dangerous — it is useless, and it
/// presents as a client bug. Failing here turns that into an obvious
/// configuration error.
pub fn check_exposure(addr: SocketAddr, allowed_hosts: &[String]) -> anyhow::Result<()> {
    if addr.ip().is_loopback() {
        return Ok(());
    }
    if allowed_hosts.iter().any(|h| !h.trim().is_empty()) {
        return Ok(());
    }
    anyhow::bail!(
        "binding to {addr} without allowed_hosts would refuse every request: \
         rmcp's Host allowlist stays loopback-only, so a client reaching this \
         server by any other name gets 403. List each name clients use in \
         [http] allowed_hosts of {SERVER_CONFIG_FILE}, or bind to loopback."
    )
}

/// The ledger's settings: its base currency, plus [`check_exposure`] on the
/// framework's `[http]` table.
///
/// The framework runs it on the device's `config.toml` when the server starts
/// and on every `config set` / `config unset`, so a configuration that would
/// serve 403 to every `/mcp` client neither starts nor gets written.
#[derive(Clone)]
pub struct LedgerSettings;

impl AppSettings for LedgerSettings {
    fn defs(&self) -> Vec<SettingDef> {
        vec![SettingDef {
            key: BASE_CURRENCY.to_owned(),
            kind: Kind::String { non_empty: true },
            scopes: vec![Scope::Workspace],
            overridable: false,
            // Live: the ledger is reloaded before every write and every
            // `validate_workspace`, so a changed base currency is picked up by
            // the next write or validation rather than by a restart. Read-only
            // calls (`query_postings`, `query_series`) serve the snapshot
            // already loaded, so they can still show the old currency until
            // one of those runs.
            apply: Apply::Live,
            // No SettingDef default: the ledger's own `base_currency` is
            // always present (init writes it), so the setting never needs a
            // fallback value of its own.
            default: None,
            section: "Ledger".to_owned(),
            doc: "The currency a series query reports in when it does not name one.".to_owned(),
            process: Process::App,
        }]
    }

    fn validate(&self, files: &AppFiles, staged: &Staged) -> Result<(), Vec<FieldError>> {
        // A file that cannot be read or parsed, or an `[http]` table that does
        // not hold valid values, is the framework's to report.
        let Ok(Some(text)) = staged.read(files.device()) else {
            return Ok(());
        };
        let Ok(mut file) = text.parse::<toml::Table>() else {
            return Ok(());
        };
        let http = match file.remove("http") {
            Some(http) => match http.try_into::<HttpConfig>() {
                Ok(http) => http,
                Err(_) => return Ok(()),
            },
            None => HttpConfig::default(),
        };
        if !http.mcp.enabled {
            return Ok(());
        }
        let addr = http.listen.unwrap_or_else(default_http_addr);
        check_exposure(addr, &http.allowed_hosts).map_err(|err| {
            vec![FieldError {
                key: Some("http.allowed_hosts".to_owned()),
                file: Some(files.device().to_path_buf()),
                message: err.to_string(),
            }]
        })
    }
}

/// The ledger the server's current workspace holds, opened once per root.
///
/// MCP sessions share one [`LedgerState`] while the workspace stays the same;
/// a `workspace select` to another root makes the next session open that one.
pub struct CurrentLedger {
    host: Arc<WorkspaceHost>,
    open: Mutex<Option<(PathBuf, Arc<Mutex<LedgerState>>)>>,
}

impl CurrentLedger {
    pub fn new(host: Arc<WorkspaceHost>) -> CurrentLedger {
        CurrentLedger {
            host,
            open: Mutex::new(None),
        }
    }

    /// The current workspace's ledger, or why there is none.
    pub fn get(&self) -> io::Result<Arc<Mutex<LedgerState>>> {
        let root = self.host.root().ok_or_else(|| {
            io::Error::other(
                "this server has no workspace selected; run \
                 `sapphire-ledger workspace select <dir>`",
            )
        })?;
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((open_root, state)) = open.as_ref()
            && *open_root == root
        {
            return Ok(Arc::clone(state));
        }
        let state = LedgerState::open(&root).map_err(|e| {
            io::Error::other(format!(
                "{} is not a ledger yet ({e}); run `sapphire-ledger init {}`",
                root.display(),
                root.display()
            ))
        })?;
        let state = Arc::new(Mutex::new(state));
        *open = Some((root, Arc::clone(&state)));
        Ok(state)
    }
}

/// The ledger's server as `serve` runs it, for one round of
/// [`serve_restarting`]: [`build`] with sync over the app's own endpoint and the
/// `mcp` status row. `edition` is the one running it.
///
/// The runtime is made afresh for each round: a server stops the one it was
/// given when it stops.
pub fn build_serving(settings: &Settings, edition: Edition) -> AppServer {
    // A value the framework does not take stops the round when the server
    // starts; until then the row reads as the defaults.
    let config = ServerConfig::from_settings(settings).unwrap_or_default();
    let http_addr = config.http.listen.unwrap_or_else(default_http_addr);
    let mcp_row = if config.http.mcp.enabled {
        format!("http://{http_addr}/mcp")
    } else {
        "off".to_owned()
    };

    // Sync over this app's own endpoint, bound when the server starts serving.
    build(edition).p2p().status_rows(Arc::new(move || {
        vec![StatusRow {
            name: "mcp".to_owned(),
            value: mcp_row.clone(),
        }]
    }))
}

/// Run the server until SIGTERM or SIGINT, restarting it in place whenever
/// `server.restart` asks. `edition` is the one running it.
pub async fn run(edition: Edition) -> anyhow::Result<()> {
    // The watch outlives the rounds and follows the workspace of whichever
    // server is serving now.
    let current: Arc<Mutex<Option<Arc<WorkspaceHost>>>> = Arc::default();
    let watched = Arc::clone(&current);
    let watch = crate::watch::spawn(move || {
        let host = watched.lock().unwrap_or_else(|e| e.into_inner()).clone();
        host?.root()
    });

    let result = serve_restarting(&LEDGER_CTX, LedgerSettings, move |settings: &Settings| {
        let server = build_serving(settings, edition);
        *current.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::clone(server.host()));
        server
    })
    .await;
    watch.abort();
    Ok(result?)
}
