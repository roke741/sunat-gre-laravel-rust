# GRE validation changes in 2026

What SUNAT changed in the electronic despatch advice (GRE) rules during 2026. It does not depend on this application: use it to review any system that issues GRE.

Source: sheets `Control de Cambios`, `Guía-Remitente2_0` and `Guía-Transportista2_0` of the workbook in [`sources/`](sources/README.md). Legal basis of the June changes: R.S. N.° 000108-2026/SUNAT.

- `ERR` rejects the document. `OBS` accepts it with an observation.
- **Reason** is catalog 20, `cac:Shipment/cbc:HandlingCode`. **Type** is catalog 61, `cac:AdditionalDocumentReference/cbc:DocumentTypeCode`.
- **TOTAL** is the indicator `SUNAT_Envio_IndicadorTrasladoTotalDAMoDS`.

## Does it affect you?

Ordinary domestic transfers (sale, purchase, transfer between your own establishments) are touched only by the rows marked **all**. The rest concerns customs documents: imports (08), exports (09), foreign goods (19), and Other (13) with a DAM.

## 2026-11-06 (sender)

Clarifications of existing rules:

| Code | Rule |
|---|---|
| ERR-2883 | The unit of measure is required when `cbc:DeliveredQuantity` is sent, unless TOTAL, a container transfer of a cargo manifest, or a type 92. |
| ERR-2781 | The item description is required, unless TOTAL, a type 92, or a type 50/52 with reason 08 or 19. |

## 2026-10-01 (sender)

| Code | Rule |
|---|---|
| ERR-3635 (new) | Reason 13: a type 50 cannot be combined with any other type. |
| ERR-3441 | Reason 13, type 50: **customs regime 90 is no longer accepted.** Allowed: `28` with a correlative of up to 8 digits, or 20, 21, 30, 36, 49, 51, 52, 60, 70, 71, 72, 73, 74, 75, 80, 81, 82, 86, 89, XC, XG with up to 6 digits. |
| ERR-3633 (new) | Reason 08, type 50/52, not TOTAL, no items: do not send `cbc:NetWeightMeasure`. |
| ERR-3634 (new) | Same case: do not send `cac:Shipment/cbc:Information` (weight difference reason). |
| ERR-2880 | In that same case the gross weight is now optional. Otherwise it stays required, except with a type 92. |
| ERR-3632 | The package count rule now applies only to reason 19, no longer to 08. |
| OBS-4320 | Reason 13 with a type 50: item units must come from catalog 65. Without a type 50: catalog 03 or 65. |

## 2026-06-17 (sender and carrier)

| Code | Rule |
|---|---|
| ERR-2108 (**all**) | The issue date cannot be later than SUNAT's reception. A server clock that runs fast, or in another time zone, causes rejections. |

## 2026-06-01 (sender)

| Code | Rule |
|---|---|
| ERR-3617, 3618, 3619 (**all, public transport**) | The date the goods are handed to the carrier has its own tag, `cac:ShipmentStage/cac:LoadingTransportEvent/cbc:OccurrenceDate`: required, not before the issue date, `YYYY-MM-DD`. They replace OBS-4385, OBS-4386 and ERR-3407. |
| ERR-3452, ERR-3454 (**all, public transport**) | The vehicle circulation card or authorization (TUCE) must not be sent, unless the "carrier vehicles and drivers" indicator is present. |
| ERR-3615 (**all, public transport**) | The "carrier vehicles and drivers" indicator cannot be combined with "scheduled transshipment". |
| ERR-3616 (**all, public transport**) | With the "carrier vehicles and drivers" indicator, the transfer cannot start before the hand-over date. Replaces ERR-3343; ERR-3406 was also removed from the start date. |
| OBS-4468 | Reason 08 without a port or airport: the RUC of the origin establishment must be the temporary warehouse in the DAM or DS. Replaces ERR-3424. |
| ERR-2554 (**all**) | Reason 18 joins 02, 04 and 07: the recipient must be the issuer. |
| Catalog 61 | New types 92, 93, 94 and 95. Type 92 (port terminal delivery order) is for the sender with reason 19. |
| ERR-3612, 3613, 3614 | Type 92: only one, not combined with 50, 52 or 91, and issued by a port administrator. |
| ERR-3623 to 3630 | Reason 19 with a type 92: do not send weights, packages, containers, seals or items. |
| ERR-3445 | Reason 13 does not accept a type 52. |
| ERR-3441 | New number formats for type 92, and for the DAM of reason 13. |
| ERR-3621, 3631, 3632 | Packages and containers: never both, and one of them is required in customs transfers. |
| ERR-3419, 3422, 3427, 3428, 3465, 3485, 3341, 3380, 3382, 3394, 3493, 2580, OBS-4383, OBS-4387 | Scope adjusted for reasons 08, 09, 13 and 19 and for type 92. |
| Catalog 65 | Units added and renamed. |

## 2026-06-01 (carrier, type 31)

This application does not issue it; listed for other systems.

| Code | Rule |
|---|---|
| ERR-3620 (new) | The related document cannot be a single GRE. |
| ERR-3622 (new) | The related document cannot be a cancelled GRE. |
| ERR-3441 | Type 52 withdrawn; DAM numbers only with regimes 10 and 40; formats added for types 93, 94 and 95. |
| ERR-3341 | Type 52 withdrawn. |

## Reading SUNAT's answer

| Code | Meaning | What to do |
|---|---|---|
| `0` | Accepted. | Keep the CDR. |
| 4000 and above | Accepted with observations. | The document is valid. **Do not issue it again.** |
| 2000–3999 | Rejected. | Correct it and use a new number. |
| Below 2000 | Exception: the document was not processed. | Check that it is not registered, fix the cause, send again. |
| `1033` | Already registered. | Look it up in SUNAT before doing anything else. |

The workbook agrees with these ranges: all its `OBS` rules are 4000 or above, and all its `ERR` rules are below 4000. It does not itself separate exceptions from rejections. That split comes from SUNAT's older *Manual del Programador*, written for invoices, which we could not open directly; we have only seen it quoted in search results.

## Units of measure

SUNAT's catalog 03 is not the current UN/ECE list. It keeps codes UN/ECE has retired, including common ones: `BX` box, `PK` pack, `CT` carton, `BG` bag, `BO` bottle, `RO` roll. A system validating against the current UN/ECE list refuses units SUNAT accepts. Use `resources/data/unit_codes.csv`.

## Still open

- **SFS and the GRE.** We found no official statement that SUNAT's offline validator supports the GRE with these rules.
- **Later versions.** The workbook of 2026-11-06 is the newest GRE one we found as of 2026-12-22, but SUNAT's page could not be opened to confirm it.

## Checklist for another system

1. Units: does it accept `BX` and `PK`, and refuse codes outside catalog 03?
2. Public transport: does it send the hand-over date in `OccurrenceDate`?
3. Dates: does it use Lima time, and never a future issue time?
4. Codes of 4000 and above: are they stored as accepted?
5. Code 1033 or an exception: does it avoid marking the document as rejected?
6. Reason 13 with a DAM: is regime 90 refused, and are other types not mixed in?
7. Imports by DAM or DS without items: are the net weight and its reason left out?
8. Reason 19 with a type 92: are weights, packages, containers and items left out?
