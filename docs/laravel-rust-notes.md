# Laravel for Rust 0.7.0 — idioms for this app

- Version: `laravel-rust =0.7.0` (pinned). Written against 0.4.0; the app compiles and passes its tests on 0.7.0.
- Docs: `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.7.0/docs/*.md`
  (or `node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs`). Sibling crates
  `laravel-rust-{http,client,database,workflow,core,...}-0.7.0` hold the sources.
- **Rule: read these docs again when a snippet here is not enough. Never guess from Laravel PHP,
  Axum or other Rust frameworks.**
- Names below marked *(renamed)* are adapted to this app; everything else is verbatim API.

**Since 0.5.0:** if the database connection drops during a query outside a transaction, the framework
reconnects and runs it once more, writes included. A write that was already committed can run twice:
an insert then hits its unique index, and a conditional `update!` reports 0 rows. Keep the unique index
on `(type_code, series, number)`.

**Since 0.7.0:** `workflow:recover` requeues a run only when it is 15 minutes overdue. The schedule runs
it every 5 minutes, so a run stranded by a crash can take about 20 minutes to continue.

## 0. Contradictions with the plan (read first)

| Plan assumes | Reality in 0.4.0 |
| --- | --- |
| `issue_date: NaiveDate` | **NOT SUPPORTED** (no chrono). Use `laravel::time::civil::Date` (jiff) — models.md "Defining fields", schema.md "Column types". |
| field `r#type` on the model | Not documented. Use `#[column("type")] pub document_type: String` (models.md "Table and column names"). |
| "register config in `src/app.rs`" | Not needed: `#[derive(Section)]` is auto-discovered; only add `pub mod sunat;` to `src/config/mod.rs`. |
| exponential step backoff | No helper for workflow steps; pass an explicit list: `.backoff([5.seconds(), 10.seconds()])`. |
| constant-time compare | No public helper (framework uses `subtle` privately). Add `subtle = "2"` to `Cargo.toml`. |
| catching unique violation | Fine, but inside any `db::transaction` a failed INSERT aborts the PG transaction — wrap the insert in a nested `db::transaction` (savepoint) or use `first_or_create(..).found_or_created()` (does both). |
| `client::fake()` in "no-arg" unit tests | Panics outside an app context. GRE client tests must take `_app: Application`. Same for `laravel::config()`, `storage`, `cache`. |
| fake a timeout | **NOT DOCUMENTED**. Use `client::failed_connection()` (gives `Error::Connection`, but `is_timeout()` is false). |
| HTTP tests that start the workflow | Tests use `QUEUE_CONNECTION=sync` + memory workflow store, so `start()` *runs* the workflow inside the request. Use `workflow::fake()` in HTTP tests. |
| `StepFailed` carries typed error | It carries only strings (`step()`, `error()`). Return outcomes you need to branch on as `Ok(enum)` from the step. |

Confirmed names: `client::fake().with(pattern, resp)`, `run.step(name, fut)`, `#[derive(Section)]` +
`#[env(..)]`, `#[middleware]`, `#[workflow]`, `#[command("...")]`, `laravel::workflow::tables!()`.

## 1. Routing — routing.md

"The default route files": `src/routes/api.rs` runs in the `api` group, stateless, prefixed `/api`.
"Route parameters", "Route groups › Middleware", "Models in route parameters":

```rust
// src/routes/api.rs
use laravel::prelude::*;

use crate::http::handlers::{despatch_advice_cdrs, despatch_advice_retries, despatch_advice_xml, despatch_advices};
use crate::http::middleware::require_api_key;

pub fn routes(route: &mut Router) {
    route.middleware(require_api_key).group(|route| {
        route.post("/despatch-advices", despatch_advices::store);
        route.get("/despatch-advices/{id}", despatch_advices::show);
        route.get("/despatch-advices/{id}/xml", despatch_advice_xml::show);
        route.get("/despatch-advices/{id}/cdr", despatch_advice_cdrs::show);
        route.post("/despatch-advices/{id}/retry", despatch_advice_retries::store);
    });
}
```
*(renamed: handler modules are suggestions following AGENTS.md "sub-resource" rule.)*

