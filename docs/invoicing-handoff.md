# Handoff: from the GRE API to an electronic invoicing system in Rust

For an AI or a developer who will build a Peruvian electronic invoicing system (*factura*, *boleta*, credit and debit notes) in Rust and has not seen this project. It says what we built, what can be reused, what is different for invoices, and what nobody has confirmed yet.

Written on 2026-12-25. SUNAT's rules change several times a year: check the dates before relying on them.

Every claim about SUNAT carries one of these marks:

| Mark | Meaning |
|---|---|
| **[official]** | Read in a SUNAT document, or in an unmodified copy of one |
| **[reference]** | Read in the code of another open source project |
| **[secondary]** | Blogs and vendors only. Find the official text before relying on it |

## 1. Where this project stands

- It is a backend API that issues the sender's despatch advice (GRE Remitente, type 09) for one company. Stack: Rust, Laravel for Rust 0.5.0, PostgreSQL, MiniJinja templates.
- The code is complete and its test suite passes (482 tests on 2026-12-22).
- **No document has been sent to SUNAT.** The signature, ZIP and client are checked against independent code, the UBL schema and a fake SUNAT. "SUNAT accepts it" is still unproven. The test CDRs are synthetic.
- It issues no invoices. Nothing in section 4 onwards is implemented here.

Read next: [`README.md`](../README.md), the [design](superpowers/specs/2026-12-20-gre-emission-api-design.md), [`laravel-rust-notes.md`](laravel-rust-notes.md) and [`sunat/`](sunat).

## 2. What to reuse

| Piece | File | For invoices |
|---|---|---|
| Signature (XMLDSig, RSA-SHA256, own C14N) | `src/sunat/signing/` | As is. It fills the first empty `ext:ExtensionContent` of any UBL document |
| Certificate from `.pfx`/`.p12` | `src/sunat/signing/certificate.rs` | As is. Reads modern and legacy (RC2/3DES) files |
| Template rendering | `src/sunat/xml/mod.rs` | As is. Write new templates in `resources/xml/` |
| ZIP and file name | `src/sunat/packaging.rs` | As is for 01, 03, 07 and 08. Summaries and voidings need another name (section 5) |
| CDR reader | `src/sunat/cdr.rs` | As is; test it with invoice CDRs |
| Error collection by JSON path | `src/sunat/documents/validation.rs`, `mod.rs` | As is |
| Decimal parsing | `src/sunat/documents/decimal.rs` | As is. Tax arithmetic is new work |
| `DocumentType` trait | `src/sunat/documents/mod.rs` | Good pattern. One implementation per document type |
| Issue service and send workflow | `src/services/`, `src/workflows/` | Copy the pattern, not the code: `sendBill` has no ticket |
| Unit codes (catalog 03), ubigeo | `resources/data/` | As is |
| SUNAT client | `src/sunat/gre_api/` | **Not reusable.** It is REST, and invoices use SOAP |
| Validation rules | `src/sunat/documents/despatch_advice/rules.rs` | Not reusable |

`src/sunat/` depends on the framework only in `gre_api/`, so the rest can be moved to a plain crate. The license is MIT.

## 3. Lessons that apply to invoices

**Signature and XML**

- Sign last and never touch the bytes afterwards: send, store and hand over the same file.
- An empty `ext:ExtensionContent` fails the UBL schema. Validate the signed document, not the unsigned one.
- Check our signature with someone else's code. We use `bergshamra` as a test-only dependency; a bug shared by our signer and our verifier would otherwise be invisible.
- Make the template engine fail on undefined and null values. Otherwise a forgotten `{% if %}` prints `none` inside a tax document.
- Reject characters that XML 1.0 cannot carry before rendering. Escaping does not fix them.
- Fix the timestamp inside the ZIP, so the same document always gives the same hash.
- Follow UBL's element order exactly. The schema test catches mistakes that SUNAT reports as an unhelpful 0306.

**Sending**

- Insert the database row under a unique index on `(type_code, series, number)` before writing the file or sending. Add the RUC to the index if there is more than one company.
- Make the request idempotent: store a hash of the canonical JSON. The same request returns the same record; the same number with other data is a 409.
- Look up that hash before validating. A client may repeat a request after the date limit has passed.
- Separate three outcomes: SUNAT refused the document, SUNAT did not process it, and we do not know. Only the first is `rejected`.
- A lost answer does not mean the document did not arrive. Never issue it again under a new number without asking SUNAT first (section 5).
- The CDR's code decides, not the status of the ticket or the HTTP code.
- Never let a late retry change a document that already has a final answer.
- SUNAT compares dates with Peruvian time. Use `America/Lima` explicitly.

**Laravel for Rust 0.5.0**

