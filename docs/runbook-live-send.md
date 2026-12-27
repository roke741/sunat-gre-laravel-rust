# Runbook: the first live GRE

How the owner sends **one real** GRE Remitente to SUNAT production. SUNAT has no
test environment for GRE: the document this produces is a real tax document.

This repository is public. Keep the certificate, the credentials, the real JSON
and the resulting XML and CDR out of it.

## 1. What you need

- The company certificate (`.pfx` or `.p12`) and its password, registered in SOL.
- The API `client_id` and `client_secret`, from SOL → Empresas → Credenciales de API SUNAT.
- A secondary SOL user allowed to issue GRE.
- The data of one transfer that will really happen.
- A series and number that no other system has used for this RUC. The numbering
  is yours: this API never assigns numbers.
- PostgreSQL running, and `xmllint` installed (included in macOS).

## 2. Configure

Copy the `SUNAT_*` and `API_KEY` lines from `.env.example` to `.env` and fill them in:

| Variable | Value |
|---|---|
| `API_KEY` | A long random secret: `openssl rand -hex 32` |
| `SUNAT_RUC` | The company's RUC, 11 digits |
| `SUNAT_COMPANY_NAME` | Its registered name, exactly as in SUNAT. Quote it if it has spaces |
| `SUNAT_SOL_USER` | The secondary SOL user, without the RUC |
| `SUNAT_SOL_PASSWORD` | That user's password |
| `SUNAT_CLIENT_ID`, `SUNAT_CLIENT_SECRET` | The API credentials |
| `SUNAT_CERTIFICATE_PATH` | Absolute path to the certificate, outside this repository |
| `SUNAT_CERTIFICATE_PASSWORD` | Its password |
| `SUNAT_SECURITY_URL`, `SUNAT_GRE_URL` | Leave the values of `.env.example` |

If you also use Laravel PHP, `laravel` may open its installer instead of the Rust
CLI. Check with `which laravel` and, if so, run this in every terminal you open:

```sh
alias laravel=~/.laravel/bin/laravel
```

The application does not start while a required variable is missing, and lists the
missing ones. Then:

```sh
docker start gre-postgres   # or your own PostgreSQL
laravel migrate
```

## 3. Preview (nothing is sent)

Write the request as `real.json`, outside this repository. The files in
`tests/fixtures/despatch_advice/` show every supported case. Then:

```sh
laravel despatch-advice:preview /path/to/real.json --out /path/to/preview
```

- `OK <file>.xml — signature verified, XSD valid`: continue.
- Anything else: the command lists each problem with its JSON path. Fix them and repeat.

Open the XML and read it as if it were the printed document: names, addresses,
ubigeos, plates, driver, weight, quantities, dates. No tool can tell that a valid
address is the wrong one.

**Optional second opinion.** SUNAT's offline validator (SFS) may check the file
too. We could not confirm from an official source that the current SFS supports
GRE 2.0 with the current validation rules (November 2026), so an SFS error about a rule is a
reason to investigate, not proof that the document is wrong.

**Do not continue unless** `cargo test` passes and the preview says `OK`.

## 4. Send

In one terminal, start the web server and the queue worker that does the sending:

```sh
laravel dev
```

In another, start the scheduler, which recovers a send interrupted by a crash:

```sh
laravel schedule:work
```

The recovery waits until the send is 15 minutes overdue, so allow about 20 minutes
after a crash.

In a third (`-s` keeps the key off the screen; type it when asked):

```sh
read -s API_KEY
curl -sS -X POST http://localhost:8000/api/despatch-advices \
  -H "Authorization: Bearer $API_KEY" -H "Content-Type: application/json" \
  --data @/path/to/real.json
```

It answers `202` with an `id`. If the connection drops, repeat the same command:
the same JSON never creates a second document.

## 5. Follow it

```sh
curl -sS http://localhost:8000/api/despatch-advices/ID -H "Authorization: Bearer $API_KEY"
```

Repeat until `status` is final. SUNAT usually answers quickly; the API checks every
10 seconds and gives up after 30 checks.

| Status | Meaning | What to do |
|---|---|---|
| `signed`, `sent` | In progress | Wait. If it stays `signed`, the queue worker is not running |
| `accepted` | Accepted | Done. Save the XML and the CDR |
| `accepted_with_notes` | Accepted, with observations in `sunat.notes` | Valid. Fix the causes before the next one |
| `rejected` | SUNAT refused the document | Read `sunat.response_code` and `sunat.description`, fix the JSON and issue it with the **next number**. Never reuse this one |
| `failed` | A technical problem; see `error` | Read below |

**When it is `failed`:**

- **SUNAT unavailable, or still processing the ticket:** wait and retry. A document
  that already has a ticket is not sent again, only checked. Without a ticket, retry
  the same day or the next: SUNAT rejects issue dates more than one day old. After
  that, issue it with a new number and date.
- **Credentials rejected:** correct `.env`, restart, and retry.
- **`1033`, already registered:** SUNAT already has that series and number. Look it
  up in SOL first. If it is this same document, it was received and there is nothing
  to resend. If it is another one, issue yours with a free number.
- **`SUNAT refused the request` or `did not process ticket`, with another code:**
  SUNAT did not judge the document. Check in SOL that it is not registered, then retry
  once. If the same code comes back, retrying will not help: correct the cause and
  issue it with the next number. This API does not accept corrected data under a number
  it already stored.
- **The signed XML is missing:** nothing was sent. Send the same request again, which
  restores the file, then retry. If it is still missing, issue it with a new number.

```sh
curl -sS -X POST http://localhost:8000/api/despatch-advices/ID/retry -H "Authorization: Bearer $API_KEY"
```

Download the documents, outside this repository:

```sh
curl -sS -o signed.xml http://localhost:8000/api/despatch-advices/ID/xml -H "Authorization: Bearer $API_KEY"
curl -sS -o cdr.xml http://localhost:8000/api/despatch-advices/ID/cdr -H "Authorization: Bearer $API_KEY"
```

## 6. Record the result

Create `docs/live-send-result.md` with only the date, the transfer reason and
transport mode, the CDR code, its description without the series and number, and any
observation codes. No RUC, names, addresses, plates or numbers.

## Production notes

- Set `APP_DEBUG=false`: with `true`, internal errors show technical details to API clients.
- Keep the queue worker (`laravel queue:work`) and the scheduler running under a supervisor.
- Back up the database and `storage/app/private`: the signed XML and CDR live there.
