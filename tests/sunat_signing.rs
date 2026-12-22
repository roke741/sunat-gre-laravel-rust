mod support;

use app::sunat::signing::{Certificate, SigningError, canonicalize, sign};
use bergshamra::{DsigContext, KeysManager};
use support::assert_xsd_valid;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn read(path: &str) -> Vec<u8> {
    let path = format!("{FIXTURES}/{path}");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn golden(name: &str) -> String {
    String::from_utf8(read(&format!("despatch_advice/{name}.xml"))).unwrap()
}

fn certificate(name: &str) -> Result<Certificate, SigningError> {
    Certificate::from_pkcs12(&read(&format!("certs/{name}.pfx")), "test")
}

fn test_certificate() -> Certificate {
    certificate("test").unwrap()
}

/// Verifies with bergshamra, an XMLDSig implementation independent of ours,
/// trusting only the key read from the test PKCS#12 file.
fn verify_independently(xml: &str) -> Result<(), String> {
    let key = bergshamra::keys::loader::load_pkcs12(&read("certs/test.pfx"), "test").map_err(|e| e.to_string())?;
    let mut keys = KeysManager::new();
    keys.add_key(key);
    let context = DsigContext::new(keys);
    match bergshamra::verify(&context, xml) {
        Ok(result) if result.is_valid() => Ok(()),
        Ok(result) => Err(format!("{result:?}")),
        Err(e) => Err(e.to_string()),
    }
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text.find(start).unwrap_or_else(|| panic!("no {start}")) + start.len();
    let to = text[from..].find(end).unwrap() + from;
    &text[from..to]
}

#[laravel::test]
fn signed_golden_verifies_independently() {
    let signed = sign(&golden("private_sale"), &test_certificate()).unwrap();

    verify_independently(&signed.xml).unwrap();
}

#[laravel::test]
fn signature_verifies_with_non_ascii_text() {
    let signed = sign(&golden("special_characters"), &test_certificate()).unwrap();

    assert!(signed.xml.contains("Peñaloza &amp; Hijos &lt;S.A.C.&gt;"));
    verify_independently(&signed.xml).unwrap();
}

#[laravel::test]
fn every_signed_golden_verifies_and_is_xsd_valid() {
    let certificate = test_certificate();
    for name in support::fixture_names() {
        let signed = sign(&golden(&name), &certificate).unwrap();

        verify_independently(&signed.xml).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_xsd_valid(&signed.xml);
    }
}

#[laravel::test]
fn tampered_document_fails_verification() {
    let signed = sign(&golden("private_sale"), &test_certificate()).unwrap();

    let tampered = signed.xml.replace("Laptop 14 inch", "Laptop 15 inch");

    assert_ne!(tampered, signed.xml);
    assert!(verify_independently(&tampered).is_err());
}

#[laravel::test]
fn signature_follows_the_sunat_profile() {
    let original = golden("private_sale");
    let signed = sign(&original, &test_certificate()).unwrap();
    let xml = &signed.xml;

    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DespatchAdvice "));
    assert!(xml.contains(
        r#"<ext:ExtensionContent><ds:Signature xmlns:ds="http://www.w3.org/2000/09/xmldsig#" Id="SignatureSP"><ds:SignedInfo>"#
    ));
    assert!(xml.contains(r#"<ds:CanonicalizationMethod Algorithm="http://www.w3.org/2001/10/xml-exc-c14n#"/>"#));
    assert!(xml.contains(r#"<ds:SignatureMethod Algorithm="http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"/>"#));
    assert!(xml.contains(r#"<ds:Reference URI=""><ds:Transforms><ds:Transform Algorithm="http://www.w3.org/2000/09/xmldsig#enveloped-signature"/></ds:Transforms>"#));
    assert!(xml.contains(r#"<ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"/>"#));
    assert!(xml.contains("<ds:KeyInfo><ds:X509Data><ds:X509Certificate>"));
    assert_eq!(xml.matches("<ds:Signature ").count(), 1);

    let signature = format!(
        "<ds:Signature {}</ds:Signature>",
        between(xml, "<ds:Signature ", "</ds:Signature>")
    );
    let unsigned = xml.replace(&signature, "").replace(
        "<ext:ExtensionContent></ext:ExtensionContent>",
        "<ext:ExtensionContent/>",
    );
    assert_eq!(unsigned, original, "signing must not change anything else");
}

#[laravel::test]
fn digest_value_is_returned() {
    let signed = sign(&golden("private_sale"), &test_certificate()).unwrap();

    assert_eq!(
        signed.digest_value,
        between(&signed.xml, "<ds:DigestValue>", "</ds:DigestValue>")
    );
    assert_eq!(signed.digest_value.len(), 44, "base64 of a SHA-256 digest");
}

#[laravel::test]
fn c14n_matches_w3c_examples() {
    for name in [
        "pis_comments_outside_document",
        "whitespace_in_content",
        "start_end_tags",
    ] {
        let input = String::from_utf8(read(&format!("c14n/{name}.xml"))).unwrap();
        let expected = String::from_utf8(read(&format!("c14n/{name}.c14n"))).unwrap();

        assert_eq!(canonicalize(&input).unwrap(), expected, "{name}");
    }
}

#[laravel::test]
fn c14n_rejects_internal_dtd_subsets() {
    let result = canonicalize(r#"<!DOCTYPE doc [<!ATTLIST doc a CDATA "x">]><doc/>"#);

    assert!(matches!(result, Err(SigningError::InvalidXml(_))), "{result:?}");
}

#[laravel::test]
fn c14n_expands_references_and_cdata() {
    let canonical = canonicalize("<a b=\"x&#9;y\">&lt;&#65;<![CDATA[<&>]]>\r\n</a>").unwrap();

    assert_eq!(canonical, "<a b=\"x&#x9;y\">&lt;A&lt;&amp;&gt;\n</a>");
}

#[laravel::test]
fn wrong_password_is_reported() {
    let result = Certificate::from_pkcs12(&read("certs/test.pfx"), "wrong");

    assert!(
        matches!(result, Err(SigningError::InvalidPassword)),
        "{:?}",
        result.err()
    );
}

#[laravel::test]
fn certificate_without_key_is_reported() {
    let result = certificate("no_key");

    assert!(matches!(result, Err(SigningError::MissingKey)), "{:?}", result.err());
}

#[laravel::test]
fn legacy_pkcs12_encryption_is_read() {
    let signed = sign(&golden("private_sale"), &certificate("legacy").unwrap()).unwrap();

    verify_independently(&signed.xml).unwrap();
}

#[laravel::test]
fn expired_certificate_is_rejected() {
    let expired = certificate("expired").unwrap();

    let result = sign(&golden("private_sale"), &expired);

    assert_eq!(expired.not_after().to_string(), "2020-01-02T00:00:00Z");
    match result {
        Err(error @ SigningError::Expired(_)) => {
            assert_eq!(error.to_string(), "The certificate expired on 2020-01-02T00:00:00Z.");
        }
        other => panic!("{:?}", other.err()),
    }
}

#[laravel::test]
fn missing_slot_is_reported() {
    let xml = golden("private_sale").replace(
        "<ext:ExtensionContent/>",
        "<ext:ExtensionContent><x xmlns=\"urn:x\"/></ext:ExtensionContent>",
    );

    let result = sign(&xml, &test_certificate());

    assert!(
        matches!(result, Err(SigningError::NoSignatureSlot)),
        "{:?}",
        result.err()
    );

    let result = sign("<doc/>", &test_certificate());

    assert!(
        matches!(result, Err(SigningError::NoSignatureSlot)),
        "{:?}",
        result.err()
    );
}

#[laravel::test]
fn invalid_xml_is_reported() {
    let xml = golden("private_sale").replace("</DespatchAdvice>", "");

    let result = sign(&xml, &test_certificate());

    assert!(matches!(result, Err(SigningError::InvalidXml(_))), "{:?}", result.err());
}

#[laravel::test]
fn tampered_signature_value_fails_verification() {
    let signed = sign(&golden("private_sale"), &test_certificate()).unwrap();
    let value = between(&signed.xml, "<ds:SignatureValue>", "</ds:SignatureValue>");
    let flipped = if value.starts_with('A') {
        value.replacen('A', "B", 1)
    } else {
        format!("A{}", &value[1..])
    };

    let tampered = signed.xml.replace(value, &flipped);

    assert!(verify_independently(&tampered).is_err());
}
