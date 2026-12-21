# Design

This document captures the locked-in design decisions for sapphire-ledger.
It is intended as a primer for contributors (human or AI) picking up the
project. The high-level concept lives in [`README.md`](../README.md); this
file goes deeper into the *why* and the on-disk shape.

## Goals

- **Local-first** household ledger using **double-entry bookkeeping**.
- **Plain-text source of truth** so a regular git workflow (or Syncthing,
  etc.) can carry the data between machines and between collaborators.
- **AI-collaborative**: a human and an AI agent (Claude, etc.) can edit the
  same ledger concurrently. Conflict surface must stay tiny.
- **Strict integrity**: a corrupt journal is worse than a slow one, so
  validation always errs on the side of rejecting bad data.

## Format: Markdown with YAML front matter, and TOML

Every record on disk is a single file in one of two formats:

| Record | Format | Why |
|---|---|---|
| Account, transaction | **Markdown with YAML front matter** | They carry free text — an account's `description`, a transaction's `comment` — that people and agents write as prose. The Markdown body is where prose belongs; every other field is front matter. |
| Assertion, price-log entry, workspace config | **TOML** | No free text, so nothing to gain from a body. |

The front matter is read and written by sapphire-framework's
`sapphire-framework-frontmatter` (YAML via `serde-saphyr`), shared with the
other `sapphire-*` apps.

The reasons TOML was first chosen over YAML still shape the format:

- **Decimal values** (amounts, exchange rates) are persisted as **strings**
  (`"1200"`, `"150.5"`) via `#[serde(with = "rust_decimal::serde::str")]`, so
  no float ever touches money. Hand-written YAML may leave an amount unquoted
  (`amount: 1200.50`); it is read as the same digits, not through a float.
- **Values YAML would misread** — a tag `yes`, a currency `NO`, an id of
  digits, a date — are quoted when the ledger writes them.
- **Broken YAML fails loudly**: `load_workspace` is fail-fast and names the
  file, so a malformed record written by an agent stops the load rather than
  being skipped.

Assertions and prices stay TOML for the reasons in the table below, which
was the original comparison:

| Format | Verdict |
|---|---|
| YAML (alone) | Indentation-sensitive; AI agents often produce broken YAML; `serde_yaml` is effectively frozen. |
| JSON / JSONL | No comments; JSONL doesn't match "one file per record". |
| Beancount | Excellent semantics but its tooling assumes many entries per file, which is the opposite of what we want for git-merge tolerance. |
| **TOML** | Line-oriented (small, local merge conflicts), Rust ecosystem is first-class, AI writes it reliably, supports comments, already used elsewhere in the `sapphire-*` workspace. |

### Schema versions and migration

`schema_version` in `.sapphire-ledger/config.toml` names the on-disk layout:

1. Every record is TOML.
2. Accounts and transactions are Markdown with YAML front matter.

A build reads exactly its own version: `load_workspace` and every
`core::ops` write refuse an older ledger (pointing at `sapphire-ledger
migrate`) and a newer one (pointing at an upgrade). `sapphire-ledger migrate`
([`migrate.rs`](../crates/sapphire-ledger-core/src/migrate.rs)) upgrades in
place:

- Nothing is written until every TOML record has parsed, read back unchanged
  from its Markdown, and been checked against any `.md` already at its
  destination. `--dry-run` stops there.
- `schema_version` is bumped last, so an interrupted run leaves an old-version
  ledger that a re-run finishes.
- TOML `#` comments have nowhere to go; files that look like they had some
  are listed.

A TOML account or transaction inside a version-2 ledger — what a client still
on version 1 syncs in after another machine migrated — fails the load, and
`migrate` sweeps it up. Every machine sharing a ledger should be upgraded
together.

## File granularity: one record, one file

The fundamental rule is **one record = one file** — a transaction, an
account, an assertion, or a price-log entry. Two people (or a person and an
AI) editing different records touch different files, so git merges become
trivial.

```
my-ledger/
├── .sapphire-ledger/
│   ├── config.toml          # workspace config (git-tracked)
│   └── .gitignore           # vestigial: still lists cache.sqlite
├── accounts/
│   └── {Type}/.../{Leaf}.md
├── transactions/
│   └── {year}/{MM}/{grain-id}.md
├── assertions/
│   └── {year}/{MM}/{grain-id}.toml
├── prices/
│   └── {year}/{MM}/{grain-id}.toml
└── budgets/
    └── {grain-id}.toml
```

A workspace is any directory that contains a `.sapphire-ledger/`
sub-directory, located by walking upward from the current directory — the
same convention `git` uses.

### Account hierarchy as directory hierarchy

Account names are colon-separated (`Assets:Cash:USD`). On disk this maps
directly to a directory tree under `accounts/`:

| Account name | File path |
|---|---|
| `Equity` | `accounts/Equity.md` |
| `Assets:Cash:JPY` | `accounts/Assets/Cash/JPY.md` |
| `Assets:Cash:USD` | `accounts/Assets/Cash/USD.md` |

Path conversion functions (`account_relative_path`,
`account_name_from_relative_path`) live in
[`workspace.rs`](../crates/sapphire-ledger-core/src/workspace.rs).

Account name validation rejects:

- Empty names or empty segments (`""`, `Assets::Cash`).
- `.` or `..` segments (path traversal).
- Segments containing `/` or `\`.

### Transaction, assertion and price-log paths

All three follow `{kind}/{year}/{MM}/{grain-id}.{ext}` — `.md` for
transactions, `.toml` for assertions and prices. The id is stored both
as the filename and as a field inside the file (`id: 0a1b2c3`) so a record
survives being moved or copied.

Ids come from [`grain-id`](https://crates.io/crates/grain-id). Records whose id
is their filename — transactions, assertions, prices — mint with
`GrainId::now_unix()` on the first attempt, whose decisecond resolution makes a
`{year}/{MM}/` listing time-ordered. Uniqueness is checked across the whole
record kind — every id already in use under `transactions/`, `assertions/` or
`prices/` — not merely against the destination path: two records minted in one
decisecond but dated in different months land in different `{year}/{MM}/`
directories, so a per-path check alone would let both keep the same id. A
collision therefore means another record of the same kind was minted in the
same decisecond; `now_unix()` is a pure function of that decisecond, so
re-minting it would return the same id forever, and `core::ops` mints
`GrainId::random()` on every retry instead. Uniqueness is the hard requirement
and ordering is the nicety, so ordering is what gives way — and inside a burst
it was unobtainable anyway. The `date` field inside each record remains the real
ordering key.

**Accounts use `GrainId::random()` from the start**: an account's id is not in
its path, so it does no ordering work, and a chart of accounts created in one
sitting would otherwise share a long leading prefix — the opposite of what CLI
completion wants. Because an account's id is not its filename, the
refuse-to-overwrite check cannot see an id collision, so `create_account`
checks the minted id against the accounts already on disk.

## Data model

All struct definitions live in [`crates/sapphire-ledger-core/src/`](../crates/sapphire-ledger-core/src/).
This section summarizes the shapes; the source is authoritative.

### Account references

`Account` carries an `id`. Postings and assertions reference an account by
`account_id`, with a denormalized `account_name` beside it:

```yaml
postings:
- account_id: 0a1b2c3           # authoritative; survives a rename
  account_name: Expenses:Food   # for whoever reads the raw file
```

The id is what links; the name is never used for matching when the id is
present. This is what makes renaming an account cheap: the account file
changes and nothing else has to.

The alternative — name-only references plus a rename operation that rewrites
every transaction — was rejected because that rewrite spans many files while
remote sync resolves conflicts per path, last-writer-wins. A client adding a
transaction under the old name mid-rename would leave a record pointing at
nothing.

Three rules follow:

1. **A stale `account_name` is not an error.** Older records keep the old name
   until rewritten for some other reason. Flagging it would reintroduce the
   whole-history rewrite this design avoids.
2. **Duplicate account ids *are* an error.** An account's path comes from its
   name, so a rename is a file move; if that races under sync, one id can land
   at two paths.
3. **Either field alone is accepted on read.** Both present means the id wins;
   name-only is resolved to an id when the record is written; neither is an
   error. A hand-written record must not require an id lookup first.

### Account ([`account.rs`](../crates/sapphire-ledger-core/src/account.rs))

`accounts/Assets/Cash/USD.md`:

```markdown
---
id: a3k9m2p
name: Assets:Cash:USD
type: Asset                  # Asset | Liability | Equity | Income | Expense
currencies:                  # empty/omitted = any currency allowed
- USD
opened_at: 2026-05-21
# closed_at: ...             # optional
---

ドル現金。旅行用の封筒に入れてある。
```

The body is the optional `description`, in Markdown. A `description:` key in
the front matter is also accepted while the body is empty, so whoever writes
the file by hand need not know which field lives where; both at once is an
error.

`default_tags` (optional) are copied into a transaction that posts to the
account when it is recorded — on write, not on read, so the file's tags stay
the whole truth and changing an account's defaults leaves past transactions
alone. `add_transaction` applies them unless `apply_default_tags` is false; the
desktop shows them in the form (so they are visible and removable) and sends
false. `update_account` (and `update_budget`) rewrite the file from its known
fields: unknown keys and comments in it are not kept.

`Account::allows_currency(&str)` returns `true` if `currencies` is empty
or contains the requested currency. The validator uses this to flag
postings that violate an account's currency constraint.

### Transaction ([`transaction.rs`](../crates/sapphire-ledger-core/src/transaction.rs))

`transactions/2026/05/0a1b2c3.md`:

```markdown
---
id: 0a1b2c3
date: 2026-05-21
narration: イオン買い物
payee: イオン                 # optional
tags:                         # optional
- grocery
status: cleared               # optional: cleared | pending
created_at: 2026-05-21T18:30:00+09:00
updated_at: 2026-05-21T18:30:00+09:00
postings:
- account_id: 0f2e9a1         # authoritative; account_name is denormalized
  account_name: Expenses:Food
  amount: "1200"              # string-encoded Decimal
  currency: JPY
  # memo: ...                 # optional, per-posting
  # price: { value: "150", currency: JPY }   # optional, see Multi-currency
- account_id: 7c4d8b0
  account_name: Liabilities:CreditCard:Rakuten
  amount: "-1200"
  currency: JPY
---

週末のまとめ買い。ポイント 2 倍デー。
```

`narration` is the one-line title; the body is the optional `comment`, in
Markdown, with the same front-matter fallback as an account's description.

`Transaction::validate()` enforces:

1. At least 2 postings.
2. Per-currency net contribution is zero, with each posting's
   contribution computed via `Posting::balance_contribution()` (which
   applies the inline `price` conversion when present — see below).

### Multi-currency

A cross-currency transaction uses Beancount-style inline prices:

```yaml
# Move 15,000 JPY into a USD cash account at a rate of 150 JPY/USD.
postings:
- account_id: 9k3n7x2
  account_name: Assets:Cash:USD
  amount: "100"
  currency: USD
  price:                      # 1 USD = 150 JPY
    value: "150"
    currency: JPY