- Params: `pub async fn show(Params(id): Params<i64>) -> ...`. Unparseable `{id}` → 404 before the handler.
- Alternative model binding: route `/despatch-advices/{despatch_advice}` + arg `advice: DespatchAdvice`
  (param name = model name in snake_case; missing row → 404 JSON `"No query results for model ..."`).
- Prefix: `route.prefix("/x").middleware(m).group(|route| { .. })`. Several middleware: `.middleware((a, b))`.
- Register a module: `pub mod despatch_advices;` in `src/http/handlers/mod.rs` (handlers.md "Basic handlers").
- Gotcha: errors from any `api` route render as JSON `{ "message": .. }` regardless of `Accept` (errors.md "Error pages").

## 2. Handlers — handlers.md, requests.md, responses.md, errors.md

**Raw JSON body (no typed validation)** — requests.md "The raw body and JSON"; source `validation/request.rs`
(`impl FromRequest for Json<T: FromInput>`, `serde_json::Value` implements it):
```rust
pub async fn store(Json(input): Json<serde_json::Value>) -> laravel::Result<Response> { .. }
// or, when you also need headers:
pub async fn store(request: Request) -> laravel::Result<Response> {
    let input: serde_json::Value = request.json()?;   // 400 if not JSON
    let raw: Option<&Bytes> = request.content();      // exact bytes, untransformed
    ..
}
```
Gotchas: body extractors (`Json`, `Request`, `Valid`) must be the **last** argument. `Json<T>` requires
`Content-Type: application/json` (else 415). Global `TrimStrings`/`ConvertEmptyStringsToNull` transforms
apply to the JSON (`"  x "` → `"x"`, `""` → `null`) — the `input_hash` is computed on the transformed value.
Never use Axum's `Json`/`Form` (they skip Laravel error handling); the prelude `Json` is Laravel's.

**Header** — requests.md "Request headers": `request.header("x-name") // Option<&str>`,
`request.bearer_token() // Option<&str>` (case-insensitive `Bearer`, trims).

**JSON with status** — responses.md "Status codes and headers", "Responses of your own":
```rust
use serde_json::json;
Ok(Json(body).into_response())                                         // 200
Ok((StatusCode::ACCEPTED, Json(body)).into_response())                 // 202
Ok((StatusCode::CONFLICT, Json(json!({ "message": ".." }))).into_response()) // 409
Ok((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({
    "message": "The given data was invalid.",
    "errors": errors,              // any Serialize value, e.g. ValidationErrors
}))).into_response())                                                  // 422 with custom body
```
Return `laravel::Result<Response>` when branches differ; `IntoResponse` is in the prelude.
401/404 via errors: `laravel::abort!(404)` / `laravel::abort!(401, "Unauthenticated.")` /
`Err(laravel::abort_with(409, "msg"))` / `opt.or_abort(404)?`. 4xx JSON body is exactly
`{ "message": "<msg>" }` (only 5xx gets `error/file/line/causes` in debug; source `errors/mod.rs`).

**XML body** — `IntoResponse::with_header` replaces `Content-Type` (source `http/into_response.rs`):
```rust
let bytes = storage::disk("local")?.get(&advice.signed_xml_path).await?;
Ok(bytes.with_header("content-type", "application/xml"))   // -> Response
```
(`storage::response(path)` also works but derives the type from the extension; be explicit.)

**Error mapping** — errors.md "Returning errors", "Errors with their own status":
- `?` on any `std::error::Error` → `laravel::Error` → 500 (message hidden as `"Server Error"` unless debug/`abort_with`).
- `#[derive(Debug, thiserror::Error, laravel::errors::Status)]` + `#[status(409)]` on a type/variant → that status, message = `#[error]` text.
- `laravel::Error::new(409, err)` sets a status at the return site. `laravel::Error::msg("..")` → 500.
- `invalid!(field => "msg")` (`laravel::validation::invalid`) → 422 `{message, errors:{field:[..]}}` — only flat field names; for our nested-path errors build the 422 body by hand as above.

## 3. Middleware — middleware.md "Defining middleware", "Middleware arguments"

