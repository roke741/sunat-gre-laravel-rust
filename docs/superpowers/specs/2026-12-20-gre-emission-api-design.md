# GRE Emission API — Design

Date: 2026-12-20
Status: draft, pending approval (owner answers applied)

## 1. Intent

An **experimental demo** backend, written in **Laravel Rust**, that issues Peruvian
electronic despatch advices (*Guía de Remisión Electrónica*, GRE) to SUNAT for a
single company.

Why: to find out whether Laravel Rust, in its current beta, can carry a real tax
document flow end to end. The owner already has a multi-company GRE system in
Laravel PHP; this project does not replace it.

**Success = one GRE Remitente (type 09) accepted by SUNAT** (CDR response code `0`).
When Laravel Rust reaches 1.0, the project can be upgraded and labeled stable.

## 2. Goals

1. JSON REST API only (no frontend), single company, configured from `.env`.
2. Issue **GRE Remitente (09)** as UBL 2.1 `DespatchAdvice`, covering **every
   transfer reason SUNAT allows for the sender GRE (catalog 20) and its special
   indicators** (e.g. M1/L-category vehicles, scheduled transshipment, empty
   vehicle/packaging return, DAM/DS references for import/export, own-site
   establishment codes), in both transport modes (public `01`, private `02`).
   The exact list comes from SUNAT's current catalog and GRE validation rules.
3. **Must be accepted on the first live attempt.** Every rule SUNAT publishes for
   the GRE that can be checked offline is enforced before signing (422), and the
   generated XML passes the UBL XSD and SUNAT's SFS validator before going live.
4. Everything built in-house:
   - XML generation with **templates** (MiniJinja, XML escaping).
   - XML digital signature (XMLDSig) from a PKCS#12 (`.pfx`) certificate.
   - ZIP packaging and SHA-256 hash.
   - SUNAT GRE REST client: OAuth2 token, send, ticket status.
   - CDR (SUNAT response) parsing.
5. Asynchronous send/poll flow with a **durable workflow**, so a restart never
   loses a document.
6. **Tests for every part**, runnable offline.
7. **Extensible by design**: adding GRE Transportista (31) or any other SUNAT
   document later means adding a document type + templates, not restructuring.

## 3. Non-goals (for now)

- PDF / printed representation, QR code.
- Frontend, user accounts, login.
- Multi-company / tenants.
- Master data (recipients, products, vehicles, drivers): the caller sends the
  complete document in the request.
- Numbering: **the caller owns series and number** and sends them in the request
  (its own system keeps the correlative). This app only rejects duplicates.
- GRE Transportista (31) and other document types (designed for, not built).
- Reversal / cancellation ("baja") of an issued GRE.
- Webhooks / callbacks.
- Production deployment.

## 4. Anti-goals (failure even if it "works")

- Depending on `xhandler-rust` or `cpeforge` crates. They are **reading references
  only**; if any code is adapted, keep their license attribution (Apache-2.0 / MIT).
- Spanish identifiers in code, routes, tables, JSON fields or messages. Everything
  is **English**. Exception: values SUNAT defines (catalog codes, UBL element
  names, `listName` attributes and similar literals required in the XML).
- Sending anything to SUNAT production before the whole flow is green offline.
- Secrets (certificate, passwords, client secret) committed to the repo.
- A design where adding the carrier GRE requires rewriting the sender GRE.

## 5. Constraints

| Item | Value |
|---|---|
| Framework | `laravel-rust` pinned to **`=0.4.0`** (beta, breaking changes between minors) |
| Rust | 1.99+ (installed: 1.99.1) |
| CLI | New Laravel CLI (`curl -fsSL https://laravel.com/install.sh \| sh`). The `laravel` currently on PATH is the PHP Composer installer 5.32 → fix PATH order |
| Project creation | `laravel new <app> --rust` (starter kit includes Inertia/React; frontend is unused and may be stripped) |
| Database | **PostgreSQL** (framework default; its test suite requires it). Run via Docker locally |
| Queue | Database driver (workflows need a delayed-job connection: database/redis/sqs) |
| SUNAT sandbox | **None exists for the GRE REST API.** The only live test is production, done once, as the final step |
| Docs | `laravel.com/rust/docs`; the crate also ships docs (`docs/upgrade.md` etc.) — read them from the installed crate when the web page is truncated |