- account_id: 2m5p8q1
  account_name: Assets:Cash:JPY
  amount: "-15000"
  currency: JPY
```

`Posting::balance_contribution()` returns `(currency, signed_amount)`:

- No price set → `(self.currency, self.amount)` as-is.
- Price set → `(price.currency, self.amount * price.value)`.

The transaction balances if every resulting currency totals zero. In the
example above, both sides contribute to JPY and net to zero.

**Out of scope for now**: lot tracking, unrealized FX P&L, and converting a
stored rate back into a balance. The price log itself is stored — see
[Price log](#price-log-pricesrs) below — but nothing yet reads it back to
convert. See the open follow-ups.

### Assertion ([`assertion.rs`](../crates/sapphire-ledger-core/src/assertion.rs))

A balance assertion declares the expected balance of an account at the end
of a given date (after all transactions on that date — hledger semantics,
not Beancount's before-the-date semantics).

```toml
id = "b7f3n0q"
account_id   = "4h6j2k9"       # authoritative; account_name is denormalized
account_name = "Assets:Brokerage"
date = "2026-05-31"
created_at = "2026-05-31T23:59:00+09:00"
updated_at = "2026-05-31T23:59:00+09:00"

[[balances]]
amount = "100"
currency = "USD"

[[balances]]
amount = "5000"
currency = "JPY"
```

One assertion file declares one account's expected balances at one date,
optionally across multiple currencies. Failure to match is a hard error
(no "warn and continue" mode). There is no Beancount-style `pad`
auto-balancing — mismatches must be fixed manually.

Subtree assertions ("`Assets` and all descendants total X") are not
supported in MVP. Leaf accounts only.

### Price log ([`prices.rs`](../crates/sapphire-ledger-core/src/prices.rs))

A standalone record of one observed exchange rate, independent of any
transaction: `1 base = rate quote` on `date`. Stored under
`prices/{year}/{MM}/{grain-id}.toml`, the same layout as transactions and
assertions.

```toml
id = "0a1b2c3"
date = "2026-05-21"
base = "USD"
quote = "JPY"
rate = "150.5"
source = "manual"              # optional
created_at = "2026-05-21T18:30:00+09:00"
updated_at = "2026-05-21T18:30:00+09:00"
```

This is storage only. `sapphire-ledger` can record a rate, but nothing yet
reads the price log back to convert a balance into `base_currency` or build a
net-worth report — that's the conversion half deferred out of Multi-currency
above.

### Budget ([`budget.rs`](../crates/sapphire-ledger-core/src/budget.rs))

A monthly spending target for one tag, optionally paired with the accounts
that fund it. Stored as `budgets/{grain-id}.toml` — TOML, because it has no
free text. A budget is not dated, so there is no `{year}/{MM}/` directory: the
path is `budgets/{id}.toml` with a random id, checked against the budgets on
disk.

```toml
id = "b1c2d3e"
name = "生活費"
tag = "living"
currency = "JPY"
monthly_amount = "100000"      # string-encoded Decimal, positive
created_at = "2026-10-16T10:00:00+09:00"
updated_at = "2026-10-16T10:00:00+09:00"

[[balance_accounts]]
account_id = "4h6j2k9"         # authoritative; account_name is denormalized
account_name = "Assets:Bank:Living"
```

`balance_accounts` may be empty; the balance view then says so instead of
drawing. References follow the account-reference rules. `name` is unique among
budgets because it is what people type.

A budget is drawn by panels, not by a report of its own: the `budget` measure
of the [series query](#series-query-seriesrs) gives its two lines, `pace`
(the monthly amount spread over each month's days) and `remaining` (the
paid-from balance against that pace). `add_budget` with `create_panels` also
makes the panels `<name> pace` and `<name> balance` from the templates below;
the latter only when the budget has balance accounts. `update_budget` keeps
those two panels in step: each one that still equals the template of the budget
as it was is rewritten from the template of the budget as it is now, so a new
tag, currency, name or set of balance accounts reaches them; a panel the user
has edited no longer equals the template and is left alone. The earlier
`budget report` command and `budget_report` tool are replaced by `panel run`
and `run_panel`.

### Panel ([`panel.rs`](../crates/sapphire-ledger-core/src/panel.rs))

A saved chart: its period and the series queries of each plot. Stored as
`panels/{id}.toml`, TOML like budgets, with a random id checked against the
panels on disk. `name` is unique among panels. A new chart is a new file, not
a new API; the same panels are an agent's query presets (`list_panels`,
`run_panel`).

```toml
id = "p1q2r3s"
name = "Living pace"
period = "month"              # month | year | last_12_months
interval = "day"              # optional; month -> day, the others -> month
# currency = "JPY"            # optional; base_currency
created_at = "2026-10-17T10:00:00+09:00"
updated_at = "2026-10-17T10:00:00+09:00"

[[plots]]
title = "Cumulative"          # optional
stacked = false               # optional; stacks the plot's bars

