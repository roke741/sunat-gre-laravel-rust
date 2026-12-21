# SUNAT catalogs for the GRE Remitente (document type 09)

Catalogs and special indicators that the sender despatch advice (*Guía de Remisión Electrónica Remitente*, UBL 2.1 `DespatchAdvice`, `CustomizationID` 2.0) uses. Rule codes such as `ERR-3417` or `OBS-4375` are SUNAT return codes. `ERR` rejects the document. `OBS` is accepted with an observation. See `gre-validation-rules.md` for the full rule table.

**Primary source.** SUNAT, *Reglas de Validación publicado al 20.06.2026* (GRE validation workbook, sheets `Catálogos` and `Guía-Remitente2_0`, change log to 2026-06-20):
`https://cpe.sunat.gob.pe/sites/default/files/2026-06/Reglas%20de%20Validaci%C3%B3n%20publicado%20al%2020.06.2026_0.xlsx` (SHA-256 `2464f123…a4fa`). cpe.sunat.gob.pe blocks automated clients (Cloudflare 403), so the file was taken from the Internet Archive copy of that exact URL. The SUNAT page "Sistemas de emisión" (`https://cpe.sunat.gob.pe/node/116`) now lists a newer workbook, *ValidacionesGREv20261106_publicacion_v1.0.xlsx* (06.11.2026), but it could not be downloaded. Its catalogs 06, 18, 20 and 61 were compared through the `thegreenter/sunat-catalog` generator output (commit of 2026-12-02, built from that file). They are identical to the 20.06.2026 file.

---

## 1. Catalog No. 20: transfer reason (`transfer.reason_code`)

XML: `/DespatchAdvice/cac:Shipment/cbc:HandlingCode` (`listAgencyName="PE:SUNAT"`, `listName="Motivo de traslado"`, `listURI="urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo20"`). Required (`ERR-3404`) and must be in the catalog (`ERR-3405`). Catalog 20 in the GRE workbook is used only by the GRE Remitente; the carrier GRE has no transfer reason. **All 14 codes are valid for the GRE Remitente.**

| Code | Spanish name (official) | English name |
|---|---|---|
| 01 | Venta | Sale |
| 02 | Compra | Purchase |
| 03 | Venta con entrega a terceros | Sale with delivery to third parties |
| 04 | Traslado entre establecimientos de la misma empresa | Transfer between establishments of the same company |
| 05 | Consignación | Consignment |
| 06 | Devolución | Return |
| 07 | Recojo de bienes transformados | Pickup of transformed goods |
| 08 | Importación | Import |
| 09 | Exportación | Export |
| 13 | Otros | Other |
| 14 | Venta sujeta a confirmación del comprador | Sale subject to buyer confirmation |
| 17 | Traslado de bienes para transformación | Transfer of goods for transformation |
| 18 | Traslado emisor itinerante CP | Transfer by itinerant issuer of payment receipts |
| 19 | Traslado de mercancía extranjera | Transfer of foreign goods |

**Differences from the open-source baseline** (01, 02, 04, 08, 09, 13, 14, 18, 19):
- 03, 05, 06, 07 and 17 exist and are valid. The baseline omitted them.
- The official name of code 19 is "Traslado de mercancía extranjera", not "Traslado a zona primaria". SUNAT added it on 2024-11-14.
- Codes 10, 11, 12, 15 and 16 do not exist in the GRE catalog.

### Per-reason requirements

"Recipient = issuer" compares document type and number (`recipient.document_type`/`document_number` against `6`/`issuer.ruc`). "Establishment RUC" is the RUC that owns the establishment code, sent in the `cbc:AddressTypeCode@listID` attribute (new JSON fields `origin.establishment_ruc` and `destination.establishment_ruc`).

