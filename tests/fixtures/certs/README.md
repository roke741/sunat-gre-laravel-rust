# Test certificates

Self-signed RSA 2048 certificates for the signing tests. **Test use only**: SUNAT does not accept them, and their private keys are public in this repository. Every file uses the password `test`.

| File | Contents |
|---|---|
| `test.pfx` | Valid for 10 years from generation. Modern PKCS#12 encryption (AES-256, PBKDF2). |
| `legacy.pfx` | The same key and certificate with the legacy encryption (RC2/3DES) that many certificate vendors still use. |
| `expired.pfx` | Valid only from 2020-01-01 to 2020-01-02. |
| `no_key.pfx` | The `test.pfx` certificate without its private key. |

Generated with OpenSSL 4.1 (`-not_before`/`-not_after` need OpenSSL 3.4 or later):

```sh
openssl req -x509 -newkey rsa:2048 -nodes -keyout test.key -out test.crt -days 3650 \
  -subj "/C=PE/O=Test Issuer S.A.C./CN=TEST ONLY - NOT VALID FOR SUNAT"
openssl pkcs12 -export -inkey test.key -in test.crt -out test.pfx -passout pass:test
openssl pkcs12 -export -legacy -inkey test.key -in test.crt -out legacy.pfx -passout pass:test
openssl pkcs12 -export -nokeys -in test.crt -out no_key.pfx -passout pass:test

openssl req -x509 -newkey rsa:2048 -nodes -keyout expired.key -out expired.crt \
  -not_before 20200101000000Z -not_after 20200102000000Z \
  -subj "/C=PE/O=Test Issuer S.A.C./CN=EXPIRED TEST ONLY"
openssl pkcs12 -export -inkey expired.key -in expired.crt -out expired.pfx -passout pass:test
```

The `.key` and `.crt` files are not kept. `test.pfx` expires in December 2036; regenerate it with the commands above before then.
