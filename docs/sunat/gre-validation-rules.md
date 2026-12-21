# GRE Remitente (09) validation rules

Every SUNAT validation that applies to the sender despatch advice (*Guía de Remisión Electrónica Remitente*, UBL 2.1 `DespatchAdvice`, `CustomizationID` 2.0), restated against our JSON input.

## Source

- **Primary (official):** SUNAT, *Reglas de Validación publicado al 20.06.2026*, sheet `Guía-Remitente2_0` (rows 1–89) plus the `General` and `Control de Cambios` sheets. URL `https://cpe.sunat.gob.pe/sites/default/files/2026-06/Reglas%20de%20Validaci%C3%B3n%20publicado%20al%2020.06.2026_0.xlsx`, linked from `https://cpe.sunat.gob.pe/node/116` ("Sistemas de emisión"). SHA-256 `2464f1239409c352f2e2768198f186f4c5985add117484fd7033418b8891a4fa`. cpe.sunat.gob.pe returns Cloudflare 403 to automated clients, so the byte-identical Internet Archive capture of that URL was used.
- **Newer version, not obtained:** SUNAT now lists *ValidacionesGREv20261106_publicacion_v1.0.xlsx* (06.11.2026). Its return-code list was diffed through `github.com/thegreenter/sunat-catalog` (`resources/gre/return-codes.php`, generated from that file on 2026-12-02). The only differences are three new codes: **3633, 3634, 3635**. They come from an update effective **2026-10-01** that also changed ERR-2880, ERR-3441, ERR-3632 and OBS-4320 (summary: `https://llbsolutions.com/es/sunat-actualiza-validaciones-gre-peru-octubre-2026/`). Rows marked **(2026-10)** below are UNCONFIRMED in exact wording (source: greenter return-code messages and the LLB Solutions summary). Get the official file before relying on them; all of them involve DAM/DS (imports and reason 13 with a DAM).
- **Legal basis of the 2026-06-01 changes:** R.S. N.° 000108-2026/SUNAT.

## Conventions

- **SUNAT code:** `ERR-nnnn` rejects the GRE. `OBS-nnnn` is accepted with an observation; we still reject it before sending so the CDR comes back clean. `XSD` means a schema or format constraint with no dedicated code (failures surface as `0306`).
- **Flags in conditions:** *M1L* = `SUNAT_Envio_IndicadorTrasladoVehiculoM1L`. *VCT* = `SUNAT_Envio_IndicadorVehiculoConductoresTransp`. *TOTAL* = `SUNAT_Envio_IndicadorTrasladoTotalDAMoDS`. *MCC* = `SUNAT_Envio_IndicadorTrasladoContenedorManifiestoCarga`. "reason" = `transfer.reason_code`. "mode" = `transfer.transport_mode`.
- **Single-line text:** any character including space, no other whitespace (newline, tab, CR), and not only spaces. **No-whitespace text:** no whitespace at all, not even a space.
- **Roles:** `vehicles[0]` is the main vehicle and `vehicles[1..]` are secondary (at most 2). `drivers[0]` is the main driver (`JobTitle` `Principal`) and `drivers[1..]` are secondary (`Secundario`, at most 2).
- **Date window:** SUNAT compares against its reception date and time. Validate against the current America/Lima (UTC-5) date and time.
- **(new)** marks a JSON path that is not in the current API contract.
- **Test names:** every `rejects_`/`accepts_` name is a test in `tests/sunat_validation.rs`. `builds_` rows and `signature_verifies_after_packaging` are not input validation: the XML renderer, signing and packaging tests (Tasks 5–8) cover them.
- **Paths:** errors use the JSON path with brackets, for example `items[0].unit_code` or `transfer.indicators[1]`. Rules marked `[]` or `[1..]` report the exact index.

## Offline-checkable rules

