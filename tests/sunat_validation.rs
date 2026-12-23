//! One test per offline-checkable row of docs/sunat/gre-validation-rules.md.

mod support;

use app::sunat::documents::{Issuer, ValidationErrors, find};
use serde_json::{Value, json};
use support::{fixture_json, issuer, now};

const ISSUER: &str = "20123456786";
const RECIPIENT: &str = "20600000005";
const CARRIER: &str = "20500000008";
const OTHER: &str = "20444444445";
const M1L: &str = "SUNAT_Envio_IndicadorTrasladoVehiculoM1L";
const TRANSSHIPMENT: &str = "SUNAT_Envio_IndicadorTransbordoProgramado";
const TOTAL: &str = "SUNAT_Envio_IndicadorTrasladoTotalDAMoDS";
const VCT: &str = "SUNAT_Envio_IndicadorVehiculoConductoresTransp";
const MCC: &str = "SUNAT_Envio_IndicadorTrasladoContenedorManifiestoCarga";

fn errors_with(input: &Value, issuer: &Issuer) -> ValidationErrors {
    match find("sender").unwrap().prepare(input, issuer, now()) {
        Ok(_) => ValidationErrors::default(),
        Err(errors) => errors,
    }
}

fn assert_rejects_with(input: &Value, issuer: &Issuer, path: &str, message: &str) {
    let errors = errors_with(input, issuer);
    let messages = errors.0.get(path).cloned().unwrap_or_default();
    assert!(
        messages.iter().any(|m| m == message),
        "expected `{path}`: {message:?}\ngot: {errors:#?}"
    );
}

fn assert_rejects(input: &Value, path: &str, message: &str) {
    assert_rejects_with(input, &issuer(), path, message);
}

fn assert_accepts(input: &Value) {
    let errors = errors_with(input, &issuer());
    assert!(errors.is_empty(), "expected no errors, got: {errors:#?}");
}

fn remove(value: &mut Value, key: &str) {
    value.as_object_mut().expect("object").remove(key);
}

fn push(value: &mut Value, item: Value) {
    value.as_array_mut().expect("array").push(item);
}

/// Reason 19 with a type 91 cargo manifest, without the container indicator.
fn loose_manifest() -> Value {
    let mut i = fixture_json("foreign_goods_manifest");
    i["transfer"]["indicators"] = json!([]);
    i["transfer"]["package_count"] = json!(1);
    i["containers"] = json!([]);
    i["items"] = json!([{
        "description": "Spare parts", "quantity": "1", "unit_code": "U",
        "manifest_transport_document": "BL-2026-001", "manifest_line": "1"
    }]);
    i
}

/// Item flagged as a normalized good with valid catalog 62 codes and a deposit certificate.
fn normalized_good() -> Value {
    let mut i = fixture_json("private_sale");
    i["items"][0]["normalized_good"] = json!(true);
    i["items"][0]["tariff_code"] = json!("1701130000");
    i["items"][0]["sunat_product_code"] = json!("50161509");
    push(
        &mut i["related_documents"],
        json!({ "type": "80", "series_number": "123456" }),
    );
    i
}

macro_rules! rejects {
    ($name:ident: $fixture:expr, |$i:ident| $change:block => $path:literal, $message:literal) => {
        #[laravel::test]
        fn $name() {
            #[allow(unused_mut)]
            let mut $i: Value = $fixture;
            $change;
            assert_rejects(&$i, $path, $message);
        }
    };
}

macro_rules! accepts {
    ($name:ident: $fixture:expr, |$i:ident| $change:block) => {
        #[laravel::test]
        fn $name() {
            #[allow(unused_mut)]
            let mut $i: Value = $fixture;
            $change;
            assert_accepts(&$i);
        }
    };
}

fn f(name: &str) -> Value {
    fixture_json(name)
}

// ── Valid scenarios ──────────────────────────────────────────────────────

accepts!(valid_fixture_passes: f("private_sale"), |i| {});
accepts!(accepts_public_sale: f("public_sale"), |i| {});
accepts!(accepts_public_sale_with_carrier_vehicles: f("public_sale_carrier_vehicles"), |i| {});
accepts!(accepts_own_transfer: f("own_transfer"), |i| {});
accepts!(accepts_purchase: f("purchase"), |i| {});
accepts!(accepts_third_party_sale: f("third_party_sale"), |i| {});
accepts!(accepts_other_reason: f("other_reason"), |i| {});
accepts!(accepts_itinerant_issuer: f("itinerant_issuer"), |i| {});
accepts!(accepts_partial_export: f("export"), |i| {});
accepts!(accepts_total_import: f("import_total"), |i| {});
accepts!(accepts_foreign_goods_with_manifest_container: f("foreign_goods_manifest"), |i| {});
accepts!(accepts_foreign_goods_with_port_order: f("foreign_goods_port_order"), |i| {});
accepts!(accepts_cargo_manifest_without_container: loose_manifest(), |i| {});
accepts!(accepts_normalized_good_with_deposit_certificate: normalized_good(), |i| {});
accepts!(accepts_consignment: f("private_sale"), |i| { i["transfer"]["reason_code"] = json!("05"); });
accepts!(accepts_sale_subject_to_confirmation: f("private_sale"), |i| { i["transfer"]["reason_code"] = json!("14"); });
accepts!(accepts_transfer_for_transformation: f("private_sale"), |i| { i["transfer"]["reason_code"] = json!("17"); });
accepts!(accepts_return_with_recipient_invoice: f("private_sale"), |i| {
    i["transfer"]["reason_code"] = json!("06");
    i["related_documents"][0]["issuer_ruc"] = json!(RECIPIENT);
});
accepts!(accepts_pickup_of_transformed_goods: f("purchase"), |i| { i["transfer"]["reason_code"] = json!("07"); });
accepts!(accepts_issue_date_yesterday: f("private_sale"), |i| { i["issue_date"] = json!("2026-12-19"); });
accepts!(accepts_issue_time_equal_to_now: f("private_sale"), |i| { i["issue_time"] = json!("12:00:00"); });
accepts!(m1l_indicator_relaxes_vehicle_rules: f("private_sale"), |i| {
    i["transfer"]["indicators"] = json!([M1L]);
    i["vehicles"] = json!([]);
    i["drivers"] = json!([]);
});
accepts!(m1l_indicator_relaxes_carrier_rules: f("public_sale"), |i| {
    i["transfer"]["indicators"] = json!([M1L]);
    remove(&mut i, "carrier");
});
accepts!(accepts_partial_import_without_total_indicator: f("import_total"), |i| {
    i["transfer"]["indicators"] = json!([]);
});
accepts!(accepts_reason_13_dam_regime_28: f("other_reason"), |i| {
    i["related_documents"] = json!([{ "type": "50", "series_number": "118-2026-28-12345678" }]);
    i["items"][0]["unit_code"] = json!("U");
    i["items"][1]["unit_code"] = json!("U");
});
accepts!(accepts_reason_description_with_detail: f("other_reason"), |i| {
    i["transfer"]["reason_description"] = json!("Venta de muestras");
});
accepts!(accepts_coordinates: f("private_sale"), |i| {
    i["origin"]["latitude"] = json!("-12.04637400");
    i["origin"]["longitude"] = json!(-77.0427934);
});
accepts!(accepts_item_description_with_line_break: f("private_sale"), |i| {
    i["items"][0]["description"] = json!("Laptop\nSerial 123");
});
accepts!(accepts_valid_gtin: f("private_sale"), |i| { i["items"][0]["gtin"] = json!("7750000000017"); });
accepts!(accepts_numeric_series_invoice: f("private_sale"), |i| {
    i["related_documents"][0]["series_number"] = json!("0001-123");
});

// ── Header ───────────────────────────────────────────────────────────────

rejects!(rejects_series_not_starting_with_t: f("private_sale"), |i| { i["series"] = json!("F001"); }
    => "series", "The series must be T followed by 3 uppercase letters or digits.");
rejects!(rejects_lowercase_series: f("private_sale"), |i| { i["series"] = json!("t001"); }
    => "series", "The series must be T followed by 3 uppercase letters or digits.");
rejects!(rejects_number_longer_than_eight_digits: f("private_sale"), |i| { i["number"] = json!(100_000_000); }
    => "number", "The number must have 1 to 8 digits.");
rejects!(rejects_number_zero: f("private_sale"), |i| { i["number"] = json!(0); }
    => "number", "The number must have 1 to 8 digits.");
rejects!(rejects_malformed_issue_date: f("private_sale"), |i| { i["issue_date"] = json!("20/12/2026"); }
    => "issue_date", "The issue date must use the format YYYY-MM-DD.");
rejects!(rejects_issue_date_older_than_yesterday: f("private_sale"), |i| { i["issue_date"] = json!("2026-12-18"); }
    => "issue_date", "The issue date cannot be more than one day in the past.");
rejects!(rejects_issue_datetime_in_the_future: f("private_sale"), |i| { i["issue_time"] = json!("12:00:01"); }
    => "issue_time", "The issue date and time cannot be in the future.");
rejects!(rejects_issue_date_after_today: f("private_sale"), |i| {
    i["issue_date"] = json!("2026-12-21");
    i["transfer"]["start_date"] = json!("2026-12-21");
} => "issue_date", "The issue date is outside the allowed range.");
rejects!(rejects_missing_issue_time: f("private_sale"), |i| { remove(&mut i, "issue_time"); }
    => "issue_time", "The issue time is required.");
