mod support;

use std::io::{Cursor, Write};

use app::sunat::cdr::{CdrError, parse_cdr_xml, parse_cdr_zip};
use support::read_fixture;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn cdr_fixture(name: &str) -> String {
    String::from_utf8(read_fixture(&format!("cdr/{name}.xml"))).unwrap()
}

fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in entries {
        if name.ends_with('/') {
            writer.add_directory(*name, SimpleFileOptions::default()).unwrap();
        } else {
            writer.start_file(*name, SimpleFileOptions::default()).unwrap();
            writer.write_all(content).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

#[laravel::test]
fn parses_accepted() {
    let xml = cdr_fixture("accepted");

    let cdr = parse_cdr_xml(&xml).unwrap();

    assert_eq!(cdr.response_code, "0");
    assert_eq!(cdr.description, "El Comprobante numero T001-1, ha sido aceptado");
    assert_eq!(cdr.reference_id, "T001-1");
    assert!(cdr.notes.is_empty());
    assert_eq!(
        cdr.qr_url.as_deref(),
        Some("https://e-factura.sunat.gob.pe/v1/contribuyente/gre/comprobantes/descargaqr?hashqr=test123")
    );
    assert_eq!(cdr.xml, xml);
}

#[laravel::test]
fn parses_notes() {
    let cdr = parse_cdr_xml(&cdr_fixture("accepted_with_notes")).unwrap();

    assert_eq!(cdr.response_code, "0");
    assert_eq!(cdr.reference_id, "T001-2");
    assert_eq!(
        cdr.notes,
        [
            "4369 - El dato ingresado como descripción del motivo de traslado no corresponde",
            "4155 - El dato ingresado en la dirección & el ubigeo no coinciden",
        ]
    );
    assert_eq!(cdr.qr_url, None);
}

#[laravel::test]
fn parses_rejected_code() {
    let cdr = parse_cdr_xml(&cdr_fixture("rejected")).unwrap();

    assert_eq!(cdr.response_code, "2335");
    assert_eq!(cdr.description, "El documento electrónico ingresado ha sido alterado");
    assert_eq!(cdr.reference_id, "T001-3");
}

#[laravel::test]
fn notes_outside_the_root_level_are_ignored() {
    let xml = cdr_fixture("rejected").replace(
        "<cbc:ReferenceID>",
        "<cbc:Note>not a top-level note</cbc:Note><cbc:ReferenceID>",
    );

    let cdr = parse_cdr_xml(&xml).unwrap();

    assert!(cdr.notes.is_empty(), "{:?}", cdr.notes);
}

#[laravel::test]
fn zip_with_cdr_parses() {
    let xml = cdr_fixture("accepted");
    // SUNAT's CDR zips usually carry an empty `dummy/` folder before the XML.
    let zip = zip_of(&[("dummy/", b""), ("R-20123456786-09-T001-1.xml", xml.as_bytes())]);

    let cdr = parse_cdr_zip(&zip).unwrap();

    assert_eq!(cdr.response_code, "0");
    assert_eq!(cdr.xml, xml);
}

#[laravel::test]
fn zip_without_xml_errors() {
    let zip = zip_of(&[("dummy/", b""), ("readme.txt", b"no CDR here")]);

    let result = parse_cdr_zip(&zip);

    assert!(matches!(result, Err(CdrError::NoXml)), "{result:?}");
}

#[laravel::test]
fn invalid_zip_errors() {
    let result = parse_cdr_zip(b"not a zip");

    assert!(matches!(result, Err(CdrError::InvalidZip(_))), "{result:?}");
}

#[laravel::test]
fn not_an_application_response_errors() {
    let despatch_advice = String::from_utf8(read_fixture("despatch_advice/private_sale.xml")).unwrap();

    let result = parse_cdr_xml(&despatch_advice);

    assert!(matches!(result, Err(CdrError::NotApplicationResponse)), "{result:?}");
}

#[laravel::test]
fn missing_response_code_errors() {
    let xml = cdr_fixture("rejected").replace("<cbc:ResponseCode>2335</cbc:ResponseCode>", "");

    let result = parse_cdr_xml(&xml);

    assert!(matches!(result, Err(CdrError::MissingResponseCode)), "{result:?}");
}

#[laravel::test]
fn malformed_xml_errors() {
    let result = parse_cdr_xml("<ar:ApplicationResponse");

    assert!(matches!(result, Err(CdrError::InvalidXml(_))), "{result:?}");
}

#[laravel::test]
fn elements_are_matched_by_namespace_not_prefix() {
    let xml = cdr_fixture("rejected").replace(
        "<cac:DocumentResponse>",
        r#"<cbc:Note xmlns:cbc="urn:example:other">foreign</cbc:Note><cac:DocumentResponse>"#,
    );

    let cdr = parse_cdr_xml(&xml).unwrap();

    assert!(cdr.notes.is_empty(), "{:?}", cdr.notes);
}

#[laravel::test]
fn empty_response_code_errors() {
    let xml = cdr_fixture("rejected").replace(">2335<", "> <");

    let result = parse_cdr_xml(&xml);

    assert!(matches!(result, Err(CdrError::MissingResponseCode)), "{result:?}");
}

#[laravel::test]
fn empty_document_is_not_an_application_response() {
    let result = parse_cdr_xml("");

    assert!(matches!(result, Err(CdrError::NotApplicationResponse)), "{result:?}");
}