| Code | Requirements (rule codes) |
|---|---|
| 01 Venta | Recipient ≠ issuer (ERR-2555). Destination establishment RUC ≠ issuer RUC (ERR-3411). A related 01/03/12 must have `issuer_ruc` = issuer RUC (ERR-3381). No supplier (OBS-4054) and no buyer (OBS-4377). |
| 02 Compra | Recipient = issuer (ERR-2554). A supplier should be sent (OBS-4375): document type 1/4/6/7 (ERR-3447), ≠ issuer (ERR-3448), RUC equal to the `issuer_ruc` of some related 01/03/12 (ERR-3442). Origin establishment RUC ≠ issuer RUC (ERR-3411). A related 04/48 must have `issuer_ruc` = issuer RUC (ERR-3381). |
| 03 Venta con entrega a terceros | Recipient ≠ issuer (ERR-2555). A buyer should be sent (OBS-4378): ≠ issuer (ERR-3334) and ≠ recipient (ERR-3335). Destination establishment RUC ≠ issuer RUC (ERR-3411). A related 01/03/12 must have `issuer_ruc` = issuer RUC (ERR-3381). |
| 04 Traslado entre establecimientos | Recipient = issuer (ERR-2554). Origin **and** destination establishment codes are required (ERR-3365, ERR-3369). Both establishment RUCs = issuer RUC (ERR-3414). |
| 05 Consignación | Recipient ≠ issuer (ERR-2555). Destination establishment RUC ≠ issuer RUC (ERR-3411). |
| 06 Devolución | Recipient document type must be 6 (RUC) (ERR-3417). Recipient ≠ issuer (ERR-2555). Destination establishment RUC ≠ issuer RUC (ERR-3411). A related 01/03/12 must have `issuer_ruc` = **recipient** RUC (ERR-3381). |
| 07 Recojo de bienes transformados | Recipient = issuer (ERR-2554). A supplier should be sent (OBS-4375): document type 6 (ERR-3447), ≠ issuer (ERR-3448), matching the `issuer_ruc` of a related 01/03/12 (ERR-3442). Origin establishment RUC ≠ issuer RUC (ERR-3411). |
| 08 Importación | A related DAM (50) or DS (52) is required (ERR-3440). Only related types 09, 49, 50, 52 and 80 are allowed (ERR-3445). DAM number regime 10 and DS regime 18 (ERR-3441). Origin establishment RUC ≠ issuer RUC (ERR-3411). The origin establishment code is required when no port or airport is given (ERR-3365). Recipient should be the importer in the DAM/DS (OBS-4435). Without `SUNAT_Envio_IndicadorTrasladoTotalDAMoDS` you get OBS-4437. Since 2026-10-01, with 50/52, not a total transfer and no items, the net weight and weight-difference reason must not be sent (ERR-3633, ERR-3634). |
| 09 Exportación | DAM (50) or DS (52) is required (ERR-3440). Only 09, 49, 50, 52 and 80 are allowed (ERR-3445). DAM regime 40 and DS regime 48 (ERR-3441). Recipient ≠ issuer (ERR-2555). The destination establishment code is required when no port is given (ERR-3369). When not a total transfer: net weight (OBS-4383) and weight-difference reason (OBS-4387), and items need DAM number 7021 and DAM series 7023 (ERR-3427, ERR-3428). Either the package count or containers must be given, never both (ERR-3419, ERR-3621). A container requires a seal (ERR-3422). Item units come from catalog 65 (ERR-3446). |
| 13 Otros | `transfer.reason_description` is required (ERR-3457): 3–100 characters, at least 3 letters, and not just catalog keywords such as "Otros" or "Venta" (OBS-4190, "Palabras Clave" sheet). Related 52 is not allowed (ERR-3445). Related 50 is allowed with regime 28 or the listed regimes (ERR-3441). Since 2026-10-01, when a 50 is present no other related type may be sent (ERR-3635) and item units must come from catalog 65 (OBS-4320). Supplier and buyer are optional. Item units come from catalog 03 or catalog 65 (OBS-4320). |
| 14 Venta sujeta a confirmación | Recipient ≠ issuer (ERR-2555). Destination establishment RUC ≠ issuer RUC (ERR-3411). |
| 17 Traslado para transformación | Recipient document type must be 6 (ERR-3417). Recipient ≠ issuer (ERR-2555). Destination establishment RUC ≠ issuer RUC (ERR-3411). |
| 18 Emisor itinerante | Recipient = issuer (ERR-2554, since 2026-06-01). Destination ubigeo and address are not required (ERR-2775, ERR-2574 do not apply). The destination establishment code must not be sent (ERR-3416). |
| 19 Mercancía extranjera | Recipient document type must be 6 (ERR-3417). Related 50, 52, 91 or 92 is required (ERR-3493), and only those are allowed (ERR-3445). At most one 91 (ERR-3494) and one 92 (ERR-3612). 91 excludes 50/52 (ERR-3463), and 92 excludes 50/52/91 (ERR-3613). A port or airport is mandatory (ERR-3483). The destination establishment code is required (ERR-3369) and its RUC = recipient RUC (ERR-3488). With 92: no weights, packages, containers or seals (ERR-3623–3628), and exactly one placeholder item line (ERR-3629, ERR-3630). With 91: items need MC data 7024/7025 (ERR-3490, ERR-3491) and the unit `U` (ERR-3446). |

