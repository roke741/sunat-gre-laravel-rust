# GRE Emission API Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Laravel Rust JSON API that validates, renders, signs, sends and tracks a SUNAT GRE Remitente (09) until SUNAT accepts it, ready for one first-time-right live send.

**Architecture:** A framework-independent `src/sunat/` module (documents + validation, XML templates, signing, packaging, CDR, GRE REST client) under a thin Laravel Rust layer (model, handlers, durable workflow, console command). Every document type plugs into a shared pipeline through one trait.

**Tech Stack:** Rust 1.99, `laravel-rust =0.4.0` (Axum/Tokio/SQLx, PostgreSQL), MiniJinja, quick-xml, rsa, sha2, p12-keystore, x509-cert, zip, base64, include_dir; tests: `#[laravel::test]`, `client::fake()`, `xmllint`, bergshamra (dev).

**Spec:** `docs/superpowers/specs/2026-12-20-gre-emission-api-design.md` — read it before any task.

## Global Constraints

- `laravel-rust` pinned to `=0.4.0`, feature `database-postgres`. Never upgrade inside this plan.
- Everything in English: identifiers, routes, tables, columns, JSON fields, error messages, docs. Only SUNAT-defined literals (catalog codes, UBL element names, `listName`/`schemeName` values, indicator names) stay as SUNAT writes them.
- `xhandler-rust` and `cpeforge` are reading references only — never dependencies. If code is adapted, add a header comment with origin + license (Apache-2.0 / MIT). Local clones: `git clone --depth 1 https://github.com/project-openubl/xhandler-rust` and `https://github.com/alvarez25leo/cpeforge` into a scratch dir.
- `src/sunat/` must not import `laravel::` except `src/sunat/gre_api/` (needs the framework HTTP client for `client::fake()`).
- No secrets in the repo: `.env`, `*.pfx`, `*.p12` git-ignored, except the test-only `tests/fixtures/certs/test.pfx`.
- Nothing is sent to SUNAT production by any task. Only the owner does that, via the runbook (Task 14).
- Test command: `cargo test` (PostgreSQL container from Task 1 must be running).
- Every test uses `#[laravel::test]` (no-arg form for pure unit tests).
- Framework syntax: follow `docs/laravel-rust-notes.md` (written in Task 1 from the 0.4.0 crate docs) and the crate docs it points to.

## Framework Corrections (found in Task 1 — override any task text below)

1. **Dates:** no chrono. Use `jiff::civil::Date` (the type behind `laravel::time::civil::Date`; add `jiff` at the same version laravel-rust uses) everywhere the plan says `chrono::NaiveDate`; `jiff::Timestamp` for `Certificate::not_after`. `src/sunat/` imports `jiff` directly, not `laravel::time`. Today's Lima date in app code: `laravel::now()` converted to `America/Lima`.
2. **Model `type` column:** `#[column("type")] pub document_type: String`.
3. **Config sections** are discovered automatically: only `pub mod sunat;` in `src/config/mod.rs`. Required env vars must get test values in `src/testing.rs` `with_envs`, or every test fails to boot.
4. **No-arg tests** cannot use `client::fake()`, `laravel::config()`, storage or cache: those tests take `_app: Application` (Task 10, Task 11+).
5. **JSON input:** handlers read `Json<serde_json::Value>`; requests need `Content-Type: application/json`. The framework trims strings and turns `""` into `null` before the handler: `input_hash` is computed on that normalized value (intended).
6. **Errors:** `laravel::Error` is not `std::error::Error` → `IssueError::Internal(String)` built with `.map_err(|e| IssueError::Internal(e.to_string()))`. 401 via `laravel::abort!(401, "Unauthenticated.")`; 422 body built by hand `(StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "message": "The given data was invalid.", "errors": errors })))`. Constant-time compare with the `subtle` crate.
7. **Duplicate race (Task 11):** use `first_or_create(..)`/`found_or_created()` or a nested `db::transaction` savepoint — never catch a unique violation inside an open transaction. The concurrency test must not hold a `db::transaction` across awaits (single test connection).
8. **Workflow (Task 13):** everything with side effects (DB, HTTP, cache, `laravel::now()`) happens inside `run.step`. Steps return `Ok(enum)` for definitive outcomes (accepted, rejected, unauthorized, in process) and `Err` only for transient failures, which the step retries with `.tries(3).backoff([5.seconds(), 10.seconds()])`. Start with `.start().unique(id)`. Tests drive runs with `app.workflow(..)`, `app.travel(..)`, `run.advance()`.
9. **HTTP tests (Task 12)** call `workflow::fake()` (the sync queue would otherwise run the workflow inside the request). Storage tests call `storage::fake("local")?` first.
10. **HTTP fake patterns** match anywhere in the URL, first match wins: register `*/comprobantes/envios/*` before `*/comprobantes/*`. Timeouts cannot be faked; `client::failed_connection()` stands in for every transport failure.

## Review Focus

1. **Non-ASCII and XML-special text** (`Peñaloza & Hijos <S.A.C.>`, accents, quotes) in names/addresses/descriptions → escaped correctly, and the signed document still verifies. Pinned in Task 6 (golden `special_characters`) and Task 7 (`signature_verifies_with_non_ascii_text`).
2. **Decimal input shape** (`"12.5"`, `12.5`, `"12,5"`, `"-1"`, `"1e3"`) → strings and numbers accepted, normalized; comma/negative/exponent rejected with 422. Pinned in Task 3 (`decimal_inputs_are_normalized_or_rejected`).
3. **Bad certificate** (wrong password, expired, no private key) → clear `SigningError` at preview/issue time, never a 500 mid-workflow. Pinned in Task 7 (`wrong_password_is_reported`, `expired_certificate_is_rejected`).
4. **Token expiring mid-poll** (401 on a ticket check) → token refreshed once and the check retried, not marked rejected. Pinned in Task 13 (`expired_token_is_refreshed_during_polling`).
5. **Garbage from SUNAT** (5xx, HTML body, empty body on ticket check) → treated as transient and retried, never `rejected`. Pinned in Task 10 (`html_or_empty_body_is_transient`) and Task 13 (`server_errors_end_in_failed_not_rejected`).