| SUNAT code | field (our JSON path) | condition | offline-checkable | English message | test name |
|---|---|---|---|---|---|
| ERR-2111, ERR-2110 | (builder) `cbc:UBLVersionID` | Must be present and equal to `2.1`. | yes | The UBL version must be 2.1. | builds_ubl_version_2_1 |
| ERR-2113, ERR-2112 | (builder) `cbc:CustomizationID` | Must be present and equal to `2.0`. | yes | The customization ID must be 2.0. | builds_customization_id_2_0 |
| ERR-1001 | `series` | Must match `^T[A-Z0-9]{3}$` (uppercase). | yes | The series must be T followed by 3 uppercase letters or digits. | rejects_series_not_starting_with_t |
| ERR-1001 | `number` | Must match `^[0-9]{1,8}$`. | yes | The number must have 1 to 8 digits. | rejects_number_longer_than_eight_digits |
| ERR-1034, ERR-1035, ERR-1036 | (builder) file name | The XML and ZIP are named `{issuer.ruc}-09-{series}-{number}`, and RUC, series and number must equal the XML content. | yes | The file name must match the issuer RUC, series and number. | builds_file_name_from_ruc_series_number |
| ERR-0155, 0156, 0157, 0158, 0159, 0160, 0161 | (builder) ZIP | The ZIP holds exactly one non-empty XML with the same base name as the ZIP. | yes | The package must contain exactly one XML with the same name as the ZIP. | builds_zip_with_single_matching_xml |
| ERR-3436 | `issue_date` | Format `YYYY-MM-DD`. | yes | The issue date must use the format YYYY-MM-DD. | rejects_malformed_issue_date |
| ERR-2108 | `issue_date` | Reception date − `issue_date` must be ≤ 1 day, so the issue date is today or yesterday (Lima). | yes | The issue date cannot be more than one day in the past. | rejects_issue_date_older_than_yesterday |
| ERR-2108 (2026-06-20) | `issue_date`, `issue_time` | The issue date and time must not be after SUNAT's reception time. | yes | The issue date and time cannot be in the future. | rejects_issue_datetime_in_the_future |
| ERR-2329 | `issue_date` | Must not be later than today and must not equal 2022-07-12. | yes | The issue date is outside the allowed range. | rejects_issue_date_after_today |
| ERR-3437 | `issue_time` | Required. | yes | The issue time is required. | rejects_missing_issue_time |
| ERR-3438 | `issue_time` | Format `hh:mm:ss` (24 h). | yes | The issue time must use the format hh:mm:ss. | rejects_malformed_issue_time |
| ERR-1050, ERR-1051 | (builder) `cbc:DespatchAdviceTypeCode` | Required and equal to `09`. | yes | The document type code must be 09. | builds_despatch_advice_type_code_09 |
| OBS-4186 | `note` | Optional. When present: 1–250 characters, single-line, not blank. | yes | The note must be single-line text of up to 250 characters. | rejects_note_longer_than_250_characters |
| OBS-4186 | `note` | Same rule: line breaks or tabs are not allowed. | yes | The note must not contain line breaks or tabs. | rejects_note_with_line_break |
| ERR-2678, ERR-2511 | (builder) issuer `schemeID` | Issuer document type must be present and equal to `6`. | yes | The issuer must be identified by RUC. | builds_issuer_scheme_id_6 |
| XSD (an11/n11) | `issuer.ruc` | Exactly 11 digits. | yes | The issuer RUC must have 11 digits. | rejects_issuer_ruc_not_eleven_digits |
| ERR-1037 | `issuer.name` | Required. | yes | The issuer name is required. | rejects_missing_issuer_name |
| OBS-4338 | `issuer.name` | Up to 250 characters, single-line, not blank. | yes | The issuer name must be single-line text of up to 250 characters. | rejects_issuer_name_with_line_break |
| OBS-4369 | `issuer.authorization_number` (new) | Optional. When present: 3–50 characters, single-line. | yes | The issuer special authorization number must have 3 to 50 characters. | rejects_short_issuer_authorization_number |
| ERR-3353 | (builder) `DespatchParty/AgentParty` | Only one `cac:PartyLegalEntity` for the issuer authorization. | yes | Only one issuer special authorization is allowed. | builds_single_issuer_authorization |
| OBS-4394, OBS-4397 | `issuer.authorization_entity` (new) | Authorization number and entity code (catalog D-37) must be sent together. | yes | The authorization number and its issuing entity must be sent together. | rejects_issuer_authorization_without_entity |
| OBS-4395 | `issuer.authorization_entity` (new) | Must be in catalog D-37. | yes | The authorization entity code is not valid. | rejects_unknown_issuer_authorization_entity |
| OBS-4371, OBS-4410 | (builder) `related_documents[]` → `cbc:DocumentType` | Send the catalog 61 description whenever a type is sent, and never send it without the type and number. | yes | The related document type description is required. | builds_related_document_type_description |
| OBS-4372 | (builder) `cbc:DocumentType` | Up to 120 characters, single-line. | yes | The related document description must have up to 120 characters. | builds_related_document_description_within_120 |
| ERR-2692 | `related_documents[].type` | Must be a catalog 61 code applicable to the GRE Remitente: 01, 03, 04, 09, 12, 48, 49, 50, 52, 71–78, 80, 81, 91, 92. | yes | The related document type is not valid for a sender despatch advice. | rejects_related_document_type_carrier_only |
| ERR-3403 | `related_documents[].series_number` | Required when `type` is set. | yes | The related document number is required. | rejects_related_document_without_number |
| ERR-3376 | `related_documents[].type` | Required when `series_number` is set. | yes | The related document type is required. | rejects_related_document_without_type |
| ERR-3340 | `related_documents[]` | The pair type + series_number must not repeat. | yes | Related documents must not be duplicated. | rejects_duplicate_related_document |
| ERR-3440 | `related_documents[].type` | Reason 08 or 09 requires at least one related document of type 50 or 52. | yes | Imports and exports require a DAM or DS related document. | rejects_export_without_dam_or_ds |
| ERR-3445 | `related_documents[].type` | Reason 08 or 09: only types 09, 49, 50, 52 and 80 are allowed. | yes | This related document type is not allowed for imports or exports. | rejects_invoice_related_to_export |
| ERR-3445 | `related_documents[].type` | Reason 13: type 52 is not allowed. | yes | A simplified declaration is not allowed for reason 13. | rejects_ds_related_to_reason_other |
| ERR-3445 | `related_documents[].type` | Reason not in {08, 09, 13, 19}: types 50 and 52 are not allowed. | yes | Customs declarations are only allowed for reasons 08, 09, 13 or 19. | rejects_dam_related_to_sale |
| ERR-3445 | `related_documents[].type` | Reason not 19: types 91 and 92 are not allowed. | yes | Cargo manifests and port orders are only allowed for reason 19. | rejects_cargo_manifest_outside_reason_19 |
| ERR-3493 | `related_documents[].type` | Reason 19 requires a related document of type 50, 52, 91 or 92. | yes | Reason 19 requires a DAM, DS, cargo manifest or port delivery order. | rejects_reason_19_without_customs_document |
| ERR-3445 | `related_documents[].type` | Reason 19: only types 50, 52, 91 and 92 are allowed. | yes | This related document type is not allowed for reason 19. | rejects_invoice_related_to_reason_19 |
| ERR-3494 | `related_documents[].type` | Reason 19: at most one type 91. | yes | Only one cargo manifest is allowed. | rejects_two_cargo_manifests |
| ERR-3612 | `related_documents[].type` | Reason 19: at most one type 92. | yes | Only one port delivery order is allowed. | rejects_two_port_delivery_orders |
| ERR-3463 | `related_documents[].type` | Reason 19 with a type 91: no type 50 or 52. | yes | A cargo manifest cannot be combined with a DAM or DS. | rejects_cargo_manifest_with_dam |
| ERR-3613 | `related_documents[].type` | Reason 19 with a type 92: no type 50, 52 or 91. | yes | A port delivery order cannot be combined with other customs documents. | rejects_port_order_with_dam |
| ERR-3635 (2026-10) | `related_documents[].type` | When a type 50 is present, no other type may be sent. Confirmed for reason 13; exact scope unconfirmed. | yes | A DAM cannot be combined with other related document types. | rejects_dam_with_other_related_types |
| ERR-3352 | `related_documents[].type`, `items[].tariff_code` (new) | A type 49 or 80 without TOTAL requires at least one item with a tariff heading (7020). | yes | A deposit certificate requires at least one item with a tariff heading. | rejects_deposit_certificate_without_tariff_heading |
| ERR-3441 | `related_documents[].series_number` | Type 01 must match `^(F[A-Z0-9]{3}\|E001\|[0-9]{1,4})-[0-9]{1,8}$` with a number > 0. | yes | The invoice number must look like F001-123. | rejects_malformed_related_invoice_number |
| ERR-3441 | `related_documents[].series_number` | Type 03 must match `^(B[A-Z0-9]{3}\|EB01\|[0-9]{1,4})-[0-9]{1,8}$` with a number > 0. | yes | The sales receipt number must look like B001-123. | rejects_malformed_related_receipt_number |
| ERR-3441 | `related_documents[].series_number` | Type 04 must match `^(L[A-Z0-9]{3}\|E001\|[0-9]{1,4})-[0-9]{1,8}$` with a number > 0. | yes | The purchase settlement number must look like L001-123. | rejects_malformed_related_settlement_number |
| ERR-3441 | `related_documents[].series_number` | Type 09 must match `^(T[A-Z0-9]{3}\|EG07\|EG02)-[0-9]{1,8}$` with a number > 0. | yes | The related despatch advice number must look like T001-123. | rejects_malformed_related_despatch_number |
| ERR-3441 | `related_documents[].series_number` | Type 12 must match `^[a-zA-Z0-9-]{1,20}-[a-zA-Z0-9-]{1,20}$`. | yes | The ticket number must be series-number with up to 20 characters each. | rejects_malformed_related_ticket_number |
| ERR-3441 | `related_documents[].series_number` | Type 48 must match `^[0-9]{1,4}-[0-9]{1,7}$` with a number > 0. | yes | The operations voucher number must be 4-digit series and 7-digit number. | rejects_malformed_operations_voucher_number |
| ERR-3441 | `related_documents[].series_number` | Types 49 and 80: numeric, up to 15 digits, > 0. | yes | The deposit certificate number must be numeric with up to 15 digits. | rejects_non_numeric_deposit_certificate |
| ERR-3441 | `related_documents[].series_number` | Type 81: alphanumeric, up to 20. | yes | The SCOP code must have up to 20 letters or digits. | rejects_long_scop_code |
| ERR-3441 | `related_documents[].series_number` | Types 50 and 52 must match `^[0-9]{3}-[0-9]{4}-[0-9]{2}-[1-9][0-9]{0,5}$`. | yes | The DAM or DS number must look like 118-2026-10-123456. | rejects_malformed_dam_number |
| ERR-3441 | `related_documents[].series_number` | Reason 08: a type 50 regime must be `10` and a type 52 regime must be `18`. | yes | The customs regime does not match an import. | rejects_import_dam_with_wrong_regime |
| ERR-3441 | `related_documents[].series_number` | Reason 09: a type 50 regime must be `40` and a type 52 regime must be `48`. | yes | The customs regime does not match an export. | rejects_export_dam_with_wrong_regime |
| ERR-3441 | `related_documents[].series_number` | Reason 19: a type 50 regime must be in {10, 20, 21, 30, 36, 70, 80} and a type 52 regime must be `18`. | yes | The customs regime does not match a transfer of foreign goods. | rejects_reason_19_dam_with_wrong_regime |
| ERR-3441 (2026-10) | `related_documents[].series_number` | Reason 13, type 50: either `NNN-YYYY-28-[1-9][0-9]{0,7}`, or regime in {20, 21, 30, 36, 70, 71, 72, 74, 75, 80, 82, 90, 49, 51, 52, 60, 73, 86, 89, XC, XG, 81} with a correlative of 1–6 digits. Changed 2026-10-01 (details unconfirmed). | yes | The DAM regime is not allowed for reason 13. | rejects_reason_13_dam_with_wrong_regime |
| ERR-3441 | `related_documents[].series_number` | Reason 19, type 91: `^01-[0-9]{3}-[14]-[0-9]{4}-[1-9][0-9]{0,5}$`. Transport way 1 when `port.type`=1 and 4 when `port.type`=2. | yes | The cargo manifest number must look like 01-118-1-2026-123. | rejects_malformed_cargo_manifest_number |
| ERR-3441 | `related_documents[].series_number` | Type 92: numeric, up to 50 digits. | yes | The port delivery order number must be numeric. | rejects_non_numeric_port_order |
| ERR-3441 | `related_documents[].series_number` | Types 71–78: up to 100 characters, no whitespace. | yes | The authorization number must have up to 100 characters and no spaces. | rejects_authorization_number_with_spaces |
| ERR-3380 | `related_documents[].issuer_ruc` | Required for types 01, 03, 04, 09, 12, 48 and 92. | yes | The issuer RUC of the related document is required. | rejects_related_invoice_without_issuer_ruc |
| ERR-3409 | `related_documents[].issuer_ruc` | When present: exactly 11 digits. | yes | The related document issuer RUC must have 11 digits. | rejects_malformed_related_issuer_ruc |
| ERR-3382 | (builder) `IssuerParty` `schemeID` | Must be `6` for types 01, 03, 04, 09, 12, 48 and 92. | yes | The related document issuer must be identified by RUC. | builds_related_issuer_scheme_id_6 |
| ERR-3381 | `related_documents[].issuer_ruc` | Reason 01 or 03 with type 01, 03 or 12: must equal `issuer.ruc`. | yes | The related sales document must be issued by the sender. | rejects_sale_invoice_from_another_issuer |
| ERR-3381 | `related_documents[].issuer_ruc` | Type 09: must equal `issuer.ruc`. | yes | The related despatch advice must be issued by the sender. | rejects_related_despatch_from_another_issuer |
| ERR-3381 | `related_documents[].issuer_ruc` | Reason 02 with type 04 or 48: must equal `issuer.ruc`. | yes | The purchase settlement must be issued by the sender. | rejects_purchase_settlement_from_another_issuer |
| ERR-3381 | `related_documents[].issuer_ruc` | Reason 06 with type 01, 03 or 12: must equal `recipient.document_number`. | yes | For returns, the related invoice must be issued by the recipient. | rejects_return_invoice_not_from_recipient |
| ERR-2759 | `recipient.document_type` | Required. | yes | The recipient document type is required. | rejects_missing_recipient_document_type |
| ERR-2760 | `recipient.document_type` | Must be in catalog 06 (0, 1, 4, 6, 7, A–G). | yes | The recipient document type is not valid. | rejects_unknown_recipient_document_type |
| ERR-3417 | `recipient.document_type` | Reasons 06, 17 and 19: must be `6`. | yes | For this transfer reason the recipient must be identified by RUC. | rejects_return_to_recipient_without_ruc |
| ERR-2757 | `recipient.document_number` | Required. | yes | The recipient document number is required. | rejects_missing_recipient_document_number |
| ERR-2758 | `recipient.document_number` | Type 6: exactly 11 digits. | yes | The recipient RUC must have 11 digits. | rejects_recipient_ruc_not_eleven_digits |
| ERR-2758 | `recipient.document_number` | Type 1: exactly 8 digits. | yes | The recipient DNI must have 8 digits. | rejects_recipient_dni_not_eight_digits |
| ERR-2758 | `recipient.document_number` | Other types: up to 15 characters, no whitespace. | yes | The recipient document number must have up to 15 characters and no spaces. | rejects_recipient_passport_with_spaces |
| ERR-2555 | `recipient.*` | Reasons 01, 03, 05, 06, 09, 14 and 17: recipient type + number must differ from issuer (6 + `issuer.ruc`). | yes | The recipient cannot be the issuer for this transfer reason. | rejects_sale_to_self |
| ERR-2554 | `recipient.*` | Reasons 02, 04, 07 and 18: recipient type + number must equal the issuer's. | yes | For this transfer reason the recipient must be the issuer. | rejects_transfer_between_establishments_to_third_party |
| ERR-2761 | `recipient.name` | Required. | yes | The recipient name is required. | rejects_missing_recipient_name |
| OBS-4152 | `recipient.name` | Up to 250 characters, single-line, not blank. | yes | The recipient name must be single-line text of up to 250 characters. | rejects_recipient_name_too_long |
| OBS-4054 | `supplier.*` (new) | Reason not in {02, 07, 13}: supplier data must not be sent. | yes | Supplier data is only allowed for reasons 02, 07 and 13. | rejects_supplier_on_sale |
| OBS-4375 | `supplier.document_number` (new) | Reasons 02 and 07: a supplier is required. | yes | A supplier is required for purchases and pickups of transformed goods. | rejects_purchase_without_supplier |
| ERR-2552 | `supplier.document_type` (new) | Reasons 02, 07 and 13: required when a supplier number is sent. | yes | The supplier document type is required. | rejects_supplier_without_document_type |
| ERR-3447 | `supplier.document_type` (new) | Reason 02: one of 1, 4, 6, 7. Reason 07: 6. Reason 13: catalog 06. | yes | The supplier document type is not valid for this transfer reason. | rejects_purchase_supplier_with_passport_type_a |
| ERR-2723 | `supplier.document_number` (new) | Reasons 02, 07 and 13: required when a supplier type or name is sent. | yes | The supplier document number is required. | rejects_supplier_without_document_number |
| ERR-3448 | `supplier.*` (new) | Reasons 02 and 07: the supplier must differ from the issuer. | yes | The supplier cannot be the issuer. | rejects_supplier_equal_to_issuer |
| ERR-3442 | `supplier.document_number` (new) | Reasons 02 and 07 with related 01, 03 or 12: must equal one of their `issuer_ruc` values. | yes | The supplier must be the issuer of a related invoice or receipt. | rejects_supplier_not_matching_related_invoice |
| ERR-2724 | `supplier.document_number` (new) | 6: 11 digits. 1: 8 digits. Others: up to 15 characters, no whitespace. | yes | The supplier document number has an invalid format. | rejects_malformed_supplier_document_number |
| ERR-3449 | `supplier.name` (new) | Reasons 02, 07 and 13: required when a supplier number is sent. | yes | The supplier name is required. | rejects_supplier_without_name |
| OBS-4106 | `supplier.name` (new) | Up to 250 characters, single-line. | yes | The supplier name must be single-line text of up to 250 characters. | rejects_supplier_name_too_long |
| OBS-4377 | `buyer.*` (new) | Reason not 03 or 13: buyer data must not be sent. | yes | Buyer data is only allowed for reasons 03 and 13. | rejects_buyer_on_sale |
| OBS-4378 | `buyer.document_number` (new) | Reason 03: a buyer is required. | yes | A buyer is required for sales with delivery to third parties. | rejects_third_party_sale_without_buyer |
| ERR-3331 | `buyer.document_type` (new) | Reasons 03 and 13: required when a buyer number is sent. | yes | The buyer document type is required. | rejects_buyer_without_document_type |
| ERR-3332 | `buyer.document_type` (new) | Reasons 03 and 13: must be in catalog 06. | yes | The buyer document type is not valid. | rejects_unknown_buyer_document_type |
| ERR-3333 | `buyer.document_number` (new) | Reasons 03 and 13: required when a buyer type or name is sent. | yes | The buyer document number is required. | rejects_buyer_without_document_number |
| ERR-3334 | `buyer.*` (new) | Reason 03: the buyer must differ from the issuer. | yes | The buyer cannot be the issuer. | rejects_buyer_equal_to_issuer |
| ERR-3335 | `buyer.*` (new) | Reason 03: the buyer must differ from the recipient. | yes | The buyer cannot be the recipient. | rejects_buyer_equal_to_recipient |
| ERR-3337 | `buyer.document_number` (new) | 6: 11 digits. 1: 8 digits. Others: up to 15 characters, no whitespace. | yes | The buyer document number has an invalid format. | rejects_malformed_buyer_document_number |
| ERR-3339 | `buyer.name` (new) | Reason 03: required when a buyer number is sent. | yes | The buyer name is required. | rejects_buyer_without_name |
| OBS-4381 | `buyer.name` (new) | Up to 250 characters, single-line. | yes | The buyer name must be single-line text of up to 250 characters. | rejects_buyer_name_too_long |
| (none) | (builder) `cac:Shipment/cbc:ID` | Constant `SUNAT_Envio`; SUNAT does not validate it. | yes | The shipment ID must be SUNAT_Envio. | builds_shipment_id_sunat_envio |
| ERR-3404 | `transfer.reason_code` | Required. | yes | The transfer reason is required. | rejects_missing_reason_code |
| ERR-3405 | `transfer.reason_code` | Must be in catalog 20 (01–09, 13, 14, 17, 18, 19). | yes | The transfer reason is not valid. | rejects_unknown_reason_code |
| ERR-3457 | `transfer.reason_description` | Reason 13: required. | yes | A description is required when the transfer reason is Other. | rejects_reason_other_without_description |
| OBS-4190 | `transfer.reason_description` | Reason 13: 3–100 characters, single-line. | yes | The transfer reason description must have 3 to 100 characters. | rejects_short_reason_description |
| OBS-4190 | `transfer.reason_description` | Reason 13: at least 3 letters. | yes | The transfer reason description must contain at least 3 letters. | rejects_reason_description_without_letters |
| OBS-4190 | `transfer.reason_description` | Reason 13: must not consist only of SUNAT keywords ("Otros", "Traslado", "Venta", "Compra", … from the "Palabras Clave" sheet). Checked in REST but deterministic. | yes | The transfer reason description must explain the reason, not repeat a generic keyword. | rejects_reason_description_only_keyword |
| OBS-4440 | (builder) `cbc:HandlingInstructions` | Emit at most one. | yes | Only one transfer reason description is allowed. | builds_single_handling_instructions |
| ERR-2880 | `transfer.gross_weight` | Required. Since 2026-10-01 there are exceptions by related document type, reason and missing items (details unconfirmed; the known exception is reason 19 with a type 92, ERR-3625). | yes | The total gross weight is required. | rejects_missing_gross_weight |
| ERR-2523 | `transfer.gross_weight` | Positive decimal, up to 12 integer digits and up to 3 decimals. | yes | The gross weight must be positive with up to 12 digits and 3 decimals. | rejects_gross_weight_with_four_decimals |
| ERR-2881 | `transfer.weight_unit` | Required. | yes | The weight unit is required. | rejects_missing_weight_unit |
| ERR-2523 | `transfer.weight_unit` | Must be `KGM` or `TNE`. | yes | The weight unit must be KGM or TNE. | rejects_weight_unit_lbr |
| ERR-3625 | `transfer.gross_weight` | Reason 19 with a type 92: must not be sent. | yes | Gross weight is not allowed with a port delivery order. | rejects_gross_weight_with_port_order |
| ERR-3395 | `transfer.items_gross_weight` (new) | Reason not in {08, 09, 19}: must not be sent. | yes | The selected items' gross weight is only allowed for imports, exports and foreign goods. | rejects_items_gross_weight_on_sale |
| OBS-4383 | `transfer.items_gross_weight` (new) | Reason 09 without TOTAL: required. | yes | Partial exports require the gross weight of the selected items. | rejects_partial_export_without_items_gross_weight |
| ERR-3623 | `transfer.items_gross_weight` (new) | Reason 19 with a type 92: must not be sent. | yes | The selected items' gross weight is not allowed with a port delivery order. | rejects_items_gross_weight_with_port_order |
| ERR-3633 (2026-10) | `transfer.items_gross_weight` (new) | Reason 08 with type 50/52, without TOTAL and with no items: must not be sent. | yes | The selected items' gross weight is not allowed when no items are listed. | rejects_import_items_gross_weight_without_items |
| ERR-3397 | `transfer.items_gross_weight` (new) | Positive decimal, up to 12 integer digits and 3 decimals. | yes | The selected items' gross weight must be positive with up to 3 decimals. | rejects_malformed_items_gross_weight |
| ERR-3398 | (builder) `cbc:NetWeightMeasure@unitCode` | Must be `KGM`. | yes | The selected items' gross weight must be in kilograms. | builds_items_gross_weight_in_kgm |
| ERR-3418 | `transfer.weight_difference_reason` (new) | Reason not in {08, 09, 19}: must not be sent. | yes | The weight difference reason is only allowed for imports, exports and foreign goods. | rejects_weight_difference_reason_on_sale |
| OBS-4387 | `transfer.weight_difference_reason` (new) | Reason 09 without TOTAL: required. | yes | Partial exports require the reason for the weight difference. | rejects_partial_export_without_weight_difference_reason |
| ERR-3624 | `transfer.weight_difference_reason` (new) | Reason 19 with a type 92: must not be sent. | yes | The weight difference reason is not allowed with a port delivery order. | rejects_weight_difference_reason_with_port_order |
| ERR-3634 (2026-10) | `transfer.weight_difference_reason` (new) | Reason 08 with type 50/52, without TOTAL and with no items: must not be sent. | yes | The weight difference reason is not allowed when no items are listed. | rejects_import_weight_difference_reason_without_items |
| OBS-4428 | `transfer.weight_difference_reason` (new) | Up to 250 characters, single-line. | yes | The weight difference reason must be single-line text of up to 250 characters. | rejects_long_weight_difference_reason |
| ERR-3489 | `transfer.package_count` | Integer, up to 13 digits. | yes | The package count must be a whole number with up to 13 digits. | rejects_fractional_package_count |
| ERR-3419 | `transfer.package_count` | Required when there is no container and either reason 09 with type 50/52, or reason 19 with type 91. | yes | The package count is required when no container is declared. | rejects_export_without_packages_or_container |
| ERR-3621 | `transfer.package_count`, `containers[]` (new) | Reasons 08, 09 and 19 with type 50/52, or reason 19 with type 91: package count and containers cannot both be sent. | yes | Send either containers or a package count, not both. | rejects_export_with_packages_and_container |
| ERR-3626 | `transfer.package_count` | Reason 19 with a type 92: must not be sent. | yes | The package count is not allowed with a port delivery order. | rejects_package_count_with_port_order |
| ERR-3631 | `transfer.package_count` | Reason 08 or 19 with type 50/52, with TOTAL and no container: required. | yes | The package count is required for a total DAM transfer without containers. | rejects_total_import_without_packages |
| ERR-3632 | `transfer.package_count` | Reason 19 (and before 2026-10-01 also 08) with type 50/52, without TOTAL and without containers: required. | yes | The package count is required when no container is declared. | rejects_partial_foreign_goods_without_packages |
| ERR-3420 | `containers[]` (new) | Reasons 08, 09 and 19: at most 2 containers. | yes | At most two containers are allowed. | rejects_three_containers |
| ERR-3421 | `containers[].number` (new) | Must not repeat. | yes | Container numbers must not repeat. | rejects_duplicate_container_number |
| OBS-4071 | `containers[].number` (new) | Up to 17 characters: `[A-Z0-9/-]`. | yes | The container number must have up to 17 uppercase letters, digits, - or /. | rejects_lowercase_container_number |
| ERR-3627 | `containers[]` (new) | Reason 19 with a type 92: must not be sent. | yes | Containers are not allowed with a port delivery order. | rejects_container_with_port_order |
| ERR-3487 | `containers[]` (new) | With MCC: at least one container. | yes | A cargo-manifest container transfer requires a container. | rejects_manifest_container_flag_without_container |
| ERR-3422 | `containers[].seal` (new) | Required when the container has a number, MCC is absent, and either reason 09 without TOTAL, or reason 08/09/19 with TOTAL. | yes | A seal number is required for each container. | rejects_export_container_without_seal |
| ERR-3495 | `containers[].seal` (new) | Reason 19 with MCC, when the matching item line has 7028 = `0` (not empty): required. | yes | A seal number is required for a non-empty container. | rejects_loaded_manifest_container_without_seal |
| ERR-3423 | `containers[].seal` (new) | Must not repeat across containers. | yes | Seal numbers must not repeat. | rejects_duplicate_seal_number |
| ERR-3628 | `containers[].seal` (new) | Reason 19 with a type 92: must not be sent. | yes | Containers are not allowed with a port delivery order. | rejects_seal_with_port_order |
| OBS-4074 | `containers[].seal` (new) | Reasons 08, 09 and 19: up to 100 characters `[A-Z0-9,]`, not all zeros. | yes | The seal number must use uppercase letters, digits and commas only. | rejects_seal_with_spaces |
| ERR-2532 | `transfer.transport_mode` | Required. | yes | The transport mode is required. | rejects_missing_transport_mode |
| ERR-2773 | `transfer.transport_mode` | Must be `01` or `02` (catalog 18). | yes | The transport mode must be 01 (public) or 02 (private). | rejects_unknown_transport_mode |
| ERR-3406 | `transfer.start_date` | Required when mode 02, or mode 01 with VCT and without M1L. | yes | The transfer start date is required. | rejects_private_transport_without_start_date |
| ERR-3407 | `transfer.start_date` | Same cases: format `YYYY-MM-DD`. | yes | The transfer start date must use the format YYYY-MM-DD. | rejects_malformed_start_date |
| ERR-3343 | `transfer.start_date` | Mode 02: must be ≥ `issue_date`. | yes | The transfer start date cannot be before the issue date. | rejects_start_date_before_issue_date |
| ERR-3616 | `transfer.start_date` | Mode 01 with VCT and without M1L: must be ≥ `transfer.carrier_handover_date`. | yes | The transfer start date cannot be before the handover to the carrier. | rejects_start_date_before_carrier_handover |
| ERR-3617 | `transfer.carrier_handover_date` (new) | Mode 01: required (XML `cac:ShipmentStage/cac:LoadingTransportEvent/cbc:OccurrenceDate`). | yes | The date the goods are handed to the carrier is required for public transport. | rejects_public_transport_without_handover_date |
| ERR-3618 | `transfer.carrier_handover_date` (new) | Mode 01: must be ≥ `issue_date`. | yes | The carrier handover date cannot be before the issue date. | rejects_handover_date_before_issue_date |
| ERR-3619 | `transfer.carrier_handover_date` (new) | Mode 01: format `YYYY-MM-DD`. | yes | The carrier handover date must use the format YYYY-MM-DD. | rejects_malformed_handover_date |
| ERR-3388 | `transfer.indicators[]` | Each value must be one of the 7 Remitente indicators (see catalogs.md §2). Any `SUNAT_*` value outside that list is rejected. | yes | The indicator is not valid for a sender despatch advice. | rejects_freight_payer_indicator |
| ERR-3344 | `transfer.indicators[]` | No indicator may repeat. | yes | Indicators must not repeat. | rejects_duplicate_indicator |
| ERR-3392 | `transfer.indicators[]` | TOTAL is only allowed with reasons 08, 09 and 19. | yes | The total DAM/DS transfer indicator is only allowed for imports, exports and foreign goods. | rejects_total_dam_indicator_on_sale |
| ERR-3485 | `transfer.indicators[]` | Reason 19 with a type 91 or 92: TOTAL is not allowed. | yes | The total DAM/DS transfer indicator requires a DAM or DS. | rejects_total_dam_indicator_with_cargo_manifest |
| OBS-4437 | `transfer.indicators[]` | Reason 08 without TOTAL: observation (the issuer is responsible for pending balances). | yes (accepted: observation only) | Partial import transfers are accepted with an observation; consider the total DAM/DS indicator. | accepts_partial_import_without_total_indicator |
| ERR-3450 | `transfer.indicators[]` | Mode 02: VCT is not allowed. | yes | The carrier vehicles and drivers indicator is not allowed for private transport. | rejects_carrier_vehicles_indicator_on_private_transport |
| ERR-3451 | `transfer.indicators[]` | Mode 01: VCT and M1L cannot be combined. | yes | The carrier vehicles and drivers indicator cannot be combined with the M1/L indicator. | rejects_carrier_vehicles_with_m1l_indicator |
| ERR-3615 | `transfer.indicators[]` | Mode 01: VCT and scheduled transshipment cannot be combined. | yes | The carrier vehicles and drivers indicator cannot be combined with scheduled transshipment. | rejects_carrier_vehicles_with_transshipment_indicator |
| ERR-3478 | `transfer.indicators[]` | MCC is only allowed with reason 19 and a type 91. | yes | The cargo-manifest container indicator requires reason 19 and a cargo manifest. | rejects_manifest_container_indicator_outside_reason_19 |
| ERR-3374 | (builder) `cbc:TransportEventTypeCode` | Never emit it; it is reserved for event guides. | yes | Transport event types are not allowed. | builds_without_transport_event_type |
| ERR-3347 | `carrier.*` | Mode 02: no carrier type, number or name. | yes | Carrier data is not allowed for private transport. | rejects_carrier_on_private_transport |
| ERR-2561 | `carrier.document_type` | Mode 01 without M1L: required. | yes | The carrier document type is required. | rejects_public_transport_without_carrier_type |
| ERR-2485 | `carrier.document_type` | Mode 01 without M1L: must be `6`. | yes | The carrier must be identified by RUC. | rejects_carrier_with_dni |
| ERR-2558 | `carrier.document_number` | Mode 01 without M1L: required. | yes | The carrier RUC is required. | rejects_public_transport_without_carrier_ruc |
| XSD (an11/n11) | `carrier.document_number` | Exactly 11 digits. | yes | The carrier RUC must have 11 digits. | rejects_carrier_ruc_not_eleven_digits |
| ERR-2560 | `carrier.document_number` | Mode 01 without M1L: must differ from `issuer.ruc`. | yes | The carrier cannot be the issuer; use private transport instead. | rejects_carrier_equal_to_issuer |
| ERR-2563 | `carrier.name` | Mode 01 without M1L: required. | yes | The carrier name is required. | rejects_public_transport_without_carrier_name |
| OBS-4165 | `carrier.name` | Mode 01 without M1L: 3–250 characters, single-line. | yes | The carrier name must have 3 to 250 characters. | rejects_short_carrier_name |
| OBS-4391 | `carrier.mtc_registration` | Mode 01 without M1L: required and not empty. | yes | The carrier MTC registration number is required. | rejects_public_transport_without_mtc_registration |
| OBS-4392 | `carrier.mtc_registration` | Mode 01 without M1L: up to 20 characters `[A-Z0-9]`, not all zeros. | yes | The MTC registration must have up to 20 uppercase letters or digits. | rejects_mtc_registration_with_dash |
| ERR-3353 | (builder) `CarrierParty` | A single `cac:PartyLegalEntity` holds the name and MTC number. | yes | Only one carrier legal entity is allowed. | builds_single_carrier_legal_entity |
| OBS-4396, ERR-3353, OBS-4394, OBS-4395, OBS-4397 | `carrier.authorization_number`, `carrier.authorization_entity` (new) | Optional: 3–50 single-line characters, only one, entity in D-37, sent together. | yes | The authorization number and its issuing entity must be sent together. | rejects_carrier_authorization_without_entity |
| ERR-2566 | `vehicles[0].plate` | Required when mode 02 without M1L, or mode 01 with VCT and without M1L. | yes | The vehicle plate is required. | rejects_private_transport_without_vehicle |
| ERR-3354 | `vehicles[0].plate` | Mode 01 without M1L and without VCT: must not be sent. | yes | Vehicle data is only allowed for public transport when the carrier vehicles indicator is set. | rejects_vehicle_on_public_transport_without_indicator |
| ERR-2567 | `vehicles[].plate` | 6–8 characters `[A-Z0-9]`, no spaces or dashes, not all zeros. | yes | The plate must have 6 to 8 uppercase letters or digits without dashes. | rejects_plate_with_dash |
| OBS-4399 | `vehicles[].registration_certificate` (new) | Mode 01 with VCT and without M1L: required for the main vehicle and for each secondary vehicle with a plate. | yes | The vehicle TUC or registration certificate is required. | rejects_carrier_vehicle_without_tuc |
| ERR-3452 | `vehicles[0].registration_certificate` (new) | Mode 01 without VCT: must not be sent. | yes | Vehicle registration data is not allowed without the carrier vehicles indicator. | rejects_tuc_on_public_transport_without_indicator |
| ERR-3355 | `vehicles[].registration_certificate` (new) | 10–15 characters `[A-Z0-9]`, not all zeros. | yes | The TUC or registration certificate must have 10 to 15 uppercase letters or digits. | rejects_short_tuc |
| ERR-3452 | `vehicles[0].authorization_number` (new) | With M1L, or mode 01 without M1L and without VCT: must not be sent. | yes | Vehicle authorizations are not allowed in this case. | rejects_vehicle_authorization_with_m1l |
| OBS-4406, ERR-3356, OBS-4403, OBS-4407, OBS-4405 | `vehicles[].authorization_number`, `vehicles[].authorization_entity` (new) | Optional: 3–50 single-line characters, one per vehicle, entity in D-37, sent together. | yes | The authorization number and its issuing entity must be sent together. | rejects_vehicle_authorization_without_entity |
| OBS-4389 | `vehicles[1..]` | At most 2 secondary vehicles. | yes | At most two secondary vehicles are allowed. | rejects_three_secondary_vehicles |
| ERR-3453 | `vehicles[1..].plate` | With M1L, or mode 01 without M1L and without VCT: must not be sent. | yes | Secondary vehicles are not allowed in this case. | rejects_secondary_vehicle_with_m1l |
| ERR-3454 | `vehicles[1..].registration_certificate`, `authorization_number` (new) | Mode 01 without VCT, or M1L (authorization): must not be sent. | yes | Secondary vehicles are not allowed in this case. | rejects_secondary_vehicle_tuc_without_indicator |
| ERR-3357 | `drivers[0]` | Required when mode 02 without M1L, or mode 01 with VCT and without M1L. | yes | A main driver is required. | rejects_private_transport_without_driver |
| ERR-3358 | (builder) `drivers[]` | Exactly one `JobTitle` `Principal`. | yes | Only one main driver is allowed. | builds_single_main_driver |
| ERR-3455 | `drivers[0].*` | With M1L, or mode 01 without M1L and without VCT: no main driver data. | yes | Driver data is not allowed in this case. | rejects_driver_on_public_transport_without_indicator |
| ERR-3456 | `drivers[1..].*` | With M1L, or mode 01 without M1L and without VCT: no secondary driver data. | yes | Driver data is not allowed in this case. | rejects_secondary_driver_with_m1l |
| (none) | `drivers[1..]` | At most 2 secondary drivers ("incremental hasta 2"; the carrier rule OBS-4376 has no Remitente code). | yes | At most two secondary drivers are allowed. | rejects_three_secondary_drivers |
| ERR-2570 | `drivers[].document_type` | Required for the main driver when one is required. Required for a secondary driver that has a document number. | yes | The driver document type is required. | rejects_driver_without_document_type |
| ERR-2571 | `drivers[].document_type` | Must be in catalog 06 and must not be `6`. | yes | The driver document type must be a personal ID, not a RUC. | rejects_driver_with_ruc |
| ERR-2568 | `drivers[].document_number` | Required for the main driver when one is required. Required for a secondary driver that has a document type or licence. | yes | The driver document number is required. | rejects_driver_without_document_number |
| ERR-2569 | `drivers[].document_number` | Type 1: 8 digits. Others: up to 15 characters, no whitespace. | yes | The driver document number has an invalid format. | rejects_driver_dni_with_seven_digits |
| ERR-3360 | `drivers[].first_name` | Required for the main driver when one is required. Required for a secondary driver that has a licence. | yes | The driver first name is required. | rejects_driver_without_first_name |
| ERR-3361 | `drivers[].last_name` | Same as the first name. | yes | The driver last name is required. | rejects_driver_without_last_name |
| OBS-4409 | `drivers[].first_name`, `drivers[].last_name` | Up to 250 characters, single-line. | yes | Driver names must be single-line text of up to 250 characters. | rejects_driver_name_with_line_break |
| ERR-2572 | `drivers[].license_number` | Required for the main driver when one is required. Required for a secondary driver that has a document number. | yes | The driver licence number is required. | rejects_driver_without_license |
| ERR-2573 | `drivers[].license_number` | 9–10 characters `[A-Z0-9]`, not all zeros. | yes | The driver licence must have 9 or 10 uppercase letters or digits. | rejects_license_with_eight_characters |
| ERR-3362 | `drivers[1..].license_number` | Secondary drivers must not repeat a licence number (empty ones ignored). | yes | Drivers must not be repeated. | rejects_duplicate_secondary_driver_license |
| ERR-2775 | `origin.ubigeo` | Required. | yes | The origin ubigeo is required. | rejects_missing_origin_ubigeo |
| ERR-2776 | `origin.ubigeo` | Exactly 6 digits. | yes | The origin ubigeo must have 6 digits. | rejects_origin_ubigeo_with_five_digits |
| ERR-3363 | `origin.ubigeo` | Must exist in catalog 13 (INEI). | yes | The origin ubigeo does not exist. | rejects_unknown_origin_ubigeo |
| ERR-3483 | `port.*` (new) | Reason 19: a port or airport is required. | yes | A port or airport is required for foreign goods transfers. | rejects_reason_19_without_port |
| ERR-3364 | `origin.ubigeo` | Reasons 08 and 19 with a valid port or airport: must equal its ubigeo (catalogs 63/64). | yes | The origin ubigeo does not match the port or airport. | rejects_import_origin_ubigeo_not_matching_port |
| ERR-2577 | `origin.address` | Required. | yes | The origin address is required. | rejects_missing_origin_address |
| OBS-4076 | `origin.address` | 3–500 characters, single-line. | yes | The origin address must have 3 to 500 characters on one line. | rejects_origin_address_with_line_break |
| ERR-3410 | `origin.establishment_ruc` (new) | Required when `origin.establishment_code` is set. | yes | The RUC that owns the origin establishment is required. | rejects_origin_establishment_without_ruc |
| ERR-3409 | `origin.establishment_ruc` (new) | Exactly 11 digits. | yes | The origin establishment RUC must have 11 digits. | rejects_malformed_origin_establishment_ruc |
| ERR-3411 | `origin.establishment_ruc` (new) | Reasons 02, 07 and 08: must differ from `issuer.ruc`. | yes | For this reason the origin establishment cannot belong to the issuer. | rejects_purchase_from_own_establishment |
| ERR-3414 | `origin.establishment_ruc` (new) | Reason 04: must equal `issuer.ruc`. | yes | For transfers between own establishments the origin must belong to the issuer. | rejects_own_transfer_from_third_party_establishment |
| ERR-3365 | `origin.establishment_code` | Required when the origin establishment RUC is set, when reason is 04, or when reason is 08 without a port or airport. | yes | The origin establishment code is required. | rejects_own_transfer_without_origin_establishment |
| XSD (n4) | `origin.establishment_code` | Exactly 4 digits (`0000` = main address). | yes | The origin establishment code must have 4 digits. | rejects_origin_establishment_code_with_letters |
| ERR-3413 | `origin.latitude`, `origin.longitude` (new) | Signed decimal, up to 3 integer digits and 8 decimals. | yes | Coordinates must have up to 3 integer digits and 8 decimals. | rejects_origin_latitude_with_nine_decimals |
| ERR-2775 | `destination.ubigeo` | Reason not 18: required. | yes | The destination ubigeo is required. | rejects_missing_destination_ubigeo |
| ERR-2776 | `destination.ubigeo` | Reason not 18: exactly 6 digits. | yes | The destination ubigeo must have 6 digits. | rejects_destination_ubigeo_with_letters |
| ERR-3368 | `destination.ubigeo` | Reason not 18: must exist in catalog 13. | yes | The destination ubigeo does not exist. | rejects_unknown_destination_ubigeo |
| ERR-3364 | `destination.ubigeo` | Reason 09 with a valid port: must equal the port's ubigeo (catalog 63). | yes | The destination ubigeo does not match the port. | rejects_export_destination_ubigeo_not_matching_port |
| ERR-2574 | `destination.address` | Reason not 18: required. | yes | The destination address is required. | rejects_missing_destination_address |
| OBS-4068 | `destination.address` | Reason not 18: 3–500 characters, single-line. | yes | The destination address must have 3 to 500 characters on one line. | rejects_short_destination_address |
| ERR-3410 | `destination.establishment_ruc` (new) | Required when `destination.establishment_code` is set. | yes | The RUC that owns the destination establishment is required. | rejects_destination_establishment_without_ruc |
| ERR-3409 | `destination.establishment_ruc` (new) | Exactly 11 digits. | yes | The destination establishment RUC must have 11 digits. | rejects_malformed_destination_establishment_ruc |
| ERR-3411 | `destination.establishment_ruc` (new) | Reasons 01, 03, 05, 06, 14 and 17: must differ from `issuer.ruc`. | yes | For this reason the destination establishment cannot belong to the issuer. | rejects_sale_to_own_establishment |
| ERR-3414 | `destination.establishment_ruc` (new) | Reason 04: must equal `issuer.ruc`. | yes | For transfers between own establishments the destination must belong to the issuer. | rejects_own_transfer_to_third_party_establishment |
| ERR-3488 | `destination.establishment_ruc` (new) | Reason 19: must equal `recipient.document_number`. | yes | The destination establishment must belong to the recipient. | rejects_foreign_goods_destination_not_recipient |
| ERR-3369 | `destination.establishment_code` | Required when the destination establishment RUC is set, when reason is 04 or 19, or when reason is 09 without a port. | yes | The destination establishment code is required. | rejects_own_transfer_without_destination_establishment |
| ERR-3416 | `destination.establishment_code` | Reason 18: must not be sent. | yes | A destination establishment is not allowed for itinerant issuer transfers. | rejects_itinerant_transfer_with_destination_establishment |
| XSD (n4) | `destination.establishment_code` | Exactly 4 digits. | yes | The destination establishment code must have 4 digits. | rejects_destination_establishment_code_with_three_digits |
| ERR-3413 | `destination.latitude`, `destination.longitude` (new) | Signed decimal, up to 3 integer digits and 8 decimals. | yes | Coordinates must have up to 3 integer digits and 8 decimals. | rejects_destination_longitude_with_four_integer_digits |
| OBS-4413 | `port.code` (new) | Reasons 08 and 09 with `port.type` = 1, and reason 08 with `port.type` = 2: required. | yes | The port or airport code is required when a location type is given. | rejects_port_type_without_code |
| ERR-3484 | `port.code` (new) | Reason 19 with `port.type` 1 or 2: required. | yes | The port or airport code is required. | rejects_reason_19_port_type_without_code |
| ERR-3459 | `port.code` (new) | Reasons 08, 09 and 19 with `port.type` = 1: must be in catalog 63. | yes | The port code is not valid. | rejects_unknown_port_code |
| ERR-3460 | `port.code` (new) | Reasons 08 and 19 with `port.type` = 2: must be in catalog 64. | yes | The airport code is not valid. | rejects_unknown_airport_code |
| OBS-4415 | `port.type` (new) | Reasons 08, 09 and 19 with a port code: required. | yes | The location type is required when a port or airport code is given. | rejects_port_code_without_type |
| OBS-4416 | `port.type` (new) | Must be `1` (port) or `2` (airport). | yes | The location type must be 1 (port) or 2 (airport). | rejects_port_type_three |
| OBS-4418 | `port.name` (new) | Required when a port or airport code is given (up to 200). | yes | The port or airport name is required. | rejects_port_code_without_name |
| (XSD) | `items[]` | At least one `cac:DespatchLine`. | yes | At least one item is required. | rejects_despatch_without_items |
| ERR-2023 | (builder) `cac:DespatchLine/cbc:ID` | Numeric, up to 4 digits, so at most 9999 items. | yes | A despatch advice can have at most 9999 items. | rejects_more_than_9999_items |
| ERR-2752 | (builder) `cac:DespatchLine/cbc:ID` | Must not repeat; number lines sequentially. | yes | Item line numbers must not repeat. | builds_unique_line_ids |
| ERR-3629, ERR-3630 | `items[]` | Reason 19 with a type 92: exactly one placeholder line (`cbc:ID`=1, `cac:OrderLineReference/cbc:LineID`=1, empty `cac:Item`) and no goods. | yes | No items are allowed with a port delivery order. | rejects_items_with_port_order |
| ERR-2580 | `items[].quantity` | Required unless TOTAL, MCC, or reason 08/19. | yes | The item quantity is required. | rejects_item_without_quantity |
| ERR-2780 | `items[].quantity` | Positive decimal, up to 12 integer digits and up to 10 decimals (no type 91). | yes | The item quantity must be positive with up to 12 digits and 10 decimals. | rejects_item_quantity_with_eleven_decimals |
| ERR-2780 | `items[].quantity` | With a type 91 and no MCC: positive integer, up to 10 digits. | yes | The item quantity must be a whole number for cargo manifest transfers. | rejects_fractional_quantity_with_cargo_manifest |
| (XSD) | `items[].quantity` | Must be > 0 ("positive"). | yes | The item quantity must be greater than zero. | rejects_zero_item_quantity |
| ERR-2883 | `items[].unit_code` | Required unless TOTAL or MCC. | yes | The item unit of measure is required. | rejects_item_without_unit_code |
| OBS-4320 | `items[].unit_code` | Without TOTAL, reason not in {08, 09, 13, 19}: must be in catalog 03 (UN/ECE Rec. 20). | yes | The item unit of measure is not a valid UN/ECE code. | rejects_unknown_item_unit_code |
| OBS-4320 | `items[].unit_code` | Without TOTAL, reason 13: catalog 03 or 65. Since 2026-10-01, with a type 50: catalog 65. | yes | The item unit of measure is not valid for this transfer. | rejects_reason_other_unknown_unit_code |
| ERR-3446 | `items[].unit_code` | Without TOTAL, reason 08/09/19 with type 50/52: must be in catalog 65. | yes | The item unit of measure must be a customs (catalog 65) unit. | rejects_export_item_unit_outside_catalog_65 |
| ERR-3446 | `items[].unit_code` | Reason 19 with a type 91 and without MCC: must be `U`. | yes | The item unit of measure must be U for cargo manifest transfers. | rejects_cargo_manifest_item_unit_not_u |
| ERR-2781 | `items[].description` | Required unless TOTAL. | yes | The item description is required. | rejects_item_without_description |
| OBS-4084 | `items[].description` | 3–500 characters, not only spaces (line breaks allowed). | yes | The item description must have 3 to 500 characters. | rejects_item_description_with_two_characters |
| OBS-4085 | `items[].code` | Optional: up to 30 characters, single-line. | yes | The item code must have up to 30 characters on one line. | rejects_item_code_longer_than_30 |
| ERR-3372 | `items[].sunat_product_code` | Required when `items[].normalized_good` (7022) = 1 and no TOTAL. | yes | Normalized goods require a SUNAT product code. | rejects_normalized_good_without_product_code |
| ERR-3002 | `items[].sunat_product_code` | Numeric, up to 8 digits, not all zeros. | yes | The SUNAT product code must be numeric with up to 8 digits. | rejects_product_code_with_letters |
| ERR-3373 | `items[].sunat_product_code` | Must exist in catalog 25 (UNSPSC). | no (catalog 25 is not vendored; SUNAT checks it) | The SUNAT product code does not exist. | — |
| ERR-3425 | `items[].sunat_product_code` | With `normalized_good` = 1 and no TOTAL: must be in catalog 62. | yes | The product code is not a normalized good. | rejects_normalized_good_with_unlisted_product_code |
| ERR-3375 | `items[].gtin` (new) | Optional: alphanumeric, up to 14. | yes | The GTIN must have up to 14 characters. | rejects_gtin_longer_than_14 |
| OBS-4335 | (builder) GTIN `schemeID` | One of `GTIN-8`, `GTIN-12`, `GTIN-13`, `GTIN-14`, chosen from the GTIN length. | yes | The GTIN type must match its length. | builds_gtin_scheme_from_length |
| OBS-4235, ERR-3064 | (builder) `cac:AdditionalItemProperty` | `cbc:Name` and `cbc:Value` must not be empty for codes 7020–7026 and 7028. | yes | Item properties must have a name and a value. | builds_item_properties_with_name_and_value |
| ERR-3426 | `items[].tariff_code` (new) | Required when `normalized_good` = 1 and no TOTAL. | yes | Normalized goods require a tariff heading. | rejects_normalized_good_without_tariff_code |
| ERR-3377 | `items[].tariff_code` (new) | Numeric, up to 10 digits, not all zeros. | yes | The tariff heading must be numeric with up to 10 digits. | rejects_tariff_code_with_dots |
| ERR-3429 | `items[].tariff_code` (new) | With `normalized_good` = 1 and no TOTAL: must be in catalog 62. | yes | The tariff heading is not a normalized good. | rejects_normalized_good_with_unlisted_tariff_code |
| ERR-3396 | `items[].normalized_good` (new) | Must be `0` or `1`. | yes | The normalized good flag must be 0 or 1. | rejects_normalized_good_flag_two |
| ERR-3379 | `items[].normalized_good` (new), `related_documents[]` | Reason not 19, no TOTAL, and some item with 7022 = 1: a related 49 or 80 is required. | yes | Normalized goods require an IVAP or withholding deposit certificate. | rejects_normalized_good_without_deposit_certificate |
| ERR-3427 | `items[].dam_number` (new) | Reason 09 without TOTAL: required (7021). | yes | Partial exports require the DAM number on each item. | rejects_partial_export_item_without_dam_number |
| ERR-3428 | `items[].dam_series` (new) | Reason 09 without TOTAL: required (7023). | yes | Partial exports require the DAM series on each item. | rejects_partial_export_item_without_dam_series |
| ERR-2769 | `items[].dam_number` (new) | Format `^[0-9]{3}-[0-9]{4}-[0-9]{2}-[1-9][0-9]{0,5}$`. | yes | The item DAM number must look like 118-2026-40-123456. | rejects_malformed_item_dam_number |
| ERR-3430 | `items[].dam_number` (new) | Reasons 08, 09 and 19 without TOTAL: must equal a related 50/52 `series_number`. | yes | The item DAM number must be one of the related DAM or DS. | rejects_item_dam_not_in_related_documents |
| ERR-3431 | `items[].dam_series` (new) | Numeric, up to 4 digits. | yes | The DAM series must be numeric with up to 4 digits. | rejects_dam_series_with_five_digits |
| ERR-3480 | `items[].manifest_container` (new) | Reason 19 with MCC: required (7026). | yes | The cargo manifest container is required on each item. | rejects_manifest_item_without_container |
| ERR-3490 | `items[].manifest_transport_document` (new) | Reason 19 with a type 91: required (7024). | yes | The cargo manifest transport document is required on each item. | rejects_manifest_item_without_transport_document |
| ERR-3491 | `items[].manifest_line` (new) | Reason 19 with a type 91: required (7025). | yes | The cargo manifest line number is required on each item. | rejects_manifest_item_without_line_number |
| ERR-3481 | `items[].manifest_seal` (new) | Reason 19 with MCC and 7028 = 0: required (7027). | yes | The seal is required for a non-empty manifest container. | rejects_loaded_manifest_item_without_seal |
| ERR-3482 | `items[].empty_container` (new) | Reason 19 with MCC: required (7028). | yes | The empty-container flag is required on each item. | rejects_manifest_item_without_empty_flag |
| ERR-3473 | `items[].manifest_*` (new) | Codes 7024–7028 are only allowed with reason 19. | yes | Cargo manifest item data is only allowed for reason 19. | rejects_manifest_item_data_on_sale |
| ERR-3466 | `items[].manifest_transport_document` (new) | Up to 25 characters `[A-Z0-9/\\-]`. | yes | The manifest transport document must have up to 25 uppercase letters, digits, /, \ or -. | rejects_lowercase_manifest_transport_document |
| ERR-3468 | `items[].manifest_line` (new) | Numeric, up to 5 digits, > 0, no leading zero. | yes | The manifest line number must be a positive number without leading zeros. | rejects_manifest_line_with_leading_zero |
| ERR-3472 | `items[].manifest_line` (new) | Type 91 without MCC: line + transport document must not repeat across items. | yes | Manifest line and transport document must not repeat. | rejects_duplicate_manifest_line |
| ERR-3492 | `items[].manifest_line` (new) | Type 91 with MCC: line + transport document + container must not repeat. | yes | Manifest line, transport document and container must not repeat. | rejects_duplicate_manifest_line_and_container |
| ERR-3470 | `items[].manifest_container` (new) | Up to 17 characters `[A-Z0-9/-]`. | yes | The manifest container must have up to 17 uppercase letters, digits, - or /. | rejects_malformed_manifest_container |
| ERR-3486 | `items[].manifest_container` (new) | Must equal one of `containers[].number`. | yes | The item container must be one of the declared containers. | rejects_item_container_not_declared |
| ERR-3474 | `items[].manifest_seal` (new) | Up to 100 characters `[A-Z0-9,]`, not all zeros. | yes | The item seal must use uppercase letters, digits and commas only. | rejects_malformed_item_seal |
| ERR-3476 | `items[].empty_container` (new) | Must be `0` or `1`. | yes | The empty-container flag must be 0 or 1. | rejects_empty_container_flag_two |
| OBS-4251, OBS-4252, OBS-4253 | (builder) `@listAgencyName`, `@listName`, `@listURI` | When emitted they must be exact: DespatchAdviceTypeCode (`PE:SUNAT` / `Tipo de Documento` / `…catalogo01`), DocumentTypeCode (`Documento relacionado al transporte` / `…catalogo61`), HandlingCode (`Motivo de traslado` / `…catalogo20`), TransportModeCode (`Modalidad de traslado` / `…catalogo18`), AddressTypeCode (`Establecimientos anexos`), AdditionalItemProperty NameCode (`Propiedad del item` / `…catalogo55`), CommodityClassification (`GS1 US` / `Item Classification`). | yes | List attributes must use SUNAT's exact values. | builds_exact_list_attributes |
| OBS-4255, OBS-4256, OBS-4257 | (builder) `@schemeName`, `@schemeAgencyName`, `@schemeURI` | Identity IDs: `Documento de Identidad` / `PE:SUNAT` / `…catalogo06`. Ubigeo IDs: `Ubigeos` / `PE:INEI`. Authorization entities: `Entidad Autorizadora` / `PE:SUNAT`. Ports: `Puertos` / `…catalogo63`. Airports: `Aeropuertos` / `…catalogo64`. | yes | Scheme attributes must use SUNAT's exact values. | builds_exact_scheme_attributes |
| OBS-4254 | (builder) `ItemClassificationCode@listID` | `UNSPSC` when emitted. | yes | The product classification list ID must be UNSPSC. | builds_unspsc_list_id |
| OBS-4258, OBS-4259 | (builder) `DeliveredQuantity@unitCodeListID`, `@unitCodeListAgencyName` | `UN/ECE rec 20` / `United Nations Economic Commission for Europe` when emitted. | yes | Unit attributes must use the UN/ECE values. | builds_exact_unit_attributes |
| ERR-1059 | (builder) `ext:UBLExtensions` signature | The XML must carry an XMLDSig signature. | yes | The despatch advice must be signed. | builds_signed_xml |
| ERR-2335 | (builder) signature | Nothing may change the XML after signing (no re-serialization or pretty printing). | yes | The signed XML must not be altered. | signature_verifies_after_packaging |

