# Canonical XML fixtures

Each `<name>.xml` is an input and `<name>.c14n` its Canonical XML 1.0 form without comments, from the W3C Recommendation *Canonical XML Version 1.0* (2001-03-15), section 3 examples: `https://www.w3.org/TR/2001/REC-xml-c14n-20010315`.

- `pis_comments_outside_document`: §3.1, verbatim.
- `whitespace_in_content`: §3.2, verbatim.
- `start_end_tags`: §3.3 without its internal DTD subset (`<!DOCTYPE doc [<!ATTLIST e9 attr CDATA "default">]>`), so `e9` gets no `attr="default"`. The signer rejects documents with an internal DTD subset instead of applying its defaults; UBL documents never have one.