[[plots.series]]              # a series query, plus how it is drawn
measure = "flow"
tags = ["living"]
account_types = ["Expense"]
cumulative = true
label = "Spent"
mark = "line"                 # line | bar; default line
```

A panel has at least one plot and each plot at least one series. The plots
share the x-axis, and each has one y-axis: a different scale is another plot,
never a second axis. Budget series are drawn dashed.

**Period.** A panel's range is relative to an anchor date (default today)
moved by an integer offset of periods, computed in core by
`panel_range(period, anchor, offset)` so the desktop, MCP and CLI agree:

| `period` | Range | One offset step |
|---|---|---|
| `month` | the calendar month containing the anchor | 1 month |
| `year` | the calendar year | 1 year |
| `last_12_months` | 12 calendar months ending with the anchor's month | 1 month |

**Templates.** Plain functions in
[`templates.rs`](../crates/sapphire-ledger-api/src/templates.rs) that build a
definition, shared by the server and the desktop: `budget_pace` (cumulative
spending against the budget, and the daily bars), `budget_balance` (the
paid-from balance against plan), `expenses_by_account` (stacked bars by the
first two name segments, top 7), `net_worth` and `income_and_expenses`.

`add_panel` and `update_panel` reject a structurally bad definition (no plots,
a plot with no series, a field that does not apply to the measure, a budget
series with no `budget`, an empty or duplicate name); `validate_workspace`
reports a panel whose budget does not resolve or whose account filter matches
no account. Panels name accounts as strings, so a rename leaves a panel
naming the old one. `update_panel` replaces the definition whole, and like the
other updates rewrites the file from its known fields: unknown keys and
comments are not kept.

The desktop's Charts screen lists the panels on its left, draws the selected
one as stacked plots on a linked x-axis, and opens an editor to create, edit,
preview and delete them.

### Series query ([`series.rs`](../crates/sapphire-ledger-core/src/series.rs))

One query that most household charts are made of: how much flowed, or what
was held, per period, filtered and grouped — `query_series(ws, params, today)`,
a pure function (`today` is a parameter so tests can fix it). Over a range
and an interval it answers `buckets` and, per series, one value per bucket.

- **Measures.** `flow` sums the matching postings' `balance_contribution()`
  in the query currency per bucket (expenses positive, income negative).
  `balance` sums their raw amounts, what the accounts hold, from the start of
  the books to the end of each bucket. `budget` is a line of a budget:
  `pace` is `monthly_amount / days in the month` per day, summed per bucket,
  so months of different lengths are exact; `remaining` is the budget's
  balance accounts at the end of the day before `from` minus the cumulative
  pace, and is an error without balance accounts.
- **Filters.** `accounts`, `account_types` and `tags` combine with AND across
  fields and OR within a list; an absent or empty list does not filter. A name
  in `accounts` matches that account and every account under it
  (`Expenses:Food` matches `Expenses:Food:Lunch`), whether or not an account
  of exactly that name exists. `tags` apply to the posting's transaction. A
  field that does not apply to the measure is an error, not ignored.
- **Buckets.** `day`, `week` (starting Monday), `month` or `year`, aligned to
  the calendar and clipped to the range; a bucket is named by its first date
  inside the range.
- **Actual vs planned.** `flow` and `balance` count only postings dated on or
  before `today`, and a bucket starting after `today` is `null`, so clients
  stop drawing actual lines at today. Budget lines cover the whole range.
- **Groups.** `group_by` (`account`, with `depth` segments of the name;
  `account_type`; `tag`) splits a series into one result series per group,
  ordered by group key, so a colour that follows order follows the group. A
  transaction with several tags counts in each; one with none goes to
  `(untagged)`. `top` keeps the largest groups by absolute total and sums the
  rest into `Other`, placed last.
- **Options.** `cumulative` makes a running total from `from`; `negate` flips
  the sign.
- **Limits.** At most 1000 buckets per query and 50 result series, counting
  groups.
- **One currency.** A query reads one currency (default `base_currency`) and
  ignores postings in others; a budget series in another currency is an
  error.

Amounts are computed at full `Decimal` precision, then rounded to 2 places
(midpoint away from zero) and normalized (`100000`, not `100000.00`).

### Opening balances

When a new account begins with a non-zero balance, that's expressed as a
regular transaction posting against `Equity:OpeningBalances`. Assertions
are reserved for verification, not for declaring initial state. This
matches Beancount and hledger conventions.

### Workspace config ([`config.rs`](../crates/sapphire-ledger-core/src/config.rs))

```toml
schema_version = 2
base_currency = "JPY"     # legacy top-level spelling, written by init too

[sapphire-ledger]
base_currency = "JPY"     # used for FX-converted reporting (planned)

[cache]
scan_interval = 60         # reserved for a future mtime-rescan consumer; unread today
```

`base_currency` will drive net-worth / FX-converted views once price
*conversion* is built on top of the price log (see [Price
log](#price-log-pricesrs)). Without it, only per-currency views are possible.

**Two spellings, one key.** `base_currency` inside `[sapphire-ledger]` is the key the
server declares ([`BASE_CURRENCY`](../crates/sapphire-ledger-server/src/lib.rs))
and the one the Settings page shows and edits. Every ledger written before
that key was declared has it at the top level instead, and both are read: the
table's spelling wins, the top-level one is the fallback, and a blank table
value is treated as absent rather than as a currency. `init` writes both
spellings with the same value: the top-level one because a build from before
the key was declared requires it and would otherwise fail to load the ledger,
the table's because that is the key the Settings page edits. Reading still
prefers the table's, so the two cannot disagree about what is in effect. Every
write through `Config::to_table` emits both, so the top-level copy never goes
stale into a wrong currency; `set_base_currency` edits the section only and
leaves the top-level copy at the currency init wrote — stale, but never in
effect. Dropping the top-level key is a separate change, for once every build
reads the table's. On
disk a fresh ledger reads:

```toml
base_currency = "JPY"