```rust
// src/http/middleware/api_key.rs
use laravel::config::Section;
use laravel::http::{Next, Request, Response, middleware};
use subtle::ConstantTimeEq;

use crate::config::sunat::Api;

#[middleware]
pub async fn require_api_key(api: Section<Api>, request: Request, next: Next) -> laravel::Result<Response> {
    let authorized = !api.key.is_empty()
        && request
            .bearer_token()
            .is_some_and(|token| bool::from(token.as_bytes().ct_eq(api.key.as_bytes())));

    if !authorized {
        laravel::abort!(401, "Unauthenticated.");
    }

    Ok(next.run(request).await)
}
```
Gotchas: extractor args (`Section<T>`, `Inject<T>`) go **before** `request`; extra route params go after
`next`. Export from `src/http/middleware/mod.rs` (`mod api_key; pub use api_key::require_api_key;`).
Alternative: `middleware.api(|api| { api.prepend(require_api_key); })` in `src/app.rs` (applies to all api routes,
including `/api/version`). Request guards (authentication.md "Request guards") need a user model — overkill here.

## 4. Configuration — configuration.md "Your own configuration sections", "Configuration in tests"

```rust
// src/config/sunat.rs   (add `pub mod sunat;` to src/config/mod.rs — no app.rs registration)
use std::path::PathBuf;
use laravel::config::Section;
use laravel::time::ExactDuration;

#[derive(Debug, Clone, Section)]
pub struct Sunat {
    #[env("SUNAT_RUC", required)]
    pub ruc: String,
    #[env("SUNAT_CERTIFICATE_PATH", required)]
    pub certificate_path: PathBuf,           // any FromStr + Default type works
    #[env("SUNAT_GRE_URL", default = "https://api-cpe.sunat.gob.pe/v1/contribuyente/gem")]
    pub gre_url: String,
    #[env("SUNAT_MAX_CHECKS", default = 30)]
    pub max_checks: u64,
    #[env("SUNAT_CLIENT_SECRET")]
    pub client_secret: Option<String>,      // optional
    #[env("SUNAT_TIMEOUT", seconds, default = 30)]
    pub timeout: ExactDuration,             // pass straight to client `.timeout(..)`
}
```
*(renamed: fields/env names illustrative; use spec §10.)* `#[env]` options: `required`, `default = ..`,
`seconds`/`minutes`, `separator = ","`. `required` can't combine with `default` or `Option`.
A non-required, non-Option field without `default` gets `Default::default()` (empty string / 0).

Read: handler/middleware/workflow `handle`/command arg `sunat: Section<Sunat>` (derefs to `Sunat`);
elsewhere `let sunat = laravel::config().section::<Sunat>().clone();` (`config()` returns `Arc<Config>`;
panics outside an app context).

Tests: a missing `required` var makes the app (and every test) refuse to start → add test values to
`with_envs([...])` in `src/testing.rs` or to `.env.testing`. Per test:
```rust
fn app_with_key() -> Application { app::testing::configure().with_env("API_KEY", "secret").create() }
#[laravel::test(app = app_with_key)]
async fn requires_api_key(app: Application) { .. }
```

## 5. Models — models.md

```rust
// src/models/despatch_advice.rs
use laravel::model::model;
use laravel::prelude::*;                       // Enum derive
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DespatchAdviceStatus { Signed, Sent, Accepted, AcceptedWithNotes, Rejected, Failed }

#[model]                                       // derives Clone, Debug, Serialize — don't re-derive
pub struct DespatchAdvice {
    pub id: i64,
    #[column("type")]
    pub document_type: String,
    pub type_code: String,
    pub series: String,
    pub number: i32,
    pub issue_date: Date,
    pub input: serde_json::Value,              // json/jsonb column
    pub status: DespatchAdviceStatus,          // text column, stored "accepted_with_notes"
    pub sunat_ticket: Option<String>,
    #[default]
    pub sunat_notes: serde_json::Value,        // DB default '[]'
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
```
"Enum columns", "JSON columns", "Timestamps" (auto-set on create/update), "Defining fields".

- Create — "Creating models": `let advice = create!(DespatchAdvice { document_type: "despatch_advice", type_code: "09", series, number, issue_date, input, status: DespatchAdviceStatus::Signed, .. }).await?;`
  (`use laravel::model::create;`). Omitting a required non-null column is a compile error; trailing `..` defers the check to runtime. Pass JSON values as variables, not inline struct literals.