- It is not Laravel PHP. Read the docs bundled with the crate; do not guess an API.
- All input and output of a workflow goes inside a step. Store files in the step and return a small value.
- Outside a transaction it repeats a query once if the connection drops, writes included. The unique index is the protection.
- Production needs three processes: web, queue worker and scheduler.
- `APP_DEBUG=false` in production, or internal errors reach the client.
- The framework is pre-1.0. If the invoicing system is not an experiment, weigh a more established Rust framework.

**Testing**

- Keep one JSON and one expected XML file per scenario. See the 28 pairs in `tests/fixtures/despatch_advice/`.
- After a test passes, break the code on purpose and see that the test fails. This found several tests that proved nothing.
- `xmllint` is missing on GitHub's Ubuntu runners: install `libxml2-utils`.
- Use only made-up RUCs with a valid check digit, and never real data in a public repository.

## 4. Sources for invoices

| Source | What it gives |
|---|---|
| [reglas-validacion-sunat](https://github.com/thegreenter/reglas-validacion-sunat), tag `2026.11.06` | SUNAT's validation workbooks and the same rules as JSON. **Start here** |
| [Programmer's manual](http://contenido.app.sunat.gob.pe/insc/ComprobantesDePago+Electronicos/manual-programador-setiembre-2016.pdf) (SUNAT, September 2016) | SOAP methods, errors, signature. Old: it predates UBL 2.1, and its URLs have changed |
| [xhandler-rust](https://github.com/project-openubl/xhandler-rust) (Apache-2.0) | Invoices, notes, summaries, voidings and SOAP client, in Rust. Also holds the XSDs that summaries and voidings need |
| [greenter](https://github.com/thegreenter/greenter) (MIT) | The PHP reference. Good for endpoints and CDR handling |
| [cpeforge](https://github.com/alvarez25leo/cpeforge) (MIT) | Another Rust SDK |
| [UBL 2.1](https://docs.oasis-open.org/ubl/os-UBL-2.1/UBL-2.1.zip) | `Invoice`, `CreditNote` and `DebitNote` schemas |

The invoice workbook is `fuente/excel/Reglasdevalidacion-26.08.2026.xlsx` in that repository, published by SUNAT on 2026-08-26 (SHA-256 `cb5e871cfe3b81abea7faf25b156e5d35b21e8c4837979350919926612da73b6`). It is the latest we found. The GRE has a separate workbook, with its own codes and catalogs: do not mix them.

In the JSON, `datos/reglas/{factura,boleta,nota-credito,nota-debito,resumen-diario,comunicacion-baja,firma,general}.json` hold the rules, `datos/catalogos/` the catalogs and `datos/control-cambios.json` the change log. Use only rules whose `estado` is `vigente`. `tipo` is `ERR` (rejected or not processed) or `OBS` (accepted with a note). `severidadPorFecha` marks notes that become errors on a date.

`cpe.sunat.gob.pe` answers 403 to automated clients. Open it in a browser to look for a newer workbook.

**Use a library or build your own?** This project built its own because it was an experiment and the owner judged the existing libraries inactive. That should be weighed again: on 2026-12-25 GitHub showed changes in xhandler-rust and cpeforge within the previous week, and xhandler-rust already covers every document listed here.

## 5. How sending works

| | GRE (this project) | Invoices |
|---|---|---|
| Protocol | REST, OAuth token | SOAP 1.1, WS-Security `UsernameToken` |
| Credentials | `client_id`, `client_secret` and SOL user | SOL user only: `{RUC}{USER}` and password |
| Answer | Ticket, then poll | `sendBill` returns the CDR in the same call |
| Test environment | None | **Yes**, the beta service |

The table is **[official]** for invoices (2016 manual) and **[reference]** for the GRE.

**Endpoints [reference]**

| Use | URL |
|---|---|
| Beta | `https://e-beta.sunat.gob.pe/ol-ti-itcpfegem-beta/billService` |
| Production | `https://e-factura.sunat.gob.pe/ol-ti-itcpfegem/billService` |
| Look up a CDR (production) | `https://e-factura.sunat.gob.pe/ol-it-wsconscpegem/billConsultService` |

The beta and CDR lookup services returned their WSDL on 2026-12-25. We sent no document to any of them.

**Methods [official]**

| Method | For | Returns |
|---|---|---|
| `sendBill(fileName, contentFile)` | One invoice or note | CDR ZIP |
| `sendSummary(fileName, contentFile)` | Daily summary, voiding | Ticket |
| `getStatus(ticket)` | Follow a ticket | `0` processed, `98` in process, `99` processed with errors, plus the CDR |
| `getStatusCdr(ruc, type, series, number)` | In `billConsultService`. Only 01, 07 and 08 with an `F` series | Status and CDR |

- Namespace `http://service.sunat.gob.pe`. `contentFile` is the ZIP in base64.
- **Beta credentials [official]:** user `{RUC}MODDATOS`. The manual shows the password as both `MODDATOS` and `moddatos`; reference code uses lowercase. No registered certificate is needed. Beta checks only the XML structure, so it does not prove that production will accept a document.
- **File names [official]:** `{RUC}-{type}-{series}-{number}`. Summaries are `{RUC}-RC-{YYYYMMDD}-{n}` and voidings `{RUC}-RA-{YYYYMMDD}-{n}`. ZIP and XML share the name.
- **Encoding:** the manual asks for ISO-8859-1 when there are accents. Greenter and xhandler-rust send UTF-8, and so does this project. Test accents and `ñ` in beta.
- **HTTP 401 [reference]:** xhandler-rust treats a 401 page from SUNAT's proxy as rate limiting, not as a wrong password. Wait and retry.

**Codes [official]**

| Code | Meaning | What to do |
|---|---|---|
| CDR with 0 | Accepted | Store the CDR |
| 0100–1999 | Exception, as a SOAP fault. The document counts as not reported | Fix it and send again |
| 2000–3999 | Rejected, with a CDR | For invoices and their notes the number is used up: issue a new one. For summaries and voidings, correct and send again |
| 4000 and up | Accepted, with observations | Store the CDR and show the notes |

- The code may come in `faultcode` (`soap-env:Client.0111`) or in `faultstring` **[reference]**.
- 1033 means the number is already registered, and 1032 that it is voided or rejected. After a lost answer, call `getStatusCdr` to recover the CDR. That is better than what the GRE allows, where our workflow can only stop and ask a person.
- 0111 means the SOL user lacks the permission to send documents.
- The manual says a rejected **GRE** does not use up its number. This project's docs say the opposite. The manual describes the old SOAP service, so the REST one is unconfirmed; using a new number is the safe choice.

## 6. A simple invoice

Everything here is **[official]**, from the 2026-08-26 workbook. Codes are the errors SUNAT gives. It covers the common case, not all rules: the invoice sheet alone has about 490 `ERR` rules in force.

**Header**

- `UBLVersionID` 2.1 and `CustomizationID` 2.0.
- Series: invoices `F` plus three characters, receipts `B` plus three. Number of up to 8 digits. A note uses the letter of the document it changes.
- `InvoiceTypeCode` is 01 or 03. Its `listID` attribute holds the operation type (catalog 51); an ordinary domestic sale is `0101`.
- The issuer needs its establishment code in `AddressTypeCode`; `0000` is the main address (3030).
- An invoice's customer must have a RUC (type 6), except for exports and a few operation types (2800).
- `cac:PaymentTerms` with `cbc:ID` = `FormaPago` is required on invoices (3244): `Contado` or `Credito`. Credit to a customer with a RUC also needs the net amount pending and at least one instalment (`Cuota001`…) with amount and due date (3249, 3251, 3254, 3256). The instalments must add up to the pending amount (3319), and each is due after the issue date (3267).

**Taxes per line**

| Case | IGV type (catalog 07) | Tax code | Name | International code |
|---|---|---|---|---|
| Taxed sale | 10 | 1000 | IGV | VAT |
| Exempt (*exonerado*) | 20 | 9997 | EXO | VAT |
| Not subject (*inafecto*) | 30 | 9998 | INA | FRE |
| Free of charge | 11–16, 21, 31–37 | 9996 | GRA | FRE |
| Export | 40 | 9995 | EXP | FRE |

- Each line has exactly one `cac:TaxTotal`, and the document has exactly one (3026, 3024).
- `Price/PriceAmount` is the unit value **without** IGV. `PricingReference/…/PriceAmount` with type `01` is the unit price **with** IGV.
- All taxed lines must have the same rate (3462).
- Quantities and unit prices take up to 10 decimals; amounts take 2.

**Arithmetic.** SUNAT allows a difference of ±1 on each of these:

| Value | Must equal | Code |
|---|---|---|
| Line `LineExtensionAmount` | unit value × quantity − discounts + charges that affect the base | 3271 |
| Line IGV | base × rate | 3103 |
| Unit price with IGV | (line value + line taxes) ÷ quantity | 3270 |
| Total base for tax 1000 | sum of the taxed lines ± global discounts and charges | 3277 |
| Total IGV | total base × rate | 3291 |
| `LegalMonetaryTotal/LineExtensionAmount` | sum of the line values | 3278 |
| `TaxInclusiveAmount` | total value + taxes | 3279 |
| `PayableAmount` | `TaxInclusiveAmount` + charges − discounts − advances + rounding | 3280 |

Example: 2 units at 100.00 plus 18% IGV. Line value 200.00, IGV 36.00, unit price with IGV 118.00, payable 236.00.

Use `rust_decimal`, never `f64`. Choose one rounding rule, round in one place, and calculate totals from the rounded lines. The tolerance is there for rounding, not to hide a wrong formula. In receipts some of these checks are only observations, but they should be met too.

**IGV rate**

- The rate is 18%. The workbook also accepts 10.5% for small restaurants and hotels in SUNAT's register (3291, 4439).
- **[secondary]** That reduced rate is reported to rise to 15% on 2027-01-01. The workbook we have does not mention 15%. Keep the rate in configuration, with start dates.

## 7. Receipts, notes and voidings

- **Credit note (07):** needs a reason from catalog 09 (2128, 2172) and, except for reason 10, the document it changes (2524). Its total cannot exceed the original invoice's (3286).
- **Receipts (03):** they can go in the daily summary (`RC`) with their notes. In a summary the customer is required above 700 soles (2514). Vendors say receipts can also be sent one by one with `sendBill` **[secondary]**.
- **Voiding an invoice:** `RA`, sent with `sendSummary`, then a ticket. It is refused more than 7 days after the issue date (2957).
- **Voiding a receipt:** in the summary, with item status 3 (catalog 19). The 7-day limit applies too.
- `RC` and `RA` use **UBL 2.0** and SUNAT's own `sac:` elements, not UBL 2.1.

**Deadlines to send**

| Document | Limit | Source |
|---|---|---|
| Invoice and its notes | 3 calendar days | **[secondary]**. The workbook says "current maximum" and gives no number (2108) |
| Receipt note sent on its own | 5 days | **[official]** (1079) |
| Receipt in a daily summary | 7 days | **[secondary]** |

## 8. What changes on 2027-01-01

From the workbook's change log **[official]**. The base is R.S. 000048-2026/SUNAT; R.S. 000143-2026/SUNAT is reported to have moved it from August 2026 **[secondary]**. A new system should follow these rules from the start.

| Document | Change | Codes |
|---|---|---|
| Invoice, receipt, notes | An invalid SUNAT product code becomes an error | 3496 |
| Invoice, receipt, notes | New fields for joint venture contracts | 3497–3502 |
| Credit note | Changes only one document, for nearly every reason | 3261 |
| Credit note | No total may exceed the original's; now also an error for receipts | 3286, 3503 |
| Daily summary | The customer's name is checked as an error | 2022 |
| Daily summary | New field for the IGV rate | 2992, 3504 |
| Daily summary | Free operations are split into four codes (06 to 09 replace 05) and report their IGV | — |
| Voiding | Accepts types 25, 28 and 56 | 2308, 2310 |

**[secondary]** The 7 days to void an invoice are reported to count from its issue, no longer from the acceptance CDR.

## 9. Suggested order of work

Each step ends in something that can be checked.

1. Decide with the owner the open points in section 10.
2. Move the reusable modules of section 2, with their tests.
3. Write the SOAP client: envelope, faults, `sendBill`, `sendSummary`, `getStatus`, `getStatusCdr`. Test it with a fake server.
4. Issue one cash invoice with one taxed line and send it to **beta**. Do this early. It is the first real check of the signature and ZIP code, and would also raise confidence in the GRE.
5. Add tax cases, credit, discounts and foreign currency, each with a fixture and a beta run.
6. Credit and debit notes.
7. Receipts, daily summary and voidings.
8. Recovery after a lost answer, with `getStatusCdr`.
9. The first production invoice, sent by the owner.
10. Withholdings (*detracción*, *percepción*, *retención*), advances and exports, only if needed.

Save the real CDRs from beta, without private data, as fixtures. This project never had any.

## 10. Questions for the owner

- Does it replace the invoicing system in use, or run beside it? They cannot share a series.
- One company or several? It changes the database, the certificates and the credentials.
- Which documents come first, and which taxes does the company really use?
- Does the company send directly to SUNAT, or must it use an OSE? SUNAT refuses direct sending from companies obliged to use one (1078).
- Is it an experiment or for daily use? That decides the framework and whether to use a library.
- Who assigns the numbers: this system or the client? The GRE API receives them in the request.
- Who produces the printed copy with its QR? The GRE API does not. An invoice normally has to be given to the customer, so this is probably in scope.
- How long must XML and CDR files be kept, and where are the backups? Ask the accountant.

## 11. Rules for whoever continues

- The repository is public. No real RUC, certificate, SOL user, password or customer data in code, tests, commits or chat.
- Only the owner sends to production.
- Code, endpoints, tables and docs in English; reports to the owner in Spanish.
- One step at a time: do it, report, wait for the go-ahead.
- Do not add an AI as co-author of commits.
- When a rule comes from memory or a blog, say so and look for SUNAT's text.