[sapphire-ledger]
base_currency = "JPY"
```

## Validation pipeline

Validation runs at two layers.

**Per-record**, on parse:

- `Transaction::validate()` — balance + posting count.
- Account-name shape (`account_name_segments`).

**Cross-record**, against the whole workspace
([`validate.rs`](../crates/sapphire-ledger-core/src/validate.rs)):

`Workspace::validate()` returns `Vec<ValidationIssue>` and never
short-circuits — the user gets every issue in one pass. Issues currently
detected:

- Two accounts share an `id` (a rename that raced under sync).
- Two accounts share a `name`. A name-only posting would otherwise resolve
  to whichever of them won the lookup table.
- Two budgets share an `id` or a `name`; a budget's balance account does not
  exist or is given no account reference at all; a budget's `monthly_amount` is
  not positive.
- Two transactions, two assertions or two price entries share an `id`. Ids
  are unique per record kind, not per `{year}/{MM}/` directory; a record
  whose date was corrected moves between directories, and that move is a
  delete-plus-add that can race under sync.
- Transaction fails per-record validation (balance, posting count).
- Posting references an account that doesn't exist in `accounts/`.
- Posting or assertion carries no account reference at all (neither
  `account_id` nor `account_name`).
- Posting currency violates the account's `currencies` constraint.
- Assertion references an undefined account.
- Assertion balance currency violates the account's `currencies`
  constraint.

`ValidationIssue` carries optional `transaction_id`, `assertion_id`, and
`account` fields so MCP tools (`validate_workspace`, and `sapphire-ledger
check` on the CLI) can return structured reports.

**Not yet implemented** (see issues):

- Balance assertions actually compared against historical posting sums.
- Date ordering / future-date sanity.
- Account `opened_at` / `closed_at` enforcement against posting dates.

## Cache strategy

There is deliberately **no ledger-specific cache**. `load_workspace` walks the
record files on every load, which is milliseconds at household scale.

The framework supplies mtime tracking (`sapphire-framework-track`) and search
(`sapphire-framework-retrieve`) when a consumer needs them; neither is wired
into any crate here yet — the `[cache]` section of the workspace config
(`scan_interval`) is reserved for whichever of them ends up consuming it. A
ledger-specific index — postings by account, running balances — is deferred
until walking is measurably slow. See issue #1.

`rusqlite` is not a dependency of this workspace, and no crate here adds one.
`grain-id` ships an optional `rusqlite` feature — off by default, and not
enabled by anything in this workspace — that only adds `ToSql`/`FromSql` impls
for `GrainId`; it is not a caching mechanism and does not pull rusqlite into
the build unless a crate here explicitly turns the feature on, so `Cargo.lock`
currently has no rusqlite entry at all. A SQLite-backed cache is a deliberate
non-goal here, not a stopgap for a slow walk that hasn't been measured yet.

## Crate structure

```
sapphire-ledger/
├── headless/                # `sapphire-ledger-headless`: the `sapphire-ledger` binary without the GUI
├── desktop/                 # egui GUI, a client of the app server; its binary runs the same commands
└── crates/
    ├── sapphire-ledger-cli/    # the command line both editions run
    ├── sapphire-ledger-server/ # the app server (`sapphire-ledger serve`) and its duplicate-id watch
    ├── sapphire-ledger-api/   # the server's methods, their parameters and results — what a client links
    ├── sapphire-ledger-core/  # data model, record I/O, migration, validation, write path
    └── sapphire-ledger-mcp/   # the ledger's MCP tools and server methods — LIBRARY only
```

The MCP crate is intentionally **a library, not a binary**. `sapphire-ledger`
registers its methods on the app server and hands its tools to the
framework, which serves them on stdio (`sapphire-ledger mcp`) and at `/mcp`.
See the [MCP server](#mcp-server) section for the details.

Mobile builds (potentially with Dioxus) and a VS Code extension are
deferred — see open follow-ups.

## MCP server

Built on sapphire-framework's MCP (`sapphire_framework::mcp`, feature `mcp`).
The ledger's tools do not open the ledger themselves: each one calls a
`sapphire-ledger.<tool>` method on the running app server over IPC, the way
the framework's own tools call `workspace.*`. So one set of tools serves both
transports the framework provides, and both act on the workspace the server
has selected:

- **stdio** — `sapphire-ledger mcp`, the framework's subcommand, which an
  agent launches as a child process. It dials the running server and never
  starts one; a missing server is reported per call, and the next call tries
  again.
- **HTTP** — `/mcp` on the server's HTTP listener, behind the workspace's
  API keys, when `config.toml` turns it on. See [Server:
  `sapphire-ledger serve`](#server-sapphire-ledger-serve) below.

The two halves live in `sapphire-ledger-mcp`:
[`methods.rs`](../crates/sapphire-ledger-mcp/src/methods.rs) is the server
side (`register` adds the methods to the app server's router; each runs
against the current workspace's `LedgerState`), and
[`tools.rs`](../crates/sapphire-ledger-mcp/src/tools.rs) is the rmcp handler
(`LedgerTools`) the framework serves.

What goes over the wire is
[`sapphire-ledger-api`](../crates/sapphire-ledger-api/src/lib.rs)'s: the
methods' names, their parameters and the records they answer with, on top of
the framework's `sapphire-framework-server-api`. A client such as the desktop
links it and nothing of the files. Its major version is the ledger's API
version (`API_VERSION`), checked in the IPC handshake, so it moves only when
the methods break. The records there mirror core's file records, which the
server converts (`sapphire-ledger-mcp`'s `wire`), until the framework can let
one definition serve both.

### Tools

Twenty tools of the ledger's own, declared in
[`tools.rs`](../crates/sapphire-ledger-mcp/src/tools.rs): nine read, eleven
write. The reading ones carry `read_only_hint = true`, which is what lets a
read-only API key call them (a unit test pins the set). Beside them the framework's read-only tools (`status`,
`workspace_show`, `workspace_search`, `workspace_read_file`,
`workspace_list_dir`, `device_list`). The framework's raw
file writes are deliberately left out: a record written without the ledger's
checks can leave the books unbalanced. Descriptions below are the tools' own
`#[tool(description = ...)]` text, condensed to one line each.