rejects!(rejects_malformed_issue_time: f("private_sale"), |i| { i["issue_time"] = json!("10:30"); }
    => "issue_time", "The issue time must use the format hh:mm:ss.");
rejects!(rejects_note_longer_than_250_characters: f("private_sale"), |i| { i["note"] = json!("a".repeat(251)); }
    => "note", "The note must be single-line text of up to 250 characters.");
rejects!(rejects_note_with_line_break: f("private_sale"), |i| { i["note"] = json!("line\nbreak"); }
    => "note", "The note must not contain line breaks or tabs.");

// ── Issuer ───────────────────────────────────────────────────────────────

fn issuer_named(ruc: &str, name: &str) -> Issuer {
    Issuer {
        ruc: ruc.into(),
        name: name.into(),
    }
}

#[laravel::test]
fn rejects_issuer_ruc_not_eleven_digits() {
    assert_rejects_with(
        &f("private_sale"),
        &issuer_named("2012345678", "Issuer"),
        "issuer.ruc",
        "The issuer RUC must have 11 digits.",
    );
}

#[laravel::test]
fn rejects_issuer_ruc_with_bad_check_digit() {
    assert_rejects_with(
        &f("private_sale"),
        &issuer_named("20123456789", "Issuer"),
        "issuer.ruc",
        "The RUC check digit is invalid.",
    );
}

#[laravel::test]
fn rejects_missing_issuer_name() {
    assert_rejects_with(
        &f("private_sale"),
        &issuer_named(ISSUER, " "),
        "issuer.name",
        "The issuer name is required.",
    );
}

#[laravel::test]
fn rejects_issuer_name_with_line_break() {
    assert_rejects_with(
        &f("private_sale"),
        &issuer_named(ISSUER, "Issuer\nName"),
        "issuer.name",
        "The issuer name must be single-line text of up to 250 characters.",
    );
}

rejects!(rejects_short_issuer_authorization_number: f("private_sale"), |i| {
    i["issuer"] = json!({ "authorization_number": "AB", "authorization_entity": "01" });
} => "issuer.authorization_number", "The issuer special authorization number must have 3 to 50 characters.");
rejects!(rejects_issuer_authorization_without_entity: f("private_sale"), |i| {
    i["issuer"] = json!({ "authorization_number": "AUTH123" });
} => "issuer.authorization_entity", "The authorization number and its issuing entity must be sent together.");
rejects!(rejects_unknown_issuer_authorization_entity: f("private_sale"), |i| {
    i["issuer"] = json!({ "authorization_number": "AUTH123", "authorization_entity": "99" });
} => "issuer.authorization_entity", "The authorization entity code is not valid.");

// ── Related documents ────────────────────────────────────────────────────

rejects!(rejects_related_document_type_carrier_only: f("private_sale"), |i| {
    i["related_documents"][0]["type"] = json!("31");
} => "related_documents[0].type", "The related document type is not valid for a sender despatch advice.");
rejects!(rejects_related_document_without_number: f("private_sale"), |i| {
    remove(&mut i["related_documents"][0], "series_number");
} => "related_documents[0].series_number", "The related document number is required.");
rejects!(rejects_related_document_without_type: f("private_sale"), |i| {
    remove(&mut i["related_documents"][0], "type");
} => "related_documents[0].type", "The related document type is required.");
rejects!(rejects_duplicate_related_document: f("private_sale"), |i| {
    let doc = i["related_documents"][0].clone();
    push(&mut i["related_documents"], doc);
} => "related_documents[1]", "Related documents must not be duplicated.");
rejects!(rejects_export_without_dam_or_ds: f("export"), |i| { i["related_documents"] = json!([]); }
    => "related_documents", "Imports and exports require a DAM or DS related document.");
rejects!(rejects_invoice_related_to_export: f("export"), |i| {
    push(&mut i["related_documents"], json!({ "type": "01", "series_number": "F001-1", "issuer_ruc": ISSUER }));
} => "related_documents[1].type", "This related document type is not allowed for imports or exports.");
rejects!(rejects_ds_related_to_reason_other: f("other_reason"), |i| {
    i["related_documents"] = json!([{ "type": "52", "series_number": "118-2026-18-1" }]);
} => "related_documents[0].type", "A simplified declaration is not allowed for reason 13.");
rejects!(rejects_dam_related_to_sale: f("private_sale"), |i| {
    push(&mut i["related_documents"], json!({ "type": "50", "series_number": "118-2026-10-1" }));
} => "related_documents[1].type", "Customs declarations are only allowed for reasons 08, 09, 13 or 19.");
rejects!(rejects_cargo_manifest_outside_reason_19: f("private_sale"), |i| {
    push(&mut i["related_documents"], json!({ "type": "91", "series_number": "01-118-1-2026-1" }));
} => "related_documents[1].type", "Cargo manifests and port orders are only allowed for reason 19.");
rejects!(rejects_reason_19_without_customs_document: f("foreign_goods_manifest"), |i| {
    i["related_documents"] = json!([]);
} => "related_documents", "Reason 19 requires a DAM, DS, cargo manifest or port delivery order.");
rejects!(rejects_invoice_related_to_reason_19: f("foreign_goods_manifest"), |i| {
    push(&mut i["related_documents"], json!({ "type": "01", "series_number": "F001-1", "issuer_ruc": ISSUER }));
} => "related_documents[1].type", "This related document type is not allowed for reason 19.");
rejects!(rejects_two_cargo_manifests: f("foreign_goods_manifest"), |i| {
    push(&mut i["related_documents"], json!({ "type": "91", "series_number": "01-118-1-2026-124" }));
} => "related_documents", "Only one cargo manifest is allowed.");
rejects!(rejects_two_port_delivery_orders: f("foreign_goods_port_order"), |i| {
    push(&mut i["related_documents"], json!({ "type": "92", "series_number": "20261234568", "issuer_ruc": CARRIER }));
} => "related_documents", "Only one port delivery order is allowed.");
rejects!(rejects_cargo_manifest_with_dam: f("foreign_goods_manifest"), |i| {
    push(&mut i["related_documents"], json!({ "type": "50", "series_number": "118-2026-10-1" }));
} => "related_documents", "A cargo manifest cannot be combined with a DAM or DS.");
rejects!(rejects_port_order_with_dam: f("foreign_goods_port_order"), |i| {
    push(&mut i["related_documents"], json!({ "type": "50", "series_number": "118-2026-10-1" }));
} => "related_documents", "A port delivery order cannot be combined with other customs documents.");
rejects!(rejects_dam_with_other_related_types: f("other_reason"), |i| {
    i["related_documents"] = json!([
        { "type": "50", "series_number": "118-2026-28-1" },
        { "type": "09", "series_number": "T001-5", "issuer_ruc": ISSUER }
    ]);
} => "related_documents[1].type", "A DAM cannot be combined with other related document types.");
rejects!(rejects_deposit_certificate_without_tariff_heading: f("private_sale"), |i| {
    push(&mut i["related_documents"], json!({ "type": "80", "series_number": "123456" }));
} => "related_documents", "A deposit certificate requires at least one item with a tariff heading.");
rejects!(rejects_malformed_related_invoice_number: f("private_sale"), |i| {
    i["related_documents"][0]["series_number"] = json!("F01-123");
} => "related_documents[0].series_number", "The invoice number must look like F001-123.");
rejects!(rejects_related_invoice_number_zero: f("private_sale"), |i| {
    i["related_documents"][0]["series_number"] = json!("F001-0");
} => "related_documents[0].series_number", "The invoice number must look like F001-123.");
rejects!(rejects_malformed_related_receipt_number: f("private_sale"), |i| {
    i["related_documents"][0] = json!({ "type": "03", "series_number": "X001-1", "issuer_ruc": ISSUER });
} => "related_documents[0].series_number", "The sales receipt number must look like B001-123.");
rejects!(rejects_malformed_related_settlement_number: f("private_sale"), |i| {
    i["related_documents"][0] = json!({ "type": "04", "series_number": "F001-1", "issuer_ruc": ISSUER });
} => "related_documents[0].series_number", "The purchase settlement number must look like L001-123.");
rejects!(rejects_malformed_related_despatch_number: f("private_sale"), |i| {
    i["related_documents"][0] = json!({ "type": "09", "series_number": "T01-1", "issuer_ruc": ISSUER });
} => "related_documents[0].series_number", "The related despatch advice number must look like T001-123.");
rejects!(rejects_malformed_related_ticket_number: f("private_sale"), |i| {
    i["related_documents"][0] = json!({ "type": "12", "series_number": "ABC", "issuer_ruc": ISSUER });
} => "related_documents[0].series_number", "The ticket number must be series-number with up to 20 characters each.");
rejects!(rejects_malformed_operations_voucher_number: f("private_sale"), |i| {
    i["related_documents"][0] = json!({ "type": "48", "series_number": "12345-1", "issuer_ruc": ISSUER });
} => "related_documents[0].series_number", "The operations voucher number must be 4-digit series and 7-digit number.");
rejects!(rejects_non_numeric_deposit_certificate: f("private_sale"), |i| {
    push(&mut i["related_documents"], json!({ "type": "49", "series_number": "ABC" }));
} => "related_documents[1].series_number", "The deposit certificate number must be numeric with up to 15 digits.");
rejects!(rejects_long_scop_code: f("private_sale"), |i| {
    push(&mut i["related_documents"], json!({ "type": "81", "series_number": "A".repeat(21) }));
} => "related_documents[1].series_number", "The SCOP code must have up to 20 letters or digits.");
rejects!(rejects_malformed_dam_number: f("export"), |i| {
    i["related_documents"][0]["series_number"] = json!("118-26-40-1");
} => "related_documents[0].series_number", "The DAM or DS number must look like 118-2026-10-123456.");
rejects!(rejects_import_dam_with_wrong_regime: f("import_total"), |i| {
    i["related_documents"][0]["series_number"] = json!("118-2026-40-654321");
} => "related_documents[0].series_number", "The customs regime does not match an import.");
rejects!(rejects_export_dam_with_wrong_regime: f("export"), |i| {
    i["related_documents"][0]["series_number"] = json!("118-2026-10-123456");
} => "related_documents[0].series_number", "The customs regime does not match an export.");
rejects!(rejects_reason_19_dam_with_wrong_regime: f("foreign_goods_manifest"), |i| {
    i["related_documents"] = json!([{ "type": "50", "series_number": "118-2026-40-1" }]);
} => "related_documents[0].series_number", "The customs regime does not match a transfer of foreign goods.");
// SUNAT withdrew regime 90 on 2026-10-01.
rejects!(rejects_reason_13_dam_with_regime_90: f("other_reason"), |i| {
    i["related_documents"] = json!([{ "type": "50", "series_number": "118-2026-90-123456" }]);
    i["items"][0]["unit_code"] = json!("U");
    i["items"][1]["unit_code"] = json!("U");
} => "related_documents[0].series_number", "The DAM regime is not allowed for reason 13.");
rejects!(rejects_reason_13_dam_with_wrong_regime: f("other_reason"), |i| {
    i["related_documents"] = json!([{ "type": "50", "series_number": "118-2026-10-1" }]);
} => "related_documents[0].series_number", "The DAM regime is not allowed for reason 13.");
rejects!(rejects_malformed_cargo_manifest_number: f("foreign_goods_manifest"), |i| {
    i["related_documents"][0]["series_number"] = json!("01-118-2-2026-123");
} => "related_documents[0].series_number", "The cargo manifest number must look like 01-118-1-2026-123.");
rejects!(rejects_cargo_manifest_way_not_matching_airport: f("foreign_goods_manifest"), |i| {
    i["port"] = json!({ "type": "2", "code": "LIM", "name": "Jorge Chávez" });
} => "related_documents[0].series_number", "The cargo manifest number must look like 01-118-1-2026-123.");
rejects!(rejects_non_numeric_port_order: f("foreign_goods_port_order"), |i| {
    i["related_documents"][0]["series_number"] = json!("ABC");
} => "related_documents[0].series_number", "The port delivery order number must be numeric.");
rejects!(rejects_authorization_number_with_spaces: f("private_sale"), |i| {
    push(&mut i["related_documents"], json!({ "type": "71", "series_number": "RES 123" }));
} => "related_documents[1].series_number", "The authorization number must have up to 100 characters and no spaces.");
rejects!(rejects_related_invoice_without_issuer_ruc: f("private_sale"), |i| {
    remove(&mut i["related_documents"][0], "issuer_ruc");
} => "related_documents[0].issuer_ruc", "The issuer RUC of the related document is required.");
rejects!(rejects_malformed_related_issuer_ruc: f("private_sale"), |i| {
    i["related_documents"][0]["issuer_ruc"] = json!("2012345678");
} => "related_documents[0].issuer_ruc", "The related document issuer RUC must have 11 digits.");
rejects!(rejects_related_issuer_ruc_with_bad_check_digit: f("private_sale"), |i| {
    i["related_documents"][0]["issuer_ruc"] = json!("20123456789");
} => "related_documents[0].issuer_ruc", "The RUC check digit is invalid.");
rejects!(rejects_sale_invoice_from_another_issuer: f("private_sale"), |i| {
    i["related_documents"][0]["issuer_ruc"] = json!(OTHER);
} => "related_documents[0].issuer_ruc", "The related sales document must be issued by the sender.");
rejects!(rejects_related_despatch_from_another_issuer: f("private_sale"), |i| {
    push(&mut i["related_documents"], json!({ "type": "09", "series_number": "T001-5", "issuer_ruc": OTHER }));
} => "related_documents[1].issuer_ruc", "The related despatch advice must be issued by the sender.");
rejects!(rejects_purchase_settlement_from_another_issuer: f("purchase"), |i| {
    push(&mut i["related_documents"], json!({ "type": "04", "series_number": "L001-1", "issuer_ruc": OTHER }));
} => "related_documents[1].issuer_ruc", "The purchase settlement must be issued by the sender.");
rejects!(rejects_return_invoice_not_from_recipient: f("private_sale"), |i| {
    i["transfer"]["reason_code"] = json!("06");
} => "related_documents[0].issuer_ruc", "For returns, the related invoice must be issued by the recipient.");

