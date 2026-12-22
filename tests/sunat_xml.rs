mod support;

use std::collections::BTreeSet;

use app::sunat::documents::{catalogs, find};
use app::sunat::xml::{XmlError, XmlRenderer, escape_xml};
use serde_json::json;
use support::{assert_xsd_valid, fixture_json, fixture_names, issuer, now};

fn renderer_with(name: &str, source: &str) -> XmlRenderer {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("xml-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("doc.xml"), source).unwrap();
    XmlRenderer::from_dir(&dir)
}

#[laravel::test]
fn escapes_all_five_characters() {
    assert_eq!(
        escape_xml(r#"a & b < c > d " e ' f"#),
        "a &amp; b &lt; c &gt; d &quot; e &apos; f"
    );
}

#[laravel::test]
fn strict_undefined_fails() {
    let renderer = renderer_with("strict", "<a>{{ missing }}</a>");

    let result = renderer.render("doc.xml", &json!({}));

    assert!(matches!(result, Err(XmlError::Render(_))), "{result:?}");
}

#[laravel::test]
fn renders_from_dir() {
    let renderer = renderer_with("escape", "<a>{{ v }}</a>");

    let xml = renderer.render("doc.xml", &json!({ "v": "x & y" })).unwrap();

    assert_eq!(xml, "<a>x &amp; y</a>");
}

#[laravel::test]
fn non_ascii_passes_through() {
    let renderer = renderer_with("non-ascii", "<a>{{ v }}</a>");

    let xml = renderer.render("doc.xml", &json!({ "v": "Peñaloza Ñandú" })).unwrap();

    assert_eq!(xml, "<a>Peñaloza Ñandú</a>");
}

#[laravel::test]
fn attribute_values_are_escaped() {
    let renderer = renderer_with("attribute", r#"<a name="{{ v }}"/>"#);

    let xml = renderer
        .render("doc.xml", &json!({ "v": r#"say "hi" & 'bye'"# }))
        .unwrap();

    assert_eq!(xml, r#"<a name="say &quot;hi&quot; &amp; &apos;bye&apos;"/>"#);
}

#[laravel::test]
fn missing_template_is_not_found() {
    let renderer = renderer_with("missing", "<a/>");

    let result = renderer.render("nope.xml", &json!({}));

    assert!(
        matches!(&result, Err(XmlError::NotFound(name)) if name == "nope.xml"),
        "{result:?}"
    );
}

#[laravel::test]
fn optional_sections_are_omitted_without_blank_lines() {
    let renderer = renderer_with(
        "blocks",
        "<a>\n{% if note %}\n  <note>{{ note }}</note>\n{% endif %}\n</a>\n",
    );

    let xml = renderer.render("doc.xml", &json!({ "note": null })).unwrap();

    assert_eq!(xml, "<a>\n</a>\n");
}

#[laravel::test]
fn numbers_render_as_written() {
    let renderer = renderer_with("numbers", "<n>{{ n }}</n>");

    let xml = renderer.render("doc.xml", &json!({ "n": 7 })).unwrap();

    assert_eq!(xml, "<n>7</n>");
}

#[laravel::test]
fn null_values_fail_instead_of_printing_none() {
    let renderer = renderer_with("null", "<a>{{ v }}</a>");

    let result = renderer.render("doc.xml", &json!({ "v": null }));

    assert!(matches!(result, Err(XmlError::Render(_))), "{result:?}");
}

#[laravel::test]
fn embedded_renderer_reports_missing_templates() {
    let result = XmlRenderer::embedded().render("despatch_advice/nope.xml", &json!({}));

    assert!(matches!(result, Err(XmlError::NotFound(_))), "{result:?}");
}

// Golden files: every fixture scenario, rendered with the sender template.

fn golden_path(name: &str, extension: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/despatch_advice")
        .join(format!("{name}.{extension}"))
}

fn render_scenario(name: &str) -> String {
    let doc = find("sender").unwrap();
    let prepared = doc
        .prepare(&fixture_json(name), &issuer(), now())
        .unwrap_or_else(|errors| panic!("{name}: {errors:?}"));
    XmlRenderer::embedded()
        .render(prepared.template, &prepared.context)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn all_goldens() -> Vec<(String, String)> {
    fixture_names()
        .into_iter()
        .map(|name| {
            let xml = render_scenario(&name);
            (name, xml)
        })
        .collect()
}

#[laravel::test]
fn golden_files_match() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let mut mismatched = Vec::new();

    for (name, actual) in all_goldens() {
        let expected_path = golden_path(&name, "xml");
        let actual_path = golden_path(&name, "actual.xml");
        if update {
            std::fs::write(&expected_path, &actual).unwrap();
        }
        match std::fs::read_to_string(&expected_path) {
            Ok(expected) if expected == actual => {
                let _ = std::fs::remove_file(&actual_path);
            }
            _ => {
                std::fs::write(&actual_path, &actual).unwrap();
                mismatched.push(name);
            }
        }
    }

    assert!(
        mismatched.is_empty(),
        "golden mismatch (see *.actual.xml): {mismatched:?}"
    );
}

#[laravel::test]
fn golden_files_are_xsd_valid() {
    let names = fixture_names();
    assert!(names.len() >= 28, "expected every scenario, found {names:?}");

    for name in names {
        let golden = std::fs::read_to_string(golden_path(&name, "xml")).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_xsd_valid(&golden);
    }
}

#[laravel::test]
fn goldens_have_no_blank_lines() {
    for (name, xml) in all_goldens() {
        assert!(!xml.lines().any(|line| line.trim().is_empty()), "{name}");
        assert!(xml.ends_with("</DespatchAdvice>\n"), "{name}");
    }
}

#[laravel::test]
fn every_transfer_reason_and_indicator_has_a_golden() {
    let mut reasons = BTreeSet::new();
    let mut indicators = BTreeSet::new();
    for name in fixture_names() {
        let input = fixture_json(&name);
        reasons.insert(input["transfer"]["reason_code"].as_str().unwrap().to_string());
        for indicator in input["transfer"]["indicators"].as_array().into_iter().flatten() {
            indicators.insert(indicator.as_str().unwrap().to_string());
        }
    }

    let expected_reasons: BTreeSet<String> = catalogs::TRANSFER_REASONS
        .iter()
        .map(|(code, _)| code.to_string())
        .collect();
    let expected_indicators: BTreeSet<String> = catalogs::INDICATORS.iter().map(|i| i.to_string()).collect();
    assert_eq!(reasons, expected_reasons);
    assert_eq!(indicators, expected_indicators);
}

#[laravel::test]
fn builds_ubl_version_2_1() {
    assert!(render_scenario("private_sale").contains("<cbc:UBLVersionID>2.1</cbc:UBLVersionID>"));
}

#[laravel::test]
fn builds_customization_id_2_0() {
    assert!(render_scenario("private_sale").contains("<cbc:CustomizationID>2.0</cbc:CustomizationID>"));
}

#[laravel::test]
fn builds_despatch_advice_type_code_09() {
    let xml = render_scenario("private_sale");

    assert!(
        xml.contains(r#"listURI="urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo01">09</cbc:DespatchAdviceTypeCode>"#)
    );
}

#[laravel::test]
fn builds_series_number_and_issue_date_time() {
    let xml = render_scenario("private_sale");

    assert!(xml.contains("<cbc:ID>T001-1</cbc:ID>"));
    assert!(xml.contains("<cbc:IssueDate>2026-12-20</cbc:IssueDate>"));
    assert!(xml.contains("<cbc:IssueTime>10:30:00</cbc:IssueTime>"));
}

#[laravel::test]
fn builds_issuer_scheme_id_6() {
    let xml = render_scenario("private_sale");
    let supplier = section(&xml, "cac:DespatchSupplierParty");

    assert!(supplier.contains(r#"<cbc:ID schemeID="6""#));
    assert!(supplier.contains(">20123456786</cbc:ID>"));
}

#[laravel::test]
fn builds_single_empty_extension_content_for_the_signer() {
    let xml = render_scenario("private_sale");

    assert_eq!(xml.matches("<ext:ExtensionContent/>").count(), 1);
    assert_eq!(xml.matches("<ext:UBLExtension>").count(), 1);
}

#[laravel::test]
fn builds_shipment_id_sunat_envio() {
    assert!(render_scenario("private_sale").contains("<cbc:ID>SUNAT_Envio</cbc:ID>"));
}

#[laravel::test]
fn builds_single_handling_instructions() {
    let xml = render_scenario("other_reason");

    assert_eq!(xml.matches("<cbc:HandlingInstructions>").count(), 1);
    assert_eq!(
        render_scenario("private_sale")
            .matches("<cbc:HandlingInstructions>")
            .count(),
        0
    );
}

#[laravel::test]
fn builds_items_gross_weight_in_kgm() {
    assert!(render_scenario("export").contains(r#"<cbc:NetWeightMeasure unitCode="KGM">10</cbc:NetWeightMeasure>"#));
}

#[laravel::test]
fn builds_related_document_type_description() {
    let xml = render_scenario("related_documents");

    for description in [
        "Factura",
        "Boleta de Venta",
        "Guía de Remisión Remitente",
        "Ticket o cinta emitido por máquina registradora",
    ] {
        assert!(
            xml.contains(&format!("<cbc:DocumentType>{description}</cbc:DocumentType>")),
            "{description}"
        );
    }
}

#[laravel::test]
fn builds_related_document_description_within_120() {
    for (code, description) in catalogs::RELATED_DOCUMENT_TYPES {
        assert!(description.chars().count() <= 120, "{code}");
        assert!(!description.contains(['\n', '\t']), "{code}");
    }
}

#[laravel::test]
fn builds_related_issuer_scheme_id_6() {
    let xml = render_scenario("related_documents");

    assert_eq!(xml.matches("<cac:IssuerParty>").count(), 4);
    for issuer in xml.split("<cac:IssuerParty>").skip(1) {
        assert!(issuer.trim_start().starts_with("<cac:PartyIdentification>"));
        assert!(issuer.contains(r#"<cbc:ID schemeID="6""#));
    }
}

#[laravel::test]
fn builds_single_issuer_authorization() {
    let xml = render_scenario("full_optional_fields");
    let despatch = section(&xml, "cac:DespatchParty");

    assert_eq!(despatch.matches("<cac:PartyLegalEntity>").count(), 1);
    assert!(despatch.contains(r#"<cbc:CompanyID schemeID="05" schemeName="Entidad Autorizadora" schemeAgencyName="PE:SUNAT">AUT-REM-123</cbc:CompanyID>"#));
}

#[laravel::test]
fn builds_single_carrier_legal_entity() {
    let xml = render_scenario("full_optional_fields");
    let carrier = section(&xml, "cac:CarrierParty");
    let own = carrier.split("<cac:AgentParty>").next().unwrap();

    assert_eq!(own.matches("<cac:PartyLegalEntity>").count(), 1);
    assert!(own.contains("<cbc:RegistrationName>Fast Cargo S.A.C.</cbc:RegistrationName>"));
    assert!(own.contains("<cbc:CompanyID>MTC1234567</cbc:CompanyID>"));
}

#[laravel::test]
fn builds_carrier_handover_date_for_public_transport() {
    let xml = render_scenario("public_sale");

    assert!(xml.contains("<cac:LoadingTransportEvent>\n"));
    assert!(xml.contains("<cbc:OccurrenceDate>2026-12-20</cbc:OccurrenceDate>"));
    assert!(!render_scenario("private_sale").contains("LoadingTransportEvent"));
}

#[laravel::test]
fn builds_without_transport_event_type() {
    for (name, xml) in all_goldens() {
        assert!(!xml.contains("TransportEventTypeCode"), "{name}");
    }
}

#[laravel::test]
fn builds_single_main_driver() {
    let xml = render_scenario("private_transport_two_vehicles_two_drivers");

    assert_eq!(xml.matches("<cbc:JobTitle>Principal</cbc:JobTitle>").count(), 1);
    assert_eq!(xml.matches("<cbc:JobTitle>Secundario</cbc:JobTitle>").count(), 1);
}

#[laravel::test]
fn builds_secondary_vehicle_as_attached_equipment() {
    let xml = render_scenario("private_transport_two_vehicles_two_drivers");
    let attached = section(&xml, "cac:AttachedTransportEquipment");

    assert!(xml.contains("<cac:TransportEquipment>\n"));
    assert!(attached.contains("<cbc:ID>TRL456</cbc:ID>"));
    assert_eq!(xml.matches("<cac:ShipmentDocumentReference>").count(), 2);
}

#[laravel::test]
fn builds_unique_line_ids() {
    let xml = render_scenario("private_sale");
    let ids: Vec<String> = xml
        .split("<cac:DespatchLine>")
        .skip(1)
        .map(|line| {
            let id = section(line, "cbc:ID").trim_start_matches("<cbc:ID>").to_string();
            let line_id = section(line, "cbc:LineID")
                .trim_start_matches("<cbc:LineID>")
                .to_string();
            assert_eq!(id, line_id);
            id
        })
        .collect();

    assert_eq!(ids, ["1", "2"]);
}

#[laravel::test]
fn builds_single_placeholder_line_for_port_delivery_order() {
    let xml = render_scenario("foreign_goods_port_order");

    assert_eq!(xml.matches("<cac:DespatchLine>").count(), 1);
    assert!(xml.contains("<cbc:LineID>1</cbc:LineID>"));
    assert!(xml.contains("<cac:Item/>"));
    assert!(!xml.contains("DeliveredQuantity"));
}

#[laravel::test]
fn builds_gtin_scheme_from_length() {
    let xml = render_scenario("full_optional_fields");

    assert!(xml.contains(r#"<cbc:ID schemeID="GTIN-13">7751234567890</cbc:ID>"#));
}

#[laravel::test]
fn builds_item_properties_with_name_and_value() {
    let xml = render_scenario("normalized_goods");

    assert!(xml.contains("<cbc:Name>Partida arancelaria</cbc:Name>"));
    assert!(xml.contains(r#"listURI="urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo55">7020</cbc:NameCode>"#));
    assert!(xml.contains("<cbc:Value>1701130000</cbc:Value>"));
    assert!(xml.contains("<cbc:Name>Indicador de bien normalizado</cbc:Name>"));
    assert!(xml.contains("<cbc:Value>1</cbc:Value>"));
}

#[laravel::test]
fn builds_containers_as_packages_with_seals() {
    let xml = render_scenario("foreign_goods_manifest");
    let package = section(&xml, "cac:Package");

    assert!(package.contains("<cbc:ID>MSKU1234567</cbc:ID>"));
    assert!(package.contains("<cbc:TraceID>SEAL123</cbc:TraceID>"));
    assert!(xml.contains("<cbc:Value>0</cbc:Value>"));
}

#[laravel::test]
fn builds_unspsc_list_id() {
    let xml = render_scenario("full_optional_fields");

    assert!(xml.contains(r#"<cbc:ItemClassificationCode listID="UNSPSC" listAgencyName="GS1 US" listName="Item Classification">43211503</cbc:ItemClassificationCode>"#));
}

#[laravel::test]
fn builds_exact_unit_attributes() {
    // The optional unitCodeListID/unitCodeListAgencyName are never emitted:
    // catalog 65 customs units are not UN/ECE codes.
    for (name, xml) in all_goldens() {
        assert!(!xml.contains("unitCodeList"), "{name}");
    }
}

#[laravel::test]
fn builds_exact_list_attributes() {
    let allowed = BTreeSet::from([
        ("listAgencyName", "PE:SUNAT"),
        ("listAgencyName", "GS1 US"),
        ("listName", "Tipo de Documento"),
        ("listName", "Documento relacionado al transporte"),
        ("listName", "Motivo de traslado"),
        ("listName", "Modalidad de traslado"),
        ("listName", "Establecimientos anexos"),
        ("listName", "Propiedad del item"),
        ("listName", "Item Classification"),
        ("listURI", "urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo01"),
        ("listURI", "urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo61"),
        ("listURI", "urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo20"),
        ("listURI", "urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo18"),
        ("listURI", "urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo55"),
    ]);
    assert_attributes_within("list", &allowed);
}

#[laravel::test]
fn builds_exact_scheme_attributes() {
    let allowed = BTreeSet::from([
        ("schemeName", "Documento de Identidad"),
        ("schemeName", "Ubigeos"),
        ("schemeName", "Entidad Autorizadora"),
        ("schemeName", "Puertos"),
        ("schemeName", "Aeropuertos"),
        ("schemeAgencyName", "PE:SUNAT"),
        ("schemeAgencyName", "PE:INEI"),
        ("schemeURI", "urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo06"),
        ("schemeURI", "urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo63"),
        ("schemeURI", "urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo64"),
    ]);
    assert_attributes_within("scheme", &allowed);
}

/// Every `{prefix}Name`, `{prefix}AgencyName` and `{prefix}URI` attribute in
/// every golden must be one of SUNAT's exact values.
fn assert_attributes_within(prefix: &str, allowed: &BTreeSet<(&str, &str)>) {
    let mut seen = 0;
    for (name, xml) in all_goldens() {
        for suffix in ["Name", "AgencyName", "URI"] {
            let attribute = format!("{prefix}{suffix}");
            let needle = format!(" {attribute}=\"");
            for rest in xml.split(&needle).skip(1) {
                let value = &rest[..rest.find('"').unwrap()];
                assert!(
                    allowed.contains(&(attribute.as_str(), value)),
                    "{name}: {attribute}={value}"
                );
                seen += 1;
            }
        }
    }
    assert!(seen > 0);
}

/// The first `<tag>…</tag>` element of the document.
fn section<'a>(xml: &'a str, tag: &str) -> &'a str {
    let start = xml.find(&format!("<{tag}>")).unwrap_or_else(|| panic!("no <{tag}>"));
    let end = xml[start..].find(&format!("</{tag}>")).unwrap() + start;
    &xml[start..end]
}
