//! SUNAT catalog values (see docs/sunat/catalogs.md).

/// Catalog 01: despatch advice document type codes.
pub const SENDER_DESPATCH_ADVICE: &str = "09";
pub const CARRIER_DESPATCH_ADVICE: &str = "31";

/// Catalog 20: transfer reasons valid for the sender despatch advice.
pub const TRANSFER_REASONS: &[(&str, &str)] = &[
    ("01", "Sale"),
    ("02", "Purchase"),
    ("03", "Sale with delivery to third parties"),
    ("04", "Transfer between establishments of the same company"),
    ("05", "Consignment"),
    ("06", "Return"),
    ("07", "Pickup of transformed goods"),
    ("08", "Import"),
    ("09", "Export"),
    ("13", "Other"),
    ("14", "Sale subject to buyer confirmation"),
    ("17", "Transfer of goods for transformation"),
    ("18", "Transfer by itinerant issuer of payment receipts"),
    ("19", "Transfer of foreign goods"),
];

/// Catalog 18: transport modes.
pub const PUBLIC_TRANSPORT: &str = "01";
pub const PRIVATE_TRANSPORT: &str = "02";

/// Special indicators sent in `cac:Shipment/cbc:SpecialInstructions`.
pub const INDICATORS: &[&str] = &[
    "SUNAT_Envio_IndicadorTrasladoVehiculoM1L",
    "SUNAT_Envio_IndicadorTransbordoProgramado",
    "SUNAT_Envio_IndicadorRetornoVehiculoEnvaseVacio",
    "SUNAT_Envio_IndicadorRetornoVehiculoVacio",
    "SUNAT_Envio_IndicadorTrasladoTotalDAMoDS",
    "SUNAT_Envio_IndicadorVehiculoConductoresTransp",
    "SUNAT_Envio_IndicadorTrasladoContenedorManifiestoCarga",
];

pub fn is_transfer_reason(code: &str) -> bool {
    TRANSFER_REASONS.iter().any(|(c, _)| *c == code)
}