---

## File Structure

```
Cargo.toml                         # laravel-rust =0.4.0 + crates below
.env.example                       # every SUNAT_* and API_KEY variable, no values
docs/laravel-rust-notes.md         # Task 1: framework idioms extracted from the 0.4.0 crate docs
docs/sunat/catalogs.md             # Task 2: confirmed catalog 20 + indicators + sources
docs/sunat/gre-validation-rules.md # Task 2/4: rule-by-rule table (SUNAT code → field → message → test)
docs/runbook-live-send.md          # Task 14
resources/data/ubigeo.csv          # Task 2: INEI ubigeo list (code,department,province,district)
resources/data/unit_codes.csv      # Task 2: catalog 03 unit codes allowed for GRE
resources/xml/shared/*.xml         # Task 6: includes (extensions, parties, addresses, items…)
resources/xml/despatch_advice/sender.xml
src/sunat/mod.rs
src/sunat/documents/mod.rs         # DocumentType trait, registry, PreparedDocument, Issuer
src/sunat/documents/validation.rs  # ValidationErrors
src/sunat/documents/decimal.rs     # Decimal input parsing
src/sunat/documents/catalogs.rs    # catalog enums/lookups (20, 06, 18, 21/61, indicators, ubigeo, units)
src/sunat/documents/despatch_advice/mod.rs    # DespatchAdviceInput + sub-structs (shared by sender/carrier)
src/sunat/documents/despatch_advice/sender.rs # SenderDespatchAdvice: DocumentType
src/sunat/documents/despatch_advice/rules.rs  # sender validation rules
src/sunat/xml/mod.rs               # XmlRenderer, escape_xml
src/sunat/signing/{mod.rs,certificate.rs,c14n.rs}
src/sunat/packaging.rs
src/sunat/cdr.rs
src/sunat/gre_api/{mod.rs,models.rs}
src/config/sunat.rs                # Sunat + Api config sections
src/models/despatch_advice.rs
database/migrations/2026_12_20_000001_create_workflow_tables.rs
database/migrations/2026_12_20_000002_create_despatch_advices_table.rs
src/services/despatch_advices.rs   # build_signed, issue
src/services/sunat_token.rs        # cached token
src/http/middleware/api_key.rs
src/http/handlers/despatch_advices.rs
src/workflows/issue_despatch_advice.rs
src/console/preview_despatch_advice.rs
tests/fixtures/certs/{test.pfx,expired.pfx}   # password "test"
tests/fixtures/xsd/                # vendored UBL 2.1 XSDs
tests/fixtures/despatch_advice/<scenario>.json + <scenario>.xml (golden)
tests/fixtures/cdr/{accepted,accepted_with_notes,rejected}.xml
tests/support/mod.rs               # shared helpers (fixture loading, xmllint, verifier)
tests/sunat_documents.rs  tests/sunat_validation.rs  tests/sunat_xml.rs
tests/sunat_signing.rs    tests/sunat_packaging.rs   tests/sunat_cdr.rs
tests/sunat_gre_api.rs    tests/despatch_advices_api.rs
tests/issue_workflow.rs   tests/preview_command.rs
```

---

### Task 1: Scaffold the project

**Files:**
- Create: whole Laravel Rust skeleton at repo root, `.gitignore` additions, `.env.example`, `docs/laravel-rust-notes.md`
- Test: generated `tests/welcome.rs`, `tests/api.rs`

**Interfaces:**
- Produces: a building app whose lib is `app`; `docs/laravel-rust-notes.md` that later tasks read for exact framework syntax.

- [ ] **Step 1: Install the new Laravel CLI and fix PATH**

Run: `curl -fsSL https://laravel.com/install.sh | sh`, then put `~/.laravel/bin` before `~/.composer/vendor/bin` in `~/.zshrc`, open a new shell.
Expected: `laravel --version` prints a line starting with `Laravel CLI`.

- [ ] **Step 2: Start PostgreSQL**

Run: `docker run -d --name gre-postgres -e POSTGRES_USER=gre -e POSTGRES_PASSWORD=gre -e POSTGRES_DB=gre -p 5432:5432 postgres:17`
Expected: `docker exec gre-postgres pg_isready` → `accepting connections`.

- [ ] **Step 3: Generate the app and move it to the repo root**

Run `laravel new gre-emission-api --rust` inside the session scratch dir, then copy its contents (incl. dotfiles) into the repo root without overwriting `docs/`. Set `DATABASE_URL=postgres://gre:gre@127.0.0.1:5432/gre` in `.env`. In `Cargo.toml` pin `laravel-rust = { version = "=0.4.0", ... }` keeping the generated features. Leave the frontend untouched.

- [ ] **Step 4: Verify it builds and its own tests pass**

Run: `laravel migrate && cargo test`
Expected: all generated tests PASS.

- [ ] **Step 5: Write `docs/laravel-rust-notes.md`**