- Find — "Retrieving models": `DespatchAdvice::find(id).await? // Option`, `find_or_fail(id).await?` (404).
- Query — "Filtering with typed columns":
  ```rust
  DespatchAdvice::query()
      .filter(DespatchAdvice::type_code.eq("09") & DespatchAdvice::series.eq(&series) & DespatchAdvice::number.eq(number))
      .first().await?          // Option<DespatchAdvice>
  ```
- Update — "Updating models": `let mut advice = ..; update!(advice { status: DespatchAdviceStatus::Sent, sunat_ticket: ticket }).await?;`
  (`use laravel::model::update;`; `Option` columns accept `T`; clear with `None::<String>`). Bulk: `update!(DespatchAdvice::query().filter(..) { .. })`. Reload: `advice.refresh().await?`.
- Unique violation — database.md "Handling errors": `Err(error) if laravel::db::is_unique_violation(&error) => ..`.
  Built-in race-safe alternative — models.md "Finding or creating models":
  ```rust
  use laravel::model::FoundOrCreated;
  let found = DespatchAdvice::first_or_create(
      DespatchAdvice::type_code.eq("09") & DespatchAdvice::series.eq(&series) & DespatchAdvice::number.eq(number),
      create!(DespatchAdvice { document_type: "despatch_advice", issue_date, input, .., .. }),
  ).found_or_created().await?;   // Created(m) | Found(m); catches the losing INSERT's unique violation
  ```
  (eq values of the condition are copied into the insert; source `model/write.rs` wraps the insert in a savepoint when in a transaction.)
- Gotcha: `#[model]` generates `query/find/create/update/delete`, so no field may use those names.

## 6. Migrations + schema — migrations.md, schema.md

File `database/migrations/2026_12_20_000002_create_despatch_advices_table.rs` (name = `YYYY_MM_DD_HHMMSS_x.rs`,
runs in name order, tracked by filename, directly in the dir — no subdirs). Picked up by
`laravel::db::migrations!(fn migrations = "database/migrations");` + `.with_migrations(migrations())` already in
`src/app.rs`; `build.rs` (`cargo::rerun-if-changed=database/migrations`) makes Cargo notice new files ("Registering migrations").

```rust
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("despatch_advices", |table| {
            table.id();
            table.string("type");
            table.string("type_code").length(2);
            table.string("series").length(4);
            table.integer("number");                       // i32
            table.date("issue_date");                      // civil::Date
            table.jsonb("input");                          // serde_json::Value
            table.string("input_hash").length(64);
            table.string("status").length(32);             // Enum
            table.string("sunat_ticket").nullable();       // Option<String>
            table.jsonb("sunat_notes").default("[]");      // #[default] on the model
            table.text("error").nullable();
            table.timestamps();                            // nullable created_at/updated_at
            table.unique(["type_code", "series", "number"]);
        })
        .await
}
```
Workflow tables ("workflows.md › The workflow tables", "migrations.md › Framework tables") — whole file:
```rust
// database/migrations/2026_12_20_000001_create_workflow_tables.rs
laravel::workflow::tables!();
```
Gotchas: forward-only (no `down`); index name default `{table}_{cols}_unique` (`.name(..)` to override);
`refresh_database` rebuilds test DB copies when app code changes (`touch src/app.rs` to force).

## 7. Transactions — database.md "Transactions", "After-commit work"

```rust
use laravel::db;
let advice = db::transaction(async |_tx| {
    let advice = create!(DespatchAdvice { .. }).await?;   // model queries join the tx automatically
    Ok(advice)
}).await?;
```
Commits on `Ok`, rolls back on `Err`. Nested `db::transaction` = savepoint (use it around an INSERT whose
unique violation you want to catch). `IssueDespatchAdvice{..}.start()` inside a transaction is deferred
until commit (returns `Started::Pending` with `.unique`). `db::after_commit(async move || { .. ; Ok(()) })`.

## 8. Storage — filesystem.md "Configuration", "Obtaining disk instances", "Retrieving files", "Testing"