Rules common to every reason: related types 91 and 92 are allowed only with reason 19 (ERR-3445). Related types 50 and 52 are allowed only with 08, 09, 13 (50 only) and 19 (ERR-3445). The net weight (`cbc:NetWeightMeasure`) and the weight-difference reason (`cbc:Information`) are allowed only with 08, 09 and 19 (ERR-3395, ERR-3418).

Source: SUNAT *Reglas de Validación publicado al 20.06.2026* (`…/2026-06/Reglas%20de%20Validaci%C3%B3n%20publicado%20al%2020.06.2026_0.xlsx`, sheets `Catálogos` and `Guía-Remitente2_0`). Catalog cross-checked against *ValidacionesGREv20261106_publicacion_v1.0.xlsx* through `github.com/thegreenter/sunat-catalog` `resources/gre/catalogs/20.php`. The 2026-10-01 deltas (ERR-3633/3634/3635, OBS-4320) are UNCONFIRMED in wording (sources: greenter `resources/gre/return-codes.php` messages and the LLB Solutions summary `https://llbsolutions.com/es/sunat-actualiza-validaciones-gre-peru-octubre-2026/`). Retrieved 2026-12-20.

---

## 2. Special indicators (`transfer.indicators[]`)

XML placement: each indicator is its own `/DespatchAdvice/cac:Shipment/cbc:SpecialInstructions` element whose text is the indicator name (an..60). Any `SpecialInstructions` value that starts with `SUNAT_` must be one of the 7 values below (ERR-3388). Each indicator may appear only once (ERR-3344). The carrier-only indicators (`SUNAT_Envio_IndicadorPagadorFlete_*`, subcontracting) are therefore **rejected** in a GRE Remitente.

| Indicator (exact value) | Meaning | Allowed when | Effects in the GRE Remitente |
|---|---|---|---|
| `SUNAT_Envio_IndicadorTransbordoProgramado` | Scheduled transshipment | Any reason or mode | Not allowed together with `IndicadorVehiculoConductoresTransp` in mode 01 (ERR-3615, since 2026-06-01). No other effect. |
| `SUNAT_Envio_IndicadorTrasladoVehiculoM1L` | Transfer in M1 or L category vehicles (cars, motorcycles) | Any mode | Mode 01: carrier type, RUC, name and MTC number are no longer required (ERR-2561/2558/2563, OBS-4391). Mode 02: vehicle plate and main driver are no longer required (ERR-2566, ERR-3357…). In both modes, vehicle authorizations, secondary vehicles and **all driver data must not be sent** (ERR-3452/3453/3454/3455/3456). Not allowed with `IndicadorVehiculoConductoresTransp` (ERR-3451). |
| `SUNAT_Envio_IndicadorRetornoVehiculoEnvaseVacio` | Vehicle returns with empty containers or packaging | Any | Only the duplicate check (ERR-3344). |
| `SUNAT_Envio_IndicadorRetornoVehiculoVacio` | Vehicle returns empty | Any | Only the duplicate check (ERR-3344). |
| `SUNAT_Envio_IndicadorTrasladoTotalDAMoDS` | Total transfer of the goods in the DAM/DS | Reasons 08, 09 and 19 only (ERR-3392), and not with related 91/92 (ERR-3485) | Item quantity, unit, description and product code are no longer required (ERR-2580, ERR-2883, ERR-2781, ERR-3372, ERR-3426). For 09, net weight, weight-difference reason and item 7021/7023 are no longer required. A container requires a seal (ERR-3422). Without a container, the package count is required for 08/19 (ERR-3631). Reason 08 without it gives OBS-4437. |
| `SUNAT_Envio_IndicadorVehiculoConductoresTransp` | The sender records the **carrier's** vehicles and drivers (RS 255-2015/SUNAT art. 3.1). This makes a "GRE Única", so no carrier GRE is needed. | Mode 01 only (ERR-3450). Not with M1L (ERR-3451) or Transbordo (ERR-3615). | In mode 01 without M1L: requires `transfer.start_date` (ERR-3406) ≥ the carrier handover date (ERR-3616), a main vehicle plate (ERR-2566), a main driver with document, names and licence (ERR-3357, 2570, 2568, 3360, 3361, 2572), and the vehicle TUC/CHV (OBS-4399). Secondary vehicles and drivers become allowed. **Without** this indicator in mode 01, vehicle, TUC, authorization and driver data **must not** be sent (ERR-3354, 3452, 3453, 3454, 3455, 3456). |
| `SUNAT_Envio_IndicadorTrasladoContenedorManifiestoCarga` | Container transfer declared in the cargo manifest (MC) | Reason 19 with related 91 only (ERR-3478) | Requires at least one container (ERR-3487) and per-item properties 7026 (container) and 7028 (empty-container flag) (ERR-3480, ERR-3482). A seal is required when the container is not empty (ERR-3481, ERR-3495). |

