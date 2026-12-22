//! SUNAT validation rules for the sender despatch advice (GRE Remitente).
//!
//! Each check cites the SUNAT return code it prevents; the full table lives in
//! `docs/sunat/gre-validation-rules.md`. All errors are collected, never just the first.

use std::collections::HashSet;
use std::str::FromStr;
use std::sync::LazyLock;

use jiff::civil::{Date, DateTime, Time};
use regex::Regex;
use rust_decimal::Decimal;
use serde_json::Value;

use super::{Carrier, DespatchAdviceInput, Driver, Item, Location, Party, RelatedDocument, Vehicle};
use crate::sunat::documents::catalogs::{self, DNI, IDENTITY_DOCUMENT_TYPES, RUC};
use crate::sunat::documents::{Issuer, ValidationErrors, parse_decimal};

const M1L: &str = "SUNAT_Envio_IndicadorTrasladoVehiculoM1L";
const TRANSSHIPMENT: &str = "SUNAT_Envio_IndicadorTransbordoProgramado";
const TOTAL: &str = "SUNAT_Envio_IndicadorTrasladoTotalDAMoDS";
const VCT: &str = "SUNAT_Envio_IndicadorVehiculoConductoresTransp";
const MCC: &str = "SUNAT_Envio_IndicadorTrasladoContenedorManifiestoCarga";

/// Validates a sender despatch advice. `now` is the current date and time in Lima.
pub fn validate_sender(input: &DespatchAdviceInput, issuer: &Issuer, now: DateTime) -> Result<(), ValidationErrors> {
    let mut v = Validator::new(input, issuer, now);
    v.header();
    v.issuer();
    v.related_documents();
    v.recipient();
    v.supplier();
    v.buyer();
    v.transfer();
    v.weights_and_packages();
    v.containers();
    v.indicators();
    v.carrier();
    v.vehicles();
    v.drivers();
    v.origin();
    v.destination();
    v.port();
    v.items();
    v.errors.into_result()
}

struct Validator<'a> {
    input: &'a DespatchAdviceInput,
    issuer: &'a Issuer,
    now: DateTime,
    errors: ValidationErrors,
    reason: &'a str,
    mode: &'a str,
    issue_date: Option<Date>,
}

impl<'a> Validator<'a> {
    fn new(input: &'a DespatchAdviceInput, issuer: &'a Issuer, now: DateTime) -> Self {
        let t = &input.transfer;
        Self {
            input,
            issuer,
            now,
            errors: ValidationErrors::default(),
            reason: t.reason_code.as_deref().unwrap_or(""),
            mode: t.transport_mode.as_deref().unwrap_or(""),
            issue_date: parse_date(&input.issue_date),
        }
    }

    fn err(&mut self, path: impl Into<String>, msg: &str) {
        self.errors.add(path, msg);
    }

    fn has(&self, indicator: &str) -> bool {
        self.input.transfer.indicators.iter().any(|i| i == indicator)
    }

    fn has_related(&self, code: &str) -> bool {
        self.input
            .related_documents
            .iter()
            .any(|d| d.document_type.as_deref() == Some(code))
    }

    fn reason_in(&self, codes: &[&str]) -> bool {
        codes.contains(&self.reason)
    }

    fn public(&self) -> bool {
        self.mode == catalogs::PUBLIC_TRANSPORT
    }

    fn private(&self) -> bool {
        self.mode == catalogs::PRIVATE_TRANSPORT
    }

    fn total(&self) -> bool {
        self.has(TOTAL)
    }

    fn customs(&self) -> bool {
        self.has_related("50") || self.has_related("52")
    }

    fn port_order(&self) -> bool {
        self.reason == "19" && self.has_related("92")
    }

    fn manifest(&self) -> bool {
        self.reason == "19" && self.has_related("91")
    }

    fn mcc(&self) -> bool {
        self.has(MCC)
    }

    /// Vehicles and drivers are mandatory: private transport, or public with the
    /// carrier vehicles indicator, and never with M1/L vehicles.
    fn crew_required(&self) -> bool {
        !self.has(M1L) && (self.private() || (self.public() && self.has(VCT)))
    }

    /// Driver and secondary vehicle data must not be sent.
    fn crew_forbidden(&self) -> bool {
        self.has(M1L) || (self.public() && !self.has(VCT))
    }

    fn is_issuer(&self, party: &Party) -> bool {
        party.document_type.as_deref() == Some(RUC)
            && party.document_number.as_deref() == Some(self.issuer.ruc.as_str())
    }