From the crate's bundled docs (`~/.cargo/registry/src/*/laravel-rust-0.4.0/docs/` and sibling crates) and laravel.com/rust/docs, record with one verbatim snippet each: route registration in `src/routes/api.rs`, handler signature + JSON/422/409 responses, `#[middleware]`, `#[derive(Section)]` config, `#[model]` with enum + JSON columns, migrations, transactions, `#[workflow]` (`run.step`, `run.sleep`, step retries, starting a run, testing a run), cache get/put with TTL, `Storage` local disk put/get, console command definition with args/options, `client::fake()` assertions. Later tasks follow these notes verbatim.

- [ ] **Step 6: git init and commit**

Add to `.gitignore`: `.env`, `*.pfx`, `*.p12`, `!tests/fixtures/certs/*.pfx`. Write `.env.example` with every variable from spec §10 (empty values).

```bash
git init && git add -A && git commit -m "chore: scaffold Laravel Rust app, design spec and plan"
```

---

### Task 2: SUNAT reference data

**Files:**
- Create: `docs/sunat/catalogs.md`, `docs/sunat/gre-validation-rules.md` (skeleton), `resources/data/ubigeo.csv`, `resources/data/unit_codes.csv`, `tests/fixtures/xsd/**`

**Interfaces:**
- Produces: confirmed lists consumed by Task 3 (`catalogs.rs`), Task 4 (rules), Task 6 (golden scenarios).

- [ ] **Step 1: Confirm catalog 20 (transfer reasons) for the sender GRE**

Baseline from both references: `01` Venta, `02` Compra, `04` Traslado entre establecimientos de la misma empresa, `08` Importación, `09` Exportación, `13` Otros, `14` Venta sujeta a confirmación del comprador, `18` Traslado emisor itinerante CP, `19` Traslado a zona primaria. Check SUNAT's current GRE catalog (cpe.sunat.gob.pe → Guía de Remisión Electrónica → catálogos / anexos) for additional codes valid for GRE Remitente (e.g. `03`, `05`, `06`, `07`, `17`). Record final list + source URL + date in `docs/sunat/catalogs.md`.

- [ ] **Step 2: Confirm special indicators**

Baseline: `SUNAT_Envio_IndicadorTrasladoVehiculoM1L`, `SUNAT_Envio_IndicadorTransbordoProgramado`, `SUNAT_Envio_IndicadorRetornoVehiculoEnvaseVacio`, `SUNAT_Envio_IndicadorRetornoVehiculoVacio`, `SUNAT_Envio_IndicadorTrasladoTotalDAMoDS`, `SUNAT_Envio_IndicadorVehiculoConductoresTransp`. Keep only those valid for GRE Remitente per SUNAT's spec; record XML placement (`cbc:SpecialInstructions`) and the fields each one makes optional/required.

- [ ] **Step 3: Collect validation rules**

Download SUNAT's GRE validation rules (Excel "Reglas de validación" for GRE Remitente). Fill `docs/sunat/gre-validation-rules.md` with a table: `SUNAT code | field (our JSON path) | condition | offline-checkable (yes/no) | English message | test name`. Every offline-checkable rule gets a row; Task 4 implements all of them.

- [ ] **Step 4: Vendor data files**

`ubigeo.csv` (INEI, as used by SUNAT), `unit_codes.csv` (catalog 03 subset allowed in GRE; at least `NIU`, `KGM`, `TNE`, `ZZ`), and OASIS UBL 2.1 XSDs (`docs.oasis-open.org/ubl/os-UBL-2.1/xsd/` — `maindoc/UBL-DespatchAdvice-2.1.xsd` + `common/` + XMLDSig schemas it imports).

- [ ] **Step 5: Verify XSDs load**

