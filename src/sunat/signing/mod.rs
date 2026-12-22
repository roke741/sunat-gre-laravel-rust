//! XMLDSig enveloped signature in SUNAT's profile: RSA-SHA256 over the
//! exclusive C14N of `SignedInfo`, SHA-256 digest of the whole document.

mod c14n;
mod certificate;

pub use c14n::canonicalize;
pub use certificate::Certificate;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use jiff::Timestamp;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;
use sha2::{Digest, Sha256};

const DS_NAMESPACE: &str = "http://www.w3.org/2000/09/xmldsig#";
const EXT_NAMESPACE: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2";
const SIGNATURE_ID: &str = "SignatureSP";
const SIGNATURE_END: &str = "</ds:Signature>";

#[derive(Debug, thiserror::Error)]
pub enum SigningError {
    #[error("The certificate password is wrong.")]
    InvalidPassword,
    #[error("The certificate has no RSA private key.")]
    MissingKey,
    #[error("The certificate file is not valid: {0}.")]
    InvalidCertificate(String),
    #[error("The certificate expired on {0}.")]
    Expired(String),
    #[error("The XML has no empty ext:ExtensionContent to hold the signature.")]
    NoSignatureSlot,
    #[error("The signature is not valid: {0}.")]
    InvalidSignature(String),
    #[error("Invalid XML: {0}")]
    InvalidXml(String),
}

/// A signed document, byte for byte what is packaged and sent.
#[derive(Debug, Clone)]
pub struct SignedXml {
    pub xml: String,
    /// The base64 SHA-256 digest of the document (`ds:DigestValue`).
    pub digest_value: String,
}

/// Signs `xml` with an enveloped signature placed in its first empty
/// `ext:ExtensionContent`. Nothing else in the document changes.
pub fn sign(xml: &str, certificate: &Certificate) -> Result<SignedXml, SigningError> {
    if certificate.not_after() < Timestamp::now() {
        return Err(SigningError::Expired(certificate.not_after().to_string()));
    }

    let mut document = strip_declaration(xml).to_string();
    let slot = open_signature_slot(&mut document)?;

    // Reference URI="" with only the enveloped transform: the digest input is
    // the inclusive C14N of the document without the signature.
    let digest_value = BASE64.encode(Sha256::digest(canonicalize(&document)?.as_bytes()));
    let signed_info = format!(
        "<ds:SignedInfo xmlns:ds=\"{DS_NAMESPACE}\">\
<ds:CanonicalizationMethod Algorithm=\"http://www.w3.org/2001/10/xml-exc-c14n#\"/>\
<ds:SignatureMethod Algorithm=\"http://www.w3.org/2001/04/xmldsig-more#rsa-sha256\"/>\
<ds:Reference URI=\"\">\
<ds:Transforms><ds:Transform Algorithm=\"http://www.w3.org/2000/09/xmldsig#enveloped-signature\"/></ds:Transforms>\
<ds:DigestMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#sha256\"/>\
<ds:DigestValue>{digest_value}</ds:DigestValue>\
</ds:Reference>\
</ds:SignedInfo>"
    );
    // SignedInfo uses only the ds namespace, declared on itself, so its
    // exclusive and inclusive canonical forms are the same wherever it sits.
    let signature_value = BASE64.encode(certificate.sign(canonicalize(&signed_info)?.as_bytes())?);
    let signature = format!(
        "<ds:Signature xmlns:ds=\"{DS_NAMESPACE}\" Id=\"{SIGNATURE_ID}\">{}\
<ds:SignatureValue>{signature_value}</ds:SignatureValue>\
<ds:KeyInfo><ds:X509Data><ds:X509Certificate>{}</ds:X509Certificate></ds:X509Data></ds:KeyInfo>\
</ds:Signature>",
        // The signed form in the document drops the ds declaration it inherits.
        signed_info.replacen(&format!(" xmlns:ds=\"{DS_NAMESPACE}\""), "", 1),
        BASE64.encode(certificate.der()),
    );
    document.insert_str(slot, &signature);

    Ok(SignedXml {
        xml: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{document}"),
        digest_value,
    })
}

