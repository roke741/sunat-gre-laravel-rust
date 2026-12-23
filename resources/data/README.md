# Reference data

| File | Content | Source | License |
|------|---------|--------|---------|
| `ubigeo.csv` | 1891 district codes (INEI ubigeo, the codes SUNAT catalog 13 points to) | INEI 2025 list via [MichaelSuarez0/ubigeos_peru](https://github.com/MichaelSuarez0/ubigeos_peru) `databases/ubigeo_inei_2025.csv` | MIT |
| `unit_codes.csv` | 2116 unit codes (SUNAT catalog 03) | SUNAT SFS file `cat_03.xml`, via [thegreenter/reglas-validacion-sunat](https://github.com/thegreenter/reglas-validacion-sunat) tag `2026.11.06`, retrieved 2026-12-22 | public sector data |

| `ports.csv` | 21 ports with their ubigeo (catalog 63) | SUNAT *Reglas de Validación publicado al 20.06.2026*, sheet `Catálogos` | public sector data |
| `airports.csv` | 31 airports with their ubigeo (catalog 64) | same | same |
| `customs_units.csv` | 276 units for despatch advices tied to a DAM or DS (catalog 65) | same | same |
| `authorization_entities.csv` | 13 entities that issue special transport authorizations (catalog D-37) | same | same |
| `normalized_goods.csv` | 52 normalized goods: tariff heading and SUNAT product code (catalog 62) | same | same |
| `reason_keywords.csv` | 69 generic keywords SUNAT flags in reason 13 descriptions (sheet `Palabras Clave`) | same | same |

Retrieved 2026-12-20. Catalog 25 (UNSPSC product codes) is not vendored: only its format is checked, and SUNAT validates the code itself.

Known gaps:

- `ubigeo.csv`: Santa Rosa de Loreto, a district created after the 2025 census, has no code yet. Codes from older lists that INEI has since retired (for example `150144` and `160109`) are not included.
- `ubigeo.csv` against SUNAT's SFS file `cat_13.xml`: 17 recent districts are only in ours (`030612`, `050413`, `050512`–`050515`, `080915`–`080918`, `090724`, `090725`, `130112`, `180107`, `221006`, `250306`, `250307`). The age of the SFS file is unknown. If SUNAT answers ERR-2776 or ERR-3363 for one of them, its list does not have the district yet.