| Tool | Does |
|---|---|
| `list_accounts` | List every account with its id, name, type, allowed currencies and open date. The id is the stable handle — it survives a rename. |
| `get_transaction` | Show one transaction, with all of its postings, by id. |
| `query_postings` | Find postings, optionally filtered by account (id or name), currency and date range; each result carries its transaction's id, date and narration. |
| `query_prices` | Find price-log entries, optionally filtered by base, quote and date range. |
| `validate_workspace` | Re-read the ledger from disk and report every validation issue. Empty array means consistent; a stale `account_name` alone is NOT an issue. |
| `add_account` | Create an account. Fails if one with that name already exists. Every account a posting names must be created first. Returns the new account's id. `default_tags` are copied into the transactions later recorded against it. |
| `add_transaction` | Record a transaction. Postings must sum to zero per currency, and every account named must already exist. The posting accounts' default tags are added to `tags` unless `apply_default_tags` is false. Nothing is written if validation fails. |
| `add_transactions` | Record several transactions in one call, each as `add_transaction` takes it — a statement or a CSV in one call rather than one per row. All are checked before any is written; if one fails, none is written and the error names its position (`#1` is the first). |
| `add_assertion` | Record a balance assertion: what an account should hold at the END of a date. A mismatch is a hard error when the books are checked. |
| `add_price` | Record an observed exchange rate in the price log: one unit of `base` costs `rate` units of `quote` on `date`. |
| `list_budgets` | List every budget: name, tag, currency, monthly amount and the accounts it is paid from. |
| `query_series` | Run a series query: flow, balance or a budget line per day, week, month or year, filtered and grouped. Single currency. |
| `list_panels` | List the saved panels, each a chart's period and queries. These are query presets. |
| `run_panel` | Run a saved panel (or an unsaved definition) for a period, `offset: -1` being the previous one. Look in `list_panels` first; use `query_series` when none fits. |
| `update_account` | Change an account's default tags; later transactions copy them. |
| `add_budget` | Create a monthly budget selected by a tag; `create_panels` also saves its pace and balance panels. |
| `update_budget` | Change a budget's fields; only those given change. |
| `add_panel` | Save a query you will run again as a preset. |
| `update_panel` | Replace a panel's definition whole. |
| `delete_panel` | Delete a panel. |

### Crate is library-only

`sapphire-ledger-mcp` exposes the tools and the methods as reusable code. It
does **not** produce a binary. There is no `sapphire-ledger-mcp` CLI to
install separately.

### stdio: `sapphire-ledger mcp`

`sapphire-ledger mcp` is the framework's `mcp` subcommand: it speaks MCP over
stdio so it can be wired directly into Claude Desktop / Claude Code as an
`mcp__sapphire-ledger__*` server. It serves the running server's selected
workspace, so `--ledger-dir` does not apply, and the old `--init` (create a
ledger where the agent stands) is gone: create one with `sapphire-ledger
init` and `workspace select` it.

### Server: `sapphire-ledger serve`