// ── Recipient ────────────────────────────────────────────────────────────

rejects!(rejects_missing_recipient_document_type: f("private_sale"), |i| { remove(&mut i["recipient"], "document_type"); }
    => "recipient.document_type", "The recipient document type is required.");
rejects!(rejects_unknown_recipient_document_type: f("private_sale"), |i| { i["recipient"]["document_type"] = json!("9"); }
    => "recipient.document_type", "The recipient document type is not valid.");
rejects!(rejects_return_to_recipient_without_ruc: f("private_sale"), |i| {
    i["transfer"]["reason_code"] = json!("06");
    i["recipient"] = json!({ "document_type": "1", "document_number": "12345678", "name": "Ana Torres" });
} => "recipient.document_type", "For this transfer reason the recipient must be identified by RUC.");
rejects!(rejects_missing_recipient_document_number: f("private_sale"), |i| { remove(&mut i["recipient"], "document_number"); }
    => "recipient.document_number", "The recipient document number is required.");
rejects!(rejects_recipient_ruc_not_eleven_digits: f("private_sale"), |i| { i["recipient"]["document_number"] = json!("2060000000"); }
    => "recipient.document_number", "The recipient RUC must have 11 digits.");
rejects!(rejects_recipient_ruc_with_bad_check_digit: f("private_sale"), |i| { i["recipient"]["document_number"] = json!("20123456788"); }
    => "recipient.document_number", "The RUC check digit is invalid.");
rejects!(rejects_recipient_dni_not_eight_digits: f("private_sale"), |i| {
    i["recipient"]["document_type"] = json!("1");
    i["recipient"]["document_number"] = json!("1234567");
} => "recipient.document_number", "The recipient DNI must have 8 digits.");
rejects!(rejects_recipient_passport_with_spaces: f("private_sale"), |i| {
    i["recipient"]["document_type"] = json!("7");
    i["recipient"]["document_number"] = json!("AB 123");
} => "recipient.document_number", "The recipient document number must have up to 15 characters and no spaces.");
rejects!(rejects_sale_to_self: f("private_sale"), |i| { i["recipient"]["document_number"] = json!(ISSUER); }
    => "recipient.document_number", "The recipient cannot be the issuer for this transfer reason.");
rejects!(rejects_transfer_between_establishments_to_third_party: f("own_transfer"), |i| {
    i["recipient"]["document_number"] = json!(RECIPIENT);
} => "recipient.document_number", "For this transfer reason the recipient must be the issuer.");
rejects!(rejects_missing_recipient_name: f("private_sale"), |i| { remove(&mut i["recipient"], "name"); }
    => "recipient.name", "The recipient name is required.");
rejects!(rejects_recipient_name_too_long: f("private_sale"), |i| { i["recipient"]["name"] = json!("a".repeat(251)); }
    => "recipient.name", "The recipient name must be single-line text of up to 250 characters.");

// ── Supplier ─────────────────────────────────────────────────────────────

rejects!(rejects_supplier_on_sale: f("private_sale"), |i| {
    i["supplier"] = json!({ "document_type": "6", "document_number": OTHER, "name": "Supplier" });
} => "supplier", "Supplier data is only allowed for reasons 02, 07 and 13.");
rejects!(rejects_purchase_without_supplier: f("purchase"), |i| { remove(&mut i, "supplier"); }
    => "supplier.document_number", "A supplier is required for purchases and pickups of transformed goods.");
rejects!(rejects_supplier_without_document_type: f("purchase"), |i| { remove(&mut i["supplier"], "document_type"); }
    => "supplier.document_type", "The supplier document type is required.");
rejects!(rejects_purchase_supplier_with_passport_type_a: f("purchase"), |i| {
    i["supplier"]["document_type"] = json!("A");
} => "supplier.document_type", "The supplier document type is not valid for this transfer reason.");
rejects!(rejects_supplier_without_document_number: f("purchase"), |i| { remove(&mut i["supplier"], "document_number"); }
    => "supplier.document_number", "The supplier document number is required.");
rejects!(rejects_supplier_equal_to_issuer: f("purchase"), |i| { i["supplier"]["document_number"] = json!(ISSUER); }
    => "supplier.document_number", "The supplier cannot be the issuer.");
rejects!(rejects_supplier_not_matching_related_invoice: f("purchase"), |i| { i["supplier"]["document_number"] = json!(CARRIER); }
    => "supplier.document_number", "The supplier must be the issuer of a related invoice or receipt.");
rejects!(rejects_malformed_supplier_document_number: f("purchase"), |i| { i["supplier"]["document_number"] = json!("123"); }
    => "supplier.document_number", "The supplier document number has an invalid format.");
rejects!(rejects_supplier_without_name: f("purchase"), |i| { remove(&mut i["supplier"], "name"); }
    => "supplier.name", "The supplier name is required.");
