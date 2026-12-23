# SUNAT source files

| File | Published | SHA-256 |
|---|---|---|
| `ValidacionesGREv20261106_publicacion_v1.0.xlsx` | 2026-11-06 | `5e1aed6df969afafca284e1cda228d36336ebf1ac31ea84f877f8170f584ec01` |

SUNAT publishes the workbook on [Sistemas de emisión](https://cpe.sunat.gob.pe/node/116), which refuses automated downloads. This copy comes from the public mirror [thegreenter/reglas-validacion-sunat](https://github.com/thegreenter/reglas-validacion-sunat) (tag `2026.11.06`), which states that it is unmodified.

To check it against the original, download the file from SUNAT in a browser and compare `shasum -a 256`. If they differ, SUNAT's file wins.

The same mirror publishes the rules, return codes and catalogs as JSON, for both the sender (09) and the carrier (31).