**Differences from the baseline:** all 6 baseline indicators are valid for the GRE Remitente. The official list adds a 7th, `SUNAT_Envio_IndicadorTrasladoContenedorManifiestoCarga`, which applies only to reason 19 with a cargo manifest.

Source: SUNAT *Reglas de Validación publicado al 20.06.2026*, sheet `Guía-Remitente2_0`, items 35–40-A and the rules that refer to them. Retrieved 2026-12-20.

---

## 3. Catalog No. 18: transport mode (`transfer.transport_mode`)

XML: `/DespatchAdvice/cac:Shipment/cac:ShipmentStage/cbc:TransportModeCode` (`listName="Modalidad de traslado"`, `listAgencyName="PE:SUNAT"`, `listURI="urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo18"`). Required (ERR-2532) and must be in the catalog (ERR-2773).

| Code | Spanish | English | Key consequences |
|---|---|---|---|
| 01 | Transporte público | Public transport (hired carrier) | Carrier RUC (type 6), name and MTC registration are required unless M1L. The carrier handover date `cbc:OccurrenceDate` is required (ERR-3617, since 2026-06-01). Vehicles and drivers are only allowed with `IndicadorVehiculoConductoresTransp`. |
| 02 | Transporte privado | Private transport (own vehicles) | No carrier data (ERR-3347). `transfer.start_date` is required and ≥ issue date (ERR-3406, ERR-3343). Main vehicle plate and main driver are required unless M1L (ERR-2566, ERR-3357). |

Source: SUNAT *Reglas de Validación publicado al 20.06.2026*, sheet `Catálogos` (No. 18). Identical in the 06.11.2026 workbook (greenter `resources/gre/catalogs/18.php`). Retrieved 2026-12-20.

---

## 4. Catalog No. 06: identity document types (subset by role)

Full GRE catalog 06: `0` DOC.TRIB.NO.DOM.SIN.RUC (non-domiciled tax document), `1` DNI, `4` Carnet de extranjería (foreigner ID card), `6` RUC, `7` Pasaporte (passport), `A` Cédula diplomática (diplomatic ID), `B` Doc. ident. país residencia – no domiciliado (non-domiciled residence-country ID), `C` TIN (natural persons), `D` IN (legal entities), `E` TAM (Andean migration card), `F` PTP (temporary stay permit), `G` Salvoconducto (safe-conduct).

| Role (JSON path) | Allowed types | Number format |
|---|---|---|
| Issuer (`issuer.*`, `cac:DespatchSupplierParty`) | `6` only (ERR-2511) | 11 digits, equal to the RUC in the file name (ERR-1034) |
| Recipient (`recipient.document_type`) | Any catalog 06 code (ERR-2760). Must be `6` for reasons 06, 17 and 19 (ERR-3417). | `6`: 11 digits. `1`: 8 digits. Others: up to 15 characters, no whitespace (ERR-2758). |
| Carrier (`carrier.document_type`, mode 01) | `6` only (ERR-2485) | 11 digits (an11/n11) |
| Drivers (`drivers[].document_type`) | Any catalog 06 code **except `6`** (ERR-2571) | `1`: 8 digits. Others: up to 15 characters, no whitespace (ERR-2569). |
| Supplier (`supplier.document_type` (new), reasons 02/07/13) | 02: `1`,`4`,`6`,`7`. 07: `6`. 13: any catalog 06 code (ERR-3447). | Same as the recipient (ERR-2724) |
| Buyer (`buyer.document_type` (new), reasons 03/13) | Any catalog 06 code (ERR-3332) | Same as the recipient (ERR-3337) |
| Related document issuer (`related_documents[].issuer_ruc`) | `6` for related types 01, 03, 04, 09, 12, 48 and 92 (ERR-3382) | 11 digits (ERR-3409) |