rejects!(rejects_supplier_name_too_long: f("purchase"), |i| { i["supplier"]["name"] = json!("a".repeat(251)); }
    => "supplier.name", "The supplier name must be single-line text of up to 250 characters.");

// ── Buyer ────────────────────────────────────────────────────────────────

rejects!(rejects_buyer_on_sale: f("private_sale"), |i| {
    i["buyer"] = json!({ "document_type": "6", "document_number": OTHER, "name": "Buyer" });
} => "buyer", "Buyer data is only allowed for reasons 03 and 13.");
rejects!(rejects_third_party_sale_without_buyer: f("third_party_sale"), |i| { remove(&mut i, "buyer"); }
    => "buyer.document_number", "A buyer is required for sales with delivery to third parties.");
rejects!(rejects_buyer_without_document_type: f("third_party_sale"), |i| { remove(&mut i["buyer"], "document_type"); }
    => "buyer.document_type", "The buyer document type is required.");
rejects!(rejects_unknown_buyer_document_type: f("third_party_sale"), |i| { i["buyer"]["document_type"] = json!("Z"); }
    => "buyer.document_type", "The buyer document type is not valid.");
rejects!(rejects_buyer_without_document_number: f("third_party_sale"), |i| { remove(&mut i["buyer"], "document_number"); }
    => "buyer.document_number", "The buyer document number is required.");
rejects!(rejects_buyer_equal_to_issuer: f("third_party_sale"), |i| { i["buyer"]["document_number"] = json!(ISSUER); }
    => "buyer.document_number", "The buyer cannot be the issuer.");
rejects!(rejects_buyer_equal_to_recipient: f("third_party_sale"), |i| { i["buyer"]["document_number"] = json!(RECIPIENT); }
    => "buyer.document_number", "The buyer cannot be the recipient.");
rejects!(rejects_malformed_buyer_document_number: f("third_party_sale"), |i| { i["buyer"]["document_number"] = json!("123"); }
    => "buyer.document_number", "The buyer document number has an invalid format.");
rejects!(rejects_buyer_without_name: f("third_party_sale"), |i| { remove(&mut i["buyer"], "name"); }
    => "buyer.name", "The buyer name is required.");
rejects!(rejects_buyer_name_too_long: f("third_party_sale"), |i| { i["buyer"]["name"] = json!("a".repeat(251)); }
    => "buyer.name", "The buyer name must be single-line text of up to 250 characters.");

// ── Transfer reason ──────────────────────────────────────────────────────

rejects!(rejects_missing_reason_code: f("private_sale"), |i| { remove(&mut i["transfer"], "reason_code"); }
    => "transfer.reason_code", "The transfer reason is required.");
rejects!(rejects_unknown_reason_code: f("private_sale"), |i| { i["transfer"]["reason_code"] = json!("99"); }
    => "transfer.reason_code", "The transfer reason is not valid.");
rejects!(rejects_reason_other_without_description: f("other_reason"), |i| { remove(&mut i["transfer"], "reason_description"); }
    => "transfer.reason_description", "A description is required when the transfer reason is Other.");
rejects!(rejects_short_reason_description: f("other_reason"), |i| { i["transfer"]["reason_description"] = json!("ab"); }
    => "transfer.reason_description", "The transfer reason description must have 3 to 100 characters.");
rejects!(rejects_reason_description_without_letters: f("other_reason"), |i| { i["transfer"]["reason_description"] = json!("123 456"); }
    => "transfer.reason_description", "The transfer reason description must contain at least 3 letters.");
rejects!(rejects_reason_description_only_keyword: f("other_reason"), |i| { i["transfer"]["reason_description"] = json!("Otros"); }
    => "transfer.reason_description", "The transfer reason description must explain the reason, not repeat a generic keyword.");
rejects!(rejects_reason_description_only_repeated_keywords: f("other_reason"), |i| {
    i["transfer"]["reason_description"] = json!("Venta, venta y compra");
} => "transfer.reason_description", "The transfer reason description must explain the reason, not repeat a generic keyword.");

// ── Weights and packages ─────────────────────────────────────────────────

rejects!(rejects_missing_gross_weight: f("private_sale"), |i| { remove(&mut i["transfer"], "gross_weight"); }
    => "transfer.gross_weight", "The total gross weight is required.");
rejects!(rejects_gross_weight_with_four_decimals: f("private_sale"), |i| { i["transfer"]["gross_weight"] = json!("1.2345"); }
    => "transfer.gross_weight", "The gross weight must be positive with up to 12 digits and 3 decimals.");
rejects!(rejects_zero_gross_weight: f("private_sale"), |i| { i["transfer"]["gross_weight"] = json!("0"); }
    => "transfer.gross_weight", "The gross weight must be positive with up to 12 digits and 3 decimals.");
rejects!(rejects_gross_weight_with_thirteen_integer_digits: f("private_sale"), |i| { i["transfer"]["gross_weight"] = json!("1234567890123"); }
    => "transfer.gross_weight", "The gross weight must be positive with up to 12 digits and 3 decimals.");
rejects!(rejects_missing_weight_unit: f("private_sale"), |i| { remove(&mut i["transfer"], "weight_unit"); }
    => "transfer.weight_unit", "The weight unit is required.");
rejects!(rejects_weight_unit_lbr: f("private_sale"), |i| { i["transfer"]["weight_unit"] = json!("LBR"); }
    => "transfer.weight_unit", "The weight unit must be KGM or TNE.");
rejects!(rejects_gross_weight_with_port_order: f("foreign_goods_port_order"), |i| {
    i["transfer"]["gross_weight"] = json!("1");
    i["transfer"]["weight_unit"] = json!("KGM");
} => "transfer.gross_weight", "Gross weight is not allowed with a port delivery order.");
rejects!(rejects_items_gross_weight_on_sale: f("private_sale"), |i| { i["transfer"]["items_gross_weight"] = json!("1"); }
    => "transfer.items_gross_weight", "The selected items' gross weight is only allowed for imports, exports and foreign goods.");
rejects!(rejects_partial_export_without_items_gross_weight: f("export"), |i| { remove(&mut i["transfer"], "items_gross_weight"); }
    => "transfer.items_gross_weight", "Partial exports require the gross weight of the selected items.");
rejects!(rejects_items_gross_weight_with_port_order: f("foreign_goods_port_order"), |i| { i["transfer"]["items_gross_weight"] = json!("1"); }
    => "transfer.items_gross_weight", "The selected items' gross weight is not allowed with a port delivery order.");
rejects!(rejects_import_items_gross_weight_without_items: f("import_total"), |i| {
    i["transfer"]["indicators"] = json!([]);
    i["transfer"]["items_gross_weight"] = json!("1");
    i["items"] = json!([]);
} => "transfer.items_gross_weight", "The selected items' gross weight is not allowed when no items are listed.");
rejects!(rejects_malformed_items_gross_weight: f("export"), |i| { i["transfer"]["items_gross_weight"] = json!("-1"); }
    => "transfer.items_gross_weight", "The selected items' gross weight must be positive with up to 3 decimals.");
rejects!(rejects_weight_difference_reason_on_sale: f("private_sale"), |i| { i["transfer"]["weight_difference_reason"] = json!("Packaging"); }
    => "transfer.weight_difference_reason", "The weight difference reason is only allowed for imports, exports and foreign goods.");
rejects!(rejects_partial_export_without_weight_difference_reason: f("export"), |i| { remove(&mut i["transfer"], "weight_difference_reason"); }
    => "transfer.weight_difference_reason", "Partial exports require the reason for the weight difference.");
rejects!(rejects_weight_difference_reason_with_port_order: f("foreign_goods_port_order"), |i| {
    i["transfer"]["weight_difference_reason"] = json!("Packaging");
} => "transfer.weight_difference_reason", "The weight difference reason is not allowed with a port delivery order.");
rejects!(rejects_import_weight_difference_reason_without_items: f("import_total"), |i| {
    i["transfer"]["indicators"] = json!([]);
    i["transfer"]["weight_difference_reason"] = json!("Packaging");
    i["items"] = json!([]);
} => "transfer.weight_difference_reason", "The weight difference reason is not allowed when no items are listed.");
rejects!(rejects_long_weight_difference_reason: f("export"), |i| { i["transfer"]["weight_difference_reason"] = json!("a".repeat(251)); }
    => "transfer.weight_difference_reason", "The weight difference reason must be single-line text of up to 250 characters.");
rejects!(rejects_fractional_package_count: f("private_sale"), |i| { i["transfer"]["package_count"] = json!(1.5); }
    => "transfer.package_count", "The package count field has an invalid type: expected a positive integer.");
rejects!(rejects_package_count_with_fourteen_digits: f("private_sale"), |i| { i["transfer"]["package_count"] = json!(10_000_000_000_000_u64); }
    => "transfer.package_count", "The package count must be a whole number with up to 13 digits.");
rejects!(rejects_export_without_packages_or_container: f("export"), |i| { remove(&mut i["transfer"], "package_count"); }
    => "transfer.package_count", "The package count is required when no container is declared.");
rejects!(rejects_export_with_packages_and_container: f("export"), |i| {
    i["containers"] = json!([{ "number": "MSKU1234567", "seal": "SEAL1" }]);
} => "transfer.package_count", "Send either containers or a package count, not both.");
rejects!(rejects_package_count_with_port_order: f("foreign_goods_port_order"), |i| { i["transfer"]["package_count"] = json!(1); }
    => "transfer.package_count", "The package count is not allowed with a port delivery order.");
rejects!(rejects_total_import_without_packages: f("import_total"), |i| { remove(&mut i["transfer"], "package_count"); }
    => "transfer.package_count", "The package count is required for a total DAM transfer without containers.");