`local` disk = `storage/app/private` (the default disk).
```rust
use laravel::storage;
storage::disk("local")?.put("despatch-advices/20123456789-09-T001-1.xml", xml.as_bytes()).await?;
let bytes = storage::disk("local")?.get(&path).await?;     // storage::NotFound if missing (→500 unless mapped)
storage::disk("local")?.exists(&path).await?;
// map NotFound to 404:
match storage::get(&path).await { Err(e) if e.is::<storage::NotFound>() => Err(laravel::abort(404)), r => r }
```
Gotchas: paths starting with `/` or containing `..` → `InvalidPath`; `get` refuses files > 8 MiB.
Tests: `let disk = storage::fake("local")?;` **first thing in the test** (fails once a disk was resolved);
`disk.assert_exists(p).await`, `assert_missing`, `assert_contents(p, bytes)`; `FakeDisk` derefs to `Disk`
(`disk.get`, `disk.files("dir")?`). Without a fake, tests write into the real `storage/app/private`.

## 9. Cache — cache.md "Retrieving items", "Retrieve and store", "Storing items", "Testing"

```rust
use laravel::cache;
use laravel::prelude::*;          // ToSpan
let token: Option<String> = cache::get("sunat:gre:token").await?;
cache::put("sunat:gre:token", &token, (expires_in as i64 - 60).seconds()).await?;
cache::forget("sunat:gre:token").await?;
let token: String = cache::remember("sunat:gre:token", 50.minutes(), async || { fetch().await }).await?;
```
`remember`'s closure returns `laravel::Result<T>` (an error is propagated, nothing cached) and the TTL is fixed
up front — for a TTL that depends on the response use `get` + `put`. Values are JSON-serialized. Tests use the
`memory` store (`CACHE_STORE=memory` in `src/testing.rs`), empty per test; expiry follows `app.travel(..)`.

## 10. Durable workflows — workflows.md (read fully)

Define — "Defining workflows" (place in `src/workflows/`, declare modules in `src/lib.rs`/`mod.rs` or it is silently skipped):
```rust
use laravel::config::Section;
use laravel::queue::Queueable;
use laravel::time::ToSpan;
use laravel::workflow::{self, Run, workflow};

#[derive(Queueable)]
pub struct IssueDespatchAdvice { pub despatch_advice_id: i64 }

#[workflow(name = "despatch_advices.issue")]          // stable name; default is the module path
impl IssueDespatchAdvice {
    async fn handle(self, run: &Run, sunat: Section<Sunat>) -> laravel::Result<()> {
        let ticket = run.step("send", self.send())
            .tries(3)
            .backoff([5.seconds(), 10.seconds()])      // last delay repeats; default 3 tries, [10s, 1m]
            .timeout(60.seconds())
            .await?;
        for n in 1..=30 {
            run.sleep(10.seconds()).await?;            // auto-named "sleep 1", "sleep 2"... (or .named(..))
            let outcome = run.step(format!("check ticket {n}"), self.check(n)).tries(3).backoff([5.seconds(), 10.seconds()]).await?;
            if outcome.is_final() { return Ok(()); }
        }
        run.step("give up", self.mark_failed("..")).await
    }

    async fn failed(self, error: &laravel::Error) { /* optional; runs once when the run fails for good */ }
}
```
Steps — "Steps", "Retries and timeouts", "Permanent step failures":
- `run.step(name: impl Into<String>, work)`: pass the future **un-awaited**; output must be `Serialize + DeserializeOwned`;
  recorded results are replayed, so each name must be unique per run → dynamic names via `format!("check ticket {n}")`.
- A step's `Err` is retried (`tries` total attempts, run suspends during backoff — no worker blocked).
  `workflow::fatal(err)` fails it without retry; `workflow::retry_after(span, err)` overrides the backoff.
  When retries run out `run.step(..).await` is `Err(StepFailed)` (`error.downcast_ref::<workflow::StepFailed>()` → `.step()`, `.error()` strings).
  So: return `Ok(Outcome::Unauthorized)`/`Ok(Outcome::Rejected{..})` for things you branch on; `Err` only for transient errors; catch the final `Err` to run a "mark failed" step instead of `?` if you want the run to end cleanly.