/// Checks a document signed by [`sign`]: its content still matches the digest
/// and the signature is the certificate's.
pub fn verify(xml: &str, certificate: &Certificate) -> Result<(), SigningError> {
    let broken = |reason: &str| SigningError::InvalidSignature(reason.into());
    let document = strip_declaration(xml);
    let start = document
        .find("<ds:Signature ")
        .ok_or_else(|| broken("there is no signature"))?;
    let end = document
        .find(SIGNATURE_END)
        .map(|at| at + SIGNATURE_END.len())
        .filter(|end| *end > start)
        .ok_or_else(|| broken("there is no signature"))?;
    let signature = &document[start..end];
    let unsigned = format!("{}{}", &document[..start], &document[end..]);

    let digest = BASE64.encode(Sha256::digest(canonicalize(&unsigned)?.as_bytes()));
    if element_text(signature, "ds:DigestValue") != Some(digest.as_str()) {
        return Err(broken("the document changed after signing"));
    }
    let signed_info = element_text(signature, "ds:SignedInfo").ok_or_else(|| broken("there is no SignedInfo"))?;
    let signed_info = format!("<ds:SignedInfo xmlns:ds=\"{DS_NAMESPACE}\">{signed_info}</ds:SignedInfo>");
    let value = element_text(signature, "ds:SignatureValue")
        .and_then(|value| BASE64.decode(value).ok())
        .ok_or_else(|| broken("there is no readable SignatureValue"))?;
    if !certificate.verifies(canonicalize(&signed_info)?.as_bytes(), &value) {
        return Err(broken("it was not made with this certificate"));
    }
    Ok(())
}

/// The content of an attribute-less element, as [`sign`] writes them.
fn element_text<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = xml.split_once(&format!("<{name}>"))?;
    Some(rest.split_once(&format!("</{name}>"))?.0)
}

/// Finds the first `ext:ExtensionContent` with no child element, expands it
/// if self-closing, and returns the byte offset inside it. Expanding an empty
/// element does not change the canonical form, so the digest is unaffected.
fn open_signature_slot(document: &mut String) -> Result<usize, SigningError> {
    let mut reader = NsReader::from_str(document);
    let mut open: Option<usize> = None;

    loop {
        let start = reader.buffer_position() as usize;
        let (namespace, event) = reader.read_resolved_event().map_err(invalid)?;
        let is_slot = |local: &str| {
            matches!(namespace, ResolveResult::Bound(ns) if ns.as_ref() == EXT_NAMESPACE) && local == "ExtensionContent"
        };
        match event {
            Event::Empty(element) if is_slot(element.local_name().as_ref()) => {
                let end = reader.buffer_position() as usize;
                let name = element.name().as_ref().to_string();
                let start_tag = format!("{}>", document[start..end].trim_end_matches("/>").trim_end());
                let position = start + start_tag.len();
                document.replace_range(start..end, &format!("{start_tag}</{name}>"));
                return Ok(position);
            }
            Event::Start(element) if is_slot(element.local_name().as_ref()) => {
                open = Some(reader.buffer_position() as usize);
            }
            Event::End(element) if is_slot(element.local_name().as_ref()) => {
                if let Some(position) = open {
                    return Ok(position);
                }
            }
            Event::Start(_) | Event::Empty(_) => open = None,
            Event::Eof => return Err(SigningError::NoSignatureSlot),
            _ => {}
        }
    }
}

fn strip_declaration(xml: &str) -> &str {
    let xml = xml.trim_start_matches('\u{feff}').trim_start();
    match xml.strip_prefix("<?xml ").and_then(|rest| rest.split_once("?>")) {
        Some((_, rest)) => rest.trim_start(),
        None => xml,
    }
}

fn invalid(error: impl std::fmt::Display) -> SigningError {
    SigningError::InvalidXml(error.to_string())
}