Attributes on every `cbc:ID@schemeID` for catalog 06: `schemeName="Documento de Identidad"`, `schemeAgencyName="PE:SUNAT"`, `schemeURI="urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo06"` (wrong values give OBS-4255/4256/4257).

Source: SUNAT *Reglas de Validación publicado al 20.06.2026*, sheets `Catálogos` (No. 06) and `Guía-Remitente2_0`. Identical in the 06.11.2026 workbook (greenter `resources/gre/catalogs/06.php`). Retrieved 2026-12-20.

---

## 5. Catalog No. 61: related documents (`related_documents[].type`)

XML: `/DespatchAdvice/cac:AdditionalDocumentReference/cbc:DocumentTypeCode` (`listAgencyName="PE:SUNAT"`, `listName="Documento relacionado al transporte"`, `listURI="urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo61"`). The code must be in catalog 61 **for the guide type** (ERR-2692). The text description goes in `cbc:DocumentType` (an..120, OBS-4371/4372), the number in `cbc:ID`, and the issuer in `cac:IssuerParty/cac:PartyIdentification/cbc:ID@schemeID="6"`.

Codes allowed in a GRE Remitente ("remitente, transportista" or "solo remitente" in the official column):

| Code | Spanish name | English | Issuer RUC required | Number format (ERR-3441) | Reason restrictions |
|---|---|---|---|---|---|
| 01 | Factura | Invoice | yes | `F[A-Z0-9]{3}-n`, `E001-n` or `[0-9]{1,4}-n` (n = 1–8 digits, > 0) | not 08/09/19 |
| 03 | Boleta de Venta | Sales receipt | yes | `B[A-Z0-9]{3}-n`, `EB01-n` or `[0-9]{1,4}-n` | not 08/09/19 |
| 04 | Liquidación de Compra | Purchase settlement | yes | `L[A-Z0-9]{3}-n`, `E001-n` or `[0-9]{1,4}-n` | not 08/09/19 |
| 09 | Guía de Remisión Remitente | Sender despatch advice | yes (= issuer RUC, ERR-3381) | `T[A-Z0-9]{3}-n`, `EG07-n` or `EG02-n`. Electronic ones must be voided "by change of recipient" (ERR-2536). | not 19 |
| 12 | Ticket o cinta de máquina registradora | Cash-register ticket | yes | `[a-zA-Z0-9-]{1,20}-[a-zA-Z0-9-]{1,20}` | not 08/09/19 |
| 48 | Comprobante de Operaciones – Ley 29972 | Operations voucher (Law 29972) | yes | `[0-9]{1,4}-[0-9]{1,7}` (> 0) | not 08/09/19 |
| 49 | Constancia de Depósito – IVAP (Ley 28211) | IVAP deposit certificate | no | numeric, up to 15 digits, > 0 | not 19 |
| 50 | Declaración Aduanera de Mercancías (DAM) | Customs declaration | no | `[0-9]{3}-[0-9]{4}-RR-[0-9]{1,6}` (customs office, year, regime, correlative without a leading zero). Regime by reason: 08 → 10; 09 → 40; 19 → 10/20/21/30/36/70/80; 13 → 28 (correlative 1–8 digits) or a listed regime. | only 08, 09, 13, 19 |
| 52 | Declaración Simplificada (DS) | Simplified declaration | no | same pattern. Regime: 08 → 18; 09 → 48; 19 → 18. | only 08, 09, 19 |
| 71 | Resolución de Adjudicación de bienes – SUNAT | SUNAT adjudication resolution | no | any non-whitespace, up to 100 | not 08/09/19 |
| 72 | Resolución de Comiso de bienes – SUNAT | SUNAT confiscation resolution | no | same | same |
| 73 | Guía de Transporte Forestal o de Fauna – SERFOR | Forestry/wildlife transport guide | no | same | same |
| 74 | Guía de Tránsito – SUCAMEC | SUCAMEC transit guide | no | same | same |
| 75 | Autorización empresa de Saneamiento Ambiental – MINSA | MINSA sanitation authorization | no | same | same |
| 76 | Autorización manejo y recojo de residuos sólidos | Solid-waste handling authorization | no | same | same |
| 77 | Certificado fitosanitario (movilización de plantas…) | Phytosanitary certificate | no | same | same |
| 78 | Registro Único de Usuarios y Transportistas de Alcohol Etílico | Ethyl-alcohol registry | no | same | same |
| 80 | Constancia de Depósito – Detracción | Withholding (detracción) deposit certificate | no | numeric, up to 15 digits, > 0 | not 19 |
| 81 | Código de autorización emitida por el SCOP | SCOP authorization code | no | alphanumeric, up to 20 | not 08/09/19 |
| 91 | Manifiesto de carga (MC) | Cargo manifest | no | `01-[0-9]{3}-V-[0-9]{4}-[0-9]{1,6}` (V = 1 for port, 4 for airport) | only 19 |
| 92 | Cita/Orden Entrega Mercancías del Terminal Portuario | Port-terminal delivery appointment or order | yes (must be a port administrator, ERR-3614) | numeric, up to 50 digits | only 19 |