- `workflow::current_step().key()` = deterministic idempotency key; `.attempt()` = 1-based attempt.
- Keep big blobs (CDR zip) out of step outputs (stored as JSON in `workflow_steps`); store the file inside the step and return a small value.
"Rules for handle": **all I/O inside steps** (DB reads/writes, HTTP, cache, `laravel::now()`); `handle` may only
await operations on `&Run`, otherwise the run fails. Branch only on inputs and recorded results. No
`tokio::time::sleep`, no `task::select!`. Return `laravel::Result<T>` (`T: Serialize`, `()` fine) to end.

Starting — "Starting runs", "Starting a run once":
```rust
pub async fn start_issue_workflow(id: i64) -> laravel::Result<()> {
    IssueDespatchAdvice { despatch_advice_id: id }
        .start()
        .unique(format!("despatch-advices.{id}"))     // active run with this key → Started::Existing
        .await?;                                      // Started::New(run_id) | Existing(run_id) | Pending (in tx)
    Ok(())
}
```
Without `.unique` it returns `RunId`. Key is released when the run completes/fails/cancels. Also `.on_queue(..)`, `.delay(..)`, `.attribute(k, v)`.
Production needs a queue worker (`laravel queue:work`) on a delay-capable connection (`database` default) and the workflow tables.

Inspect — "Inspecting and cancelling runs": `workflow::find(run_id).await? // Option<RunInfo>` → `status()`
(`workflow::Status::{Pending, Running, Waiting, Completed, Failed, Cancelled}`), `steps()`, `error()`, `output::<T>()`;
`workflow::runs().workflow("despatch_advices.issue").status(Status::Failed).limit(10).await?`;
`workflow::retry(run_id).await? // false if not failed`; `workflow::cancel(run_id).await?`. `RunId` can be stored in a `uuid` column.
CLI: `workflow:list`, `workflow:show {id}`, `workflow:retry {id}`, `workflow:recover` (schedule it), `workflow:prune`.

Testing — "Testing" (tests use memory store + sync queue; no tables/worker needed):
```rust
use laravel::testing::prelude::*;   // RunsWorkflows: app.workflow(..)
use laravel::workflow;

let workflows = workflow::fake();                     // HTTP tests: record starts, don't run them
app.post("/api/despatch-advices").token("secret").json(input).await.assert_accepted();
workflows.assert_started_where::<IssueDespatchAdvice>(|run| run.despatch_advice_id == id);
// also assert_started::<W>(), assert_started_times::<W>(n), assert_nothing_started()

let http = client::fake().with("*/comprobantes/envios/*", json!({ "codRespuesta": "98" }));
let run = app.workflow(IssueDespatchAdvice { despatch_advice_id: id }).await; // advances until done/suspended
run.assert_sleeping();
app.travel(10.seconds());
run.advance().await;                                   // simulate the worker waking up
run.assert_retrying("check ticket 1");                 // step failed, waiting for backoff
app.travel(5.seconds()); run.advance().await;
run.assert_step_ran("send").assert_step_not_ran("x").assert_step_tries("check ticket 1", 2);
run.assert_completed();   // assert_completed_with(v), assert_failed(), assert_failed_with("msg")
let info = run.info();    // Option<RunInfo>
app.workflow(W { .. }).with_step("send", "TICKET-1").await;   // stub a step's output (0 tries)
```
Loops: drive with `for _ in 0..n { app.travel(10.seconds()); run.advance().await; }`. Keep the `client::fake()` handle alive for the whole test.

## 11. Queued jobs — queues.md (only what workflows need)

Workflows run on the queue: `QUEUE_CONNECTION` (`database` default; `sync` in tests; `sync` pauses runs at the
first sleep). Jobs table already migrated (`laravel::queue::tables!()`). Worker: `laravel queue:work`.
No separate jobs are needed for this plan.

## 12. Console commands — console.md "Writing commands", "Arguments and options", "Exit status", "Writing output", "Testing commands"