## Additional checks (ours, stricter than SUNAT's offline rules)

SUNAT does not reject these offline, but each one prevents a rejection against its registries or keeps the input unambiguous.

| Check | field | English message | test name |
|---|---|---|---|
| RUC check digit (module 11) on every RUC: issuer, recipient, supplier, buyer, carrier, establishments, related document issuers. A RUC that fails it cannot exist at SUNAT (ERR-3443, ERR-3348, ERR-3412…). | any RUC | The RUC check digit is invalid. | rejects_recipient_ruc_with_bad_check_digit, rejects_issuer_ruc_with_bad_check_digit, rejects_related_issuer_ruc_with_bad_check_digit |
| Number must be at least 1. | `number` | The number must have 1 to 8 digits. | rejects_number_zero |
| Series must be uppercase. | `series` | The series must be T followed by 3 uppercase letters or digits. | rejects_lowercase_series |
| The carrier handover date is only emitted for public transport, so it is refused elsewhere instead of being dropped. | `transfer.carrier_handover_date` | The carrier handover date is only allowed for public transport. | rejects_handover_date_on_private_transport |
| A port or airport is only meaningful for reasons 08, 09 and 19. | `port` | A port or airport is only allowed for imports, exports and foreign goods. | rejects_port_on_sale |
| The GTIN length picks its `schemeID` (OBS-4335), so it must be 8, 12, 13 or 14 digits. | `items[].gtin` | The GTIN must have 8, 12, 13 or 14 digits. | rejects_gtin_with_invalid_length |
| Units deleted from UN/ECE Rec. 20 (for example `BX`, `PK`) are refused. | `items[].unit_code` | The item unit of measure is not a valid UN/ECE code. | rejects_deleted_un_ece_unit_code |
| Reason 13 descriptions: Spanish connectors (y, de, la, para…) count as filler, so "Venta y compra" is still only keywords. | `transfer.reason_description` | The transfer reason description must explain the reason, not repeat a generic keyword. | rejects_reason_description_only_repeated_keywords |
| Unknown JSON fields are refused, and shape errors (wrong type, missing required object) are reported on their path. | any | The X field is not allowed. / The X field has an invalid type: expected …. | tests/sunat_documents.rs |

