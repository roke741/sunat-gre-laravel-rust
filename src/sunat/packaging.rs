//! The ZIP SUNAT receives: one XML named like the ZIP, plus its SHA-256.

use std::io::{Cursor, Write};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

#[derive(Debug, Clone)]
pub struct Package {
    /// `{file_name}.zip`
    pub zip_name: String,
    pub zip_base64: String,
    /// Lowercase hex SHA-256 of the ZIP bytes.
    pub hash_sha256: String,
}

#[derive(Debug, thiserror::Error)]
pub enum PackagingError {
    #[error("The XML to package is empty.")]
    EmptyXml,
    #[error("The ZIP could not be written: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("The ZIP could not be written: {0}")]
    Io(#[from] std::io::Error),
}

/// `{ruc}-{type_code}-{series}-{number}`, the name SUNAT expects for both
/// the ZIP and the XML inside it (number without zero padding).
pub fn file_name(ruc: &str, type_code: &str, series: &str, number: u32) -> String {
    format!("{ruc}-{type_code}-{series}-{number}")
}

/// Zips the signed XML byte for byte. A fixed entry timestamp keeps the hash
/// stable, so packaging the same document twice yields the same `hashZip`.
pub fn package(file_name: &str, xml: &[u8]) -> Result<Package, PackagingError> {
    if xml.is_empty() {
        return Err(PackagingError::EmptyXml);
    }

    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.start_file(format!("{file_name}.xml"), options)?;
    writer.write_all(xml)?;
    let zip = writer.finish()?.into_inner();

    Ok(Package {
        zip_name: format!("{file_name}.zip"),
        hash_sha256: Sha256::digest(&zip).iter().map(|byte| format!("{byte:02x}")).collect(),
        zip_base64: STANDARD.encode(&zip),
    })
}
