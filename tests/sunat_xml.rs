use app::sunat::xml::{XmlError, XmlRenderer, escape_xml};
use serde_json::json;

fn renderer_with(name: &str, source: &str) -> XmlRenderer {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("xml-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("doc.xml"), source).unwrap();
    XmlRenderer::from_dir(&dir)
}

#[laravel::test]
fn escapes_all_five_characters() {
    assert_eq!(
        escape_xml(r#"a & b < c > d " e ' f"#),
        "a &amp; b &lt; c &gt; d &quot; e &apos; f"
    );
}

#[laravel::test]
fn strict_undefined_fails() {
    let renderer = renderer_with("strict", "<a>{{ missing }}</a>");

    let result = renderer.render("doc.xml", &json!({}));

    assert!(matches!(result, Err(XmlError::Render(_))), "{result:?}");
}

#[laravel::test]
fn renders_from_dir() {
    let renderer = renderer_with("escape", "<a>{{ v }}</a>");

    let xml = renderer.render("doc.xml", &json!({ "v": "x & y" })).unwrap();

    assert_eq!(xml, "<a>x &amp; y</a>");
}

#[laravel::test]
fn non_ascii_passes_through() {
    let renderer = renderer_with("non-ascii", "<a>{{ v }}</a>");

    let xml = renderer.render("doc.xml", &json!({ "v": "Peñaloza Ñandú" })).unwrap();

    assert_eq!(xml, "<a>Peñaloza Ñandú</a>");
}

#[laravel::test]
fn attribute_values_are_escaped() {
    let renderer = renderer_with("attribute", r#"<a name="{{ v }}"/>"#);

    let xml = renderer
        .render("doc.xml", &json!({ "v": r#"say "hi" & 'bye'"# }))
        .unwrap();

    assert_eq!(xml, r#"<a name="say &quot;hi&quot; &amp; &apos;bye&apos;"/>"#);
}

#[laravel::test]
fn missing_template_is_not_found() {
    let renderer = renderer_with("missing", "<a/>");

    let result = renderer.render("nope.xml", &json!({}));

    assert!(
        matches!(&result, Err(XmlError::NotFound(name)) if name == "nope.xml"),
        "{result:?}"
    );
}

#[laravel::test]
fn optional_sections_are_omitted_without_blank_lines() {
    let renderer = renderer_with(
        "blocks",
        "<a>\n{% if note %}\n  <note>{{ note }}</note>\n{% endif %}\n</a>\n",
    );

    let xml = renderer.render("doc.xml", &json!({ "note": null })).unwrap();

    assert_eq!(xml, "<a>\n</a>\n");
}

#[laravel::test]
fn numbers_render_as_written() {
    let renderer = renderer_with("numbers", "<n>{{ n }}</n>");

    let xml = renderer.render("doc.xml", &json!({ "n": 7 })).unwrap();

    assert_eq!(xml, "<n>7</n>");
}

#[laravel::test]
fn null_values_fail_instead_of_printing_none() {
    let renderer = renderer_with("null", "<a>{{ v }}</a>");

    let result = renderer.render("doc.xml", &json!({ "v": null }));

    assert!(matches!(result, Err(XmlError::Render(_))), "{result:?}");
}

#[laravel::test]
fn embedded_renderer_reports_missing_templates() {
    let result = XmlRenderer::embedded().render("despatch_advice/nope.xml", &json!({}));

    assert!(matches!(result, Err(XmlError::NotFound(_))), "{result:?}");
}