**Built.** Since #19 there is one command, `sapphire-ledger`, which both
editions (the headless one and the desktop app, #62) put on PATH.
`sapphire-ledger serve` — what an installed service runs, from the
`sapphire-ledger-server` library — is the ledger's
[sapphire-framework](https://github.com/sapphire-turtle/sapphire-framework)
app server: the framework's `AppServer` (IPC socket, the current workspace,
signals, `<data dir>/logs/app.log`) plus what is the ledger's own — sync
over the app's own endpoint with the workspace's other devices, the `sapphire-ledger.*` methods its
MCP tools call, and the duplicate-id watch. The framework's other verbs
(`status`, `service install|uninstall|status`,
`workspace init|select|join|show|move|remove`, `device …`, `api-key …`, `config …`,
`update`, `mcp`) are flattened into the same command line beside the ledger's own.
Since sapphire-framework 0.30 the server syncs on its own: there is no
`sapphire-bridge` and no workgroup, and the workspace's devices are its ledger
(`.sapphire-ledger/devices/`). The original reasoning for `/mcp` lives in
[`docs/superpowers/specs/2026-09-02-ledger-server-design.md`](superpowers/specs/2026-09-02-ledger-server-design.md);
its key-file and user/device sections were superseded by sapphire-framework's
API keys (0.24; 0.15 to 0.23 had the workgroup's external devices), described below.

**The server serves one workspace: the one selected.** `--ledger-dir` is for
the ledger's own verbs; the server serves whatever `workspace select` (or
`workspace init`, `workspace join`) last chose, remembered in
`<config dir>/workspace.toml` across restarts. The MCP tools and the watch
follow a switch without a restart.

**The ledger's own verbs still work on the files directly.** `init`, `check`
and the write commands do not go through the server: the ledger keeps
no cache a second process could collide on, so they need nothing from it. A
running server notices their writes the way it notices a human's editor.
Routing them over IPC instead is a later step.

**HTTP settings live in `<config dir>/config.toml`**, not in flags, because
the service manager starts the binary as plain `serve`. The tables are the
framework's (`ServerConfig`), shared by every sapphire app, and
`sapphire-ledger config list|get|set|unset` edits them by key
(`http.listen`, `http.allowed_hosts`, `http.mcp.enabled`), with `--restart`
to apply the change:

```toml
[http]
listen = "127.0.0.1:3173"      # the ledger's default when omitted
allowed_hosts = ["ledger.example.net"]

[http.mcp]
enabled = true                 # serve /mcp; off by default
```

A missing file is all defaults — `/mcp` **off**; an unknown key is an error,
so a typo cannot quietly fall back to loopback. The file used to be
`server.toml`, with `[mcp] http = true` for what is now `[http.mcp] enabled`:
the server moves `server.toml` over to `config.toml` on its first start
(keeping it as `server.toml.v1`), and a file that still has `[mcp]` is
refused with a message saying where the setting went. The ledger's earlier
format (`[http] enabled` / `addr`) is an error too: rename `addr` to `listen`
and replace `enabled = true` with `[http.mcp] enabled = true`. A listener
that cannot bind is logged and does not stop the server.

**The `Host` allowlist is never empty.** rmcp refuses any request whose
`Host` header isn't on an allowlist, and its own default is loopback-only.
The framework always adds loopback on top of `allowed_hosts`, so an empty
list is never handed to rmcp, which would read that as "allow every host"
instead of "loopback only". `listen` is what widens the bind, and
`allowed_hosts` is what widens this list. With `/mcp` on and bound beyond
loopback with no `allowed_hosts` at all, `sapphire-ledger serve` **refuses
to start**, and `config set` refuses to write it: a wide bind with an empty allowlist would 403 every request,
which is useless rather than dangerous, and would present as a client bug
rather than a configuration mistake.

**TLS is out of scope.** `/mcp` is plain HTTP, and has
no plans to speak anything else, so any bind past loopback puts every
client's bearer token on the wire in cleartext. Put it behind a reverse
proxy that terminates TLS, or reach it over a network that is already
encrypted (a WireGuard or Tailscale interface, say), rather than exposing
`listen` directly.

**Clients hold the workspace's API keys.** A bearer token belongs to an API
key kept in the served workspace (`<root>/.sapphire-ledger/api_keys/<id>.toml`,
synced with it), so nothing else is needed to check one. The store
keeps only the token's hash; the token itself is shown once, by
`api-key add` or `rotate` (`external-device` is a hidden alias for one
release). Every key has a profile: `read-only` may call only the MCP tools
marked `readOnlyHint` (the ledger's reading tools and the framework's), and
`read-write` (or `admin`) everything. A refused token is 401, a call its
profile does not allow 403. Keys the workgroup's external devices held before
0.24 are imported once, keeping their tokens, as **read-only**: an agent that
records entries over HTTP needs a new key, `api-key add <name> --profile
read-write`. This server holds no user registry of its own.

**`/api/series` answers one series query for Grafana.** The ledger's own
route ([`http.rs`](../crates/sapphire-ledger-mcp/src/http.rs)) is on the same listener as `/mcp`,
behind the same external-device token, and is served whatever `[mcp] http`
says — so the listener is always up, on loopback by default. A `GET` takes
`query_series`' parameters flat in the query string, with **one series per
request** (`accounts`, `account_types` and `tags` repeat:
`accounts=Expenses:Food&accounts=Expenses:Rent`; an empty value, as an unset
Grafana variable sends, is the parameter left out), and answers rows:

```json
[{"date": "2026-10-01", "series": "Expenses:Food", "value": 12000}]
```

`date` is the bucket, `series` the result series' label, `value` a number; a
bucket after today in an actual series is no row, so a line stops at today.
A bad parameter or a query `query_series` refuses is 400, a server with no
ledger selected 503, both as `{"error": "…"}`. Prometheus' `/metrics` was
ruled out — a scrape keeps the value *now*, and a backdated transaction would
never reach the history; a query language Grafana speaks natively is
[#47](https://github.com/sapphire-turtle/sapphire-ledger/issues/47).

#### Grafana

Through the [Infinity](https://grafana.com/grafana/plugins/yesoreyeram-infinity-datasource/)
data source, which asks from Grafana's backend, so a Grafana on the same
host reaches the ledger on loopback:

- **Data source.** URL `http://127.0.0.1:3173`; a custom header
  `Authorization: Bearer <token>`, the token of an external device allowed
  the ledger (`external-device add`); that URL in Infinity's own allowed
  hosts.
- **Query.** Type JSON, parser *backend*, URL
  `/api/series?measure=flow&interval=month&group_by=account&depth=2&from=${__from:date:YYYY-MM-DD}&to=${__to:date:YYYY-MM-DD}`;
  columns `date` (time), `series` (string), `value` (number); then the
  **Partition by values** transformation on `series` for a line per group.
  The columns never change, so one query set up this way serves any
  parameters.
- **Grafana in Docker.** The container's `127.0.0.1` is not the host's: use
  `host.docker.internal` (with `--add-host=host.docker.internal:host-gateway`
  on Linux) and set `[http] listen` to an address the container reaches.
  The `Host` allowlist is rmcp's and guards `/mcp` alone, so `/api/series`
  needs no `allowed_hosts` entry — but with `/mcp` also on, a bind past
  loopback still needs one, or `serve` refuses to start.

**Duplicate ids are reported, never resolved.** A background watch re-walks
the workspace once at startup and then every five minutes, and logs any id
(or, for accounts, any name) claimed by more than one file at `WARN`, naming
the id and every path carrying it. It does not merge, delete, or re-id
anything. This matters because two of ledger's own path conventions embed
mutable data — a transaction's or assertion's path derives from its *date*,
an account's from its *name* — so a client offline across a rename or a date
correction can resurrect a stale path under sync and leave one id at two
files. A duplicated transaction is a wrong balance, so the server surfaces
the problem loudly rather than guessing at a fix.

A first-time setup:

```
sapphire-ledger init ~/ledger                         # the ledger's files
sapphire-ledger service install                       # or run `sapphire-ledger serve` in a terminal
sapphire-ledger workspace select ~/ledger             # what the server serves
sapphire-ledger api-key add laptop --profile read-write  # token to stdout, once
sapphire-ledger status
```

`init` and `workspace init` can come in either order: `init` completes a
marker the framework made, keeping its `[workspace.*]` tables.

`last_updated_by` is not implemented. `Authenticated` carries the API key's
id and name — that is the hook the field will use once it exists,
but no record schema has the field yet.

### Library API shape

- `sapphire_ledger_mcp::register(router, source)` adds the ledger's methods
  to the app server's IPC router; `source` resolves the current workspace's
  `LedgerState` per call (`serve::CurrentLedger`), opened once per root.
- `LedgerMethods` is one call's work over an `Arc<Mutex<LedgerState>>`; its
  unit tests pin the ledger's behaviour without a server.
- `sapphire_ledger_mcp::service()` is the `McpService` handed to
  `AppServer::mcp`, building a `LedgerTools` per session.
- `sapphire_ledger_server::build()` is the whole server minus sync,
  which the integration test (`crates/sapphire-ledger-server/tests/mcp_tools.rs`)
  runs and drives over IPC.

## Licensing

| Crate | License |
|---|---|
| `sapphire-ledger-core` | MIT OR Apache-2.0 |
| `sapphire-ledger-mcp`  | MIT OR Apache-2.0 |
| `sapphire-ledger-cli` | MIT OR Apache-2.0 |
| `sapphire-ledger-server` | MIT OR Apache-2.0 |
| `sapphire-ledger-headless` (`headless/`) | MIT OR Apache-2.0 |
| `sapphire-ledger-desktop` | MIT OR Apache-2.0 (initial) |

Permissive everywhere for MVP. If a desktop or mobile build is eventually
distributed through an official store (Mac App Store, Microsoft Store,
iOS/Android), the corresponding crate may switch to GPL-3.0-or-later for
that distribution channel. The reverse direction (GPL → permissive) is
hard to undo without contributor consent, so the default stays
permissive until there is a reason to tighten it.

## Status

- ✅ Workspace scaffold, `cargo build` clean.
- ✅ Data model (accounts, transactions, postings, prices, assertions, config).
- ✅ TOML round-trip with serde.
- ✅ Accounts and transactions as Markdown with YAML front matter (schema 2),
  with `sapphire-ledger migrate` from schema 1.
- ✅ Path conventions, workspace discovery, `init_workspace`.
- ✅ Repository I/O and cross-record validation + `sapphire-ledger check`.
- ✅ Record ids everywhere, with id-linked account references.
- ✅ Price-log records (storage; conversion and reporting deferred).
- ✅ `core::ops` write path.
- ✅ Framework dependency (`AppContext`) + `LedgerState` session object.
- ✅ One binary (#19): `sapphire-ledger serve` is the framework app server,
  with a duplicate-id watch; the framework's verbs sit beside the ledger's.
- ✅ MCP on the framework's MCP (sapphire-framework#233): the ledger's tools
  call the server over IPC, served on stdio (`sapphire-ledger mcp`) and at
  `/mcp` behind the workspace's API keys.
- 🚧 Sync is wired but not yet exercised end to end; the
  ledger's own verbs still write the files directly rather than over IPC.
- ✅ CLI write commands (`account add`, `tx add`, `assertion add`, `price add`, `tx list`).
- ✅ Desktop GUI (`sapphire-ledger-desktop`): a pure client of the running
  server, like sapphire-sync's. The Ledger tab reads and writes through the
  `sapphire-ledger.*` methods (accounts with balances, postings, validation
  issues, new transaction / account forms); the Sync tab is the framework's
  `SyncPanel`. CJK text uses a font the OS already has
  (`sapphire_framework::gui::fonts`); no font is bundled.
- 🚧 Price conversion / base-currency reporting.
- 🚧 Phase 2: see the issue tracker.

See [GitHub issues](https://github.com/fluo10/sapphire-ledger/issues) for
follow-up work.