rejects!(rejects_partial_foreign_goods_without_packages: f("foreign_goods_manifest"), |i| {
    i["transfer"]["indicators"] = json!([]);
    i["related_documents"] = json!([{ "type": "50", "series_number": "118-2026-10-1" }]);
    i["containers"] = json!([]);
    i["items"] = json!([{ "description": "Spare parts", "quantity": "1", "unit_code": "U", "dam_number": "118-2026-10-1" }]);
} => "transfer.package_count", "The package count is required when no container is declared.");

// ── Containers ───────────────────────────────────────────────────────────

fn export_with_containers(containers: Value) -> Value {
    let mut i = f("export");
    remove(&mut i["transfer"], "package_count");
    i["containers"] = containers;
    i
}

accepts!(accepts_export_with_sealed_container: export_with_containers(json!([{ "number": "MSKU1234567", "seal": "SEAL1" }])), |i| {});
rejects!(rejects_three_containers: export_with_containers(json!([
    { "number": "C1", "seal": "S1" }, { "number": "C2", "seal": "S2" }, { "number": "C3", "seal": "S3" }
])), |i| {} => "containers", "At most two containers are allowed.");
rejects!(rejects_duplicate_container_number: export_with_containers(json!([
    { "number": "C1", "seal": "S1" }, { "number": "C1", "seal": "S2" }
])), |i| {} => "containers[1].number", "Container numbers must not repeat.");
rejects!(rejects_lowercase_container_number: export_with_containers(json!([{ "number": "msku1", "seal": "S1" }])), |i| {}
    => "containers[0].number", "The container number must have up to 17 uppercase letters, digits, - or /.");
rejects!(rejects_container_with_port_order: f("foreign_goods_port_order"), |i| { i["containers"] = json!([{ "number": "C1" }]); }
    => "containers", "Containers are not allowed with a port delivery order.");
rejects!(rejects_manifest_container_flag_without_container: f("foreign_goods_manifest"), |i| { i["containers"] = json!([]); }
    => "containers", "A cargo-manifest container transfer requires a container.");
rejects!(rejects_export_container_without_seal: export_with_containers(json!([{ "number": "C1" }])), |i| {}
    => "containers[0].seal", "A seal number is required for each container.");
rejects!(rejects_loaded_manifest_container_without_seal: f("foreign_goods_manifest"), |i| { remove(&mut i["containers"][0], "seal"); }
    => "containers[0].seal", "A seal number is required for a non-empty container.");
rejects!(rejects_duplicate_seal_number: export_with_containers(json!([
    { "number": "C1", "seal": "S1" }, { "number": "C2", "seal": "S1" }
])), |i| {} => "containers[1].seal", "Seal numbers must not repeat.");
rejects!(rejects_seal_with_port_order: f("foreign_goods_port_order"), |i| { i["containers"] = json!([{ "number": "C1", "seal": "S1" }]); }
    => "containers", "Containers are not allowed with a port delivery order.");
rejects!(rejects_seal_with_spaces: export_with_containers(json!([{ "number": "C1", "seal": "AB 12" }])), |i| {}
    => "containers[0].seal", "The seal number must use uppercase letters, digits and commas only.");

// ── Transport mode and dates ─────────────────────────────────────────────

rejects!(rejects_missing_transport_mode: f("private_sale"), |i| { remove(&mut i["transfer"], "transport_mode"); }
    => "transfer.transport_mode", "The transport mode is required.");
rejects!(rejects_unknown_transport_mode: f("private_sale"), |i| { i["transfer"]["transport_mode"] = json!("03"); }
    => "transfer.transport_mode", "The transport mode must be 01 (public) or 02 (private).");
rejects!(rejects_private_transport_without_start_date: f("private_sale"), |i| { remove(&mut i["transfer"], "start_date"); }
    => "transfer.start_date", "The transfer start date is required.");
rejects!(rejects_malformed_start_date: f("private_sale"), |i| { i["transfer"]["start_date"] = json!("2026/12/20"); }
    => "transfer.start_date", "The transfer start date must use the format YYYY-MM-DD.");
rejects!(rejects_start_date_before_issue_date: f("private_sale"), |i| { i["transfer"]["start_date"] = json!("2026-12-19"); }
    => "transfer.start_date", "The transfer start date cannot be before the issue date.");
rejects!(rejects_start_date_before_carrier_handover: f("public_sale_carrier_vehicles"), |i| {
    i["transfer"]["carrier_handover_date"] = json!("2026-12-22");
} => "transfer.start_date", "The transfer start date cannot be before the handover to the carrier.");
rejects!(rejects_public_transport_without_handover_date: f("public_sale"), |i| { remove(&mut i["transfer"], "carrier_handover_date"); }
    => "transfer.carrier_handover_date", "The date the goods are handed to the carrier is required for public transport.");
rejects!(rejects_handover_date_before_issue_date: f("public_sale"), |i| { i["transfer"]["carrier_handover_date"] = json!("2026-12-19"); }
    => "transfer.carrier_handover_date", "The carrier handover date cannot be before the issue date.");
rejects!(rejects_malformed_handover_date: f("public_sale"), |i| { i["transfer"]["carrier_handover_date"] = json!("20-12-2026"); }
    => "transfer.carrier_handover_date", "The carrier handover date must use the format YYYY-MM-DD.");
rejects!(rejects_handover_date_on_private_transport: f("private_sale"), |i| { i["transfer"]["carrier_handover_date"] = json!("2026-12-20"); }
    => "transfer.carrier_handover_date", "The carrier handover date is only allowed for public transport.");

// ── Indicators ───────────────────────────────────────────────────────────

rejects!(rejects_freight_payer_indicator: f("private_sale"), |i| {
    i["transfer"]["indicators"] = json!(["SUNAT_Envio_IndicadorPagadorFlete_Remitente"]);
} => "transfer.indicators[0]", "The indicator is not valid for a sender despatch advice.");
rejects!(rejects_duplicate_indicator: f("private_sale"), |i| {
    i["transfer"]["indicators"] = json!(["SUNAT_Envio_IndicadorRetornoVehiculoVacio", "SUNAT_Envio_IndicadorRetornoVehiculoVacio"]);
} => "transfer.indicators[1]", "Indicators must not repeat.");
rejects!(rejects_total_dam_indicator_on_sale: f("private_sale"), |i| { i["transfer"]["indicators"] = json!([TOTAL]); }
    => "transfer.indicators", "The total DAM/DS transfer indicator is only allowed for imports, exports and foreign goods.");
rejects!(rejects_total_dam_indicator_with_cargo_manifest: f("foreign_goods_manifest"), |i| { push(&mut i["transfer"]["indicators"], json!(TOTAL)); }
    => "transfer.indicators", "The total DAM/DS transfer indicator requires a DAM or DS.");
rejects!(rejects_carrier_vehicles_indicator_on_private_transport: f("private_sale"), |i| { i["transfer"]["indicators"] = json!([VCT]); }
    => "transfer.indicators", "The carrier vehicles and drivers indicator is not allowed for private transport.");
rejects!(rejects_carrier_vehicles_with_m1l_indicator: f("public_sale_carrier_vehicles"), |i| { push(&mut i["transfer"]["indicators"], json!(M1L)); }
    => "transfer.indicators", "The carrier vehicles and drivers indicator cannot be combined with the M1/L indicator.");
rejects!(rejects_carrier_vehicles_with_transshipment_indicator: f("public_sale_carrier_vehicles"), |i| {
    push(&mut i["transfer"]["indicators"], json!(TRANSSHIPMENT));
} => "transfer.indicators", "The carrier vehicles and drivers indicator cannot be combined with scheduled transshipment.");
rejects!(rejects_manifest_container_indicator_outside_reason_19: f("private_sale"), |i| { i["transfer"]["indicators"] = json!([MCC]); }
    => "transfer.indicators", "The cargo-manifest container indicator requires reason 19 and a cargo manifest.");

// ── Carrier ──────────────────────────────────────────────────────────────

rejects!(rejects_carrier_on_private_transport: f("private_sale"), |i| {
    i["carrier"] = json!({ "document_type": "6", "document_number": CARRIER, "name": "Fast Cargo" });
} => "carrier", "Carrier data is not allowed for private transport.");
rejects!(rejects_public_transport_without_carrier: f("public_sale"), |i| { remove(&mut i, "carrier"); }
    => "carrier.document_number", "The carrier RUC is required.");
rejects!(rejects_public_transport_without_carrier_type: f("public_sale"), |i| { remove(&mut i["carrier"], "document_type"); }
    => "carrier.document_type", "The carrier document type is required.");
rejects!(rejects_carrier_with_dni: f("public_sale"), |i| { i["carrier"]["document_type"] = json!("1"); }
    => "carrier.document_type", "The carrier must be identified by RUC.");
rejects!(rejects_public_transport_without_carrier_ruc: f("public_sale"), |i| { remove(&mut i["carrier"], "document_number"); }
    => "carrier.document_number", "The carrier RUC is required.");
rejects!(rejects_carrier_ruc_not_eleven_digits: f("public_sale"), |i| { i["carrier"]["document_number"] = json!("2050000000"); }
    => "carrier.document_number", "The carrier RUC must have 11 digits.");
rejects!(rejects_carrier_equal_to_issuer: f("public_sale"), |i| { i["carrier"]["document_number"] = json!(ISSUER); }
    => "carrier.document_number", "The carrier cannot be the issuer; use private transport instead.");