## Rules that need SUNAT registries (not offline-checkable)

| SUNAT code | field (our JSON path) | condition | offline-checkable | English message | test name |
|---|---|---|---|---|---|
| ERR-0154 | `issuer.ruc` | The caller (SOL user or PSE) must be authorized for the issuer RUC. | no | The credentials are not authorized to send for this RUC. | maps_sunat_0154_to_unauthorized_issuer |
| ERR-2325, ERR-2336 | (certificate) | The signing certificate must be registered with SUNAT and valid. | no | The signing certificate is not registered or has expired. | maps_sunat_2325_to_certificate_error |
| ERR-1033, ERR-1032 | `series`, `number` | Series-number was already sent with other data, or is voided or rejected. | no | This series and number were already used. | maps_sunat_1033_to_duplicate_number |
| ERR-2010, ERR-2011, ERR-3439 | `issuer.ruc` | Issuer RUC must be active, "habido", and liable to taxes other than income categories 1/2/4 only. | no | The issuer RUC is not active or not authorized. | maps_sunat_2010_to_inactive_issuer |
| ERR-2536 | `related_documents[].series_number` | A related electronic 09 must be voided "by change of recipient". | no | The related despatch advice is not voided for change of recipient. | maps_sunat_2536_to_related_despatch_error |
| ERR-3341, ERR-3465, ERR-3394 | `related_documents[]` (50/52) | The DAM/DS must exist, not be voided or filed, and multiple DAM/DS must share the importer or exporter. | no | The DAM or DS does not exist or is not valid. | maps_sunat_3341_to_dam_not_found |
| ERR-3464 | `related_documents[]` (91) | The cargo manifest must exist. | no | The cargo manifest does not exist. | maps_sunat_3464_to_manifest_not_found |
| OBS-4432, ERR-3342, OBS-4404 | `related_documents[]` (49/80) | The deposit certificate must not be reused in the last 15 days and must exist at SUNAT. | no | The deposit certificate is already used or not found. | maps_sunat_3342_to_deposit_reused |
| OBS-4382, ERR-3207 | `related_documents[]` (01/03/04/09/48) | The electronic receipt must exist, and a printed (numeric-series) one must be authorized. | no | The related document does not exist at SUNAT. | maps_sunat_3207_to_unauthorized_printed_document |
| ERR-3408, ERR-3614 | `related_documents[].issuer_ruc` | The RUC must exist, and for type 92 it must be a port administrator. | no | The related document issuer RUC does not exist. | maps_sunat_3408_to_unknown_related_issuer |
| ERR-3443, OBS-4373, OBS-4374, ERR-3444 | `recipient.document_number` | The RUC must exist (active and "habido" give OBS), and the DNI must exist in RENIEC. | no | The recipient document does not exist at SUNAT or RENIEC. | maps_sunat_3443_to_unknown_recipient |
| OBS-4435 | `recipient.document_number` | Reason 08: the recipient should be the DAM/DS importer. | no | The recipient is not the importer in the DAM or DS. | maps_sunat_4435_to_importer_mismatch |
| ERR-2621, OBS-4051, OBS-4052, ERR-2450 | `supplier.document_number` (new) | The supplier RUC or DNI must exist. | no | The supplier document does not exist at SUNAT or RENIEC. | maps_sunat_2621_to_unknown_supplier |
| ERR-3336, OBS-4379, OBS-4380, ERR-3338 | `buyer.document_number` (new) | The buyer RUC or DNI must exist. | no | The buyer document does not exist at SUNAT or RENIEC. | maps_sunat_3336_to_unknown_buyer |
| ERR-3348, ERR-3349, ERR-3350, ERR-3351 | `carrier.document_number` | The carrier RUC must exist, be active and "habido", and be liable to the right taxes. | no | The carrier RUC is not valid at SUNAT. | maps_sunat_3348_to_unknown_carrier |
| OBS-4393 | `carrier.mtc_registration` | Must be in the MTC registry. | no | The MTC registration was not found. | maps_sunat_4393_to_unknown_mtc_registration |
| OBS-4398, OBS-4400 | `vehicles[].plate`, `vehicles[].registration_certificate` (new) | Must be in the MTC plate and registration databases. | no | The vehicle plate or registration certificate was not found. | maps_sunat_4398_to_unknown_plate |
| ERR-3359, OBS-4412 | `drivers[]` | The DNI must exist in RENIEC, and the licence in the MTC database. | no | The driver DNI or licence was not found. | maps_sunat_3359_to_unknown_driver |
| ERR-3412 | `origin.establishment_ruc`, `destination.establishment_ruc` (new) | The RUC must exist. | no | The establishment RUC does not exist. | maps_sunat_3412_to_unknown_establishment_ruc |
| OBS-4468 | `origin.establishment_ruc` (new) | Reason 08 without a port or airport: should be the temporary-warehouse RUC in the DAM/DS (replaced ERR-3424 on 2026-06-01). | no | The origin establishment is not the DAM temporary warehouse. | maps_sunat_4468_to_warehouse_mismatch |
| ERR-3366, ERR-3367 | `origin.establishment_code` | Unless `0000`, the code must be registered for that RUC with the same ubigeo as `origin.ubigeo`. | no | The origin establishment is not registered or its ubigeo does not match. | maps_sunat_3366_to_unregistered_origin_establishment |
| ERR-3370, ERR-3371 | `destination.establishment_code` | Unless `0000`, the code must be registered for that RUC with the same ubigeo as `destination.ubigeo`. | no | The destination establishment is not registered or its ubigeo does not match. | maps_sunat_3370_to_unregistered_destination_establishment |
| OBS-4442 | `containers[]` (new) | With MCC: the number of item lines per container must not be fewer than the transport documents in the manifest. | no | The container lists fewer transport documents than the manifest. | maps_sunat_4442_to_manifest_container_mismatch |
| OBS-4436 | `items[].quantity` | With TOTAL and reason 08 or 19: quantity vs. DAM series balance (already used). | no | There is no remaining DAM balance for this transfer. | maps_sunat_4436_to_dam_balance_exhausted |
| ERR-3378 | `items[].tariff_code` (new) | Must exist in SUNAT's tariff list. | no | The tariff heading does not exist. | maps_sunat_3378_to_unknown_tariff_code |
| ERR-3432 | `items[].dam_series` (new) | Must exist as a series in the related DAM/DS. | no | The DAM series does not exist in the DAM. | maps_sunat_3432_to_unknown_dam_series |
| ERR-3467, ERR-3469, ERR-3471, ERR-3475, ERR-3477 | `items[].manifest_*` (new) | Transport document, line, container, seal and empty flag must match the cargo manifest. | no | The item does not match the cargo manifest. | maps_sunat_3467_to_manifest_mismatch |