```rust
// src/console/preview_despatch_advice.rs   (add `mod preview_despatch_advice;` to src/console/mod.rs)
use std::path::PathBuf;
use laravel::console::{Console, command};

/// Build, sign and validate a despatch advice from a JSON file without sending it.
#[command("despatch-advice:preview")]
pub async fn preview_despatch_advice(
    /// Path to the input JSON.
    path: PathBuf,
    /// Directory for the signed XML.
    #[arg(long)]
    out: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<u8> {
    // ...
    console.line(format!("OK {file_name}.xml — signature verified, XSD valid")); // stdout
    console.error("..");                                                         // stderr
    Ok(1)                                                                        // non-zero exit
}
```
Auto-discovered (`#[command]` fns need only a compiled `mod`). Returning `Err` → stderr + exit 1.
Injected params (`&mut Console`, `Section<T>`, `Inject<T>`, `&Application`) are not CLI args. Run: `laravel despatch-advice:preview x.json --out dir`.
Test:
```rust
app.command("despatch-advice:preview tests/fixtures/despatch_advice/basic.json --out /tmp/x")
    .await
    .assert_successful()                 // or assert_failed(), assert_exit_code(1)
    .assert_output_contains("OK ");      // stdout (line/table); stderr: assert_error_output_contains
// exact args without shell-splitting: app.command_args(["despatch-advice:preview", path, "--out", dir])
```
Commands run real side effects in tests.

## 13. HTTP client — http-client.md

Requests — "Request data", "Headers", "URL parameters", "Timeouts", "Error handling":
```rust
use laravel::http::client;
let response = client::post("{+base}/v1/clientessol/{client_id}/oauth2/token/")
    .url_parameters([("base", security_url.as_str()), ("client_id", client_id.as_str())]) // {x} percent-encoded segment; {+x} raw
    .form([("grant_type", "password"), ("username", &username)])
    .timeout(30.seconds())
    .await;                    // Ok(response) even for 4xx/5xx; Err only if not sent / timed out
match response {
    Ok(r) if r.status() == 401 => ..,
    Ok(r) => { let v: serde_json::Value = r.json()?; let t = r.text(); .. }
    Err(client::Error::Connection(e)) if e.is_timeout() => ..,
    Err(e) => ..,
}
client::post(url).json(json!({ "archivo": { .. } })).token(&access_token).await?;
```
`Error` variants: `Connection`, `Status` (only with `.ensure_successful()`/`.retry`), `Decode` (`json()` failed), `Invalid`.
Default timeouts 30 s total / 10 s connect. No retries unless `.retry(n, ..)` (plan: none).

Testing — "Faking responses", "Response sequences", "Inspecting requests", "Stray requests":
```rust
let http = client::fake()
    .with("api-seguridad.sunat.gob.pe/v1/clientessol/*", json!({ "access_token": "t", "expires_in": 3600 }))
    .with("*/comprobantes/envios/*", client::sequence().push(json!({ "codRespuesta": "98" })).push(json!({ "codRespuesta": "0", "arcCdr": cdr })))
    .with("*/comprobantes/*", client::response().status(500).body("<html>oops</html>"))
    .with("down.example/*", client::failed_connection())
    .prevent_stray_requests();          // unmatched → Error::Invalid (default: empty 200)

http.assert_sent(|request| {
    request.method() == laravel::http::Method::POST
        && request.url() == "https://api-seguridad.sunat.gob.pe/v1/clientessol/abc/oauth2/token/"
        && request.data()["username"] == "20123456789MODDATOS"     // form or JSON fields as Value
        && request.has_header("authorization", "Bearer t")
});
let body: serde_json::Value = http.sent()[0].json()?;            // or request.body() bytes
http.assert_not_sent(|r| r.url().contains("/comprobantes/") && r.method() == Method::POST);
http.assert_sent_count(2);
http.assert_nothing_sent();
```
Gotchas: patterns match **anywhere** in the URL, `*` wildcard, first registered match wins (register specific
before generic: `envios` before `comprobantes`). Responses: status `u16`, `&str`, `json!` value,
`client::response().status(..).header(..).json(..)/.body(..)`, `failed_connection()`, sequence, or `|req: &client::Request| ..`.
Exhausted sequence → `Error::Invalid` unless `.when_empty(..)`. Bind the handle (`let http = ..`), never `let _ =`.
Timeout simulation: NOT DOCUMENTED (use `failed_connection()`).

## 14. Testing — testing.md