rejects!(rejects_public_transport_without_carrier_name: f("public_sale"), |i| { remove(&mut i["carrier"], "name"); }
    => "carrier.name", "The carrier name is required.");
rejects!(rejects_short_carrier_name: f("public_sale"), |i| { i["carrier"]["name"] = json!("AB"); }
    => "carrier.name", "The carrier name must have 3 to 250 characters.");
rejects!(rejects_public_transport_without_mtc_registration: f("public_sale"), |i| { remove(&mut i["carrier"], "mtc_registration"); }
    => "carrier.mtc_registration", "The carrier MTC registration number is required.");
rejects!(rejects_mtc_registration_with_dash: f("public_sale"), |i| { i["carrier"]["mtc_registration"] = json!("MTC-123"); }
    => "carrier.mtc_registration", "The MTC registration must have up to 20 uppercase letters or digits.");
rejects!(rejects_carrier_authorization_without_entity: f("public_sale"), |i| { i["carrier"]["authorization_number"] = json!("AUTH123"); }
    => "carrier.authorization_entity", "The authorization number and its issuing entity must be sent together.");

// ── Vehicles ─────────────────────────────────────────────────────────────

fn private_m1l() -> Value {
    let mut i = f("private_sale");
    i["transfer"]["indicators"] = json!([M1L]);
    i["drivers"] = json!([]);
    i
}

rejects!(rejects_private_transport_without_vehicle: f("private_sale"), |i| { i["vehicles"] = json!([]); }
    => "vehicles", "The vehicle plate is required.");
rejects!(rejects_vehicle_on_public_transport_without_indicator: f("public_sale"), |i| { i["vehicles"] = json!([{ "plate": "ABC123" }]); }
    => "vehicles", "Vehicle data is only allowed for public transport when the carrier vehicles indicator is set.");
rejects!(rejects_plate_with_dash: f("private_sale"), |i| { i["vehicles"][0]["plate"] = json!("AB-12"); }
    => "vehicles[0].plate", "The plate must have 6 to 8 uppercase letters or digits without dashes.");
rejects!(rejects_carrier_vehicle_without_tuc: f("public_sale_carrier_vehicles"), |i| { remove(&mut i["vehicles"][0], "registration_certificate"); }
    => "vehicles[0].registration_certificate", "The vehicle TUC or registration certificate is required.");
rejects!(rejects_tuc_on_public_transport_without_indicator: f("public_sale"), |i| {
    i["transfer"]["indicators"] = json!([M1L]);
    i["vehicles"] = json!([{ "plate": "ABC123", "registration_certificate": "TUC1234567" }]);
} => "vehicles[0].registration_certificate", "Vehicle registration data is not allowed without the carrier vehicles indicator.");
rejects!(rejects_short_tuc: f("public_sale_carrier_vehicles"), |i| { i["vehicles"][0]["registration_certificate"] = json!("TUC1"); }
    => "vehicles[0].registration_certificate", "The TUC or registration certificate must have 10 to 15 uppercase letters or digits.");
rejects!(rejects_vehicle_authorization_with_m1l: private_m1l(), |i| {
    i["vehicles"][0]["authorization_number"] = json!("AUTH123");
    i["vehicles"][0]["authorization_entity"] = json!("06");
} => "vehicles[0].authorization_number", "Vehicle authorizations are not allowed in this case.");
rejects!(rejects_vehicle_authorization_without_entity: f("private_sale"), |i| { i["vehicles"][0]["authorization_number"] = json!("AUTH123"); }
    => "vehicles[0].authorization_entity", "The authorization number and its issuing entity must be sent together.");
rejects!(rejects_short_vehicle_authorization_number: f("private_sale"), |i| {
    i["vehicles"][0]["authorization_number"] = json!("AB");
    i["vehicles"][0]["authorization_entity"] = json!("06");
} => "vehicles[0].authorization_number", "The vehicle authorization number must have 3 to 50 characters.");
rejects!(rejects_three_secondary_vehicles: f("private_sale"), |i| {
    i["vehicles"] = json!([{ "plate": "AAA111" }, { "plate": "BBB222" }, { "plate": "CCC333" }, { "plate": "DDD444" }]);
} => "vehicles", "At most two secondary vehicles are allowed.");
rejects!(rejects_secondary_vehicle_with_m1l: private_m1l(), |i| { push(&mut i["vehicles"], json!({ "plate": "BBB222" })); }
    => "vehicles[1]", "Secondary vehicles are not allowed in this case.");
rejects!(rejects_secondary_vehicle_tuc_without_indicator: f("public_sale"), |i| {
    i["transfer"]["indicators"] = json!([M1L]);
    i["vehicles"] = json!([{ "plate": "AAA111" }, { "plate": "BBB222", "registration_certificate": "TUC1234567" }]);
} => "vehicles[1]", "Secondary vehicles are not allowed in this case.");

// ── Drivers ──────────────────────────────────────────────────────────────

fn driver(number: &str, license: &str) -> Value {
    json!({ "document_type": "1", "document_number": number, "first_name": "Luis", "last_name": "Soto", "license_number": license })
}

rejects!(rejects_private_transport_without_driver: f("private_sale"), |i| { i["drivers"] = json!([]); }
    => "drivers", "A main driver is required.");
rejects!(rejects_driver_on_public_transport_without_indicator: f("public_sale"), |i| { i["drivers"] = json!([driver("12345678", "Q12345678")]); }
    => "drivers", "Driver data is not allowed in this case.");
rejects!(rejects_secondary_driver_with_m1l: private_m1l(), |i| {
    i["drivers"] = json!([driver("12345678", "Q12345678"), driver("87654321", "Q87654321")]);
} => "drivers", "Driver data is not allowed in this case.");
rejects!(rejects_three_secondary_drivers: f("private_sale"), |i| {
    i["drivers"] = json!([
        driver("11111111", "Q11111111"), driver("22222222", "Q22222222"),
        driver("33333333", "Q33333333"), driver("44444444", "Q44444444")
    ]);
} => "drivers", "At most two secondary drivers are allowed.");
rejects!(rejects_driver_without_document_type: f("private_sale"), |i| { remove(&mut i["drivers"][0], "document_type"); }
    => "drivers[0].document_type", "The driver document type is required.");
rejects!(rejects_driver_with_ruc: f("private_sale"), |i| { i["drivers"][0]["document_type"] = json!("6"); }
    => "drivers[0].document_type", "The driver document type must be a personal ID, not a RUC.");
rejects!(rejects_driver_without_document_number: f("private_sale"), |i| { remove(&mut i["drivers"][0], "document_number"); }
    => "drivers[0].document_number", "The driver document number is required.");
rejects!(rejects_driver_dni_with_seven_digits: f("private_sale"), |i| { i["drivers"][0]["document_number"] = json!("1234567"); }
    => "drivers[0].document_number", "The driver document number has an invalid format.");
rejects!(rejects_driver_without_first_name: f("private_sale"), |i| { remove(&mut i["drivers"][0], "first_name"); }
    => "drivers[0].first_name", "The driver first name is required.");
rejects!(rejects_driver_without_last_name: f("private_sale"), |i| { remove(&mut i["drivers"][0], "last_name"); }
    => "drivers[0].last_name", "The driver last name is required.");
rejects!(rejects_driver_name_with_line_break: f("private_sale"), |i| { i["drivers"][0]["first_name"] = json!("Juan\nCarlos"); }
    => "drivers[0].first_name", "Driver names must be single-line text of up to 250 characters.");
rejects!(rejects_driver_without_license: f("private_sale"), |i| { remove(&mut i["drivers"][0], "license_number"); }
    => "drivers[0].license_number", "The driver licence number is required.");
rejects!(rejects_license_with_eight_characters: f("private_sale"), |i| { i["drivers"][0]["license_number"] = json!("Q1234567"); }
    => "drivers[0].license_number", "The driver licence must have 9 or 10 uppercase letters or digits.");
rejects!(rejects_duplicate_secondary_driver_license: f("private_sale"), |i| {
    push(&mut i["drivers"], driver("22222222", "Q22222222"));
    push(&mut i["drivers"], driver("33333333", "Q22222222"));
} => "drivers[2].license_number", "Drivers must not be repeated.");
rejects!(rejects_secondary_driver_with_license_but_no_number: f("private_sale"), |i| {
    push(&mut i["drivers"], json!({ "license_number": "Q22222222", "first_name": "Ana", "last_name": "Ruiz" }));
} => "drivers[1].document_number", "The driver document number is required.");

// ── Origin ───────────────────────────────────────────────────────────────

rejects!(rejects_missing_origin_ubigeo: f("private_sale"), |i| { remove(&mut i["origin"], "ubigeo"); }
    => "origin.ubigeo", "The origin ubigeo is required.");
rejects!(rejects_origin_ubigeo_with_five_digits: f("private_sale"), |i| { i["origin"]["ubigeo"] = json!("15010"); }
    => "origin.ubigeo", "The origin ubigeo must have 6 digits.");
rejects!(rejects_unknown_origin_ubigeo: f("private_sale"), |i| { i["origin"]["ubigeo"] = json!("999999"); }
    => "origin.ubigeo", "The origin ubigeo does not exist.");
rejects!(rejects_reason_19_without_port: f("foreign_goods_manifest"), |i| { remove(&mut i, "port"); }
    => "port", "A port or airport is required for foreign goods transfers.");
rejects!(rejects_import_origin_ubigeo_not_matching_port: f("import_total"), |i| { i["origin"]["ubigeo"] = json!("150101"); }
    => "origin.ubigeo", "The origin ubigeo does not match the port or airport.");