## Carrier-only (deferred)

Rules that appear only in the `Guía-Transportista2_0` sheet (document type 31). The GRE Remitente does not use them.

| SUNAT code | condition |
|---|---|
| ERR-3345 | A related 31/65/66/67/68/69 allows at most 2 related documents. |
| ERR-3346 | Otherwise only 1 related document (except an electronic 09). |
| ERR-3433 | A related electronic 09 must exist for its issuer. |
| ERR-3620 | A related 09 must not be a "GRE Única" (sender GRE with VCT). |
| ERR-3622 | A related 09 must not be voided. |
| ERR-2541, ERR-2542 | Sender (remitente) document type present and in catalog 06. |
| ERR-3383, ERR-3384 | Sender document number present and well formed (RUC 11, DNI 8, other ≤15). |
| ERR-3385, OBS-4420, OBS-4421, ERR-3386 | Sender RUC exists, active, "habido"; sender DNI exists. |
| ERR-3387, OBS-4422 | Sender name present, ≤250 single-line. |
| ERR-3434 | Recipient must equal the recipient of the related electronic 09 (reason ≠ 18). |
| ERR-3435 | At least one item with quantity > 0 unless the related documents and total-transfer flag exempt it. |
| OBS-4434 | No item detail when the related 09/01/04/50/52 plus the total-goods flag cover it. |
| ERR-3458 | Item line 0 only allowed for the optional goods annotation. |
| OBS-4431 | No arrival ubigeo when the related 09 is printed (numeric series). |
| OBS-4178 | Arrival address required for a related printed 09 without scheduled transshipment. |
| OBS-4376 | At most 2 secondary drivers. |
| OBS-4429, OBS-4430 | Optional goods annotation (line 0) required in some cases; 3–500 chars. |
| OBS-4388 | Freight payer indicator (`SUNAT_Envio_IndicadorPagadorFlete_Remitente/Subcontratador/Tercero`) required. |
| OBS-4425, ERR-3391, OBS-4424, ERR-3390, ERR-3389 | Subcontractor document type 6, number present, ≠ carrier, RUC exists. |
| OBS-4426, OBS-4427 | Subcontractor name present, ≤250 single-line. |
| OBS-4401, ERR-3399, OBS-4402, ERR-3400, ERR-3401, ERR-3402 | Third-party freight payer document type in catalog 06, number present and well formed, exists. |
| OBS-4370, OBS-4423 | Third-party freight payer name present, ≤250 single-line. |