    fn port_ubigeo(&self) -> Option<&'static str> {
        let port = self.input.port.as_ref()?;
        let code = port.code.as_deref()?;
        match port.port_type.as_deref()? {
            "1" => catalogs::port_ubigeo(code),
            "2" => catalogs::airport_ubigeo(code),
            _ => None,
        }
    }

    // ── Header ────────────────────────────────────────────────────────────

    fn header(&mut self) {
        let input = self.input;
        if !SERIES.is_match(&input.series) {
            self.err(
                "series",
                "The series must be T followed by 3 uppercase letters or digits.",
            );
        }
        if !(1..=99_999_999).contains(&input.number) {
            self.err("number", "The number must have 1 to 8 digits.");
        }

        let today = self.now.date();
        match self.issue_date {
            None => self.err("issue_date", "The issue date must use the format YYYY-MM-DD."),
            Some(date) if date > today => self.err("issue_date", "The issue date is outside the allowed range."),
            Some(date) if date < today.yesterday().expect("valid date") => {
                self.err("issue_date", "The issue date cannot be more than one day in the past.")
            }
            Some(_) => {}
        }

        match input.issue_time.as_deref() {
            None => self.err("issue_time", "The issue time is required."),
            Some(time) => match parse_time(time) {
                None => self.err("issue_time", "The issue time must use the format hh:mm:ss."),
                Some(time) => {
                    if self.issue_date.is_some_and(|d| d.to_datetime(time) > self.now) {
                        self.err("issue_time", "The issue date and time cannot be in the future.");
                    }
                }
            },
        }

        if let Some(note) = &input.note {
            if has_line_break(note) {
                self.err("note", "The note must not contain line breaks or tabs.");
            } else if !text(note, 1, 250) {
                self.err("note", "The note must be single-line text of up to 250 characters.");
            }
        }
    }

    fn issuer(&mut self) {
        let issuer = self.issuer;
        if !digits(&issuer.ruc, 11) {
            self.err("issuer.ruc", "The issuer RUC must have 11 digits.");
        } else if !ruc_check_digit(&issuer.ruc) {
            self.err("issuer.ruc", "The RUC check digit is invalid.");
        }
        if issuer.name.trim().is_empty() {
            self.err("issuer.name", "The issuer name is required.");
        } else if !text(&issuer.name, 1, 250) {
            self.err(
                "issuer.name",
                "The issuer name must be single-line text of up to 250 characters.",
            );
        }

        if let Some(auth) = &self.input.issuer {
            self.authorization(
                "issuer",
                auth.authorization_number.as_deref(),
                auth.authorization_entity.as_deref(),
                "The issuer special authorization number must have 3 to 50 characters.",
            );
        }
    }

    /// Special authorization number + catalog D-37 entity, always sent together.
    fn authorization(&mut self, path: &str, number: Option<&str>, entity: Option<&str>, length_msg: &str) {
        if let Some(number) = number
            && !text(number, 3, 50)
        {
            self.err(format!("{path}.authorization_number"), length_msg);
        }
        match (number, entity) {
            (Some(_), None) | (None, Some(_)) => self.err(
                format!("{path}.authorization_entity"),
                "The authorization number and its issuing entity must be sent together.",
            ),
            _ => {}
        }
        if let Some(entity) = entity
            && !catalogs::is_authorization_entity(entity)
        {
            self.err(
                format!("{path}.authorization_entity"),
                "The authorization entity code is not valid.",
            );
        }
    }

    // ── Related documents ─────────────────────────────────────────────────

    fn related_documents(&mut self) {
        let docs = &self.input.related_documents;
        let reason = self.reason;
        let mut seen = HashSet::new();

        for (i, doc) in docs.iter().enumerate() {
            let path = format!("related_documents[{i}]");
            let (Some(code), Some(number)) = (doc.document_type.as_deref(), doc.series_number.as_deref()) else {
                if doc.document_type.is_none() {
                    self.err(format!("{path}.type"), "The related document type is required.");
                }
                if doc.series_number.is_none() {
                    self.err(
                        format!("{path}.series_number"),
                        "The related document number is required.",
                    );
                }
                continue;
            };

            if catalogs::related_document_description(code).is_none() {
                self.err(
                    format!("{path}.type"),
                    "The related document type is not valid for a sender despatch advice.",
                );
                continue;
            }
            if !seen.insert((code, number)) {
                self.err(&path, "Related documents must not be duplicated.");
            }

            let type_path = format!("{path}.type");
            if self.reason_in(&["08", "09"]) && !["09", "49", "50", "52", "80"].contains(&code) {
                self.err(
                    &type_path,
                    "This related document type is not allowed for imports or exports.",
                );
            }
            if reason == "13" && code == "52" {
                self.err(&type_path, "A simplified declaration is not allowed for reason 13.");
            }
            if !self.reason_in(&["08", "09", "13", "19"]) && ["50", "52"].contains(&code) {
                self.err(
                    &type_path,
                    "Customs declarations are only allowed for reasons 08, 09, 13 or 19.",
                );
            }
            if reason != "19" && ["91", "92"].contains(&code) {
                self.err(
                    &type_path,
                    "Cargo manifests and port orders are only allowed for reason 19.",
                );
            }
            if reason == "19" && !["50", "52", "91", "92"].contains(&code) {
                self.err(&type_path, "This related document type is not allowed for reason 19.");
            }
            if reason == "13" && self.has_related("50") && code != "50" {
                self.err(
                    &type_path,
                    "A DAM cannot be combined with other related document types.",
                );
            }

            self.related_number(&path, code, number);
            self.related_issuer(&path, code, doc);
        }

        let count = |code: &str| docs.iter().filter(|d| d.document_type.as_deref() == Some(code)).count();
        if self.reason_in(&["08", "09"]) && !self.customs() {
            self.err(
                "related_documents",
                "Imports and exports require a DAM or DS related document.",
            );
        }
        if reason == "19" {
            if !(self.customs() || self.has_related("91") || self.has_related("92")) {
                self.err(
                    "related_documents",
                    "Reason 19 requires a DAM, DS, cargo manifest or port delivery order.",
                );
            }
            if count("91") > 1 {
                self.err("related_documents", "Only one cargo manifest is allowed.");
            }
            if count("92") > 1 {
                self.err("related_documents", "Only one port delivery order is allowed.");
            }
            if self.has_related("91") && self.customs() {
                self.err(
                    "related_documents",
                    "A cargo manifest cannot be combined with a DAM or DS.",
                );
            }
            if self.has_related("92") && (self.customs() || self.has_related("91")) {
                self.err(
                    "related_documents",
                    "A port delivery order cannot be combined with other customs documents.",
                );
            }
        }
        if (self.has_related("49") || self.has_related("80"))
            && !self.total()
            && !self.input.items.iter().any(|i| i.tariff_code.is_some())
        {
            self.err(
                "related_documents",
                "A deposit certificate requires at least one item with a tariff heading.",
            );
        }
    }

    fn related_number(&mut self, path: &str, code: &str, number: &str) {
        let path = format!("{path}.series_number");
        let (pattern, msg): (&Regex, &str) = match code {
            "01" => (&INVOICE, "The invoice number must look like F001-123."),
            "03" => (&RECEIPT, "The sales receipt number must look like B001-123."),
            "04" => (&SETTLEMENT, "The purchase settlement number must look like L001-123."),
            "09" => (&DESPATCH, "The related despatch advice number must look like T001-123."),
            "12" => (
                &TICKET,
                "The ticket number must be series-number with up to 20 characters each.",
            ),
            "48" => (
                &OPERATIONS_VOUCHER,
                "The operations voucher number must be 4-digit series and 7-digit number.",
            ),
            "49" | "80" => (
                &DEPOSIT,
                "The deposit certificate number must be numeric with up to 15 digits.",
            ),
            "81" => (&SCOP, "The SCOP code must have up to 20 letters or digits."),
            "50" | "52" => return self.customs_number(&path, code, number),
            "91" => (
                &CARGO_MANIFEST,
                "The cargo manifest number must look like 01-118-1-2026-123.",
            ),
            "92" => (&PORT_ORDER, "The port delivery order number must be numeric."),
            _ => (
                &AUTHORIZATION_DOC,
                "The authorization number must have up to 100 characters and no spaces.",
            ),
        };
        let positive = !matches!(code, "01" | "03" | "04" | "09" | "48" | "49" | "80")
            || number.rsplit('-').next().is_some_and(|n| n.bytes().any(|b| b != b'0'));
        if !pattern.is_match(number) || !positive {
            self.err(&path, msg);
            return;
        }

        if code == "91" {
            let way = number.split('-').nth(2);
            let expected = match self.input.port.as_ref().and_then(|p| p.port_type.as_deref()) {
                Some("1") => Some("1"),
                Some("2") => Some("4"),
                _ => None,
            };
            if expected.is_some() && way != expected {
                self.err(&path, "The cargo manifest number must look like 01-118-1-2026-123.");
            }
        }
    }

    /// DAM (50) and DS (52) numbers: customs office-year-regime-correlative.
    fn customs_number(&mut self, path: &str, code: &str, number: &str) {
        if self.reason == "13" && code == "50" {
            let ok =
                REASON_13_DAM.is_match(number) || (DAM.is_match(number) && REASON_13_REGIMES.contains(&regime(number)));
            if !ok {
                self.err(path, "The DAM regime is not allowed for reason 13.");
            }
            return;
        }
        if !DAM.is_match(number) {
            self.err(path, "The DAM or DS number must look like 118-2026-10-123456.");
            return;
        }
        let regime = regime(number);
        let (allowed, msg): (&[&str], &str) = match (self.reason, code) {
            ("08", "50") => (&["10"], "The customs regime does not match an import."),
            ("08", "52") => (&["18"], "The customs regime does not match an import."),
            ("09", "50") => (&["40"], "The customs regime does not match an export."),
            ("09", "52") => (&["48"], "The customs regime does not match an export."),
            ("19", "50") => (
                &["10", "20", "21", "30", "36", "70", "80"],
                "The customs regime does not match a transfer of foreign goods.",
            ),
            ("19", "52") => (
                &["18"],
                "The customs regime does not match a transfer of foreign goods.",
            ),
            _ => return,
        };
        if !allowed.contains(&regime) {
            self.err(path, msg);
        }
    }

    fn related_issuer(&mut self, path: &str, code: &str, doc: &RelatedDocument) {
        let path = format!("{path}.issuer_ruc");
        let Some(ruc) = doc.issuer_ruc.as_deref() else {
            if ["01", "03", "04", "09", "12", "48", "92"].contains(&code) {
                self.err(&path, "The issuer RUC of the related document is required.");
            }
            return;
        };
        if !self.ruc(&path, ruc, "The related document issuer RUC must have 11 digits.") {
            return;
        }

        let sales = ["01", "03", "12"].contains(&code);
        let own = ruc == self.issuer.ruc;
        if self.reason_in(&["01", "03"]) && sales && !own {
            self.err(&path, "The related sales document must be issued by the sender.");
        }
        if code == "09" && !own {
            self.err(&path, "The related despatch advice must be issued by the sender.");
        }
        if self.reason == "02" && ["04", "48"].contains(&code) && !own {
            self.err(&path, "The purchase settlement must be issued by the sender.");
        }
        if self.reason == "06" && sales && self.input.recipient.document_number.as_deref() != Some(ruc) {
            self.err(
                &path,
                "For returns, the related invoice must be issued by the recipient.",
            );
        }
    }

    // ── Parties ───────────────────────────────────────────────────────────

    fn recipient(&mut self) {
        let recipient = &self.input.recipient;
        match recipient.document_type.as_deref() {
            None => self.err("recipient.document_type", "The recipient document type is required."),
            Some(t) if !IDENTITY_DOCUMENT_TYPES.contains(&t) => {
                self.err("recipient.document_type", "The recipient document type is not valid.")
            }
            Some(t) if t != RUC && self.reason_in(&["06", "17", "19"]) => self.err(
                "recipient.document_type",
                "For this transfer reason the recipient must be identified by RUC.",
            ),
            _ => {}
        }
        match recipient.document_number.as_deref() {
            None => self.err(
                "recipient.document_number",
                "The recipient document number is required.",
            ),
            Some(number) => {
                let doc_type = recipient.document_type.as_deref().unwrap_or_default();
                let msg = match doc_type {
                    RUC => "The recipient RUC must have 11 digits.",
                    DNI => "The recipient DNI must have 8 digits.",
                    _ => "The recipient document number must have up to 15 characters and no spaces.",
                };
                self.identity_number("recipient.document_number", doc_type, number, msg);
            }
        }

        if recipient.document_type.is_some() && recipient.document_number.is_some() {
            let is_issuer = self.is_issuer(recipient);
            if is_issuer && self.reason_in(&["01", "03", "05", "06", "09", "14", "17"]) {
                self.err(
                    "recipient.document_number",
                    "The recipient cannot be the issuer for this transfer reason.",
                );
            }
            if !is_issuer && self.reason_in(&["02", "04", "07", "18"]) {
                self.err(
                    "recipient.document_number",
                    "For this transfer reason the recipient must be the issuer.",
                );
            }
        }

        match recipient.name.as_deref() {
            None => self.err("recipient.name", "The recipient name is required."),
            Some(name) if !text(name, 1, 250) => self.err(
                "recipient.name",
                "The recipient name must be single-line text of up to 250 characters.",
            ),
            _ => {}
        }
    }

    fn supplier(&mut self) {
        let Some(supplier) = &self.input.supplier else {
            if self.reason_in(&["02", "07"]) {
                self.err(
                    "supplier.document_number",
                    "A supplier is required for purchases and pickups of transformed goods.",
                );
            }
            return;
        };
        if !self.reason_in(&["02", "07", "13"]) {
            self.err("supplier", "Supplier data is only allowed for reasons 02, 07 and 13.");
            return;
        }

        let (doc_type, number) = (supplier.document_type.as_deref(), supplier.document_number.as_deref());
        if number.is_some() && doc_type.is_none() {
            self.err("supplier.document_type", "The supplier document type is required.");
        }
        if let Some(t) = doc_type {
            let allowed: &[&str] = match self.reason {
                "02" => &["1", "4", "6", "7"],
                "07" => &["6"],
                _ => IDENTITY_DOCUMENT_TYPES,
            };
            if !allowed.contains(&t) {
                self.err(
                    "supplier.document_type",
                    "The supplier document type is not valid for this transfer reason.",
                );
            }
        }
        if number.is_none() && (doc_type.is_some() || supplier.name.is_some()) {
            self.err("supplier.document_number", "The supplier document number is required.");
        }
        if let Some(number) = number {
            self.identity_number(
                "supplier.document_number",
                doc_type.unwrap_or_default(),
                number,
                "The supplier document number has an invalid format.",
            );
            if self.reason_in(&["02", "07"]) {
                if self.is_issuer(supplier) {
                    self.err("supplier.document_number", "The supplier cannot be the issuer.");
                }
                let invoice_issuers: Vec<&str> = self
                    .input
                    .related_documents
                    .iter()
                    .filter(|d| matches!(d.document_type.as_deref(), Some("01" | "03" | "12")))
                    .filter_map(|d| d.issuer_ruc.as_deref())
                    .collect();
                let has_invoices = self
                    .input
                    .related_documents
                    .iter()
                    .any(|d| matches!(d.document_type.as_deref(), Some("01" | "03" | "12")));
                if has_invoices && !invoice_issuers.contains(&number) {
                    self.err(
                        "supplier.document_number",
                        "The supplier must be the issuer of a related invoice or receipt.",
                    );
                }
            }
            if supplier.name.is_none() {
                self.err("supplier.name", "The supplier name is required.");
            }
        }
        if let Some(name) = &supplier.name
            && !text(name, 1, 250)
        {
            self.err(
                "supplier.name",
                "The supplier name must be single-line text of up to 250 characters.",
            );
        }
    }

    fn buyer(&mut self) {
        let Some(buyer) = &self.input.buyer else {
            if self.reason == "03" {
                self.err(
                    "buyer.document_number",
                    "A buyer is required for sales with delivery to third parties.",
                );
            }
            return;
        };
        if !self.reason_in(&["03", "13"]) {
            self.err("buyer", "Buyer data is only allowed for reasons 03 and 13.");
            return;
        }

        let (doc_type, number) = (buyer.document_type.as_deref(), buyer.document_number.as_deref());
        if number.is_some() && doc_type.is_none() {
            self.err("buyer.document_type", "The buyer document type is required.");
        }
        if let Some(t) = doc_type
            && !IDENTITY_DOCUMENT_TYPES.contains(&t)
        {
            self.err("buyer.document_type", "The buyer document type is not valid.");
        }
        if number.is_none() && (doc_type.is_some() || buyer.name.is_some()) {
            self.err("buyer.document_number", "The buyer document number is required.");
        }
        if let Some(number) = number {
            self.identity_number(
                "buyer.document_number",
                doc_type.unwrap_or_default(),
                number,
                "The buyer document number has an invalid format.",
            );
            if self.reason == "03" {
                if self.is_issuer(buyer) {
                    self.err("buyer.document_number", "The buyer cannot be the issuer.");
                }
                let recipient = &self.input.recipient;
                if recipient.document_type.as_deref() == doc_type
                    && recipient.document_number.as_deref() == Some(number)
                {
                    self.err("buyer.document_number", "The buyer cannot be the recipient.");
                }
                if buyer.name.is_none() {
                    self.err("buyer.name", "The buyer name is required.");
                }
            }
        }
        if let Some(name) = &buyer.name
            && !text(name, 1, 250)
        {
            self.err(
                "buyer.name",
                "The buyer name must be single-line text of up to 250 characters.",
            );
        }
    }

    /// Document number by identity type: RUC 11 digits with a valid check digit,
    /// DNI 8 digits, anything else up to 15 characters without whitespace.
    fn identity_number(&mut self, path: &str, doc_type: &str, number: &str, format_msg: &str) {
        match doc_type {
            RUC => {
                self.ruc(path, number, format_msg);
            }
            DNI if !digits(number, 8) => self.err(path, format_msg),
            _ if !no_whitespace(number, 1, 15) => self.err(path, format_msg),
            _ => {}
        }
    }

    /// RUC format and check digit. Returns whether it is valid.
    fn ruc(&mut self, path: &str, ruc: &str, format_msg: &str) -> bool {
        if !digits(ruc, 11) {
            self.err(path, format_msg);
            false
        } else if !ruc_check_digit(ruc) {
            self.err(path, "The RUC check digit is invalid.");
            false
        } else {
            true
        }
    }

    // ── Transfer ──────────────────────────────────────────────────────────

    fn transfer(&mut self) {
        let t = &self.input.transfer;
        match t.reason_code.as_deref() {
            None => self.err("transfer.reason_code", "The transfer reason is required."),
            Some(code) if !catalogs::is_transfer_reason(code) => {
                self.err("transfer.reason_code", "The transfer reason is not valid.")
            }
            _ => {}
        }
        if self.reason == "13" {
            self.reason_description();
        }

        match t.transport_mode.as_deref() {
            None => self.err("transfer.transport_mode", "The transport mode is required."),
            Some("01" | "02") => {}
            Some(_) => self.err(
                "transfer.transport_mode",
                "The transport mode must be 01 (public) or 02 (private).",
            ),
        }

        let handover = t.carrier_handover_date.as_deref().map(parse_date);
        if let Some(None) = handover {
            self.err(
                "transfer.carrier_handover_date",
                "The carrier handover date must use the format YYYY-MM-DD.",
            );
        }
        let handover = handover.flatten();
        if self.public() {
            if t.carrier_handover_date.is_none() {
                self.err(
                    "transfer.carrier_handover_date",
                    "The date the goods are handed to the carrier is required for public transport.",
                );
            }
            if let (Some(h), Some(issue)) = (handover, self.issue_date)
                && h < issue
            {
                self.err(
                    "transfer.carrier_handover_date",
                    "The carrier handover date cannot be before the issue date.",
                );
            }
        } else if t.carrier_handover_date.is_some() {
            self.err(
                "transfer.carrier_handover_date",
                "The carrier handover date is only allowed for public transport.",
            );
        }

        let start = t.start_date.as_deref().map(parse_date);
        if let Some(None) = start {
            self.err(
                "transfer.start_date",
                "The transfer start date must use the format YYYY-MM-DD.",
            );
        }
        let start = start.flatten();
        let start_required = self.private() || (self.public() && self.has(VCT) && !self.has(M1L));
        if start_required && t.start_date.is_none() {
            self.err("transfer.start_date", "The transfer start date is required.");
        }
        if let Some(start) = start {
            if self.private() && self.issue_date.is_some_and(|issue| start < issue) {
                self.err(
                    "transfer.start_date",
                    "The transfer start date cannot be before the issue date.",
                );
            }
            if self.public() && self.has(VCT) && !self.has(M1L) && handover.is_some_and(|h| start < h) {
                self.err(
                    "transfer.start_date",
                    "The transfer start date cannot be before the handover to the carrier.",
                );
            }
        }
    }

    fn reason_description(&mut self) {
        let path = "transfer.reason_description";
        let Some(description) = self.input.transfer.reason_description.as_deref() else {
            return self.err(path, "A description is required when the transfer reason is Other.");
        };
        if !text(description, 3, 100) {
            self.err(path, "The transfer reason description must have 3 to 100 characters.");
        } else if description.chars().filter(|c| c.is_alphabetic()).count() < 3 {
            self.err(path, "The transfer reason description must contain at least 3 letters.");
        } else if only_keywords(description) {
            self.err(
                path,
                "The transfer reason description must explain the reason, not repeat a generic keyword.",
            );
        }
    }

    fn weights_and_packages(&mut self) {
        let t = &self.input.transfer;
        let port_order = self.port_order();
        let foreign_trade = self.reason_in(&["08", "09", "19"]);
        let partial_export = self.reason == "09" && !self.total();
        let import_without_items =
            self.reason == "08" && self.customs() && !self.total() && self.input.items.is_empty();

        match &t.gross_weight {
            None if !port_order => self.err("transfer.gross_weight", "The total gross weight is required."),
            Some(_) if port_order => self.err(
                "transfer.gross_weight",
                "Gross weight is not allowed with a port delivery order.",
            ),
            Some(weight) if !positive_decimal(weight, 12, 3) => self.err(
                "transfer.gross_weight",
                "The gross weight must be positive with up to 12 digits and 3 decimals.",
            ),
            _ => {}
        }
        match t.weight_unit.as_deref() {
            None if t.gross_weight.is_some() => self.err("transfer.weight_unit", "The weight unit is required."),
            Some(unit) if unit != "KGM" && unit != "TNE" => {
                self.err("transfer.weight_unit", "The weight unit must be KGM or TNE.")
            }
            _ => {}
        }

        let path = "transfer.items_gross_weight";
        match &t.items_gross_weight {
            Some(_) if !foreign_trade => self.err(
                path,
                "The selected items' gross weight is only allowed for imports, exports and foreign goods.",
            ),
            Some(_) if port_order => self.err(
                path,
                "The selected items' gross weight is not allowed with a port delivery order.",
            ),
            Some(_) if import_without_items => self.err(
                path,
                "The selected items' gross weight is not allowed when no items are listed.",
            ),
            Some(weight) if !positive_decimal(weight, 12, 3) => self.err(
                path,
                "The selected items' gross weight must be positive with up to 3 decimals.",
            ),
            None if partial_export => self.err(path, "Partial exports require the gross weight of the selected items."),
            _ => {}
        }

        let path = "transfer.weight_difference_reason";
        match t.weight_difference_reason.as_deref() {
            Some(_) if !foreign_trade => self.err(
                path,
                "The weight difference reason is only allowed for imports, exports and foreign goods.",
            ),
            Some(_) if port_order => self.err(
                path,
                "The weight difference reason is not allowed with a port delivery order.",
            ),
            Some(_) if import_without_items => self.err(
                path,
                "The weight difference reason is not allowed when no items are listed.",
            ),
            Some(reason) if !text(reason, 1, 250) => self.err(
                path,
                "The weight difference reason must be single-line text of up to 250 characters.",
            ),
            None if partial_export => self.err(path, "Partial exports require the reason for the weight difference."),
            _ => {}
        }

        let path = "transfer.package_count";
        let containers = !self.input.containers.is_empty();
        let customs_transfer = (foreign_trade && self.customs()) || self.manifest();
        match t.package_count {
            Some(n) if n >= 10_u64.pow(13) => {
                self.err(path, "The package count must be a whole number with up to 13 digits.")
            }
            Some(_) if port_order => self.err(path, "The package count is not allowed with a port delivery order."),
            Some(_) if containers && customs_transfer => {
                self.err(path, "Send either containers or a package count, not both.")
            }
            None if !containers => {
                if (self.reason == "09" && self.customs()) || self.manifest() {
                    self.err(path, "The package count is required when no container is declared.");
                }
                if self.reason_in(&["08", "19"]) && self.customs() && self.total() {
                    self.err(
                        path,
                        "The package count is required for a total DAM transfer without containers.",
                    );
                }
                if self.reason == "19" && self.customs() && !self.total() {
                    self.err(path, "The package count is required when no container is declared.");
                }
            }
            _ => {}
        }
    }

    fn containers(&mut self) {
        let containers = &self.input.containers;
        if self.mcc() && containers.is_empty() {
            self.err(
                "containers",
                "A cargo-manifest container transfer requires a container.",
            );
        }
        if containers.is_empty() {
            return;
        }
        if self.port_order() {
            return self.err("containers", "Containers are not allowed with a port delivery order.");
        }
        if self.reason_in(&["08", "09", "19"]) && containers.len() > 2 {
            self.err("containers", "At most two containers are allowed.");
        }

        let seal_required = !self.mcc()
            && ((self.reason == "09" && !self.total()) || (self.reason_in(&["08", "09", "19"]) && self.total()));
        let (mut numbers, mut seals) = (HashSet::new(), HashSet::new());
        for (i, container) in containers.iter().enumerate() {
            let path = format!("containers[{i}]");
            if !CONTAINER.is_match(&container.number) {
                self.err(
                    format!("{path}.number"),
                    "The container number must have up to 17 uppercase letters, digits, - or /.",
                );
            }
            if !numbers.insert(container.number.as_str()) {
                self.err(format!("{path}.number"), "Container numbers must not repeat.");
            }

            let loaded = self.reason == "19"
                && self.mcc()
                && self.input.items.iter().any(|item| {
                    item.manifest_container.as_deref() == Some(container.number.as_str())
                        && item.empty_container == Some(false)
                });
            match container.seal.as_deref() {
                None if seal_required => {
                    self.err(format!("{path}.seal"), "A seal number is required for each container.")
                }
                None if loaded => self.err(
                    format!("{path}.seal"),
                    "A seal number is required for a non-empty container.",
                ),
                Some(seal) => {
                    if !seal_format(seal) {
                        self.err(
                            format!("{path}.seal"),
                            "The seal number must use uppercase letters, digits and commas only.",
                        );
                    }
                    if !seals.insert(seal) {
                        self.err(format!("{path}.seal"), "Seal numbers must not repeat.");
                    }
                }
                None => {}
            }
        }
    }

    fn indicators(&mut self) {
        let mut seen = HashSet::new();
        for (i, indicator) in self.input.transfer.indicators.iter().enumerate() {
            let path = format!("transfer.indicators[{i}]");
            if !catalogs::INDICATORS.contains(&indicator.as_str()) {
                self.err(&path, "The indicator is not valid for a sender despatch advice.");
            } else if !seen.insert(indicator.as_str()) {
                self.err(&path, "Indicators must not repeat.");
            }
        }

        let path = "transfer.indicators";
        if self.total() {
            if !self.reason_in(&["08", "09", "19"]) {
                self.err(
                    path,
                    "The total DAM/DS transfer indicator is only allowed for imports, exports and foreign goods.",
                );
            } else if self.reason == "19" && (self.has_related("91") || self.has_related("92")) {
                self.err(path, "The total DAM/DS transfer indicator requires a DAM or DS.");
            }
        }
        if self.has(VCT) {
            if self.private() {
                self.err(
                    path,
                    "The carrier vehicles and drivers indicator is not allowed for private transport.",
                );
            } else if self.public() {
                if self.has(M1L) {
                    self.err(
                        path,
                        "The carrier vehicles and drivers indicator cannot be combined with the M1/L indicator.",
                    );
                }
                if self.has(TRANSSHIPMENT) {
                    self.err(
                        path,
                        "The carrier vehicles and drivers indicator cannot be combined with scheduled transshipment.",
                    );
                }
            }
        }
        if self.mcc() && !self.manifest() {
            self.err(
                path,
                "The cargo-manifest container indicator requires reason 19 and a cargo manifest.",
            );
        }
    }

    // ── Transport ─────────────────────────────────────────────────────────

    fn carrier(&mut self) {
        let carrier = self.input.carrier.as_ref();
        if self.private() {
            if carrier.is_some_and(|c| c.document_type.is_some() || c.document_number.is_some() || c.name.is_some()) {
                self.err("carrier", "Carrier data is not allowed for private transport.");
            }
            return;
        }
        let required = self.public() && !self.has(M1L);
        let empty = Carrier {
            document_type: None,
            document_number: None,
            name: None,
            mtc_registration: None,
            authorization_number: None,
            authorization_entity: None,
        };
        let carrier = carrier.unwrap_or(&empty);

        match carrier.document_type.as_deref() {
            None if required => self.err("carrier.document_type", "The carrier document type is required."),
            Some(t) if t != RUC => self.err("carrier.document_type", "The carrier must be identified by RUC."),
            _ => {}
        }
        match carrier.document_number.as_deref() {
            None if required => self.err("carrier.document_number", "The carrier RUC is required."),
            Some(ruc) => {
                let valid = self.ruc("carrier.document_number", ruc, "The carrier RUC must have 11 digits.");
                if valid && ruc == self.issuer.ruc {
                    self.err(
                        "carrier.document_number",
                        "The carrier cannot be the issuer; use private transport instead.",
                    );
                }
            }
            None => {}
        }
        match carrier.name.as_deref() {
            None if required => self.err("carrier.name", "The carrier name is required."),
            Some(name) if !text(name, 3, 250) => {
                self.err("carrier.name", "The carrier name must have 3 to 250 characters.")
            }
            _ => {}
        }
        match carrier.mtc_registration.as_deref() {
            None if required => self.err(
                "carrier.mtc_registration",
                "The carrier MTC registration number is required.",
            ),
            Some(mtc) if !upper_alnum(mtc, 1, 20) => self.err(
                "carrier.mtc_registration",
                "The MTC registration must have up to 20 uppercase letters or digits.",
            ),
            _ => {}
        }
        self.authorization(
            "carrier",
            carrier.authorization_number.as_deref(),
            carrier.authorization_entity.as_deref(),
            "The carrier special authorization number must have 3 to 50 characters.",
        );
    }

    fn vehicles(&mut self) {
        let vehicles = &self.input.vehicles;
        let public_without_vct = self.public() && !self.has(M1L) && !self.has(VCT);
        let crew_vct = self.public() && self.has(VCT) && !self.has(M1L);

        if vehicles.is_empty() {
            if self.crew_required() {
                self.err("vehicles", "The vehicle plate is required.");
            }
            return;
        }
        if public_without_vct {
            return self.err(
                "vehicles",
                "Vehicle data is only allowed for public transport when the carrier vehicles indicator is set.",
            );
        }
        if vehicles.len() > 3 {
            self.err("vehicles", "At most two secondary vehicles are allowed.");
        }

        for (i, vehicle) in vehicles.iter().enumerate() {
            let path = format!("vehicles[{i}]");
            if i > 0 && self.crew_forbidden() {
                self.err(&path, "Secondary vehicles are not allowed in this case.");
                continue;
            }
            if !upper_alnum(&vehicle.plate, 6, 8) {
                self.err(
                    format!("{path}.plate"),
                    "The plate must have 6 to 8 uppercase letters or digits without dashes.",
                );
            }
            self.vehicle_documents(&path, vehicle, crew_vct);
        }
    }

    fn vehicle_documents(&mut self, path: &str, vehicle: &Vehicle, crew_vct: bool) {
        match vehicle.registration_certificate.as_deref() {
            None if crew_vct => self.err(
                format!("{path}.registration_certificate"),
                "The vehicle TUC or registration certificate is required.",
            ),
            Some(_) if self.public() && !self.has(VCT) => self.err(
                format!("{path}.registration_certificate"),
                "Vehicle registration data is not allowed without the carrier vehicles indicator.",
            ),
            Some(tuc) if !upper_alnum(tuc, 10, 15) => self.err(
                format!("{path}.registration_certificate"),
                "The TUC or registration certificate must have 10 to 15 uppercase letters or digits.",
            ),
            _ => {}
        }
        if self.has(M1L) && (vehicle.authorization_number.is_some() || vehicle.authorization_entity.is_some()) {
            return self.err(
                format!("{path}.authorization_number"),
                "Vehicle authorizations are not allowed in this case.",
            );
        }
        self.authorization(
            path,
            vehicle.authorization_number.as_deref(),
            vehicle.authorization_entity.as_deref(),
            "The vehicle authorization number must have 3 to 50 characters.",
        );
    }

    fn drivers(&mut self) {
        let drivers = &self.input.drivers;
        if drivers.is_empty() {
            if self.crew_required() {
                self.err("drivers", "A main driver is required.");
            }
            return;
        }
        if self.crew_forbidden() {
            self.err("drivers", "Driver data is not allowed in this case.");
            return;
        }
        if drivers.len() > 3 {
            self.err("drivers", "At most two secondary drivers are allowed.");
        }

        let mut licenses = HashSet::new();
        for (i, driver) in drivers.iter().enumerate() {
            self.driver(i, driver);
            if i > 0
                && let Some(license) = driver.license_number.as_deref()
                && !licenses.insert(license)
            {
                self.err(format!("drivers[{i}].license_number"), "Drivers must not be repeated.");
            }
        }
    }

    fn driver(&mut self, i: usize, d: &Driver) {
        let path = |field: &str| format!("drivers[{i}].{field}");
        let main = i == 0;
        let (doc_type, number, license) = (
            d.document_type.as_deref(),
            d.document_number.as_deref(),
            d.license_number.as_deref(),
        );

        if doc_type.is_none() && (main || number.is_some()) {
            self.err(path("document_type"), "The driver document type is required.");
        }
        if let Some(t) = doc_type
            && (t == RUC || !IDENTITY_DOCUMENT_TYPES.contains(&t))
        {
            self.err(
                path("document_type"),
                "The driver document type must be a personal ID, not a RUC.",
            );
        }
        match number {
            None if main || doc_type.is_some() || license.is_some() => {
                self.err(path("document_number"), "The driver document number is required.")
            }
            Some(n) if (doc_type == Some(DNI) && !digits(n, 8)) || !no_whitespace(n, 1, 15) => self.err(
                path("document_number"),
                "The driver document number has an invalid format.",
            ),
            _ => {}
        }
        for (field, value, msg) in [
            (
                "first_name",
                d.first_name.as_deref(),
                "The driver first name is required.",
            ),
            ("last_name", d.last_name.as_deref(), "The driver last name is required."),
        ] {
            match value {
                None if main || license.is_some() => self.err(path(field), msg),
                Some(name) if !text(name, 1, 250) => self.err(
                    path(field),
                    "Driver names must be single-line text of up to 250 characters.",
                ),
                _ => {}
            }
        }
        match license {
            None if main || number.is_some() => {
                self.err(path("license_number"), "The driver licence number is required.")
            }
            Some(l) if !upper_alnum(l, 9, 10) => self.err(
                path("license_number"),
                "The driver licence must have 9 or 10 uppercase letters or digits.",
            ),
            _ => {}
        }
    }

    // ── Locations ─────────────────────────────────────────────────────────

    fn origin(&mut self) {
        let origin = &self.input.origin;
        self.ubigeo(
            "origin",
            origin,
            "The origin ubigeo is required.",
            "The origin ubigeo must have 6 digits.",
            "The origin ubigeo does not exist.",
        );
        if self.reason_in(&["08", "19"])
            && let (Some(port), Some(ubigeo)) = (self.port_ubigeo(), origin.ubigeo.as_deref())
            && port != ubigeo
        {
            self.err("origin.ubigeo", "The origin ubigeo does not match the port or airport.");
        }
        match origin.address.as_deref() {
            None => self.err("origin.address", "The origin address is required."),
            Some(a) if !text(a, 3, 500) => self.err(
                "origin.address",
                "The origin address must have 3 to 500 characters on one line.",
            ),
            _ => {}
        }

        let code_required = self.reason == "04" || (self.reason == "08" && self.input.port.is_none());
        self.establishment(
            "origin",
            origin,
            code_required,
            "The origin establishment code is required.",
            "The origin establishment code must have 4 digits.",
            "The RUC that owns the origin establishment is required.",
            "The origin establishment RUC must have 11 digits.",
        );
        if let Some(ruc) = origin.establishment_ruc.as_deref() {
            let own = ruc == self.issuer.ruc;
            if own && self.reason_in(&["02", "07", "08"]) {
                self.err(
                    "origin.establishment_ruc",
                    "For this reason the origin establishment cannot belong to the issuer.",
                );
            }
            if !own && self.reason == "04" {
                self.err(
                    "origin.establishment_ruc",
                    "For transfers between own establishments the origin must belong to the issuer.",
                );
            }
        }
        self.coordinates("origin", origin);
    }

    fn destination(&mut self) {
        let destination = &self.input.destination;
        let itinerant = self.reason == "18";
        if !itinerant || destination.ubigeo.is_some() {
            self.ubigeo(
                "destination",
                destination,
                "The destination ubigeo is required.",
                "The destination ubigeo must have 6 digits.",
                "The destination ubigeo does not exist.",
            );
        }
        if self.reason == "09"
            && let (Some(port), Some(ubigeo)) = (self.port_ubigeo(), destination.ubigeo.as_deref())
            && port != ubigeo
        {
            self.err("destination.ubigeo", "The destination ubigeo does not match the port.");
        }
        match destination.address.as_deref() {
            None if !itinerant => self.err("destination.address", "The destination address is required."),
            Some(a) if !text(a, 3, 500) => self.err(
                "destination.address",
                "The destination address must have 3 to 500 characters on one line.",
            ),
            _ => {}
        }

        if itinerant && destination.establishment_code.is_some() {
            self.err(
                "destination.establishment_code",
                "A destination establishment is not allowed for itinerant issuer transfers.",
            );
        }
        let code_required = self.reason_in(&["04", "19"]) || (self.reason == "09" && self.input.port.is_none());
        self.establishment(
            "destination",
            destination,
            code_required,
            "The destination establishment code is required.",
            "The destination establishment code must have 4 digits.",
            "The RUC that owns the destination establishment is required.",
            "The destination establishment RUC must have 11 digits.",
        );
        if let Some(ruc) = destination.establishment_ruc.as_deref() {
            let own = ruc == self.issuer.ruc;
            if own && self.reason_in(&["01", "03", "05", "06", "14", "17"]) {
                self.err(
                    "destination.establishment_ruc",
                    "For this reason the destination establishment cannot belong to the issuer.",
                );
            }
            if !own && self.reason == "04" {
                self.err(
                    "destination.establishment_ruc",
                    "For transfers between own establishments the destination must belong to the issuer.",
                );
            }
            if self.reason == "19" && self.input.recipient.document_number.as_deref() != Some(ruc) {
                self.err(
                    "destination.establishment_ruc",
                    "The destination establishment must belong to the recipient.",
                );
            }
        }
        self.coordinates("destination", destination);
    }

    fn ubigeo(&mut self, place: &str, location: &Location, required: &str, format: &str, unknown: &str) {
        let path = format!("{place}.ubigeo");
        match location.ubigeo.as_deref() {
            None => self.err(path, required),
            Some(u) if !digits(u, 6) => self.err(path, format),
            Some(u) if !catalogs::is_ubigeo(u) => self.err(path, unknown),
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn establishment(
        &mut self,
        place: &str,
        location: &Location,
        code_required: bool,
        code_missing: &str,
        code_format: &str,
        ruc_missing: &str,
        ruc_format: &str,
    ) {
        let (code_path, ruc_path) = (
            format!("{place}.establishment_code"),
            format!("{place}.establishment_ruc"),
        );
        match location.establishment_code.as_deref() {
            None if code_required || location.establishment_ruc.is_some() => self.err(code_path, code_missing),
            Some(code) => {
                if !digits(code, 4) {
                    self.err(code_path, code_format);
                }
                if location.establishment_ruc.is_none() {
                    self.err(&ruc_path, ruc_missing);
                }
            }
            None => {}
        }
        if let Some(ruc) = location.establishment_ruc.as_deref() {
            self.ruc(&ruc_path, ruc, ruc_format);
        }
    }

    fn coordinates(&mut self, place: &str, location: &Location) {
        for (field, value) in [("latitude", &location.latitude), ("longitude", &location.longitude)] {
            if let Some(value) = value
                && !coordinate(value)
            {
                self.err(
                    format!("{place}.{field}"),
                    "Coordinates must have up to 3 integer digits and 8 decimals.",
                );
            }
        }
    }

    fn port(&mut self) {
        let Some(port) = &self.input.port else {
            if self.reason == "19" {
                self.err("port", "A port or airport is required for foreign goods transfers.");
            }
            return;
        };
        if !self.reason_in(&["08", "09", "19"]) {
            return self.err(
                "port",
                "A port or airport is only allowed for imports, exports and foreign goods.",
            );
        }

        let (port_type, code) = (port.port_type.as_deref(), port.code.as_deref());
        match port_type {
            None if code.is_some() => self.err(
                "port.type",
                "The location type is required when a port or airport code is given.",
            ),
            Some(t) if t != "1" && t != "2" => {
                self.err("port.type", "The location type must be 1 (port) or 2 (airport).")
            }
            _ => {}
        }
        match (port_type, code) {
            (Some("1" | "2"), None) if self.reason == "19" => {
                self.err("port.code", "The port or airport code is required.")
            }
            (Some("1"), None) | (Some("2"), None) if self.reason_in(&["08", "09"]) => self.err(
                "port.code",
                "The port or airport code is required when a location type is given.",
            ),
            (Some("1"), Some(c)) if catalogs::port_ubigeo(c).is_none() => {
                self.err("port.code", "The port code is not valid.")
            }
            (Some("2"), Some(c)) if catalogs::airport_ubigeo(c).is_none() => {
                self.err("port.code", "The airport code is not valid.")
            }
            _ => {}
        }
        if code.is_some() && !port.name.as_deref().is_some_and(|n| text(n, 1, 200)) {
            self.err("port.name", "The port or airport name is required.");
        }
    }

    // ── Items ─────────────────────────────────────────────────────────────

    fn items(&mut self) {
        let items = &self.input.items;
        if self.port_order() {
            if !items.is_empty() {
                self.err("items", "No items are allowed with a port delivery order.");
            }
            return;
        }
        if items.is_empty() {
            return self.err("items", "At least one item is required.");
        }
        if items.len() > 9999 {
            self.err("items", "A despatch advice can have at most 9999 items.");
        }

        let normalized = items.iter().any(|i| i.normalized_good == Some(true));
        if normalized && self.reason != "19" && !self.total() && !(self.has_related("49") || self.has_related("80")) {
            self.err(
                "related_documents",
                "Normalized goods require an IVAP or withholding deposit certificate.",
            );
        }

        let mut manifest_lines = HashSet::new();
        for (i, item) in items.iter().enumerate() {
            self.item(i, item);
            self.item_customs(i, item);
            self.item_manifest(i, item, &mut manifest_lines);
        }
    }

    fn item(&mut self, i: usize, item: &Item) {
        let path = |field: &str| format!("items[{i}].{field}");
        let total = self.total();
        let manifest_units = self.manifest() && !self.mcc();

        match &item.quantity {
            None if !(total || self.mcc() || self.reason_in(&["08", "19"])) => {
                self.err(path("quantity"), "The item quantity is required.")
            }
            Some(q) if zero_decimal(q) => self.err(path("quantity"), "The item quantity must be greater than zero."),
            Some(q) if manifest_units && !whole_number(q, 10) => self.err(
                path("quantity"),
                "The item quantity must be a whole number for cargo manifest transfers.",
            ),
            Some(q) if !positive_decimal(q, 12, 10) => self.err(
                path("quantity"),
                "The item quantity must be positive with up to 12 digits and 10 decimals.",
            ),
            _ => {}
        }

        match item.unit_code.as_deref() {
            None if !(total || self.mcc()) => self.err(path("unit_code"), "The item unit of measure is required."),
            Some(unit) => {
                let customs_unit = catalogs::is_customs_unit(unit);
                let error = if manifest_units {
                    (unit != "U").then_some("The item unit of measure must be U for cargo manifest transfers.")
                } else if total {
                    None
                } else if self.reason_in(&["08", "09", "19"]) && self.customs() {
                    (!customs_unit).then_some("The item unit of measure must be a customs (catalog 65) unit.")
                } else if self.reason == "13" {
                    let ok = if self.has_related("50") {
                        customs_unit
                    } else {
                        customs_unit || catalogs::is_unit_code(unit)
                    };
                    (!ok).then_some("The item unit of measure is not valid for this transfer.")
                } else {
                    (!catalogs::is_unit_code(unit)).then_some("The item unit of measure is not a valid UN/ECE code.")
                };
                if let Some(msg) = error {
                    self.err(path("unit_code"), msg);
                }
            }
            None => {}
        }

        match item.description.as_deref() {
            None if !total => self.err(path("description"), "The item description is required."),
            Some(d) if d.trim().is_empty() || !(3..=500).contains(&d.chars().count()) => self.err(
                path("description"),
                "The item description must have 3 to 500 characters.",
            ),
            _ => {}
        }
        if let Some(code) = item.code.as_deref()
            && !text(code, 1, 30)
        {
            self.err(path("code"), "The item code must have up to 30 characters on one line.");
        }
        if let Some(gtin) = item.gtin.as_deref() {
            if !gtin.chars().all(|c| c.is_ascii_alphanumeric()) || gtin.len() > 14 {
                self.err(path("gtin"), "The GTIN must have up to 14 characters.");
            } else if ![8, 12, 13, 14].contains(&gtin.len()) || !gtin.bytes().all(|b| b.is_ascii_digit()) {
                self.err(path("gtin"), "The GTIN must have 8, 12, 13 or 14 digits.");
            }
        }

        let normalized = item.normalized_good == Some(true) && !total;
        match item.sunat_product_code.as_deref() {
            None if normalized => self.err(
                path("sunat_product_code"),
                "Normalized goods require a SUNAT product code.",
            ),
            Some(code) if !numeric_upto(code, 8) => self.err(
                path("sunat_product_code"),
                "The SUNAT product code must be numeric with up to 8 digits.",
            ),
            Some(code) if normalized && !catalogs::is_normalized_product_code(code) => {
                self.err(path("sunat_product_code"), "The product code is not a normalized good.")
            }
            _ => {}
        }
        match item.tariff_code.as_deref() {
            None if normalized => self.err(path("tariff_code"), "Normalized goods require a tariff heading."),
            Some(code) if !numeric_upto(code, 10) => self.err(
                path("tariff_code"),
                "The tariff heading must be numeric with up to 10 digits.",
            ),
            Some(code) if normalized && !catalogs::is_normalized_tariff_code(code) => {
                self.err(path("tariff_code"), "The tariff heading is not a normalized good.")
            }
            _ => {}
        }
    }

    fn item_customs(&mut self, i: usize, item: &Item) {
        let path = |field: &str| format!("items[{i}].{field}");
        let partial_export = self.reason == "09" && !self.total();

        match item.dam_number.as_deref() {
            None if partial_export => self.err(
                path("dam_number"),
                "Partial exports require the DAM number on each item.",
            ),
            Some(dam) if !DAM.is_match(dam) => self.err(
                path("dam_number"),
                "The item DAM number must look like 118-2026-40-123456.",
            ),
            Some(dam) if self.reason_in(&["08", "09", "19"]) && !self.total() => {
                let related = self.input.related_documents.iter().any(|d| {
                    matches!(d.document_type.as_deref(), Some("50" | "52")) && d.series_number.as_deref() == Some(dam)
                });
                if !related {
                    self.err(
                        path("dam_number"),
                        "The item DAM number must be one of the related DAM or DS.",
                    );
                }
            }
            _ => {}
        }
        match item.dam_series.as_deref() {
            None if partial_export => self.err(
                path("dam_series"),
                "Partial exports require the DAM series on each item.",
            ),
            Some(series) if !numeric_upto(series, 4) => self.err(
                path("dam_series"),
                "The DAM series must be numeric with up to 4 digits.",
            ),
            _ => {}
        }
    }

    fn item_manifest<'b>(&mut self, i: usize, item: &'b Item, lines: &mut HashSet<(&'b str, &'b str, &'b str)>) {
        let path = |field: &str| format!("items[{i}].{field}");
        let fields = [
            (
                "manifest_transport_document",
                item.manifest_transport_document.is_some(),
            ),
            ("manifest_line", item.manifest_line.is_some()),
            ("manifest_container", item.manifest_container.is_some()),
            ("manifest_seal", item.manifest_seal.is_some()),
            ("empty_container", item.empty_container.is_some()),
        ];
        if self.reason != "19" {
            for (field, present) in fields {
                if present {
                    self.err(path(field), "Cargo manifest item data is only allowed for reason 19.");
                }
            }
            return;
        }

        let (mcc, manifest) = (self.mcc(), self.manifest());
        match item.manifest_transport_document.as_deref() {
            None if manifest => self.err(
                path("manifest_transport_document"),
                "The cargo manifest transport document is required on each item.",
            ),
            Some(doc) if !MANIFEST_DOCUMENT.is_match(doc) => self.err(
                path("manifest_transport_document"),
                "The manifest transport document must have up to 25 uppercase letters, digits, /, \\ or -.",
            ),
            _ => {}
        }
        match item.manifest_line.as_deref() {
            None if manifest => self.err(
                path("manifest_line"),
                "The cargo manifest line number is required on each item.",
            ),
            Some(line) if !MANIFEST_LINE.is_match(line) => self.err(
                path("manifest_line"),
                "The manifest line number must be a positive number without leading zeros.",
            ),
            _ => {}
        }
        match item.manifest_container.as_deref() {
            None if mcc => self.err(
                path("manifest_container"),
                "The cargo manifest container is required on each item.",
            ),
            Some(c) if !CONTAINER.is_match(c) => self.err(
                path("manifest_container"),
                "The manifest container must have up to 17 uppercase letters, digits, - or /.",
            ),
            Some(c) if !self.input.containers.iter().any(|k| k.number == c) => self.err(
                path("manifest_container"),
                "The item container must be one of the declared containers.",
            ),
            _ => {}
        }
        match item.manifest_seal.as_deref() {
            None if mcc && item.empty_container == Some(false) => self.err(
                path("manifest_seal"),
                "The seal is required for a non-empty manifest container.",
            ),
            Some(seal) if !seal_format(seal) => self.err(
                path("manifest_seal"),
                "The item seal must use uppercase letters, digits and commas only.",
            ),
            _ => {}
        }
        if mcc && item.empty_container.is_none() {
            self.err(
                path("empty_container"),
                "The empty-container flag is required on each item.",
            );
        }

        if manifest
            && let (Some(doc), Some(line)) = (
                item.manifest_transport_document.as_deref(),
                item.manifest_line.as_deref(),
            )
        {
            let container = if mcc {
                item.manifest_container.as_deref().unwrap_or("")
            } else {
                ""
            };
            if !lines.insert((line, doc, container)) {
                let msg = if mcc {
                    "Manifest line, transport document and container must not repeat."
                } else {
                    "Manifest line and transport document must not repeat."
                };
                self.err(path("manifest_line"), msg);
            }
        }
    }
}

// ── Formats ───────────────────────────────────────────────────────────────

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

static SERIES: LazyLock<Regex> = LazyLock::new(|| regex(r"^T[A-Z0-9]{3}$"));
static INVOICE: LazyLock<Regex> = LazyLock::new(|| regex(r"^(F[A-Z0-9]{3}|E001|[0-9]{1,4})-[0-9]{1,8}$"));
static RECEIPT: LazyLock<Regex> = LazyLock::new(|| regex(r"^(B[A-Z0-9]{3}|EB01|[0-9]{1,4})-[0-9]{1,8}$"));
static SETTLEMENT: LazyLock<Regex> = LazyLock::new(|| regex(r"^(L[A-Z0-9]{3}|E001|[0-9]{1,4})-[0-9]{1,8}$"));
static DESPATCH: LazyLock<Regex> = LazyLock::new(|| regex(r"^(T[A-Z0-9]{3}|EG07|EG02)-[0-9]{1,8}$"));
static TICKET: LazyLock<Regex> = LazyLock::new(|| regex(r"^[a-zA-Z0-9-]{1,20}-[a-zA-Z0-9-]{1,20}$"));
static OPERATIONS_VOUCHER: LazyLock<Regex> = LazyLock::new(|| regex(r"^[0-9]{1,4}-[0-9]{1,7}$"));
static DEPOSIT: LazyLock<Regex> = LazyLock::new(|| regex(r"^[0-9]{1,15}$"));
static SCOP: LazyLock<Regex> = LazyLock::new(|| regex(r"^[a-zA-Z0-9]{1,20}$"));
static DAM: LazyLock<Regex> = LazyLock::new(|| regex(r"^[0-9]{3}-[0-9]{4}-[0-9]{2}-[1-9][0-9]{0,5}$"));
static REASON_13_DAM: LazyLock<Regex> = LazyLock::new(|| regex(r"^[0-9]{3}-[0-9]{4}-28-[1-9][0-9]{0,7}$"));
static CARGO_MANIFEST: LazyLock<Regex> = LazyLock::new(|| regex(r"^01-[0-9]{3}-[14]-[0-9]{4}-[1-9][0-9]{0,5}$"));
static PORT_ORDER: LazyLock<Regex> = LazyLock::new(|| regex(r"^[0-9]{1,50}$"));
static AUTHORIZATION_DOC: LazyLock<Regex> = LazyLock::new(|| regex(r"^\S{1,100}$"));
static CONTAINER: LazyLock<Regex> = LazyLock::new(|| regex(r"^[A-Z0-9/-]{1,17}$"));
static MANIFEST_DOCUMENT: LazyLock<Regex> = LazyLock::new(|| regex(r"^[A-Z0-9/\\-]{1,25}$"));
static MANIFEST_LINE: LazyLock<Regex> = LazyLock::new(|| regex(r"^[1-9][0-9]{0,4}$"));

const REASON_13_REGIMES: &[&str] = &[
    "20", "21", "30", "36", "70", "71", "72", "74", "75", "80", "82", "90", "49", "51", "52", "60", "73", "86", "89",
    "XC", "XG", "81",
];

fn regime(dam: &str) -> &str {
    dam.split('-').nth(2).unwrap_or("")
}

fn parse_date(value: &str) -> Option<Date> {
    if value.len() != 10 {
        return None;
    }
    value.parse().ok()
}

fn parse_time(value: &str) -> Option<Time> {
    static TIME: LazyLock<Regex> = LazyLock::new(|| regex(r"^([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]$"));
    TIME.is_match(value).then(|| value.parse().ok()).flatten()
}

fn digits(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|b| b.is_ascii_digit())
}