rejects!(rejects_missing_origin_address: f("private_sale"), |i| { remove(&mut i["origin"], "address"); }
    => "origin.address", "The origin address is required.");
rejects!(rejects_origin_address_with_line_break: f("private_sale"), |i| { i["origin"]["address"] = json!("Av. Example\n123"); }
    => "origin.address", "The origin address must have 3 to 500 characters on one line.");
rejects!(rejects_origin_establishment_without_ruc: f("private_sale"), |i| { i["origin"]["establishment_code"] = json!("0000"); }
    => "origin.establishment_ruc", "The RUC that owns the origin establishment is required.");
rejects!(rejects_malformed_origin_establishment_ruc: f("own_transfer"), |i| { i["origin"]["establishment_ruc"] = json!("123"); }
    => "origin.establishment_ruc", "The origin establishment RUC must have 11 digits.");
rejects!(rejects_purchase_from_own_establishment: f("purchase"), |i| {
    i["origin"]["establishment_code"] = json!("0000");
    i["origin"]["establishment_ruc"] = json!(ISSUER);
} => "origin.establishment_ruc", "For this reason the origin establishment cannot belong to the issuer.");
rejects!(rejects_own_transfer_from_third_party_establishment: f("own_transfer"), |i| { i["origin"]["establishment_ruc"] = json!(OTHER); }
    => "origin.establishment_ruc", "For transfers between own establishments the origin must belong to the issuer.");
rejects!(rejects_own_transfer_without_origin_establishment: f("own_transfer"), |i| {
    remove(&mut i["origin"], "establishment_code");
    remove(&mut i["origin"], "establishment_ruc");
} => "origin.establishment_code", "The origin establishment code is required.");
rejects!(rejects_origin_establishment_code_with_letters: f("own_transfer"), |i| { i["origin"]["establishment_code"] = json!("00A1"); }
    => "origin.establishment_code", "The origin establishment code must have 4 digits.");
rejects!(rejects_origin_latitude_with_nine_decimals: f("private_sale"), |i| { i["origin"]["latitude"] = json!("-12.123456789"); }
    => "origin.latitude", "Coordinates must have up to 3 integer digits and 8 decimals.");

// ── Destination ──────────────────────────────────────────────────────────

rejects!(rejects_missing_destination_ubigeo: f("private_sale"), |i| { remove(&mut i["destination"], "ubigeo"); }
    => "destination.ubigeo", "The destination ubigeo is required.");
rejects!(rejects_destination_ubigeo_with_letters: f("private_sale"), |i| { i["destination"]["ubigeo"] = json!("15013A"); }
    => "destination.ubigeo", "The destination ubigeo must have 6 digits.");
rejects!(rejects_unknown_destination_ubigeo: f("private_sale"), |i| { i["destination"]["ubigeo"] = json!("150199"); }
    => "destination.ubigeo", "The destination ubigeo does not exist.");
rejects!(rejects_export_destination_ubigeo_not_matching_port: f("export"), |i| { i["destination"]["ubigeo"] = json!("150101"); }
    => "destination.ubigeo", "The destination ubigeo does not match the port.");
rejects!(rejects_missing_destination_address: f("private_sale"), |i| { remove(&mut i["destination"], "address"); }
    => "destination.address", "The destination address is required.");
rejects!(rejects_short_destination_address: f("private_sale"), |i| { i["destination"]["address"] = json!("AB"); }
    => "destination.address", "The destination address must have 3 to 500 characters on one line.");
rejects!(rejects_destination_establishment_without_ruc: f("private_sale"), |i| { i["destination"]["establishment_code"] = json!("0001"); }
    => "destination.establishment_ruc", "The RUC that owns the destination establishment is required.");
rejects!(rejects_malformed_destination_establishment_ruc: f("own_transfer"), |i| { i["destination"]["establishment_ruc"] = json!("123"); }
    => "destination.establishment_ruc", "The destination establishment RUC must have 11 digits.");
rejects!(rejects_sale_to_own_establishment: f("private_sale"), |i| {
    i["destination"]["establishment_code"] = json!("0001");
    i["destination"]["establishment_ruc"] = json!(ISSUER);
} => "destination.establishment_ruc", "For this reason the destination establishment cannot belong to the issuer.");
rejects!(rejects_own_transfer_to_third_party_establishment: f("own_transfer"), |i| { i["destination"]["establishment_ruc"] = json!(OTHER); }
    => "destination.establishment_ruc", "For transfers between own establishments the destination must belong to the issuer.");
rejects!(rejects_foreign_goods_destination_not_recipient: f("foreign_goods_manifest"), |i| { i["destination"]["establishment_ruc"] = json!(OTHER); }
    => "destination.establishment_ruc", "The destination establishment must belong to the recipient.");
rejects!(rejects_own_transfer_without_destination_establishment: f("own_transfer"), |i| {
    remove(&mut i["destination"], "establishment_code");
    remove(&mut i["destination"], "establishment_ruc");
} => "destination.establishment_code", "The destination establishment code is required.");
rejects!(rejects_itinerant_transfer_with_destination_establishment: f("itinerant_issuer"), |i| {
    i["destination"] = json!({ "establishment_code": "0001", "establishment_ruc": ISSUER });
} => "destination.establishment_code", "A destination establishment is not allowed for itinerant issuer transfers.");
rejects!(rejects_destination_establishment_code_with_three_digits: f("own_transfer"), |i| { i["destination"]["establishment_code"] = json!("001"); }
    => "destination.establishment_code", "The destination establishment code must have 4 digits.");
rejects!(rejects_destination_longitude_with_four_integer_digits: f("private_sale"), |i| { i["destination"]["longitude"] = json!("1234.5"); }
    => "destination.longitude", "Coordinates must have up to 3 integer digits and 8 decimals.");

// ── Port ─────────────────────────────────────────────────────────────────

rejects!(rejects_port_type_without_code: f("export"), |i| { remove(&mut i["port"], "code"); }
    => "port.code", "The port or airport code is required when a location type is given.");
rejects!(rejects_reason_19_port_type_without_code: f("foreign_goods_manifest"), |i| { remove(&mut i["port"], "code"); }
    => "port.code", "The port or airport code is required.");
rejects!(rejects_unknown_port_code: f("export"), |i| { i["port"]["code"] = json!("XXX"); }
    => "port.code", "The port code is not valid.");
rejects!(rejects_unknown_airport_code: f("import_total"), |i| { i["port"] = json!({ "type": "2", "code": "XXX", "name": "Unknown" }); }
    => "port.code", "The airport code is not valid.");
rejects!(rejects_port_code_without_type: f("export"), |i| { remove(&mut i["port"], "type"); }
    => "port.type", "The location type is required when a port or airport code is given.");
rejects!(rejects_port_type_three: f("export"), |i| { i["port"]["type"] = json!("3"); }
    => "port.type", "The location type must be 1 (port) or 2 (airport).");
rejects!(rejects_port_code_without_name: f("export"), |i| { remove(&mut i["port"], "name"); }
    => "port.name", "The port or airport name is required.");
rejects!(rejects_port_on_sale: f("private_sale"), |i| { i["port"] = json!({ "type": "1", "code": "CLL", "name": "Callao" }); }
    => "port", "A port or airport is only allowed for imports, exports and foreign goods.");

// ── Items ────────────────────────────────────────────────────────────────

rejects!(rejects_despatch_without_items: f("private_sale"), |i| { i["items"] = json!([]); }
    => "items", "At least one item is required.");
rejects!(rejects_more_than_9999_items: f("private_sale"), |i| {
    let item = i["items"][0].clone();
    i["items"] = Value::Array(vec![item; 10_000]);
} => "items", "A despatch advice can have at most 9999 items.");
rejects!(rejects_items_with_port_order: f("foreign_goods_port_order"), |i| {
    i["items"] = json!([{ "description": "Goods", "quantity": "1", "unit_code": "U" }]);
} => "items", "No items are allowed with a port delivery order.");
rejects!(rejects_item_without_quantity: f("private_sale"), |i| { remove(&mut i["items"][0], "quantity"); }
    => "items[0].quantity", "The item quantity is required.");
rejects!(rejects_item_quantity_with_eleven_decimals: f("private_sale"), |i| { i["items"][0]["quantity"] = json!("1.12345678901"); }
    => "items[0].quantity", "The item quantity must be positive with up to 12 digits and 10 decimals.");
rejects!(rejects_fractional_quantity_with_cargo_manifest: loose_manifest(), |i| { i["items"][0]["quantity"] = json!("1.5"); }
    => "items[0].quantity", "The item quantity must be a whole number for cargo manifest transfers.");
rejects!(rejects_zero_item_quantity: f("private_sale"), |i| { i["items"][0]["quantity"] = json!("0"); }
    => "items[0].quantity", "The item quantity must be greater than zero.");
rejects!(rejects_item_without_unit_code: f("private_sale"), |i| { remove(&mut i["items"][0], "unit_code"); }
    => "items[0].unit_code", "The item unit of measure is required.");
rejects!(rejects_unknown_item_unit_code: f("private_sale"), |i| { i["items"][0]["unit_code"] = json!("XXX"); }
    => "items[0].unit_code", "The item unit of measure is not a valid UN/ECE code.");
