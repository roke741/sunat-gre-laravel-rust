mod support;

use std::io::{Cursor, Read};

use app::sunat::documents::find;
use app::sunat::packaging::{Package, PackagingError, file_name, package};
use app::sunat::signing::{Certificate, sign};
use app::sunat::xml::XmlRenderer;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};
use support::{fixture_json, issuer, now, read_fixture, verify_independently};
use zip::{CompressionMethod, ZipArchive};

const XML: &[u8] = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<a>Peñaloza</a>".as_bytes();

fn zip_bytes(package: &Package) -> Vec<u8> {
    STANDARD.decode(&package.zip_base64).unwrap()
}

fn archive(package: &Package) -> ZipArchive<Cursor<Vec<u8>>> {
    ZipArchive::new(Cursor::new(zip_bytes(package))).unwrap()
}

fn entry(package: &Package) -> (String, CompressionMethod, Vec<u8>) {
    let mut archive = archive(package);
    let mut file = archive.by_index(0).unwrap();
    let mut content = Vec::new();
    file.read_to_end(&mut content).unwrap();
    (file.name().unwrap().to_string(), file.compression(), content)
}

fn signed_golden(name: &str) -> String {
    let golden = String::from_utf8(read_fixture(&format!("despatch_advice/{name}.xml"))).unwrap();
    let certificate = Certificate::from_pkcs12(&read_fixture("certs/test.pfx"), "test").unwrap();
    sign(&golden, &certificate).unwrap().xml
}

#[laravel::test]
fn file_name_format() {
    assert_eq!(file_name("20123456789", "09", "T001", 123), "20123456789-09-T001-123");
}

#[laravel::test]
fn builds_file_name_from_ruc_series_number() {
    let issuer = issuer();
    let document = find("sender")
        .unwrap()
        .prepare(&fixture_json("private_sale"), &issuer, now())
        .unwrap();
    let xml = XmlRenderer::embedded()
        .render(document.template, &document.context)
        .unwrap();

    let name = file_name(&issuer.ruc, document.type_code, &document.series, document.number);

    assert_eq!(name, "20123456786-09-T001-1");
    assert!(xml.contains("<cbc:ID>T001-1</cbc:ID>"), "{xml}");
    assert!(xml.contains("<cbc:DespatchAdviceTypeCode"), "{xml}");
    assert!(xml.contains(">20123456786</cbc:ID>"), "{xml}");
}

#[laravel::test]
fn zip_has_single_entry_with_xml_name() {
    let package = package("20123456789-09-T001-123", XML).unwrap();

    assert_eq!(package.zip_name, "20123456789-09-T001-123.zip");
    assert_eq!(archive(&package).len(), 1);
    assert_eq!(entry(&package).0, "20123456789-09-T001-123.xml");
}

#[laravel::test]
fn builds_zip_with_single_matching_xml() {
    let xml = signed_golden("private_sale");

    let package = package("20123456786-09-T001-1", xml.as_bytes()).unwrap();

    let (name, compression, content) = entry(&package);
    assert_eq!(archive(&package).len(), 1);
    assert_eq!(name.strip_suffix(".xml"), package.zip_name.strip_suffix(".zip"));
    assert_eq!(compression, CompressionMethod::Deflated);
    assert!(!content.is_empty());
}

#[laravel::test]
fn hash_is_sha256_of_zip_bytes() {
    let package = package("20123456789-09-T001-123", XML).unwrap();

    let expected: String = Sha256::digest(zip_bytes(&package))
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(package.hash_sha256, expected);
    assert_eq!(package.hash_sha256.len(), 64);
}

#[laravel::test]
fn roundtrip_content_is_identical() {
    let package = package("20123456789-09-T001-123", XML).unwrap();

    assert_eq!(entry(&package).2, XML);
}

#[laravel::test]
fn packaging_is_deterministic() {
    let first = package("20123456789-09-T001-123", XML).unwrap();
    let second = package("20123456789-09-T001-123", XML).unwrap();

    assert_eq!(first.hash_sha256, second.hash_sha256);
}

#[laravel::test]
fn signature_verifies_after_packaging() {
    let xml = signed_golden("special_characters");

    let package = package("20123456786-09-T001-1", xml.as_bytes()).unwrap();

    let content = String::from_utf8(entry(&package).2).unwrap();
    assert_eq!(content, xml);
    verify_independently(&content).unwrap();
}

#[laravel::test]
fn empty_xml_is_rejected() {
    let result = package("20123456789-09-T001-123", b"");

    assert!(matches!(result, Err(PackagingError::EmptyXml)), "{result:?}");
}
