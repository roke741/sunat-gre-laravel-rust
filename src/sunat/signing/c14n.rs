//! Canonical XML 1.0 without comments (<https://www.w3.org/TR/2001/REC-xml-c14n-20010315>)
//! of a whole document: the form the signature digest is computed on.

use std::collections::BTreeMap;

use quick_xml::XmlVersion;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesPI, BytesStart, Event};
use quick_xml::reader::Reader;

use super::SigningError;

const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// Namespace URI by prefix; `""` is the default namespace.
type Scope = BTreeMap<String, String>;

#[derive(PartialEq)]
enum Root {
    Before,
    Inside,
    After,
}

/// Canonical form of `xml`: no XML declaration, DTD or comments, line breaks
/// normalized, references and CDATA replaced by their characters, empty
/// elements expanded, namespace declarations and attributes sorted, and only
/// the namespace declarations that change the parent's scope kept.
///
/// Malformed documents are refused, and so are internal DTD subsets: their
/// attribute defaults and entities would change the canonical form, and UBL
/// documents never carry one.
pub fn canonicalize(xml: &str) -> Result<String, SigningError> {
    let mut reader = Reader::from_str(xml);
    let mut output = String::with_capacity(xml.len());
    let mut scopes = vec![Scope::new()];
    let mut text = String::new();
    let mut position = Root::Before;

    loop {
        let event = reader.read_event().map_err(invalid)?;
        if !matches!(event, Event::Text(_) | Event::CData(_) | Event::GeneralRef(_)) {
            write_text(&mut output, &text);
            text.clear();
        }

        match event {
            Event::Start(_) | Event::Empty(_) if position == Root::After => {
                return Err(invalid("the document has more than one root element"));
            }
            Event::Start(element) => {
                write_start_tag(&mut output, &element, &mut scopes)?;
                position = Root::Inside;
            }
            Event::Empty(element) => {
                write_start_tag(&mut output, &element, &mut scopes)?;
                write_end_tag(&mut output, element.name().as_ref(), &mut scopes, &mut position)?;
            }
            Event::End(element) => write_end_tag(&mut output, element.name().as_ref(), &mut scopes, &mut position)?,
            Event::Text(content) if position == Root::Inside => text.push_str(&content.xml10_content()),
            Event::CData(content) if position == Root::Inside => text.push_str(&content.xml10_content()),
            Event::GeneralRef(reference) if position == Root::Inside => {
                match reference.resolve_char_ref().map_err(invalid)? {
                    Some(character) => text.push(character),
                    None => text.push_str(
                        resolve_predefined_entity(&reference)
                            .ok_or_else(|| invalid(format!("unknown entity &{};", &*reference)))?,
                    ),
                }
            }
            Event::Text(content) if content.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n')) => {}
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) => {
                return Err(invalid("the document has text outside its root element"));
            }
            Event::PI(instruction) => {
                if position == Root::After {
                    output.push('\n');
                }
                write_processing_instruction(&mut output, &instruction);
                if position == Root::Before {
                    output.push('\n');
                }
            }
            Event::DocType(doctype) if doctype.contains('[') => {
                return Err(invalid("internal DTD subsets are not supported"));
            }
            Event::DocType(_) | Event::Decl(_) | Event::Comment(_) => {}
            Event::Eof if position == Root::After => return Ok(output),
            Event::Eof => return Err(invalid("the document has no root element or it is not closed")),
        }
    }
}

/// Writes the start tag: the namespace declarations that differ from the
/// parent's scope (default first, then by prefix), then the attributes sorted
/// by namespace URI and local name. Opens the element's scope.
fn write_start_tag(output: &mut String, element: &BytesStart, scopes: &mut Vec<Scope>) -> Result<(), SigningError> {
    let parent = scopes.last().expect("document scope");
    let mut scope = parent.clone();
    let mut attributes = Vec::new();

    for attribute in element.attributes() {
        let attribute = attribute.map_err(invalid)?;
        let name = attribute.key.as_ref().to_string();
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(invalid)?
            .into_owned();
        if name == "xmlns" {
            scope.insert(String::new(), value);
        } else if let Some(prefix) = name.strip_prefix("xmlns:") {
            if value.is_empty() {
                return Err(invalid(format!("the prefix {prefix} cannot be undeclared")));
            }
            scope.insert(prefix.to_string(), value);
        } else {
            attributes.push((name, value));
        }
    }

    let qualified = element.name();
    let name = qualified.as_ref();
    if let Some((prefix, _)) = name.split_once(':') {
        namespace_of(&scope, prefix)?;
    }

    let mut sorted = Vec::with_capacity(attributes.len());
    for (name, value) in attributes {
        let key = match name.split_once(':') {
            Some((prefix, local)) => (namespace_of(&scope, prefix)?.to_string(), local.to_string()),
            None => (String::new(), name.clone()),
        };
        sorted.push((key, name, value));
    }
    sorted.sort();
    if let Some(pair) = sorted.windows(2).find(|pair| pair[0].0 == pair[1].0) {
        return Err(invalid(format!("the attribute {} is repeated", pair[1].1)));
    }

    output.push('<');
    output.push_str(name);
    for (prefix, uri) in &scope {
        let inherited = parent.get(prefix).map_or("", String::as_str);
        if prefix == "xml" || inherited == uri {
            continue;
        }
        let declaration = if prefix.is_empty() {
            "xmlns".to_string()
        } else {
            format!("xmlns:{prefix}")
        };
        write_attribute(output, &declaration, uri);
    }
    for (_, name, value) in &sorted {
        write_attribute(output, name, value);
    }
    output.push('>');

    scopes.push(scope);
    Ok(())
}

fn write_end_tag(
    output: &mut String,
    name: &str,
    scopes: &mut Vec<Scope>,
    position: &mut Root,
) -> Result<(), SigningError> {
    output.push_str("</");
    output.push_str(name);
    output.push('>');
    scopes.pop();
    if scopes.len() == 1 {
        *position = Root::After;
    }
    Ok(())
}

fn namespace_of<'a>(scope: &'a Scope, prefix: &str) -> Result<&'a str, SigningError> {
    if prefix == "xml" {
        return Ok(XML_NAMESPACE);
    }
    scope
        .get(prefix)
        .map(String::as_str)
        .ok_or_else(|| invalid(format!("the prefix {prefix} is not declared")))
}

fn write_attribute(output: &mut String, name: &str, value: &str) {
    output.push(' ');
    output.push_str(name);
    output.push_str("=\"");
    for character in value.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '"' => output.push_str("&quot;"),
            '\t' => output.push_str("&#x9;"),
            '\n' => output.push_str("&#xA;"),
            '\r' => output.push_str("&#xD;"),
            character => output.push(character),
        }
    }
    output.push('"');
}

fn write_text(output: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '\r' => output.push_str("&#xD;"),
            character => output.push(character),
        }
    }
}

/// `<?target data?>` with the whitespace after the target reduced to one
/// space, or `<?target?>` when there is no data.
fn write_processing_instruction(output: &mut String, instruction: &BytesPI) {
    let data = instruction.content().replace("\r\n", "\n").replace('\r', "\n");
    let data = data.trim_start_matches([' ', '\t', '\n']);
    output.push_str("<?");
    output.push_str(instruction.target());
    if !data.is_empty() {
        output.push(' ');
        output.push_str(data);
    }
    output.push_str("?>");
}

fn invalid(error: impl std::fmt::Display) -> SigningError {
    SigningError::InvalidXml(error.to_string())
}