// UN/ECE retired these codes, but SUNAT's catalog 03 still lists them.
accepts!(accepts_retired_unit_codes_in_catalog_03: f("private_sale"), |i| {
    i["items"][0]["unit_code"] = json!("BX");
    i["items"][1]["unit_code"] = json!("PK");
});
// The reverse: a current UN/ECE code that catalog 03 does not have.
rejects!(rejects_unit_code_outside_catalog_03: f("private_sale"), |i| { i["items"][0]["unit_code"] = json!("NTU"); }
    => "items[0].unit_code", "The item unit of measure is not a valid UN/ECE code.");
rejects!(rejects_reason_other_unknown_unit_code: f("other_reason"), |i| { i["items"][0]["unit_code"] = json!("XXX"); }
    => "items[0].unit_code", "The item unit of measure is not valid for this transfer.");
rejects!(rejects_export_item_unit_outside_catalog_65: f("export"), |i| { i["items"][0]["unit_code"] = json!("NIU"); }
    => "items[0].unit_code", "The item unit of measure must be a customs (catalog 65) unit.");
rejects!(rejects_cargo_manifest_item_unit_not_u: loose_manifest(), |i| { i["items"][0]["unit_code"] = json!("NIU"); }
    => "items[0].unit_code", "The item unit of measure must be U for cargo manifest transfers.");
rejects!(rejects_item_without_description: f("private_sale"), |i| { remove(&mut i["items"][0], "description"); }
    => "items[0].description", "The item description is required.");
rejects!(rejects_item_description_with_two_characters: f("private_sale"), |i| { i["items"][0]["description"] = json!("AB"); }
    => "items[0].description", "The item description must have 3 to 500 characters.");
rejects!(rejects_item_code_longer_than_30: f("private_sale"), |i| { i["items"][0]["code"] = json!("A".repeat(31)); }
    => "items[0].code", "The item code must have up to 30 characters on one line.");
rejects!(rejects_normalized_good_without_product_code: normalized_good(), |i| { remove(&mut i["items"][0], "sunat_product_code"); }
    => "items[0].sunat_product_code", "Normalized goods require a SUNAT product code.");
rejects!(rejects_product_code_with_letters: f("private_sale"), |i| { i["items"][0]["sunat_product_code"] = json!("ABC"); }
    => "items[0].sunat_product_code", "The SUNAT product code must be numeric with up to 8 digits.");
rejects!(rejects_normalized_good_with_unlisted_product_code: normalized_good(), |i| { i["items"][0]["sunat_product_code"] = json!("43211503"); }
    => "items[0].sunat_product_code", "The product code is not a normalized good.");
rejects!(rejects_gtin_longer_than_14: f("private_sale"), |i| { i["items"][0]["gtin"] = json!("123456789012345"); }
    => "items[0].gtin", "The GTIN must have up to 14 characters.");
rejects!(rejects_gtin_with_invalid_length: f("private_sale"), |i| { i["items"][0]["gtin"] = json!("12345"); }
    => "items[0].gtin", "The GTIN must have 8, 12, 13 or 14 digits.");
rejects!(rejects_normalized_good_without_tariff_code: normalized_good(), |i| { remove(&mut i["items"][0], "tariff_code"); }
    => "items[0].tariff_code", "Normalized goods require a tariff heading.");
rejects!(rejects_tariff_code_with_dots: f("private_sale"), |i| { i["items"][0]["tariff_code"] = json!("1701.13.00"); }
    => "items[0].tariff_code", "The tariff heading must be numeric with up to 10 digits.");
rejects!(rejects_normalized_good_with_unlisted_tariff_code: normalized_good(), |i| { i["items"][0]["tariff_code"] = json!("8471300000"); }
    => "items[0].tariff_code", "The tariff heading is not a normalized good.");
rejects!(rejects_normalized_good_flag_two: f("private_sale"), |i| { i["items"][0]["normalized_good"] = json!(2); }
    => "items[0].normalized_good", "The normalized good field has an invalid type: expected a boolean.");
rejects!(rejects_normalized_good_without_deposit_certificate: normalized_good(), |i| { i["related_documents"].as_array_mut().unwrap().pop(); }
    => "related_documents", "Normalized goods require an IVAP or withholding deposit certificate.");
rejects!(rejects_partial_export_item_without_dam_number: f("export"), |i| { remove(&mut i["items"][0], "dam_number"); }
    => "items[0].dam_number", "Partial exports require the DAM number on each item.");
rejects!(rejects_partial_export_item_without_dam_series: f("export"), |i| { remove(&mut i["items"][0], "dam_series"); }
    => "items[0].dam_series", "Partial exports require the DAM series on each item.");
rejects!(rejects_malformed_item_dam_number: f("export"), |i| { i["items"][0]["dam_number"] = json!("118-2026-40"); }
    => "items[0].dam_number", "The item DAM number must look like 118-2026-40-123456.");
rejects!(rejects_item_dam_not_in_related_documents: f("export"), |i| { i["items"][0]["dam_number"] = json!("118-2026-40-999"); }
    => "items[0].dam_number", "The item DAM number must be one of the related DAM or DS.");
rejects!(rejects_dam_series_with_five_digits: f("export"), |i| { i["items"][0]["dam_series"] = json!("12345"); }
    => "items[0].dam_series", "The DAM series must be numeric with up to 4 digits.");

// ── Cargo manifest items ─────────────────────────────────────────────────

rejects!(rejects_manifest_item_without_container: f("foreign_goods_manifest"), |i| { remove(&mut i["items"][0], "manifest_container"); }
    => "items[0].manifest_container", "The cargo manifest container is required on each item.");
rejects!(rejects_manifest_item_without_transport_document: f("foreign_goods_manifest"), |i| { remove(&mut i["items"][0], "manifest_transport_document"); }
    => "items[0].manifest_transport_document", "The cargo manifest transport document is required on each item.");
rejects!(rejects_manifest_item_without_line_number: f("foreign_goods_manifest"), |i| { remove(&mut i["items"][0], "manifest_line"); }
    => "items[0].manifest_line", "The cargo manifest line number is required on each item.");
rejects!(rejects_loaded_manifest_item_without_seal: f("foreign_goods_manifest"), |i| { remove(&mut i["items"][0], "manifest_seal"); }
    => "items[0].manifest_seal", "The seal is required for a non-empty manifest container.");
rejects!(rejects_manifest_item_without_empty_flag: f("foreign_goods_manifest"), |i| { remove(&mut i["items"][0], "empty_container"); }
    => "items[0].empty_container", "The empty-container flag is required on each item.");
rejects!(rejects_manifest_item_data_on_sale: f("private_sale"), |i| { i["items"][0]["manifest_line"] = json!("1"); }
    => "items[0].manifest_line", "Cargo manifest item data is only allowed for reason 19.");
rejects!(rejects_lowercase_manifest_transport_document: f("foreign_goods_manifest"), |i| { i["items"][0]["manifest_transport_document"] = json!("bl-1"); }
    => "items[0].manifest_transport_document", "The manifest transport document must have up to 25 uppercase letters, digits, /, \\ or -.");
rejects!(rejects_manifest_line_with_leading_zero: f("foreign_goods_manifest"), |i| { i["items"][0]["manifest_line"] = json!("01"); }
    => "items[0].manifest_line", "The manifest line number must be a positive number without leading zeros.");
rejects!(rejects_duplicate_manifest_line: loose_manifest(), |i| {
    let item = i["items"][0].clone();
    push(&mut i["items"], item);
} => "items[1].manifest_line", "Manifest line and transport document must not repeat.");
rejects!(rejects_duplicate_manifest_line_and_container: f("foreign_goods_manifest"), |i| {
    let item = i["items"][0].clone();
    push(&mut i["items"], item);
} => "items[1].manifest_line", "Manifest line, transport document and container must not repeat.");
rejects!(rejects_malformed_manifest_container: f("foreign_goods_manifest"), |i| { i["items"][0]["manifest_container"] = json!("msku"); }
    => "items[0].manifest_container", "The manifest container must have up to 17 uppercase letters, digits, - or /.");
rejects!(rejects_item_container_not_declared: f("foreign_goods_manifest"), |i| { i["items"][0]["manifest_container"] = json!("OTHER123"); }
    => "items[0].manifest_container", "The item container must be one of the declared containers.");
rejects!(rejects_malformed_item_seal: f("foreign_goods_manifest"), |i| { i["items"][0]["manifest_seal"] = json!("seal 1"); }
    => "items[0].manifest_seal", "The item seal must use uppercase letters, digits and commas only.");
rejects!(rejects_empty_container_flag_two: f("foreign_goods_manifest"), |i| { i["items"][0]["empty_container"] = json!(2); }
    => "items[0].empty_container", "The empty container field has an invalid type: expected a boolean.");

// ── Collection and context ───────────────────────────────────────────────

#[laravel::test]
fn collects_every_error_instead_of_stopping_at_the_first() {
    let mut i = f("private_sale");
    i["series"] = json!("F001");
    i["origin"]["ubigeo"] = json!("999999");
    i["items"][0]["unit_code"] = json!("XXX");

    let errors = errors_with(&i, &issuer());

    for path in ["series", "origin.ubigeo", "items[0].unit_code"] {
        assert!(errors.0.contains_key(path), "missing {path}: {errors:#?}");
    }
}

#[laravel::test]
fn context_has_canonical_decimals_and_related_descriptions() {
    let doc = find("sender")
        .unwrap()
        .prepare(&f("private_sale"), &issuer(), now())
        .unwrap();

    assert_eq!(doc.context["transfer"]["gross_weight"], "12.5");
    assert_eq!(doc.context["items"][1]["quantity"], "5");
    assert_eq!(doc.context["related_documents"][0]["description"], "Factura");
}
