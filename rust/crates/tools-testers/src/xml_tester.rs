use std::sync::Mutex;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use libxml::error::{StructuredError, XmlErrorLevel};
use libxml::parser::{Parser, ParserOptions, XmlParseFailure};
use libxml::schemas::{SchemaParserContext, SchemaValidationContext};
use libxml::tree::{Document, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "XMLTester",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0116}'),
        strings: "XMLTester",
        accepted_data_types: &[data_types::XML, data_types::XSD],
    },
    invoke,
};

/// libxml2's schema module is not documented as thread-safe.
static LIBXML: Mutex<()> = Mutex::new(());

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "validate" => call(payload, |r: ValidateRequest| Ok(validate(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateRequest {
    pub xsd: String,
    pub xml: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Informational,
    Success,
    Warning,
    Error,
}

/// The info bar of the original tool. Its text is either the resource key `messageKey`, whose
/// `{0}` placeholder takes `messageArgs[0]`, or the library text `message`.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateResponse {
    pub severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_key: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub message_args: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl ValidateResponse {
    fn key(severity: Severity, key: &'static str, args: Vec<String>) -> Self {
        ValidateResponse {
            severity,
            message_key: Some(key),
            message_args: args,
            message: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationMessage {
    Text(String),
    Key(&'static str, Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationResult {
    pub severity: Severity,
    pub message: ValidationMessage,
}

impl ValidationResult {
    fn text(severity: Severity, message: impl Into<String>) -> Self {
        ValidationResult {
            severity,
            message: ValidationMessage::Text(message.into()),
        }
    }

    fn key(key: &'static str, arg: String) -> Self {
        ValidationResult {
            severity: Severity::Warning,
            message: ValidationMessage::Key(key, vec![arg]),
        }
    }
}

pub fn validate(request: &ValidateRequest) -> ValidateResponse {
    if request.xsd.trim().is_empty() || request.xml.trim().is_empty() {
        return ValidateResponse::key(Severity::Informational, "ValidationImpossibleMsg", Vec::new());
    }
    let result = validate_xml_against_xsd(&request.xsd, &request.xml);
    match (result.severity, result.message) {
        (Severity::Success, _) => ValidateResponse::key(Severity::Success, "XmlValidMessage", Vec::new()),
        (severity, ValidationMessage::Key(key, args)) => ValidateResponse::key(severity, key, args),
        (Severity::Error, ValidationMessage::Text(text)) if text.trim().is_empty() => {
            ValidateResponse::key(Severity::Error, "XmlInvalidMessage", Vec::new())
        }
        (severity, ValidationMessage::Text(text)) => ValidateResponse {
            severity,
            message_key: None,
            message_args: Vec::new(),
            message: Some(text),
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct XmlNamespace {
    prefix: String,
    uri: String,
}

/// Port of DevToys' `XsdHelper.ValidateXmlAgainstXsd`.
pub fn validate_xml_against_xsd(xsd: &str, xml: &str) -> ValidationResult {
    let _guard = LIBXML.lock().unwrap_or_else(|e| e.into_inner());
    let xsd = strip_bom(xsd);
    let xml = strip_bom(xml);

    let xsd_document = match parse(xsd) {
        Ok(document) => document,
        Err(message) => return ValidationResult::text(Severity::Error, format!("XSD: {message}")),
    };
    let mut schema_parser = match SchemaParserContext::try_from_document(&xsd_document) {
        Ok(parser) => parser,
        Err(errors) => return ValidationResult::text(Severity::Error, format!("XSD: {}", join_messages(&errors))),
    };
    let mut validator = match SchemaValidationContext::from_parser(&mut schema_parser) {
        Ok(validator) => validator,
        Err(errors) => return ValidationResult::text(Severity::Error, format!("XSD: {}", join_messages(&errors))),
    };

    let xml_document = match parse(xml) {
        Ok(document) => document,
        Err(message) => return ValidationResult::text(Severity::Error, format!("XML: {message}")),
    };

    let (Some(xsd_root), Some(xml_root)) = (xsd_document.get_root_element(), xml_document.get_root_element()) else {
        return ValidationResult::text(Severity::Error, String::new());
    };
    let target_namespace = xsd_root.get_property_no_ns("targetNamespace");
    let root_namespace = xml_root.get_namespace().map(|ns| ns.get_href());

    // .NET validates an element whose namespace has no schema laxly and, without
    // ReportValidationWarnings, silently; libxml2 rejects it with "no matching global declaration".
    // The namespace checks below then explain why the result is meaningless.
    let root_has_schema = root_namespace.as_deref().unwrap_or("") == target_namespace.as_deref().unwrap_or("");
    if root_has_schema && let Err(errors) = validator.validate_document(&xml_document) {
        let severity = if errors.iter().all(is_warning) {
            Severity::Warning
        } else {
            Severity::Error
        };
        return ValidationResult::text(severity, join_messages(&errors));
    }

    let xsd_namespaces = namespaces_in_scope(&xsd_root);
    let xml_namespaces = namespaces_in_scope(&xml_root);
    let xsd_own_namespaces: Vec<&XmlNamespace> = xsd_namespaces
        .iter()
        .filter(|ns| !ns.prefix.to_lowercase().starts_with("xs"))
        .collect();

    let missing_in_xsd: Vec<&XmlNamespace> = xml_namespaces
        .iter()
        .filter(|ns| {
            target_namespace
                .as_deref()
                .is_none_or(|target| !ns.uri.eq_ignore_ascii_case(target))
        })
        .filter(|ns| !xsd_own_namespaces.contains(ns))
        .collect();
    if !missing_in_xsd.is_empty() {
        return ValidationResult::key("XsdNamespacesInconsistentMsg", format_namespaces(&missing_in_xsd));
    }

    if let Some(target) = &target_namespace
        && !xml_namespaces.iter().any(|ns| &ns.uri == target)
    {
        return ValidationResult::key("TargetNamespaceNotDefinedInXml", target.clone());
    }

    let missing_in_xml: Vec<&XmlNamespace> = xsd_own_namespaces
        .into_iter()
        .filter(|ns| !xml_namespaces.contains(ns))
        .collect();
    if !missing_in_xml.is_empty() {
        return ValidationResult::key("XmlNamespacesInconsistentMsg", format_namespaces(&missing_in_xml));
    }

    ValidationResult::text(Severity::Success, String::new())
}

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

fn parse(text: &str) -> Result<Document, String> {
    let options = ParserOptions {
        recover: false,
        no_net: true,
        // The text is UTF-8 by now, whatever encoding its XML declaration names.
        encoding: Some("UTF-8"),
        ..ParserOptions::default()
    };
    match Parser::default().parse_string_with_diagnostics(text, options) {
        Ok((document, _)) => Ok(document),
        Err(XmlParseFailure::ParseFailed(errors)) => Err(errors
            .iter()
            .find(|e| !is_warning(e))
            .or(errors.first())
            .map(describe_parse_error)
            .unwrap_or_default()),
        Err(failure) => Err(format!("{failure:?}")),
    }
}

fn is_warning(error: &StructuredError) -> bool {
    matches!(error.level, XmlErrorLevel::Warning)
}

fn describe_parse_error(error: &StructuredError) -> String {
    let message = error
        .message
        .as_deref()
        .unwrap_or_default()
        .trim()
        .trim_end_matches('.');
    match (error.line, error.col) {
        (Some(line), Some(col)) => format!("{message}. Line {line}, position {col}."),
        _ => message.to_owned(),
    }
}

fn join_messages(errors: &[StructuredError]) -> String {
    errors
        .iter()
        .filter_map(|e| e.message.as_deref())
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
}

fn namespaces_in_scope(root: &Node) -> Vec<XmlNamespace> {
    root.get_namespace_declarations()
        .into_iter()
        .map(|ns| XmlNamespace {
            prefix: ns.get_prefix(),
            uri: ns.get_href(),
        })
        .filter(|ns| ns.prefix != "xml")
        .collect()
}

fn format_namespaces(namespaces: &[&XmlNamespace]) -> String {
    namespaces
        .iter()
        .map(|ns| {
            if ns.prefix.is_empty() {
                format!("xmlns=\"{}\"", ns.uri)
            } else {
                format!("xmlns:{}=\"{}\"", ns.prefix, ns.uri)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

const RESOURCES: &[(&str, &str)] = &[
    (
        "TargetNamespaceNotDefinedInXml",
        "Validation result will potentially always be 'valid' since the XML does not reference the following \"targetNamespace\" defined in the XSD: {0}",
    ),
    (
        "XmlNamespacesInconsistentMsg",
        "Validation result will always be 'valid' since the XML does not define these namespace(s) defined in the XSD: {0}",
    ),
    (
        "XsdNamespacesInconsistentMsg",
        "Validation result will always be 'valid' since the XSD does not define these namespace(s) defined in the XML: {0}",
    ),
];

fn english(key: &str, args: &[String]) -> String {
    let template = RESOURCES.iter().find(|(k, _)| *k == key).map_or(key, |(_, v)| v);
    args.iter().enumerate().fold(template.to_owned(), |text, (i, arg)| {
        text.replace(&format!("{{{i}}}"), arg)
    })
}

/// Validate XML data against an XSD schema.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The XSD text, or a path to a file containing it.
    #[arg(short = 's', long)]
    xsd: String,
    /// The XML text, or a path to a file containing it.
    #[arg(short = 'x', long)]
    xml: String,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let xsd = cli::read_input_text(&args.xsd)?;
    let xml = cli::read_input_text(&args.xml)?;
    if xsd.trim().is_empty() {
        eprintln!("Please specify an input XSD");
        return Ok(-1);
    }
    if xml.trim().is_empty() {
        eprintln!("Please specify an input XML");
        return Ok(-1);
    }
    let result = validate_xml_against_xsd(&xsd, &xml);
    let message = match (&result.severity, result.message) {
        (Severity::Success, _) => return Ok(0),
        (_, ValidationMessage::Key(key, args)) => english(key, &args),
        (_, ValidationMessage::Text(text)) if text.trim().is_empty() => {
            "Validation failed for an unknown reason.".to_owned()
        }
        (_, ValidationMessage::Text(text)) => text,
    };
    eprintln!("{message}");
    Ok(-1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_nesting_is_an_error_not_a_stack_overflow() {
        let xsd = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="a"/></xs:schema>"#;
        let xml = format!("{}{}", "<a>".repeat(100_000), "</a>".repeat(100_000));
        assert_eq!(validate_xml_against_xsd(xsd, &xml).severity, Severity::Error);
    }

    fn data(name: &str) -> String {
        let path = format!("{}/testdata/xml_tester/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(path).unwrap()
    }

    fn check(xsd: &str, xml: &str) -> ValidationResult {
        validate_xml_against_xsd(&data(xsd), &data(xml))
    }

    #[test]
    fn invalid_xml_file() {
        let result = check("ValidXsd.xml", "InvalidXml.xml");
        assert_eq!(result.severity, Severity::Error);
        let ValidationMessage::Text(text) = result.message else {
            panic!("expected text")
        };
        assert!(
            text.contains("Character content other than whitespace is not allowed"),
            "{text}"
        );
    }

    #[test]
    fn valid_xml_schema() {
        assert_eq!(check("ValidXsd.xml", "ValidXml.xml").severity, Severity::Success);
    }

    #[test]
    fn invalid_xsd_schema() {
        let result = check("InvalidXsd.xml", "ValidXml.xml");
        assert_eq!(result.severity, Severity::Error);
        let ValidationMessage::Text(text) = result.message else {
            panic!("expected text")
        };
        assert!(text.starts_with("XSD: "), "{text}");
    }

    #[test]
    fn no_namespaces_missing() {
        assert_eq!(
            check("ValidXsdWithNamespace.xml", "ValidXmlWithNamespace.xml").severity,
            Severity::Success
        );
    }

    #[test]
    fn xsd_target_namespace_is_not_predefined_elsewhere_in_xsd_header() {
        assert_eq!(check("ValidXsd.xml", "ValidXml.xml").severity, Severity::Success);
    }

    #[test]
    fn namespaces_missing_in_xml() {
        assert_eq!(
            check("ValidXsdWithNamespace.xml", "ValidXmlWithoutNamespace.xml"),
            ValidationResult::key("TargetNamespaceNotDefinedInXml", "https://www.w3schools.com".into())
        );
    }

    #[test]
    fn namespaces_missing_in_xsd() {
        assert_eq!(
            check("ValidXsdWithoutNamespace.xml", "ValidXmlWithNamespace.xml"),
            ValidationResult::key(
                "XsdNamespacesInconsistentMsg",
                "xmlns=\"https://www.w3schools.com\"".into()
            )
        );
    }

    #[test]
    fn xml_is_missing_targeted_namespace() {
        assert_eq!(
            check("ValidXsdOnlyWithTargetNamespace.xml", "ValidXmlWithoutNamespace.xml"),
            ValidationResult::key("TargetNamespaceNotDefinedInXml", "https://www.w3schools.com".into())
        );
    }

    #[test]
    fn xsd_namespace_not_declared_in_xml() {
        let xsd = data("ValidXsdWithNamespace.xml").replace(
            "xmlns=\"https://www.w3schools.com\"",
            "xmlns=\"https://www.w3schools.com\" xmlns:o=\"urn:other\"",
        );
        assert_eq!(
            validate_xml_against_xsd(&xsd, &data("ValidXmlWithNamespace.xml")),
            ValidationResult::key("XmlNamespacesInconsistentMsg", "xmlns:o=\"urn:other\"".into())
        );
    }

    #[test]
    fn schema_without_namespace_and_xml_without_namespace_is_valid() {
        assert_eq!(
            check("ValidXsdWithoutNamespace.xml", "ValidXmlWithoutNamespace.xml").severity,
            Severity::Success
        );
    }

    #[test]
    fn content_errors_are_reported() {
        let xml = data("ValidXml.xml").replace("<price>8.99</price>", "<price>cheap</price>");
        let result = validate_xml_against_xsd(&data("ValidXsd.xml"), &xml);
        assert_eq!(result.severity, Severity::Error);
        let ValidationMessage::Text(text) = result.message else {
            panic!("expected text")
        };
        assert!(text.contains("price"), "{text}");
    }

    #[test]
    fn xml_namespace_declared_but_not_in_xsd() {
        let xml = r#"<note xmlns="https://www.w3schools.com" xmlns:x="urn:x"><to>a</to><from>b</from><heading>c</heading><body>d</body></note>"#;
        let result = validate_xml_against_xsd(&data("ValidXsdWithNamespace.xml"), xml);
        assert_eq!(
            result,
            ValidationResult::key("XsdNamespacesInconsistentMsg", "xmlns:x=\"urn:x\"".into())
        );
    }

    #[test]
    fn gui_messages() {
        let request = |xsd: &str, xml: &str| ValidateRequest {
            xsd: xsd.into(),
            xml: xml.into(),
        };
        assert_eq!(
            validate(&request(" ", "<a/>")),
            ValidateResponse::key(Severity::Informational, "ValidationImpossibleMsg", Vec::new())
        );
        assert_eq!(
            validate(&request(&data("ValidXsd.xml"), &data("ValidXml.xml"))),
            ValidateResponse::key(Severity::Success, "XmlValidMessage", Vec::new())
        );
        let response = validate(&request(&data("ValidXsd.xml"), "<bookstore"));
        assert_eq!(response.severity, Severity::Error);
        assert!(response.message.unwrap().starts_with("XML: "));
    }

    #[test]
    fn english_fills_placeholders() {
        assert_eq!(
            english("TargetNamespaceNotDefinedInXml", &["urn:a".into()]),
            "Validation result will potentially always be 'valid' since the XML does not reference the following \"targetNamespace\" defined in the XSD: urn:a"
        );
    }

    #[test]
    fn declared_encoding_does_not_change_the_text() {
        let xsd = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="word"><xs:simpleType>
            <xs:restriction base="xs:string"><xs:enumeration value="привет"/></xs:restriction>
            </xs:simpleType></xs:element></xs:schema>"#;
        for encoding in ["utf-8", "utf-16", "windows-1251", "shift_jis"] {
            let xml = format!(r#"<?xml version="1.0" encoding="{encoding}"?><word>привет</word>"#);
            let result = validate_xml_against_xsd(xsd, &xml);
            assert_eq!(
                result,
                ValidationResult::text(Severity::Success, String::new()),
                "{encoding}"
            );
        }
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke("validate", serde_json::json!({"xsd": "", "xml": ""})).unwrap();
        assert_eq!(
            response,
            serde_json::json!({"severity": "informational", "messageKey": "ValidationImpossibleMsg"})
        );
    }
}