fn numeric_upto(value: &str, max: usize) -> bool {
    (1..=max).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit()) && value.bytes().any(|b| b != b'0')
}

/// Uppercase letters and digits only, within the length, and not all zeros.
fn upper_alnum(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.len())
        && value.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && value.bytes().any(|b| b != b'0')
}

fn seal_format(value: &str) -> bool {
    (1..=100).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b',')
        && value.bytes().any(|b| b != b'0' && b != b',')
}

fn has_line_break(value: &str) -> bool {
    value.chars().any(|c| c.is_whitespace() && c != ' ')
}

/// Single-line text within the length (in characters), not only spaces.
fn text(value: &str, min: usize, max: usize) -> bool {
    !value.trim().is_empty() && !has_line_break(value) && (min..=max).contains(&value.chars().count())
}

fn no_whitespace(value: &str, min: usize, max: usize) -> bool {
    !value.chars().any(char::is_whitespace) && (min..=max).contains(&value.chars().count())
}

/// SUNAT's RUC check digit (module 11).
pub(crate) fn ruc_check_digit(ruc: &str) -> bool {
    const WEIGHTS: [u32; 10] = [5, 4, 3, 2, 7, 6, 5, 4, 3, 2];
    let d: Vec<u32> = ruc.chars().filter_map(|c| c.to_digit(10)).collect();
    if d.len() != 11 {
        return false;
    }
    let sum: u32 = d.iter().zip(WEIGHTS).map(|(a, w)| a * w).sum();
    let check = match 11 - sum % 11 {
        10 => 0,
        11 => 1,
        c => c,
    };
    check == d[10]
}

