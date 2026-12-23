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

/// Catalog 06: identity document types.
pub const IDENTITY_DOCUMENT_TYPES: &[&str] = &["0", "1", "4", "6", "7", "A", "B", "C", "D", "E", "F", "G"];
pub const RUC: &str = "6";
pub const DNI: &str = "1";

/// Catalog 61: related document types allowed in a sender despatch advice.
pub const RELATED_DOCUMENT_TYPES: &[(&str, &str)] = &[
    ("01", "Factura"),
    ("03", "Boleta de Venta"),
    ("04", "Liquidación de Compra"),
    ("09", "Guía de Remisión Remitente"),
    ("12", "Ticket o cinta emitido por máquina registradora"),
    ("48", "Comprobante de Operaciones – Ley N° 29972"),
    ("49", "Constancia de Depósito - IVAP (Ley 28211)"),
    ("50", "Declaración Aduanera de Mercancías"),
    ("52", "Declaración Simplificada (DS)"),
    ("71", "Resolución de Adjudicación de bienes – SUNAT"),
    ("72", "Resolución de Comiso de bienes – SUNAT"),
    ("73", "Guía de Transporte Forestal o de Fauna - SERFOR"),
    ("74", "Guía de Tránsito – SUCAMEC"),
    (
        "75",
        "Autorización para operar como empresa de Saneamiento Ambiental – MINSA -",
    ),
    (
        "76",
        "Autorización para manejo y recojo de residuos sólidos peligrosos y no peligrosos",
    ),
    (
        "77",
        "Certificado fitosanitario la movilización de plantas, productos vegetales, y otros artículos reglamentados",
    ),
    ("78", "Registro Único de Usuarios y Transportistas de Alcohol Etílico"),
    ("80", "Constancia de Depósito – Detracción"),
    ("81", "Código de autorización emitida por el SCOP"),
    ("91", "Manifiesto de carga (MC)"),
    ("92", "Cita/Orden Entrega Mercancías del Terminal Portuario"),
];

pub fn related_document_description(code: &str) -> Option<&'static str> {
    RELATED_DOCUMENT_TYPES.iter().find(|(c, _)| *c == code).map(|(_, d)| *d)
}

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

macro_rules! data {
    ($file:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/data/", $file))
    };
}

/// Rows of a vendored CSV file, header skipped. Handles quoted fields.
fn rows(csv: &'static str) -> impl Iterator<Item = Vec<String>> {
    csv.lines().skip(1).filter(|l| !l.is_empty()).map(|line| {
        let (mut fields, mut field, mut quoted) = (Vec::new(), String::new(), false);
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' if quoted && chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => quoted = !quoted,
                ',' if !quoted => fields.push(std::mem::take(&mut field)),
                c => field.push(c),
            }
        }
        fields.push(field);
        fields
    })
}

fn first_column(csv: &'static str) -> HashSet<String> {
    rows(csv).map(|mut r| r.swap_remove(0)).collect()
}

fn code_to_last_column(csv: &'static str) -> HashMap<String, String> {
    rows(csv)
        .map(|mut r| {
            let last = r.pop().unwrap_or_default();
            (r.swap_remove(0), last)
        })
        .collect()
}

static UBIGEOS: LazyLock<HashSet<String>> = LazyLock::new(|| first_column(data!("ubigeo.csv")));
static UNIT_CODES: LazyLock<HashSet<String>> = LazyLock::new(|| first_column(data!("unit_codes.csv")));
static CUSTOMS_UNITS: LazyLock<HashSet<String>> = LazyLock::new(|| first_column(data!("customs_units.csv")));
static AUTHORIZATION_ENTITIES: LazyLock<HashSet<String>> =
    LazyLock::new(|| first_column(data!("authorization_entities.csv")));
static PORTS: LazyLock<HashMap<String, String>> = LazyLock::new(|| code_to_last_column(data!("ports.csv")));
static AIRPORTS: LazyLock<HashMap<String, String>> = LazyLock::new(|| code_to_last_column(data!("airports.csv")));
static NORMALIZED_GOODS: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
    rows(data!("normalized_goods.csv"))
        .map(|r| (r[0].clone(), r[2].clone()))
        .collect()
});
static REASON_KEYWORDS: LazyLock<Vec<(String, bool, bool)>> = LazyLock::new(|| {
    rows(data!("reason_keywords.csv"))
        .map(|r| (r[0].clone(), r[1] == "yes", r[2] == "yes"))
        .collect()
});

/// Catalog 13 (INEI ubigeo).
pub fn is_ubigeo(code: &str) -> bool {
    UBIGEOS.contains(code)
}

/// Catalog 03: SUNAT's own list, which keeps codes UN/ECE has retired.
pub fn is_unit_code(code: &str) -> bool {
    UNIT_CODES.contains(code)
}

/// Catalog 65: units for despatch advices tied to a DAM or DS.
pub fn is_customs_unit(code: &str) -> bool {
    CUSTOMS_UNITS.contains(code)
}

/// Catalog D-37: entities that issue special transport authorizations.
pub fn is_authorization_entity(code: &str) -> bool {
    AUTHORIZATION_ENTITIES.contains(code)
}

/// Catalog 63: port code → ubigeo.
pub fn port_ubigeo(code: &str) -> Option<&'static str> {
    PORTS.get(code).map(String::as_str)
}

/// Catalog 64: airport code → ubigeo.
pub fn airport_ubigeo(code: &str) -> Option<&'static str> {
    AIRPORTS.get(code).map(String::as_str)
}

/// Catalog 62: normalized goods, as (tariff heading, SUNAT product code).
pub fn is_normalized_tariff_code(code: &str) -> bool {
    NORMALIZED_GOODS.iter().any(|(t, _)| t == code)
}

pub fn is_normalized_product_code(code: &str) -> bool {
    NORMALIZED_GOODS.iter().any(|(_, p)| p == code)
}

/// SUNAT's generic keywords for reason 13 descriptions ("Palabras Clave"):
/// (keyword, matches the whole text, matches inside the text).
pub fn reason_keywords() -> &'static [(String, bool, bool)] {
    &REASON_KEYWORDS
}
