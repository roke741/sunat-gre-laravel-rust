//! Reads SUNAT's CDR (Constancia de Recepción), a UBL ApplicationResponse.

use std::io::{Cursor, Read};

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;
use zip::ZipArchive;

const APPLICATION_RESPONSE: &str = "urn:oasis:names:specification:ubl:schema:xsd:ApplicationResponse-2";
const CAC: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2";
const CBC: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2";

#[derive(Debug, Clone)]
pub struct Cdr {
    /// `0` accepted; anything else is the SUNAT error code.
    pub response_code: String,
    pub description: String,
    /// Observations: top-level `cbc:Note` elements.
    pub notes: Vec<String>,
    /// The `{series}-{number}` the response is about.
    pub reference_id: String,
    /// For an accepted guía, the link its printed copy's QR code encodes.
    pub qr_url: Option<String>,
    pub xml: String,
}

#[derive(Debug, thiserror::Error)]
pub enum CdrError {
    #[error("The CDR zip is not valid: {0}")]
    InvalidZip(String),
    #[error("The CDR zip holds no XML file.")]
    NoXml,
    #[error("The CDR XML is not valid: {0}")]
    InvalidXml(String),
    #[error("The CDR is not an ApplicationResponse.")]
    NotApplicationResponse,
    #[error("The CDR has no response code.")]
    MissingResponseCode,
}

/// Elements the parser cares about, by namespace rather than prefix.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Name {
    Root,
    DocumentResponse,
    Response,
    DocumentReference,
    Note,
    ResponseCode,
    Description,
    ReferenceId,
    DocumentDescription,
    Other,
}

fn name(namespace: &ResolveResult, local: &str) -> Name {
    let ResolveResult::Bound(namespace) = namespace else {
        return Name::Other;
    };
    match (namespace.as_ref(), local) {
        (APPLICATION_RESPONSE, "ApplicationResponse") => Name::Root,
        (CAC, "DocumentResponse") => Name::DocumentResponse,
        (CAC, "Response") => Name::Response,
        (CAC, "DocumentReference") => Name::DocumentReference,
        (CBC, "Note") => Name::Note,
        (CBC, "ResponseCode") => Name::ResponseCode,
        (CBC, "Description") => Name::Description,
        (CBC, "ReferenceID") => Name::ReferenceId,
        (CBC, "DocumentDescription") => Name::DocumentDescription,
        _ => Name::Other,
    }
}

pub fn parse_cdr_xml(xml: &str) -> Result<Cdr, CdrError> {
    use Name::*;

    let mut reader = NsReader::from_str(xml);
    let mut path: Vec<Name> = Vec::new();
    let mut text = String::new();
    let (mut response_code, mut description, mut reference_id, mut qr_url) = (None, None, None, None);
    let mut notes = Vec::new();
    let mut has_root = false;

    loop {
        let (namespace, event) = reader.read_resolved_event().map_err(invalid)?;
        match event {
            Event::Start(element) if path.is_empty() => {
                if name(&namespace, element.local_name().as_ref()) != Root {
                    return Err(CdrError::NotApplicationResponse);
                }
                path.push(Root);
                has_root = true;
            }
            Event::Empty(element) if path.is_empty() => {
                return Err(match name(&namespace, element.local_name().as_ref()) {
                    Root => CdrError::MissingResponseCode,
                    _ => CdrError::NotApplicationResponse,
                });
            }
            Event::Start(element) => {
                path.push(name(&namespace, element.local_name().as_ref()));
                text.clear();
            }
            Event::Text(content) => text.push_str(&content.xml10_content()),
            Event::CData(content) => text.push_str(&content.xml10_content()),
            Event::GeneralRef(reference) => match reference.resolve_char_ref().map_err(invalid)? {
                Some(character) => text.push(character),
                None => text.push_str(
                    resolve_predefined_entity(&reference)
                        .ok_or_else(|| invalid(format!("unknown entity &{};", &*reference)))?,
                ),
            },
            Event::End(_) => {
                let value = text.trim().to_string();
                match path.as_slice() {
                    [Root, Note] => notes.push(value),
                    [Root, DocumentResponse, Response, ResponseCode] if !value.is_empty() => {
                        _ = response_code.get_or_insert(value)
                    }
                    [Root, DocumentResponse, Response, Description] => _ = description.get_or_insert(value),
                    [Root, DocumentResponse, Response, ReferenceId] => _ = reference_id.get_or_insert(value),
                    [Root, DocumentResponse, DocumentReference, DocumentDescription] if !value.is_empty() => {
                        _ = qr_url.get_or_insert(value)
                    }
                    _ => {}
                }
                path.pop();
                text.clear();
            }
            Event::Eof if !has_root => return Err(CdrError::NotApplicationResponse),
            Event::Eof if path.is_empty() => break,
            Event::Eof => return Err(invalid("unexpected end of document")),
            _ => {}
        }
    }

    Ok(Cdr {
        response_code: response_code.ok_or(CdrError::MissingResponseCode)?,
        description: description.unwrap_or_default(),
        notes,
        reference_id: reference_id.unwrap_or_default(),
        qr_url,
        xml: xml.to_string(),
    })
}

/// Parses the first XML entry of the zip SUNAT returns (which usually also
/// carries an empty `dummy/` folder).
pub fn parse_cdr_zip(zip: &[u8]) -> Result<Cdr, CdrError> {
    let mut archive = ZipArchive::new(Cursor::new(zip)).map_err(|e| CdrError::InvalidZip(e.to_string()))?;

    for index in 0..archive.len() {
        let mut file = archive
            .by_index(index)
            .map_err(|e| CdrError::InvalidZip(e.to_string()))?;
        let is_xml = file
            .name()
            .is_ok_and(|name| name.to_ascii_lowercase().ends_with(".xml"));
        if !is_xml {
            continue;
        }
        let mut xml = String::new();
        file.read_to_string(&mut xml).map_err(invalid)?;
        return parse_cdr_xml(&xml);
    }

    Err(CdrError::NoXml)
}

fn invalid(error: impl ToString) -> CdrError {
    CdrError::InvalidXml(error.to_string())
}