fn positive_decimal(value: &Value, max_integer_digits: u32, max_scale: u32) -> bool {
    parse_decimal(value, max_scale)
        .is_ok_and(|d| d > Decimal::ZERO && d.trunc().to_string().len() <= max_integer_digits as usize)
}

fn zero_decimal(value: &Value) -> bool {
    parse_decimal(value, 28).is_ok_and(|d| d.is_zero())
}

fn whole_number(value: &Value, max_digits: u32) -> bool {
    parse_decimal(value, 0).is_ok_and(|d| d > Decimal::ZERO && d.to_string().len() <= max_digits as usize)
}

/// Signed decimal with up to 3 integer digits and 8 decimals.
fn coordinate(value: &Value) -> bool {
    let text = match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return false,
    };
    let unsigned = text.strip_prefix('-').unwrap_or(&text);
    let (int, frac) = unsigned.split_once('.').unwrap_or((unsigned, "0"));
    (1..=3).contains(&int.len())
        && (1..=8).contains(&frac.len())
        && int.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit())
        && Decimal::from_str(&text).is_ok()
}

/// Whether a reason-13 description is made only of SUNAT's generic keywords.
fn only_keywords(description: &str) -> bool {
    let normalize = |s: &str| {
        s.chars()
            .map(|c| match c {
                'á' | 'Á' => 'a',
                'é' | 'É' => 'e',
                'í' | 'Í' => 'i',
                'ó' | 'Ó' => 'o',
                'ú' | 'Ú' | 'ü' | 'Ü' => 'u',
                c => c.to_ascii_lowercase(),
            })
            .collect::<String>()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let text = normalize(description);
    let keywords = catalogs::reason_keywords();
    if keywords.iter().any(|(k, exact, _)| *exact && normalize(k) == text) {
        return true;
    }

    let mut within: Vec<String> = keywords
        .iter()
        .filter(|(_, _, within)| *within)
        .map(|(k, _, _)| normalize(k))
        .collect();
    within.sort_by_key(|k| std::cmp::Reverse(k.len()));
    let mut rest = format!(" {text} ");
    for keyword in within {
        let pattern = format!(" {keyword} ");
        while rest.contains(&pattern) {
            rest = rest.replace(&pattern, " ");
        }
    }
    const FILLER: &[&str] = &[
        "y", "e", "o", "u", "de", "del", "la", "el", "los", "las", "a", "al", "para", "por", "con", "en",
    ];
    rest.split_whitespace().all(|word| FILLER.contains(&word))
}