Run: `xmllint --noout --schema tests/fixtures/xsd/maindoc/UBL-DespatchAdvice-2.1.xsd <(echo '<x/>')`
Expected: schema compiles (the `<x/>` instance itself fails validation — that's fine; no "failed to compile" error).

- [ ] **Step 6: Commit** — `git commit -m "docs: SUNAT GRE catalogs, validation rules and XSDs"`

---

### Task 3: Document core and input types

**Files:**
- Create: `src/sunat/mod.rs`, `src/sunat/documents/{mod.rs,validation.rs,decimal.rs,catalogs.rs}`, `src/sunat/documents/despatch_advice/{mod.rs,sender.rs}` (sender with `prepare` returning context only; rules come in Task 4)
- Modify: `src/lib.rs` (`pub mod sunat;`)
- Test: `tests/sunat_documents.rs`

**Interfaces:**
- Produces:

```rust
// validation.rs
#[derive(Debug, Default, Clone, PartialEq, serde::Serialize)]
pub struct ValidationErrors(pub std::collections::BTreeMap<String, Vec<String>>); // JSON path → messages
impl ValidationErrors { pub fn add(&mut self, path: impl Into<String>, msg: impl Into<String>); pub fn is_empty(&self) -> bool; pub fn into_result(self) -> Result<(), ValidationErrors>; }

// decimal.rs — accepts JSON string or number; returns canonical string, no exponent, no trailing zeros beyond max_scale
pub fn parse_decimal(v: &serde_json::Value, max_scale: u32) -> Result<rust_decimal::Decimal, String>;

// documents/mod.rs
pub struct Issuer { pub ruc: String, pub name: String }
pub struct PreparedDocument {
    pub type_code: &'static str,       // "09"
    pub template: &'static str,        // "despatch_advice/sender.xml"
    pub series: String, pub number: u32,
    pub issue_date: chrono::NaiveDate,
    pub id: String,                    // "T001-123" (no zero padding)
    pub context: serde_json::Value,    // template context, already normalized
}
pub trait DocumentType: Send + Sync + 'static {
    fn key(&self) -> &'static str;          // "sender"
    fn type_code(&self) -> &'static str;    // "09"
    fn prepare(&self, input: &serde_json::Value, issuer: &Issuer) -> Result<PreparedDocument, ValidationErrors>;
}
pub fn find(key: &str) -> Option<&'static dyn DocumentType>; // "sender" → Some; "carrier" → None
pub const KNOWN_UNSUPPORTED: &[&str] = &["carrier"];          // → 422 "not supported yet"

// despatch_advice/mod.rs — serde input, shared by sender and future carrier
pub struct DespatchAdviceInput { series, number, issue_date, issue_time: Option, note: Option<String>,
    recipient: Party, transfer: Transfer, origin: Location, destination: Location,
    carrier: Option<Carrier>, vehicles: Vec<Vehicle>, drivers: Vec<Driver>,
    items: Vec<Item>, related_documents: Vec<RelatedDocument>, indicators: Vec<String> }
// Location has optional `establishment_code`; Transfer has reason_code, reason_description: Option,
// transport_mode, start_date, gross_weight (serde_json::Value → parse_decimal), weight_unit, package_count: Option<u32>.
```

- [ ] **Step 1: Write failing tests**

```rust
#[laravel::test] fn registry_finds_sender_only() { assert!(find("sender").is_some()); assert!(find("carrier").is_none()); }
#[laravel::test] fn decimal_inputs_are_normalized_or_rejected() {
    assert_eq!(parse_decimal(&json!("12.5"), 3).unwrap().to_string(), "12.5");
    assert_eq!(parse_decimal(&json!(12.5), 3).unwrap().to_string(), "12.5");
    for bad in [json!("12,5"), json!("-1"), json!("1e3"), json!("abc"), json!(null)] { assert!(parse_decimal(&bad, 3).is_err()); }
    assert!(parse_decimal(&json!("1.2345"), 3).is_err()); // too many decimals
}
#[laravel::test] fn sender_prepares_id_and_type_code() {
    let doc = find("sender").unwrap().prepare(&fixture_json("private_sale"), &issuer()).unwrap();
    assert_eq!((doc.type_code, doc.id.as_str(), doc.template), ("09", "T001-1", "despatch_advice/sender.xml"));
}
#[laravel::test] fn malformed_json_shape_reports_paths() { /* missing "recipient" → errors contain key "recipient" */ }
```

Create `tests/fixtures/despatch_advice/private_sale.json` (reason 01, mode 02, one vehicle, one driver, two items) and helper `fixture_json(name)` in `tests/support/mod.rs`.

- [ ] **Step 2: Run** `cargo test --test sunat_documents` → FAIL (unresolved imports).
- [ ] **Step 3: Implement** the interfaces above. Serde shape errors map to `ValidationErrors` keyed by JSON path (use `serde_path_to_error`).
- [ ] **Step 4: Run** `cargo test --test sunat_documents` → PASS.
- [ ] **Step 5: Commit** — `git commit -m "feat(sunat): document type registry and despatch advice input"`

---

### Task 4: Sender GRE validation rules

**Files:**
- Create: `src/sunat/documents/despatch_advice/rules.rs`
- Modify: `sender.rs` (`prepare` calls `rules::validate_sender` before building context), `docs/sunat/gre-validation-rules.md` (fill test names)
- Test: `tests/sunat_validation.rs`

**Interfaces:**
- Consumes: Task 3 types, `docs/sunat/gre-validation-rules.md`, `resources/data/*.csv`
- Produces: `pub fn validate_sender(input: &DespatchAdviceInput, issuer: &Issuer, today: chrono::NaiveDate) -> Result<(), ValidationErrors>` (`today` injected for testability; `prepare` passes Lima's current date, UTC-5).

- [ ] **Step 1: Write failing tests — one per row of the rules doc, plus at minimum:**

| Test | Input change on `private_sale.json` | Expected error path |
|---|---|---|
| `valid_fixture_passes` | none | `Ok(())` |
| `series_must_be_t_plus_three` | `"series": "F001"` | `series` |
| `number_range` | `0`, `100000000` | `number` |
| `ruc_checksum` | recipient RUC `20123456788` | `recipient.document_number` |
| `dni_eight_digits` | type `1`, `"1234567"` | `recipient.document_number` |
| `unknown_reason_code` | `"99"` | `transfer.reason_code` |
| `other_reason_needs_description` | `13` without `reason_description` | `transfer.reason_description` |
| `own_sites_need_establishment_codes` | `04` without codes; recipient ≠ issuer | `origin.establishment_code`, `destination.establishment_code`, `recipient.document_number` |
| `import_export_need_dam` | `08`/`09` without related doc of DAM type | `related_documents` |
| `public_mode_needs_carrier` | mode `01`, no carrier | `carrier` |
| `private_mode_needs_vehicle_and_driver` | mode `02`, empty vehicles | `vehicles` |
| `m1l_indicator_relaxes_vehicle_rules` | mode `02`, M1L indicator, no vehicle plate/driver | `Ok(())` (or the exact relaxation the rules doc records) |
| `start_date_not_before_issue_date` | start < issue | `transfer.start_date` |
| `unknown_ubigeo` | `"999999"` | `origin.ubigeo` |
| `unknown_unit_code` | `"XXX"` | `items.0.unit_code` |
| `weight_positive` | `"0"` | `transfer.gross_weight` |
| `at_least_one_item` | `[]` | `items` |
| `plate_format` | `"AB-12"` | `vehicles.0.plate` |
| `indicator_not_allowed` | unknown indicator | `indicators.0` |

Every message is a plain English sentence (e.g. `"The RUC check digit is invalid."`).

- [ ] **Step 2: Run** `cargo test --test sunat_validation` → FAIL.
- [ ] **Step 3: Implement `validate_sender`** collecting all errors (never stop at the first). Ubigeo/unit lists loaded once from `resources/data` via `include_str!` + `std::sync::LazyLock`.
- [ ] **Step 4: Run** → PASS; every rules-doc row has its test name filled.
- [ ] **Step 5: Commit** — `git commit -m "feat(sunat): sender GRE validation rules"`

---

### Task 5: XML renderer

**Files:**
- Create: `src/sunat/xml/mod.rs`, `resources/xml/despatch_advice/.gitkeep`
- Test: `tests/sunat_xml.rs` (renderer part)

**Interfaces:**
- Produces:

```rust
pub fn escape_xml(s: &str) -> String;          // & < > " '  →  &amp; &lt; &gt; &quot; &apos;
pub struct XmlRenderer { /* minijinja::Environment<'static> */ }
impl XmlRenderer {
    pub fn embedded() -> Self;                  // templates from resources/xml via include_dir!
    pub fn from_dir(path: &std::path::Path) -> Self; // tests only
    pub fn render(&self, template: &str, context: &serde_json::Value) -> Result<String, XmlError>;
}
#[derive(Debug, thiserror::Error)] pub enum XmlError { #[error("template {0} not found")] NotFound(String), #[error("render failed: {0}")] Render(String) }
```

Approach: `env.set_auto_escape_callback(|_| AutoEscape::Custom("xml"))` + `env.set_formatter(...)` that applies `escape_xml` to values unless marked safe; strict undefined behavior (`UndefinedBehavior::Strict`) so a typo in a template fails the render. Trim blocks/lstrip on.

- [ ] **Step 1: Failing tests** — `escapes_all_five_characters`, `strict_undefined_fails` (template `{{ missing }}` → `Err(Render)`), `renders_from_dir` (tmp template `<a>{{ v }}</a>` with `v = "x & y"` → `<a>x &amp; y</a>`), `non_ascii_passes_through` (`"Peñaloza"` unchanged).
- [ ] **Step 2: Run** `cargo test --test sunat_xml` → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** — `git commit -m "feat(sunat): MiniJinja XML renderer with XML escaping"`

---

### Task 6: Sender template and golden files

**Files:**
- Create: `resources/xml/shared/{ubl_extensions,supplier,customer,shipment,addresses,items,related_documents}.xml`, `resources/xml/despatch_advice/sender.xml`, `tests/fixtures/despatch_advice/<scenario>.{json,xml}`
- Modify: `sender.rs` (context fields match template variables)
- Test: `tests/sunat_xml.rs` (golden part), `tests/support/mod.rs` (`assert_xsd_valid(xml: &str)` running `xmllint --noout --schema tests/fixtures/xsd/maindoc/UBL-DespatchAdvice-2.1.xsd -`)

**Interfaces:**
- Consumes: `XmlRenderer`, `DocumentType::prepare`
- Produces: the template `despatch_advice/sender.xml`; output with exactly one empty `<ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/>` for the signer (Task 7).

Map: use xhandler `xhandler/resources/templates/xbuilder/renderer/despatch_advice.xml` + includes and SUNAT's GRE Remitente XML spec (UBL 2.1, `cbc:UBLVersionID` 2.1, `cbc:CustomizationID` 2.0). Indicators render as `cbc:SpecialInstructions`.

- [ ] **Step 1: Write scenario fixtures (JSON)** — one per confirmed catalog-20 code (`reason_01_sale`, `reason_02_purchase`, …), one per confirmed indicator (`indicator_m1l`, …), `public_transport`, `private_transport_two_vehicles_two_drivers`, `related_documents`, `special_characters` (`"Peñaloza & Hijos <S.A.C.>"`, `"Av. José Gálvez 'B'"`), `optional_sections_omitted`.
- [ ] **Step 2: Failing test** — `golden_files_match`: for every `*.json` in the folder, `prepare` + `render` equals the sibling `.xml` byte-for-byte; on mismatch write `<scenario>.actual.xml` and fail. `golden_files_are_xsd_valid`: every golden passes `assert_xsd_valid`.
- [ ] **Step 3: Run** → FAIL (no template).
- [ ] **Step 4: Write templates**; generate each golden once via `UPDATE_GOLDEN=1 cargo test --test sunat_xml`, then **review every golden by hand against SUNAT's spec** before committing.
- [ ] **Step 5: Run** `cargo test --test sunat_xml` → PASS (incl. XSD).
- [ ] **Step 6: Commit** — `git commit -m "feat(sunat): GRE remitente template with golden files"`

---

### Task 7: XML signing

**Files:**
- Create: `src/sunat/signing/{mod.rs,certificate.rs,c14n.rs}`, `tests/fixtures/certs/{test.pfx,expired.pfx}`
- Test: `tests/sunat_signing.rs`

**Interfaces:**
- Produces:

```rust
pub struct Certificate { /* RsaPrivateKey + leaf cert DER */ }
impl Certificate {
    pub fn from_pkcs12(der: &[u8], password: &str) -> Result<Self, SigningError>;
    pub fn not_after(&self) -> chrono::DateTime<chrono::Utc>;
}
pub struct SignedXml { pub xml: String, pub digest_value: String }
pub fn sign(xml: &str, certificate: &Certificate) -> Result<SignedXml, SigningError>;
pub(crate) fn canonicalize(xml: &str) -> Result<String, SigningError>; // inclusive C14N 1.0, no comments
#[derive(Debug, thiserror::Error)] pub enum SigningError {
  #[error("The certificate password is wrong.")] InvalidPassword,
  #[error("The certificate has no RSA private key.")] MissingKey,
  #[error("The certificate expired on {0}.")] Expired(String),
  #[error("The XML has no empty ext:ExtensionContent to hold the signature.")] NoSignatureSlot,
  #[error("Invalid XML: {0}")] InvalidXml(String) }
```

Profile (copy from xhandler `xhandler/src/xsigner/mod.rs`): enveloped signature in the first empty `ext:ExtensionContent`; `CanonicalizationMethod` `http://www.w3.org/2001/10/xml-exc-c14n#`; `SignatureMethod` `http://www.w3.org/2001/04/xmldsig-more#rsa-sha256`; `Reference URI=""` with enveloped transform; `DigestMethod` `http://www.w3.org/2001/04/xmlenc#sha256`; `KeyInfo/X509Data/X509Certificate`. Signature `Id`: `"SignatureSP"`. `sign` rejects an expired certificate (`Expired`).

- [ ] **Step 1: Generate test certificates** with `openssl req -x509 -newkey rsa:2048 -days 3650 …` → `openssl pkcs12 -export -passout pass:test` (`test.pfx`), and one with `-days 1` back-dated via `faketime` or `openssl ca -startdate/-enddate` in the past (`expired.pfx`). Commit the commands in `tests/fixtures/certs/README.md`.
- [ ] **Step 2: Failing tests**

```rust
#[laravel::test] fn signed_golden_verifies_independently()  // sign private_sale golden → verify with bergshamra (dev-dep); fallback xmlsec1 CLI
#[laravel::test] fn signature_verifies_with_non_ascii_text() // special_characters golden
#[laravel::test] fn tampered_document_fails_verification()   // change one item description after signing → verify Err
#[laravel::test] fn c14n_matches_w3c_examples()              // W3C xml-c14n §3.1–3.3 inputs/outputs as fixtures
#[laravel::test] fn wrong_password_is_reported()             // → SigningError::InvalidPassword
#[laravel::test] fn expired_certificate_is_rejected()        // → SigningError::Expired(_)
#[laravel::test] fn missing_slot_is_reported()               // XML without ext:ExtensionContent → NoSignatureSlot
#[laravel::test] fn digest_value_is_returned()               // SignedXml.digest_value == text of ds:DigestValue
```

- [ ] **Step 3: Run** `cargo test --test sunat_signing` → FAIL.
- [ ] **Step 4: Implement** (c14n on quick-xml events; key via `p12-keystore`, cert via `x509-cert`, RSA PKCS#1 v1.5 + SHA-256 via `rsa`/`sha2`).
- [ ] **Step 5: Run** → PASS.
- [ ] **Step 6: Commit** — `git commit -m "feat(sunat): XMLDSig signer with independent verification"`

---

### Task 8: Packaging

**Files:** Create `src/sunat/packaging.rs`; Test `tests/sunat_packaging.rs`

**Interfaces:**
```rust
pub fn file_name(ruc: &str, type_code: &str, series: &str, number: u32) -> String; // "20123456789-09-T001-123"
pub struct Package { pub zip_name: String /* <file_name>.zip */, pub zip_base64: String, pub hash_sha256: String /* lowercase hex of zip bytes */ }
pub fn package(file_name: &str, xml: &[u8]) -> Result<Package, PackagingError>;   // one entry "<file_name>.xml", deflate
```

- [ ] **Step 1: Failing tests** — `file_name_format`, `zip_has_single_entry_with_xml_name`, `hash_is_sha256_of_zip_bytes`, `roundtrip_content_is_identical`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement** (`zip`, `sha2`, `base64` STANDARD). **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** — `git commit -m "feat(sunat): zip packaging"`

---

### Task 9: CDR parsing

**Files:** Create `src/sunat/cdr.rs`, `tests/fixtures/cdr/{accepted,accepted_with_notes,rejected}.xml`; Test `tests/sunat_cdr.rs`

**Interfaces:**
```rust
pub struct Cdr { pub response_code: String, pub description: String, pub notes: Vec<String>, pub reference_id: String, pub xml: String }
pub fn parse_cdr_xml(xml: &str) -> Result<Cdr, CdrError>;
pub fn parse_cdr_zip(zip: &[u8]) -> Result<Cdr, CdrError>; // first *.xml entry
```
Fields: `cac:DocumentResponse/cac:Response/cbc:ResponseCode`, `.../cbc:Description`, `.../cbc:ReferenceID`, top-level `cbc:Note` list. Fixtures modeled on xhandler's CDR test resources (`ApplicationResponse`).

- [ ] **Step 1: Failing tests** — `parses_accepted`, `parses_notes`, `parses_rejected_code`, `zip_with_cdr_parses`, `not_an_application_response_errors`.
- [ ] **Step 2–4:** Run FAIL → implement with quick-xml → Run PASS.
- [ ] **Step 5: Commit** — `git commit -m "feat(sunat): CDR parser"`

---

### Task 10: GRE REST client

**Files:** Create `src/sunat/gre_api/{mod.rs,models.rs}`; Test `tests/sunat_gre_api.rs`

**Interfaces:**
```rust
pub struct GreEndpoints { pub security_url: String, pub gre_url: String }
pub struct GreCredentials { pub ruc: String, pub sol_user: String, pub sol_password: String, pub client_id: String, pub client_secret: String }
pub struct Token { pub access_token: String, pub expires_in_seconds: u64 }
pub enum TicketStatus { InProcess, Accepted { cdr_zip: Vec<u8> }, Rejected { cdr_zip: Option<Vec<u8>>, code: String, message: String } }
#[derive(Debug, thiserror::Error)] pub enum GreApiError {
  #[error("SUNAT rejected the credentials: {0}")] Unauthorized(String),   // 401/400 on token, 401 elsewhere
  #[error("SUNAT refused the request: {code} {message}")] Refused { code: String, message: String },
  #[error("SUNAT is unavailable: {0}")] Transient(String),                 // 5xx, connection, timeout, non-JSON body
}
pub struct GreClient { pub endpoints: GreEndpoints, pub credentials: GreCredentials }
impl GreClient {
  pub async fn token(&self) -> Result<Token, GreApiError>;
  pub async fn send(&self, token: &str, package: &Package) -> Result<String /* numTicket */, GreApiError>;
  pub async fn ticket_status(&self, token: &str, ticket: &str) -> Result<TicketStatus, GreApiError>;
}
```
Wire format (xhandler `xsender/rest.rs`): token `POST {security}/v1/clientessol/{client_id}/oauth2/token/` form `grant_type=password, scope=https://api-cpe.sunat.gob.pe, client_id, client_secret, username={ruc}{sol_user}, password`; send `POST {gre}/comprobantes/{zip_name without .zip}` JSON `{"archivo":{"nomArchivo":zip_name,"arcGreZip":zip_base64,"hashZip":hash}}` → `numTicket`; status `GET {gre}/comprobantes/envios/{ticket}` → `codRespuesta` `"98"` InProcess, `"0"` Accepted (`arcCdr` base64), `"99"` Rejected (`error.numError`, `error.desError`, optional `arcCdr`). Path segments percent-encoded. Timeout 30 s; no client-level retries (the workflow retries).

- [ ] **Step 1: Failing tests** with `client::fake()` — `token_request_shape` (asserts URL, form fields, username concatenation), `token_401_is_unauthorized`, `send_returns_ticket`, `send_body_shape` (nomArchivo/arcGreZip/hashZip), `ticket_98_in_process`, `ticket_0_accepted_with_cdr`, `ticket_99_rejected_with_error`, `html_or_empty_body_is_transient`, `server_500_is_transient`, `connection_failure_is_transient`.
- [ ] **Step 2–4:** Run FAIL → implement with `laravel::http::client` → Run PASS.
- [ ] **Step 5: Commit** — `git commit -m "feat(sunat): GRE REST client"`

---

### Task 11: Persistence and the issue service

**Files:**
- Create: `src/config/sunat.rs`, both migrations, `src/models/despatch_advice.rs`, `src/services/despatch_advices.rs`
- Modify: `src/app.rs` (register migrations/config), `src/lib.rs`, `src/config/mod.rs`
- Test: `tests/despatch_advices_api.rs` (service-level tests first)

**Interfaces:**
- Consumes: Tasks 3–8.
- Produces:

```rust
// config/sunat.rs — #[derive(Clone, Section)]
pub struct Sunat { ruc, company_name, sol_user, sol_password, client_id, client_secret,
                   certificate_path, certificate_password, security_url, gre_url }  // env names per spec §10
pub struct Api { key }                                                              // API_KEY
// model
pub enum DespatchAdviceStatus { Signed, Sent, Accepted, AcceptedWithNotes, Rejected, Failed } // stored snake_case
pub struct DespatchAdvice { id: i64, r#type: String, type_code: String, series: String, number: i32,
    issue_date: NaiveDate, input: serde_json::Value, input_hash: String, status: DespatchAdviceStatus,
    signed_xml_path: String, digest_value: String, sunat_ticket: Option<String>,
    sunat_response_code: Option<String>, sunat_description: Option<String>,
    sunat_notes: serde_json::Value /* [] */, cdr_path: Option<String>, error: Option<String>, timestamps }
// unique index (type_code, series, number)
// services/despatch_advices.rs
pub enum IssueError { Validation(ValidationErrors), UnsupportedType(String), Conflict, Signing(SigningError), Internal(laravel::Error) }
pub enum IssueOutcome { Created(DespatchAdvice), Existing(DespatchAdvice) }
pub fn build_signed(input: &serde_json::Value) -> Result<(PreparedDocument, SignedXml), IssueError>; // no DB, no network
pub async fn issue(input: serde_json::Value) -> Result<IssueOutcome, IssueError>; // build_signed → store file → insert; does NOT start the workflow
```
`input_hash` = SHA-256 of canonical JSON (`serde_json` with sorted keys). Existing row with same hash → `Existing`; different hash → `Conflict`. Insert races resolved by catching the unique-violation and re-reading. File path: `despatch-advices/{file_name}.xml` on the `local` disk.

- [ ] **Step 1: Failing tests** — `issue_creates_signed_record`, `same_input_returns_existing`, `different_input_same_number_conflicts`, `concurrent_duplicates_create_one_record` (two `tokio::join!` calls → one `Created`, one `Existing`), `unsupported_type`, `build_signed_has_no_side_effects` (no rows, no files).
- [ ] **Step 2–4:** Run FAIL → implement → Run PASS (`cargo test --test despatch_advices_api`).
- [ ] **Step 5: Commit** — `git commit -m "feat: despatch advice persistence and issue service"`

---

### Task 12: HTTP API

**Files:** Create `src/http/middleware/api_key.rs`, `src/http/handlers/despatch_advices.rs`; Modify `src/routes/api.rs`, `src/http/handlers/mod.rs`; Test `tests/despatch_advices_api.rs` (HTTP part)

**Interfaces:**
- Consumes: Task 11 service; Task 13's `start_issue_workflow(id: i64)` (stub it in this task as a no-op `pub async fn start_issue_workflow(id: i64) -> laravel::Result<()>` in `src/workflows/issue_despatch_advice.rs`; Task 13 fills it).
- Produces routes (spec §9): `POST /api/despatch-advices` (202 Created + start workflow / 200 Existing / 409 / 422), `GET /api/despatch-advices/{id}`, `GET …/{id}/xml` (`application/xml`), `GET …/{id}/cdr` (404 until present), `POST …/{id}/retry` (202 only when `failed`, else 409).

Response body for POST/GET: `{ "id", "type", "series", "number", "status", "sunat": { "ticket", "response_code", "description", "notes" }, "error" }`. 422 body: `{ "message": "The given data was invalid.", "errors": ValidationErrors }`. Auth: `Authorization: Bearer <API_KEY>`, constant-time compare; 401 `{ "message": "Unauthenticated." }`.

- [ ] **Step 1: Failing tests** — `requires_api_key` (401 for missing/wrong), `validation_errors_are_422_with_paths`, `store_returns_202`, `repeat_returns_200_same_id`, `conflict_returns_409`, `carrier_type_is_422_not_supported`, `show_returns_status`, `xml_download`, `cdr_404_until_available`, `retry_only_when_failed`.
- [ ] **Step 2–4:** Run FAIL → implement → Run PASS.
- [ ] **Step 5: Commit** — `git commit -m "feat: despatch advice HTTP API"`

---

### Task 13: Durable send workflow

**Files:** Create/fill `src/workflows/issue_despatch_advice.rs`, `src/services/sunat_token.rs`; Modify `src/app.rs`; Test `tests/issue_workflow.rs`

**Interfaces:**
- Consumes: Tasks 8–12.
- Produces: `IssueDespatchAdvice { despatch_advice_id: i64 }` (`#[workflow]`), `pub async fn start_issue_workflow(id: i64) -> laravel::Result<()>`, `pub async fn sunat_token(force_refresh: bool) -> Result<String, GreApiError>` (cache key `sunat:gre:token`, TTL `expires_in_seconds - 60`).

Behaviour (decided values):
- If the record has no `sunat_ticket`: step `"send"` → package signed XML, `send` → save ticket, status `sent`.
- If it already has a ticket (retry case): **never resend**; go straight to polling.
- Polling: `run.sleep(10.seconds())` then step `"check ticket {n}"`, n = 1..=30. `InProcess` → continue; `Accepted` → store CDR file (`despatch-advices/{file_name}-cdr.xml`), parse, status `accepted` or `accepted_with_notes` (notes non-empty), save code/description/notes; `Rejected` → store CDR if any, status `rejected`, save code/message.
- `Unauthorized` on send/ticket → refresh token once (`sunat_token(true)`) and repeat that call once; second `Unauthorized` → `failed`.
- `Transient` → step retries: 3 tries, exponential backoff from 5 s. Exhausted → status `failed`, `error` = message.
- 30 checks still `InProcess` → `failed` with `"SUNAT is still processing ticket {t}; retry later."`.
- `POST …/retry` → status back to `sent` (or `signed` if no ticket) and `start_issue_workflow` again (unique per record).

- [ ] **Step 1: Failing tests** (faked HTTP, `run` executed in-test per notes) — `accepted_path`, `in_process_then_accepted`, `accepted_with_notes`, `rejected_path_stores_cdr`, `expired_token_is_refreshed_during_polling`, `server_errors_end_in_failed_not_rejected`, `max_checks_ends_in_failed`, `retry_with_ticket_does_not_resend` (assert no POST to `/comprobantes/` on retry), `token_is_cached_between_calls`.
- [ ] **Step 2–4:** Run FAIL → implement → Run PASS.
- [ ] **Step 5: Full suite** `cargo test` → all PASS.
- [ ] **Step 6: Commit** — `git commit -m "feat: durable SUNAT send and ticket polling workflow"`

---

### Task 14: Preview command, offline gate and runbook

**Files:** Create `src/console/preview_despatch_advice.rs`, `docs/runbook-live-send.md`; Modify `src/console/mod.rs`; Test `tests/preview_command.rs`

**Interfaces:**
- Consumes: `build_signed` (Task 11), `assert_xsd_valid` logic (reuse as `pub fn xsd_errors(xml: &str) -> Vec<String>` in the command via `xmllint`).
- Produces: `laravel despatch-advice:preview <path.json> [--out <dir>]` → on success writes `<out>/<file_name>.xml` (signed) and prints `OK <file_name>.xml — signature verified, XSD valid`; on failure prints each validation/XSD error and exits non-zero. Never touches the DB or network.

- [ ] **Step 1: Failing tests** — `preview_writes_signed_xml`, `preview_reports_validation_errors_and_exits_non_zero`, `preview_reports_bad_certificate`, `preview_has_no_side_effects`.
- [ ] **Step 2–4:** Run FAIL → implement → Run PASS.
- [ ] **Step 5: Write `docs/runbook-live-send.md`** (owner-facing, in English per Global Constraints): prerequisites (spec §12), `.env` fill-in table, `laravel despatch-advice:preview real.json --out storage/app/private/preview`, validate that file with SUNAT SFS (install steps + expected "sin errores"), start `laravel dev`, `curl` POST with the real JSON, poll `GET` until terminal status, what to do on `rejected` (do not resend same number; fix and use next number) and `failed` (`POST …/retry`), then record CDR code/description + date in `docs/live-send-result.md`.
- [ ] **Step 6: Offline gate run** — `cargo test` all PASS; preview on every golden scenario succeeds.
- [ ] **Step 7: Commit** — `git commit -m "feat: preview command and live-send runbook"`