Not allowed in a GRE Remitente ("solo transportista"): 31, 65, 66, 67, 68, 69, 82, 93, 94, 95.

Other cross-field rules: type + number must not repeat (ERR-3340). A related 49 or 80 without the total-DAM indicator requires at least one item with tariff heading 7020 (ERR-3352). An item flagged as a normalized good (7022 = 1) requires a related 49 or 80 unless the reason is 19 (ERR-3379).

Source: SUNAT *Reglas de Validación publicado al 20.06.2026*, sheet `Catálogos` (No. 61, "Documentos relacionados aplicables a las GRE (versión 2.0)") and `Guía-Remitente2_0` items 11–14. Catalog identical in the 06.11.2026 workbook (greenter `resources/gre/catalogs/61.php`). Retrieved 2026-12-20.

---

## 6. Units of measure

| Use | XML | Allowed |
|---|---|---|
| Total gross weight (`transfer.gross_weight`, `transfer.weight_unit`) | `cac:Shipment/cbc:GrossWeightMeasure@unitCode` | `KGM` (kilograms) or `TNE` (tonnes) only (ERR-2881, ERR-2523). Value: positive decimal, up to 12 integer digits and 3 decimals. |
| Gross weight of selected items (`transfer.items_gross_weight` (new), reasons 08/09/19 only) | `cac:Shipment/cbc:NetWeightMeasure@unitCode` | `KGM` only (ERR-3398) |
| Item quantity (`items[].unit_code`) | `cac:DespatchLine/cbc:DeliveredQuantity@unitCode` | Catalog 03 (UN/ECE Rec. 20 rev. 13) for reasons other than 08/09/13/19 (OBS-4320, observation only). Catalog 03 or 65 for 13. Catalog 65 (GRE units for DAM/DS) for 08/09/19 with a related 50/52 (ERR-3446), and since 2026-10-01 also for 13 with a related 50. `U` for 19 with a related 91 (ERR-3446). Optional attributes: `unitCodeListID="UN/ECE rec 20"` and `unitCodeListAgencyName="United Nations Economic Commission for Europe"` (OBS-4258/4259). |

The catalog 03 and 65 code lists are not reproduced here.

Source: SUNAT *Reglas de Validación publicado al 20.06.2026*, sheet `Guía-Remitente2_0` items 24, 26 and 75, and sheet `Catálogos` Nos. 03 and 65. The OBS-4320 change for reason 13 is UNCONFIRMED (source: LLB Solutions summary of the 2026-10-01 update). Retrieved 2026-12-20.

---

## 7. Other catalogs referenced by the GRE Remitente (not vendored)

| Catalog | Use | Rule |
|---|---|---|
| 13 Ubigeo (INEI) | `origin.ubigeo`, `destination.ubigeo` (6 digits) | ERR-2776, ERR-3363, ERR-3368 (checked in XSL, so offline with a vendored list) |
| 25 UNSPSC product code | `items[].sunat_product_code` (numeric, up to 8 digits) | ERR-3002, ERR-3373 |
| 55 item property codes | 7020 tariff heading, 7021 DAM/DS number, 7022 normalized-good flag, 7023 DAM series, 7024–7028 cargo-manifest data | §80–88 |
| 62 normalized goods | tariff heading / product code pairs that require 49/80 | ERR-3425, ERR-3429 |
| 63 ports / 64 airports | `port.code` (new), reasons 08/09/19 | ERR-3459, ERR-3460, ERR-3364 |
| D-37 authorizing entities | special-authorization issuers (sender, carrier, vehicle) | OBS-4395, OBS-4407 |

Source: SUNAT *Reglas de Validación publicado al 20.06.2026*, sheet `Catálogos`. Retrieved 2026-12-20.
