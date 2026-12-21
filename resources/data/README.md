# Reference data

| File | Content | Source | License |
|------|---------|--------|---------|
| `ubigeo.csv` | 1891 district codes (INEI ubigeo, the codes SUNAT catalog 13 points to) | INEI 2025 list via [MichaelSuarez0/ubigeos_peru](https://github.com/MichaelSuarez0/ubigeos_peru) `databases/ubigeo_inei_2025.csv` | MIT |
| `unit_codes.csv` | 1827 unit codes (UN/ECE Recommendation 20, SUNAT catalog 03), deleted codes excluded | [datasets/unece-units-of-measure](https://github.com/datasets/unece-units-of-measure) v17.0 | ODC-PDDL-1.0 |

| `ports.csv` | 21 ports with their ubigeo (catalog 63) | SUNAT *Reglas de Validación publicado al 20.06.2026*, sheet `Catálogos` | public sector data |
| `airports.csv` | 31 airports with their ubigeo (catalog 64) | same | same |
| `customs_units.csv` | 276 units for despatch advices tied to a DAM or DS (catalog 65) | same | same |
| `authorization_entities.csv` | 13 entities that issue special transport authorizations (catalog D-37) | same | same |
| `normalized_goods.csv` | 52 normalized goods: tariff heading and SUNAT product code (catalog 62) | same | same |
| `reason_keywords.csv` | 69 generic keywords SUNAT flags in reason 13 descriptions (sheet `Palabras Clave`) | same | same |

Retrieved 2026-12-20. Catalog 25 (UNSPSC product codes) is not vendored: only its format is checked, and SUNAT validates the code itself.

Known gaps:

- `ubigeo.csv`: Santa Rosa de Loreto, a district created after the 2025 census, has no code yet. Codes from older lists that INEI has since retired (for example `150144` and `160109`) are not included.
- `unit_codes.csv`: codes UN/ECE marked as deleted, such as `BX` and `PK`, are rejected. Use `NIU` (unit), `ZZ` or a current code instead.
