# CDR fixtures

Synthetic SUNAT CDRs (`ApplicationResponse`), shaped as SUNAT's GRE manual
describes the CDR of a guía and modeled on xhandler's test resources. SUNAT
has no beta environment for GRE, so none was captured; replace them with
real (anonymized) CDRs when available.

- `accepted.xml` — code 0, SUNAT signature block, QR link in `DocumentDescription`.
- `accepted_with_notes.xml` — code 0 with two observations; default
  namespace and unusual prefixes, a character reference and a CDATA section.
- `rejected.xml` — code 2335.
