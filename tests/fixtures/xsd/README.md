# UBL 2.1 schemas

These are the `xsd/common/` and `xsd/maindoc/UBL-DespatchAdvice-2.1.xsd` schemas from the OASIS UBL 2.1 package (<https://docs.oasis-open.org/ubl/os-UBL-2.1/UBL-2.1.zip>), copied unchanged on 2026-12-20. The copyright notices inside each file still apply.

An empty `ext:ExtensionContent` is invalid under these schemas, so validate the signed document, not the unsigned one.

```sh
xmllint --noout --schema tests/fixtures/xsd/maindoc/UBL-DespatchAdvice-2.1.xsd signed.xml
```
