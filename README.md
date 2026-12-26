# SUNAT GRE API in Laravel for Rust

An API that issues Peruvian electronic despatch advices (*Guía de Remisión
Electrónica*, GRE) through SUNAT's REST API, for a single company. It is built with
[Laravel for Rust](https://laravel.com/rust/docs).

> **Experimental.** No document issued with it has been sent to SUNAT yet, and SUNAT
> has no test environment for GRE. Laravel for Rust itself is at 0.5; this project
> will be called stable when the framework reaches 1.0.

## What it does

You send a JSON request. The API:

1. validates it against SUNAT's published rules that can be checked offline;
2. builds the UBL 2.1 XML and signs it with your certificate;
3. sends it to SUNAT and follows the ticket, surviving restarts and outages;
4. stores SUNAT's answer (the CDR) and reports a clear status.

| | |
|---|---|
| Supported | GRE Remitente (type 09), all its transfer reasons and indicators |
| Not yet | GRE Transportista (31) and other documents |
| Out of scope | Printed copy (PDF, QR), several companies, assigning numbers: the series and number come in your request |

## Try it without SUNAT

You need [Rust](https://rustup.rs), the Laravel for Rust CLI, Docker and `xmllint`
(included in macOS; `libxml2-utils` on Debian and Ubuntu).

```sh
docker run -d --name gre-postgres -p 5432:5432 \
  -e POSTGRES_USER=gre -e POSTGRES_PASSWORD=gre -e POSTGRES_DB=gre postgres:17
cargo test
```

The tests use their own configuration, test certificates and a faked SUNAT.

To run the application, copy `.env.example` to `.env` and fill in `API_KEY` and the
`SUNAT_*` variables. It does not start while one is missing. Then check a request
without storing or sending anything:

```sh
laravel despatch-advice:preview request.json --out preview
```

To send a real document, follow [the live send runbook](docs/runbook-live-send.md).

## API

Every endpoint needs `Authorization: Bearer <API_KEY>`.

| Endpoint | Result |
|---|---|
| `POST /api/despatch-advices` | `202` new document, `200` same request repeated, `409` number used by another request, `422` invalid data |
| `GET /api/despatch-advices/{id}` | Status and SUNAT's answer |
| `GET /api/despatch-advices/{id}/xml` | Signed XML |
| `GET /api/despatch-advices/{id}/cdr` | CDR, once SUNAT has answered |
| `POST /api/despatch-advices/{id}/retry` | Restarts a `failed` document |

[`tests/fixtures/despatch_advice/`](tests/fixtures/despatch_advice) has a request for
every supported case; start with `private_sale.json`.

A document goes from `signed` to `sent`, and ends in one of these:

| Status | Meaning |
|---|---|
| `accepted` | Accepted |
| `accepted_with_notes` | Accepted, with observations |
| `rejected` | SUNAT refused the document. Its number cannot be used again |
| `failed` | A technical problem. SUNAT did not refuse it, and it can be retried |

## How it is organized

| Path | Contents |
|---|---|
| `src/sunat/` | Documents and rules, XML, signature, ZIP, CDR and SUNAT client |
| `resources/xml/` | XML templates (MiniJinja) |
| `src/services/`, `src/workflows/` | Issuing, sending and polling |
| `src/http/`, `src/console/` | API and preview command |
| `docs/sunat/` | SUNAT's rules and catalogs, mapped to fields and tests |
| `docs/sunat/gre-changes-2026.md` | SUNAT's 2026 changes and a checklist to review any GRE system |
| `docs/invoicing-handoff.md` | What we learned, for building an electronic invoicing system |

The signature is checked in the tests with an independent implementation, and every
sample document validates against the UBL 2.1 schema.

## Credits and license

[xhandler-rust](https://github.com/project-openubl/xhandler-rust) and
[cpeforge](https://github.com/alvarez25leo/cpeforge) were valuable references.

MIT. See [LICENSE](LICENSE). The application skeleton comes from Laravel for Rust, also
MIT ([LICENSE.md](LICENSE.md)). This project is not affiliated with SUNAT or Laravel.