Forms — "Writing tests", "Configuring your tests":
```rust
#[laravel::test] fn pure() { .. }                                   // no app (no config/storage/client/db)
#[laravel::test] async fn with_app(app: Application) -> laravel::Result<()> { .. Ok(()) }
#[laravel::test] async fn ctx_only(_app: Application) { .. }        // app context, no requests
#[laravel::test(app = app_with_key)] async fn custom(app: Application) { .. }
```
Requests — "Customizing request headers", "Sending input":
```rust
app.post("/api/despatch-advices")
    .token("secret")                         // Authorization: Bearer secret
    .header("x-custom", "1")
    .json(json!({ .. }))                     // JSON body + Accept: application/json
    .await
    .assert_status(202)                      // assert_ok/accepted/unauthorized/not_found/unprocessable, assert_status(409)
    .assert_json(json!({ "status": "signed" }))         // partial match from root
    .assert_json_path("sunat.ticket", serde_json::Value::Null)
    .assert_header("content-type", "application/xml");
// raw body: .header("content-type", "application/json").body(r#"{..}"#)
let response = app.get(&format!("/api/despatch-advices/{id}")).token("secret").await;
let id = response.json()["id"].as_i64().unwrap();   // also .text(), .bytes(), .status()
```
Other JSON assertions: `assert_exact_json`, `assert_json_fragment`, `assert_json_missing_path`, `assert_json_count_at`, `assert_json_structure`, `assert_json_matches(|j| j.equals(..).etc())`.
`assert_invalid(&["field"])` reads Laravel's 422 `errors` shape (works for our hand-built body if keys match).
DB — "Database assertions": `app.assert_database_has("despatch_advices", json!({ "id": id, "status": "signed" })).await;`
`assert_database_missing`, `assert_database_count(table, n)`, `assert_database_empty(table)`, `assert_model_exists(&m)`; or query the model and `assert_eq!`.
refresh_database — "Refreshing the database": each test borrows its own DB copy (`<db>_1`, ..) running in a
never-committed transaction; auto-increment IDs don't reset (never assert `id == 1`); the PG user needs CREATEDB.
Source (`db/pools.rs`, `migrations/refresh.rs`): a refreshing test runs on **one** connection; each checkout is
wrapped in a savepoint, so a unique violation outside an explicit transaction doesn't poison the test.
Concurrency: `let (a, b) = tokio::join!(issue(input.clone()), issue(input));` works (both futures share the test's
context and its single connection, so statements interleave per checkout). A future holding a `db::transaction`
across awaits blocks the other; after 5 s it fails with "couldn't acquire a connection ... runs on one connection".
Time — "Time travel": `app.travel(10.seconds())`, `travel_to`, `freeze_time()`; read time via `laravel::now()`.
Fakes: bind handles to names (`let http = client::fake();`, `let disk = storage::fake("local")?;`, `let workflows = workflow::fake();`).
Errors — "Testing errors": `.assert_error::<IssueError>()`, `assert_nothing_reported()`.

## 15. Errors — errors.md, prelude.md

- `laravel::Result<T>` = `Result<T, laravel::Error>`; the prelude does **not** import them — write `laravel::Result`.
- Custom errors: `#[derive(Debug, thiserror::Error)]` (+ optional `laravel::errors::Status` and `#[status(..)]`); `?` converts any `std::error::Error` (and `client::Error`, `db` errors) into `laravel::Error`.
- From `laravel::Error`: `.status()`, `.is::<E>()`, `.downcast_ref::<E>()`, `.chain()`, `.context("..")` (prelude `ErrorContext`: `result.context("..")?`, keeps status).
- `laravel::Error` does **not** implement `std::error::Error` (source `core/src/error.rs`: only `Display`/`Debug` + blanket `From<E: Into<anyhow::Error>>`), so it can't be a thiserror `#[from]`/`#[source]`/`#[error(transparent)]` field. Use `#[error("{0}")] Internal(laravel::Error)` and `.map_err(IssueError::Internal)` (or a hand-written `impl From<laravel::Error>`). Your thiserror enum itself converts back with `?`.
- `laravel::report(err)` logs/reports a 5xx and continues; 4xx are never reported.