## 6. Approaches considered

### XML generation (decided: A)

| | Approach | Trade-off |
|---|---|---|
| **A ✅** | **MiniJinja templates** (`.xml` files with Jinja syntax, Blade-like) rendered with a dedicated environment using **XML escaping** | Reads like SUNAT's sample XML, easy to diff against the spec. Errors surface at runtime → covered by golden-file tests |
| B | `quick-xml` writer in Rust code | Compiler-checked, but verbose and hard to compare visually with SUNAT samples |
| C | serde structs serialized to XML | Fully typed, but UBL namespaces/attributes make it awkward |

Chosen by the owner: **A**. Reference: `xhandler-rust` uses the same idea with Tera
(`xhandler/resources/templates/xbuilder/renderer/despatch_advice.xml`).
Laravel Rust's own views use MiniJinja with **HTML** auto-escaping, so the XML
renderer must be a separate MiniJinja environment with XML escaping, not the
framework's view system.

### Signing (decided: own implementation)

Write our own signer (C14N + RSA + SHA-256 + PKCS#12 loading) using small crates
(`quick-xml`, `rsa`, `sha2`, `p12-keystore`, `x509-cert`, `base64`), modeled on
`xhandler-rust`'s `xhandler/src/xsigner/` (≈860 lines incl. tests), whose profile
SUNAT accepts: enveloped signature, `Reference URI=""`, RSA-SHA256, SHA-256 digest,
signature placed in the first empty `ext:ExtensionContent`. Exact algorithm URIs
and canonicalization behavior: copy xhandler's profile, verified by tests (§10).

## 7. Architecture

Two layers:

1. **`sunat` module — framework-independent.** Pure Rust, no `laravel::` imports
   except where unavoidable. Everything SUNAT-specific lives here, so it is
   unit-testable and portable.
2. **Application layer — Laravel Rust.** HTTP handlers, models, migrations,
   workflow, config. Thin glue over `sunat`.

```
src/
├── sunat/
│   ├── mod.rs
│   ├── documents/
│   │   ├── mod.rs              # DocumentType trait + registry
│   │   └── despatch_advice/
│   │       ├── mod.rs          # DespatchAdvice data (sender & carrier share UBL)
│   │       └── sender.rs       # GRE Remitente (09): rules, template, defaults
│   │                           # (carrier.rs — GRE Transportista (31) — later)
│   ├── xml/                    # MiniJinja env with XML escaping, render()
│   ├── signing/                # Pkcs12 certificate, c14n, Signer
│   ├── packaging/              # file name, zip, sha256, base64
│   ├── gre_api/                # OAuth2 token (cached), send, ticket status
│   └── cdr/                    # parse CDR zip → response code, description, notes
├── http/handlers/despatch_advices.rs
├── models/despatch_advice.rs
├── workflows/issue_despatch_advice.rs
└── config/sunat.rs             # #[derive(Section)] from .env
resources/xml/
├── despatch_advice/
│   ├── sender.xml              # GRE Remitente
│   └── (carrier.xml later)
└── shared/                     # UBL extensions, parties, addresses… includes
```

### Extensibility rule

A **document type** is one implementation of a `DocumentType` trait (name final
to the builder) that provides: SUNAT type code (`"09"`), template path, input
validation, the data passed to the template, and the series prefix. The rest of
the pipeline (render → sign → package → send → poll → parse CDR) is shared and
knows nothing about a specific type. Adding GRE Transportista = new type +
`carrier.xml` + tests.

## 8. Flow

```
POST /api/despatch-advices
  → validate input incl. SUNAT offline rules (422 on error)
  → series+number already exists? same input → 200 with the existing document;
    different input → 409
  → render XML → sign → store signed XML → insert record (status=signed)
  → start workflow → respond 202 { id, series, number, status }

Workflow IssueDespatchAdvice (durable, one run per document):
  step "send"        → token (cached) → POST zip → ticket       → status=sent
  loop:
    sleep N seconds
    step "check ticket #i" → codRespuesta:
        98 → in process, continue (up to a max number of checks)
        0  → store CDR, parse → status=accepted (or accepted_with_notes if CDR has notes)
        99 → store CDR/error  → status=rejected
  network/5xx errors → step retries with backoff; exhausted → status=failed
```

Signing happens synchronously in the request so the stored XML is immutable once
accepted by the API, and template/validation errors return immediately.
The unique (type_code, series, number) constraint settles concurrent duplicates.

### Statuses

`signed` → `sent` → `accepted` | `accepted_with_notes` | `rejected` | `failed`

`failed` = technical failure (network, SUNAT down, retries exhausted). It can be
retried; `rejected` cannot (SUNAT refused the document).

## 9. API

All routes under `/api`, JSON, authenticated with a static API key
(`Authorization: Bearer <API_KEY>` from `.env`).

| Method | Route | Result |
|---|---|---|
| POST | `/api/despatch-advices` | 202, document id + series/number + status. Same series+number with identical input → 200 with the existing document (safe retry); with different input → 409 |
| GET | `/api/despatch-advices/{id}` | Status, SUNAT ticket, response code, description, notes |
| GET | `/api/despatch-advices/{id}/xml` | Signed XML |
| GET | `/api/despatch-advices/{id}/cdr` | CDR XML (when available) |
| POST | `/api/despatch-advices/{id}/retry` | Restart the send flow, only when `failed` |

Request body (sketch; final fields are the builder's, derived from SUNAT's GRE
spec and validation rules):

```json
{
  "type": "sender",
  "series": "T001",
  "number": 123,
  "issue_date": "2026-12-20",
  "note": "optional",
  "recipient": { "document_type": "6", "document_number": "20123456789", "name": "ACME SAC" },
  "transfer": {
    "reason_code": "01",
    "transport_mode": "02",
    "start_date": "2026-12-21",
    "gross_weight": "12.500",
    "weight_unit": "KGM"
  },
  "origin":      { "ubigeo": "150101", "address": "..." },
  "destination": { "ubigeo": "150131", "address": "..." },
  "carrier":  { "document_number": "20...", "name": "...", "mtc_registration": "..." },
  "vehicles": [{ "plate": "ABC123" }],
  "drivers":  [{ "document_type": "1", "document_number": "...", "first_name": "...", "last_name": "...", "license": "..." }],
  "items":    [{ "code": "SKU-1", "description": "...", "quantity": "2", "unit_code": "NIU" }],
  "related_documents": [{ "type_code": "01", "number": "F001-123" }]
}
```

`type` accepts only `"sender"` for now; `"carrier"` returns 422 "not supported yet".
`carrier` is required for public transport, `vehicles`/`drivers` for private.
`series` must match SUNAT's format for the sender GRE (`T` + 3 alphanumerics);
`number` is 1–99999999.

## 10. Data

- `despatch_advices`: id, type, type_code, series, number, issue_date, input
  (JSON, as validated), input_hash, status, signed_xml_path, digest_value, sunat_ticket, sunat_response_code,
  sunat_description, sunat_notes (JSON), cdr_path, error, timestamps.
  Unique (type_code, series, number).
- Workflow tables: `laravel::workflow::tables!()`.
- Files on the private `local` disk: `despatch-advices/{RUC}-{type}-{series}-{number}.xml` and `…-cdr.xml`.

### Configuration (`.env`)

`SUNAT_RUC`, `SUNAT_COMPANY_NAME`, `SUNAT_SOL_USER`, `SUNAT_SOL_PASSWORD`,
`SUNAT_CLIENT_ID`, `SUNAT_CLIENT_SECRET`, `SUNAT_CERTIFICATE_PATH`,
`SUNAT_CERTIFICATE_PASSWORD`, `SUNAT_SECURITY_URL`
(`https://api-seguridad.sunat.gob.pe`), `SUNAT_GRE_URL`
(`https://api-cpe.sunat.gob.pe/v1/contribuyente/gem`), `API_KEY`,
plus the issuer's fixed data the XML needs (builder decides which). Certificate file lives outside the repo.

### SUNAT GRE REST API (reference: xhandler `xsender/rest.rs`)

- Token: `POST {security}/v1/clientessol/{client_id}/oauth2/token/`, form
  `grant_type=password`, `scope`, `client_id`, `client_secret`, `username`
  (RUC + SOL user), `password`.
- Send: `POST {gre}/comprobantes/{file_name}` with bearer token; body includes the
  zip in base64 and its SHA-256 hash → `numTicket`.
- Status: `GET {gre}/comprobantes/envios/{ticket}` → `codRespuesta`, `arcCdr`,
  `error.numError/desError`.

## 11. Testing (every part, offline)

| Part | Tests |
|---|---|
| XML renderer | Golden files: **one per transfer reason and per special indicator**, in both transport modes, plus related docs and multiple items; escaping (`&`, `<`, `>`, quotes, `ñ`, accents); missing optional sections omitted. **Every golden file must validate against the UBL 2.1 `DespatchAdvice` XSD** (`xmllint`, XSDs vendored in `tests/fixtures`) |
| Validation | One test per offline-checkable SUNAT rule: valid input passes, each violation returns 422 with a clear English message |
| Signing | Test-only self-signed `.pfx` generated with `openssl` into `tests/fixtures`; sign then **verify with an independent implementation** (`bergshamra` as dev-dependency, or `xmlsec1` CLI); C14N unit tests with W3C examples; tampered document fails verification |
| Packaging | File name format, zip holds exactly one entry, hash matches |
| GRE API client | `client::fake()`: token OK/401, token cache/expiry, send OK/errors, ticket `98`/`0`/`99`, 5xx, connection failure |
| CDR parser | Fixture CDRs: accepted, accepted with notes, rejected |
| Workflow | Faked HTTP: accepted path, in-process-then-accepted, rejected, network failure → retries → failed, retry endpoint |
| API | 401 without key, 422 validation, 202 happy path, same series+number same input → 200, different input → 409, concurrent duplicates → one document, `carrier` type → 422 |

## 12. Milestones

1. **Setup**: new Laravel CLI, `laravel new --rust`, pin `=0.4.0`, PostgreSQL in
   Docker, git init, strip unused frontend if practical.
2. **`sunat::xml` + sender template** + golden tests.
3. **`sunat::signing`** + independent verification tests.
4. **`sunat::packaging`, `gre_api`, `cdr`** + faked-HTTP tests.
5. **Persistence, API, workflow** + HTTP/workflow tests.
6. **Offline gate (mandatory, all must pass before going live)**:
   - full flow green against faked SUNAT;
   - a console command (e.g. `despatch-advice:preview <file.json>`) that validates,
     renders and signs a request **without sending it**, run on the **real
     transfer data**;
   - that signed XML passes the UBL XSD **and SUNAT's SFS validator**;
   - signature verified by the independent implementation.
7. **Live**: the **owner** sends **one** real GRE Remitente to SUNAT production,
   following a step-by-step runbook (`docs/runbook-live-send.md`) written by the
   builder; credentials stay in the owner's `.env`, never in the repo or chat.
   Record the result (CDR) in the repo docs.

### Owner prerequisites (needed only for milestone 7)

- Company `.pfx` certificate + password.
- GRE API `client_id` / `client_secret` (SOL → Empresas → Credenciales de API SUNAT).
- Secondary SOL user with GRE profile.
- Data for one **real** transfer (it becomes a real tax document), including the
  series and number to use (must not collide with GREs already issued by other
  systems for the same RUC).
- SUNAT's SFS installed (Java) for the offline gate.

## 13. Left to the builder

- Exact JSON field names and the concrete validation rules, taken from SUNAT's
  current GRE spec, catalog 20 and published validation rules (xhandler's
  `despatch_advice.xml` template as a map of what the XML needs).
- `DocumentType` trait shape and registry.
- MiniJinja XML escaping implementation.
- Crate choices within the stated families; pin versions.
- Poll interval and max checks; retry/backoff numbers.
- How to treat SUNAT "already registered" answers if a send is retried after SUNAT
  received it.
- Table column types and indexes.
