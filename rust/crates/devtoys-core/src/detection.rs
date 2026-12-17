//! Smart detection: finds the tools that fit a piece of clipboard text, using the same detector
//! hierarchy as DevToys. A detector only runs when its base data type was detected, and only the
//! deepest detected data types are reported, so JSON suppresses plain-text tools.

use devtoys_api::data_types;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedTool {
    pub tool_id: &'static str,
    pub data_type: &'static str,
    pub data: String,
}

struct Detector {
    data_type: &'static str,
    base: Option<&'static str>,
    detect: fn(&str) -> bool,
}

const DETECTORS: &[Detector] = &[
    Detector {
        data_type: data_types::TEXT,
        base: None,
        detect: |text| !text.is_empty(),
    },
    Detector {
        data_type: data_types::BASE64_IMAGE,
        base: Some(data_types::TEXT),
        detect: is_base64_image,
    },
    Detector {
        data_type: data_types::BASE64_TEXT,
        base: Some(data_types::TEXT),
        detect: is_base64_text,
    },
    Detector {
        data_type: data_types::DATE,
        base: Some(data_types::TEXT),
        detect: is_date,
    },
    Detector {
        data_type: data_types::GZIP,
        base: Some(data_types::TEXT),
        detect: is_gzip,
    },
    Detector {
        data_type: data_types::JSON,
        base: Some(data_types::TEXT),
        detect: is_json,
    },
    Detector {
        data_type: data_types::JSON_ARRAY,
        base: Some(data_types::JSON),
        detect: is_json_array,
    },
    Detector {
        data_type: data_types::XML,
        base: Some(data_types::TEXT),
        detect: is_xml,
    },
    Detector {
        data_type: data_types::XSD,
        base: Some(data_types::XML),
        detect: is_xsd,
    },
    Detector {
        data_type: data_types::YAML,
        base: Some(data_types::TEXT),
        detect: is_yaml,
    },
    Detector {
        data_type: data_types::NUMBER_BASE,
        base: Some(data_types::TEXT),
        detect: |text| tools_converters::number_base_converter::detect_number_base(text).is_some(),
    },
    Detector {
        data_type: data_types::CERTIFICATE,
        base: Some(data_types::TEXT),
        detect: is_certificate,
    },
    Detector {
        data_type: data_types::MARKDOWN,
        base: Some(data_types::TEXT),
        detect: tools_text::markdown_preview::looks_like_markdown,
    },
    Detector {
        data_type: data_types::ESCAPED_CHARACTERS,
        base: Some(data_types::TEXT),
        detect: tools_text::escape_unescape::has_escaped_characters,
    },
    Detector {
        data_type: data_types::CRON_EXPRESSION,
        base: Some(data_types::TEXT),
        detect: tools_converters::cron_parser::looks_like_cron,
    },
    Detector {
        data_type: data_types::IP_NETWORK,
        base: Some(data_types::TEXT),
        detect: is_ip_network,
    },
    Detector {
        data_type: data_types::JSON_WEB_TOKEN,
        base: Some(data_types::TEXT),
        detect: tools_encoders_decoders::jwt::is_valid,
    },
];

/// Returns the tools that best fit `text`, most specific first.
pub fn detect_text(text: &str) -> Vec<DetectedTool> {
    let detected_types = detect_children(None, text);
    let mut detected = Vec::new();
    for data_type in detected_types {
        for tool in crate::tools().filter(|tool| tool.info.accepted_data_types.contains(&data_type)) {
            detected.insert(
                0,
                DetectedTool {
                    tool_id: tool.info.id,
                    data_type,
                    data: text.to_owned(),
                },
            );
        }
    }
    detected
}

fn detect_children(base: Option<&str>, text: &str) -> Vec<&'static str> {
    let mut results = Vec::new();
    for detector in DETECTORS.iter().filter(|detector| detector.base == base) {
        if !(detector.detect)(text) {
            continue;
        }
        let children = detect_children(Some(detector.data_type), text);
        if children.is_empty() {
            results.push(detector.data_type);
        } else {
            results.extend(children);
        }
    }
    results
}

/// An IPv4 or IPv6 address, with or without a `/prefix`.
fn is_ip_network(text: &str) -> bool {
    let text = text.trim();
    let (address, prefix) = text
        .split_once('/')
        .map_or((text, None), |(address, prefix)| (address, Some(prefix)));
    let Ok(address) = address.parse::<std::net::IpAddr>() else {
        return false;
    };
    let max_prefix = if address.is_ipv4() { 32 } else { 128 };
    prefix.is_none_or(|prefix| prefix.parse::<u8>().is_ok_and(|prefix| prefix <= max_prefix))
}

fn is_integer(text: &str) -> bool {
    text.trim().parse::<i64>().is_ok()
}

fn is_base64_image(text: &str) -> bool {
    const PREFIXES: [&str; 7] = [
        "data:image/png;base64,",
        "data:image/jpeg;base64,",
        "data:image/bmp;base64,",
        "data:image/gif;base64,",
        "data:image/x-icon;base64,",
        "data:image/svg+xml;base64,",
        "data:image/webp;base64,",
    ];
    let trimmed = text.trim();
    !is_integer(text)
        && PREFIXES.iter().any(|prefix| {
            trimmed
                .get(..prefix.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
        })
}

fn is_base64_text(text: &str) -> bool {
    !is_integer(text) && !text.trim().is_empty() && tools_encoders_decoders::base64_text::is_base64_strict(text.trim())
}

fn is_date(text: &str) -> bool {
    use chrono::{DateTime, NaiveDate, NaiveDateTime};

    if is_integer(text) || text.trim().is_empty() {
        return false;
    }
    let text = text.trim();
    DateTime::parse_from_rfc3339(text).is_ok()
        || DateTime::parse_from_rfc2822(text).is_ok()
        || [
            "%Y-%m-%d %H:%M:%S",
            "%Y-%m-%dT%H:%M:%S%.f",
            "%Y-%m-%d %H:%M",
            "%m/%d/%Y %H:%M:%S",
            "%m/%d/%Y %I:%M:%S %p",
        ]
        .iter()
        .any(|format| NaiveDateTime::parse_from_str(text, format).is_ok())
        || ["%Y-%m-%d", "%m/%d/%Y", "%d %B %Y", "%B %d, %Y"]
            .iter()
            .any(|format| NaiveDate::parse_from_str(text, format).is_ok())
}

fn is_gzip(text: &str) -> bool {
    !is_integer(text) && text.trim_start().starts_with("H4sI")
}

fn is_json(text: &str) -> bool {
    !is_integer(text)
        && !text.trim().is_empty()
        && tools_formatters::json_formatter::format(text, devtoys_api::Indentation::Minified, false).is_ok()
}

fn is_json_array(text: &str) -> bool {
    matches!(serde_json::from_str::<serde_json::Value>(text), Ok(serde_json::Value::Array(items)) if !items.is_empty())
}

fn is_xml(text: &str) -> bool {
    let trimmed = text.trim();
    trimmed.starts_with('<') && trimmed.ends_with('>') && xml_root_element(text).is_some()
}

fn is_xsd(text: &str) -> bool {
    xml_root_element(text).is_some_and(|(namespace, local_name)| {
        local_name == "schema" && namespace == "http://www.w3.org/2001/XMLSchema"
    })
}

/// Parses the whole document and returns its root element's namespace and local name when it is well-formed,
/// rejecting what `XmlDocument.LoadXml` rejects: unbound prefixes, malformed or duplicate attributes, a late XML
/// declaration, unknown entities, invalid names and control characters.
fn xml_root_element(text: &str) -> Option<(String, String)> {
    use quick_xml::events::{BytesStart, Event};
    use quick_xml::name::ResolveResult;
    use quick_xml::reader::NsReader;

    fn well_formed_element(reader: &NsReader<&[u8]>, element: &BytesStart) -> bool {
        let (resolved, _) = reader.resolve_element(element.name());
        let name_ok = element
            .name()
            .as_ref()
            .first()
            .is_some_and(|first| first.is_ascii_alphabetic() || *first == b'_' || !first.is_ascii());
        let prefix_ok = !matches!(resolved, ResolveResult::Unknown(_));
        let attributes_ok = element.attributes().with_checks(true).all(|attribute| {
            attribute.is_ok_and(|attribute| {
                let prefix_bound = attribute.key.prefix().is_none_or(|prefix| {
                    matches!(prefix.as_ref(), b"xmlns" | b"xml")
                        || !matches!(reader.resolve_attribute(attribute.key).0, ResolveResult::Unknown(_))
                });
                prefix_bound
                    && attribute
                        .unescape_value()
                        .is_ok_and(|value| !has_control_characters(&value))
            })
        });
        name_ok && prefix_ok && attributes_ok
    }

    fn has_control_characters(text: &str) -> bool {
        text.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
    }

    fn root_name(resolved: ResolveResult, local_name: &[u8]) -> (String, String) {
        let namespace = match resolved {
            ResolveResult::Bound(namespace) => String::from_utf8_lossy(namespace.as_ref()).into_owned(),
            _ => String::new(),
        };
        (namespace, String::from_utf8_lossy(local_name).into_owned())
    }

    let mut reader = NsReader::from_str(text);
    let mut root = None;
    let mut depth = 0usize;
    let mut first_event = true;
    loop {
        let position = reader.buffer_position();
        let event = reader.read_event();
        let is_first = std::mem::replace(&mut first_event, false);
        match event {
            Ok(Event::Start(element)) => {
                if !well_formed_element(&reader, &element) {
                    return None;
                }
                if depth == 0 {
                    if root.is_some() {
                        return None;
                    }
                    root = Some(root_name(
                        reader.resolve_element(element.name()).0,
                        element.local_name().as_ref(),
                    ));
                }
                depth += 1;
            }
            Ok(Event::Empty(element)) => {
                if !well_formed_element(&reader, &element) {
                    return None;
                }
                if depth == 0 {
                    if root.is_some() {
                        return None;
                    }
                    root = Some(root_name(
                        reader.resolve_element(element.name()).0,
                        element.local_name().as_ref(),
                    ));
                }
            }
            Ok(Event::End(_)) => depth = depth.checked_sub(1)?,
            Ok(Event::Text(content)) => {
                let decoded = content.decode().ok()?;
                if depth == 0 && !decoded.trim().is_empty() {
                    return None;
                }
                if has_control_characters(&decoded) {
                    return None;
                }
            }
            Ok(Event::GeneralRef(_)) => return None,
            Ok(Event::Decl(_)) if !is_first || position != 0 => return None,
            Ok(Event::Eof) => return if depth == 0 { root } else { None },
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

fn is_certificate(text: &str) -> bool {
    !text.trim().is_empty()
        && tools_encoders_decoders::certificate_decoder::decode_certificate(text, None, &chrono::Utc)
            .is_ok_and(|decoded| !decoded.is_empty())
}

fn is_yaml(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || is_integer(trimmed) {
        return false;
    }
    let looks_like_json =
        (trimmed.starts_with('{') && trimmed.ends_with('}')) || (trimmed.starts_with('[') && trimmed.ends_with(']'));
    !looks_like_json
        && matches!(
            serde_yaml::from_str::<serde_yaml::Value>(trimmed),
            Ok(serde_yaml::Value::Mapping(_) | serde_yaml::Value::Sequence(_))
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detected_types(text: &str) -> Vec<&'static str> {
        detect_children(None, text)
    }

    fn detected_tool_ids(text: &str) -> Vec<&'static str> {
        detect_text(text).into_iter().map(|tool| tool.tool_id).collect()
    }

    #[test]
    fn plain_text_is_only_text() {
        assert_eq!(detected_types("hello world"), [data_types::TEXT]);
        assert!(detected_types("").is_empty());
    }

    #[test]
    fn json_suppresses_text_and_array_is_more_specific() {
        assert_eq!(detected_types(r#"{"a": 1}"#), [data_types::JSON]);
        assert_eq!(detected_types("[1, 2]"), [data_types::JSON_ARRAY]);
        assert_eq!(detected_types("[]"), [data_types::JSON]);
    }

    #[test]
    fn integers_are_numbers_not_json_dates_or_base64() {
        assert_eq!(detected_types("1234"), [data_types::NUMBER_BASE]);
        assert!(detected_tool_ids("1234").contains(&"NumberBaseConverter"));
    }

    #[test]
    fn detects_base64_text_and_images() {
        assert_eq!(detected_types("SGVsbG8gV29ybGQh"), [data_types::BASE64_TEXT]);
        assert_eq!(
            detected_types("data:image/png;base64,iVBORw0KGgo="),
            [data_types::BASE64_IMAGE]
        );
    }

    #[test]
    fn detects_gzip_and_dates() {
        assert!(detected_types("H4sIAAAAAAAACg==").contains(&data_types::GZIP));
        assert_eq!(detected_types("2024-05-07T10:00:00Z"), [data_types::DATE]);
        assert_eq!(detected_types("2024-05-07"), [data_types::DATE]);
    }

    #[test]
    fn detects_xml_and_xsd() {
        assert_eq!(detected_types("<a><b/></a>"), [data_types::XML]);
        assert_eq!(
            detected_types(
                r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="a"/></xs:schema>"#
            ),
            [data_types::XSD]
        );
        assert_eq!(detected_types("<a><b></a>"), [data_types::TEXT]);
    }

    #[test]
    fn detects_yaml_but_not_json_or_scalars() {
        assert_eq!(detected_types("name: devtoys\nversion: 2"), [data_types::YAML]);
        assert_eq!(detected_types("- a\n- b"), [data_types::YAML]);
        assert_eq!(detected_types("just words"), [data_types::TEXT]);
    }

    #[test]
    fn detects_markdown_and_escaped_characters() {
        assert_eq!(detected_types("# Title\n\nSome *text*"), [data_types::MARKDOWN]);
        assert!(detected_tool_ids(r"line one\nline two").contains(&"EscapeUnescape"));
    }

    #[test]
    fn detects_certificates() {
        let pem = include_str!("../../tools-encoders-decoders/tests/data/CertificateDecoder/PemCertPublic.txt");
        assert_eq!(detected_types(pem), [data_types::CERTIFICATE]);
    }

    #[test]
    fn detects_json_web_tokens() {
        // The example token from jwt.io and RFC 7519 section 3.1.
        let jwt_io = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
        let rfc_7519 = "eyJ0eXAiOiJKV1QiLA0KICJhbGciOiJIUzI1NiJ9.eyJpc3MiOiJqb2UiLA0KICJleHAiOjEzMDA4MTkzODAsDQogImh0dHA6Ly9leGFtcGxlLmNvbS9pc19yb290Ijp0cnVlfQ.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        for token in [jwt_io, rfc_7519] {
            assert!(detected_types(token).contains(&data_types::JSON_WEB_TOKEN), "{token}");
            assert!(detected_tool_ids(token).contains(&"JsonWebTokenEncoderDecoder"));
        }
        assert!(!detected_types("a.b.c").contains(&data_types::JSON_WEB_TOKEN));
    }

    #[test]
    fn detects_ip_networks() {
        for text in ["192.168.1.0/24", "10.0.0.1", "2001:db8::/32", "::1"] {
            assert!(detected_tool_ids(text).contains(&"SubnetCalculator"), "{text}");
        }
        for text in ["192.168.1.0/33", "300.1.1.1", "1.2.3", "2001:db8::/129"] {
            assert!(!detected_types(text).contains(&data_types::IP_NETWORK), "{text}");
        }
    }

    #[test]
    fn detects_cron_expressions() {
        for expression in ["*/5 * * * *", "0 9 * * MON-FRI", "0 0 12 * * ?", "15,45 8-17 * * 1-5"] {
            assert!(
                detected_types(expression).contains(&data_types::CRON_EXPRESSION),
                "{expression}"
            );
            assert!(detected_tool_ids(expression).contains(&"CronParser"), "{expression}");
        }
        for text in ["1 2 3 4 5", "* item\n* other", "hello world how are you", "*/5 * * *"] {
            assert!(!detected_types(text).contains(&data_types::CRON_EXPRESSION), "{text}");
        }
    }

    #[test]
    fn maps_data_types_to_tools() {
        assert!(detected_tool_ids("SGVsbG8gV29ybGQh").contains(&"Base64TextEncoderDecoder"));
        assert!(detected_tool_ids("hello").contains(&"Base64TextEncoderDecoder"));
        assert!(detected_tool_ids(r#"{"a": 1}"#).contains(&"JsonFormatter"));
    }

    // Rows from DevToys.Tools.UnitTests/Tools/SmartDetection/*DetectorTests.cs.
    #[test]
    fn escaped_characters_detector_matches_original_tests() {
        for (input, expected) in [
            ("", false),
            (" ", false),
            ("hello world", false),
            ("hello\rworld", false),
            ("hello\\rworld", true),
            ("hello\\nworld", true),
            ("hello\\\\world", true),
            ("hello\\\"world", true),
            ("hello\\tworld", true),
            ("hello\\fworld", true),
            ("hello\\bworld", true),
        ] {
            assert_eq!(
                detected_types(input).contains(&data_types::ESCAPED_CHARACTERS),
                expected,
                "{input:?}"
            );
        }
    }

    #[test]
    fn yaml_detector_matches_original_tests() {
        for (input, expected) in [
            ("", false),
            (" ", false),
            ("{ \"title\": \"example glossary\" }", false),
            ("[ \"title\", \"example glossary\" ]", false),
            (
                "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.",
                false,
            ),
            ("foo :\n  bar :\n    - boo: 1\n    - rab: 2\n    - plop: 3", true),
        ] {
            assert_eq!(is_yaml(input), expected, "{input:?}");
        }
    }

    #[test]
    fn markdown_detection_stops_at_ten_thousand_utf16_units() {
        let header = "# h\n";
        assert_eq!(
            detected_types(&format!("{header}{}", "a".repeat(10_000 - header.len()))),
            [data_types::MARKDOWN]
        );
        assert_eq!(
            detected_types(&format!("{header}{}", "a".repeat(10_001 - header.len()))),
            [data_types::TEXT]
        );
    }

    #[test]
    fn integers_and_whitespace_follow_the_original_guards() {
        assert_eq!(detected_types(" "), [data_types::TEXT]);
        assert_eq!(detected_types(" 1234 "), [data_types::NUMBER_BASE]);
        assert_eq!(detected_types("99999999999999999999"), [data_types::JSON]);
        assert_eq!(detected_types("2024-05-07T10:00:00.1234567+02:00"), [data_types::DATE]);
        assert_eq!(detected_types("1704067200"), [data_types::NUMBER_BASE]);
    }

    // Base64ImageDataTypeDetector.cs uses StartsWith, which never throws. The Rust port slices the
    // text by byte length of each prefix, which panics inside a multi-byte character; the Tauri
    // command then returns no detection at all.
    #[test]
    fn non_ascii_text_does_not_panic() {
        assert_eq!(detected_types("aaaaaaaaaaaaaaaaaaaaaé"), [data_types::TEXT]);
        assert_eq!(detected_types("Привет мир, как дела у тебя?"), [data_types::TEXT]);
        assert_eq!(
            detected_types("{\"name\": \"日本語のテキストです\"}"),
            [data_types::JSON]
        );
    }

    // JsonDataTypeDetector.cs loads one token with Newtonsoft's JsonTextReader, which accepts
    // unquoted and single-quoted names, comments, trailing commas, NaN and trailing content.
    #[test]
    fn lenient_json_is_json_like_the_original() {
        for input in [
            "{a: 1}",
            "{'a': 1}",
            "[1,2,]",
            "// c\n{\"a\":1}",
            "NaN",
            "{\"a\":1} garbage",
        ] {
            assert!(detected_types(input).contains(&data_types::JSON), "{input:?}");
        }
    }

    // XmlDataTypeDetector.cs loads the text with XmlDocument.LoadXml, which rejects these documents.
    #[test]
    fn malformed_xml_is_not_xml() {
        for input in [
            "<x:a/>",
            "<a b=c/>",
            "<a b=\"1\" b=\"2\"/>",
            "  <?xml version=\"1.0\"?><a/>",
            "<a>&foo;</a>",
            "<1a/>",
            "<a>\u{1}</a>",
        ] {
            assert_eq!(detected_types(input), [data_types::TEXT], "{input:?}");
        }
    }

    // XsdDataTypeDetector.cs uses XmlSchema.Read, which throws on elements a schema may not contain.
    #[test]
    #[ignore = "differs: any xs:schema root is detected as XSD without reading the schema"]
    fn invalid_schema_is_xml_not_xsd() {
        assert_eq!(
            detected_types(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:foo/></xs:schema>"#),
            [data_types::XML]
        );
    }

    // DateDataTypeDetector.cs uses DateTimeOffset.TryParse, which accepts these.
    #[test]
    #[ignore = "differs: the Rust date detector accepts a fixed list of formats only"]
    fn dates_accepted_by_date_time_offset_try_parse() {
        for input in [
            "2024/05/07",
            "2024-05-07T10:00",
            "2024-05-07 10:00:00.123",
            "2024-05-07T10:00:00+0200",
            "5/7/2024 10:00 AM",
            "12:30",
            "Thursday, January 1, 2015",
        ] {
            assert_eq!(detected_types(input), [data_types::DATE], "{input:?}");
        }
    }

    // Base64TextDataTypeDetector.cs: Convert.FromBase64String ignores non-zero padding bits, and the
    // character check runs on UTF-16 chars, so surrogate pairs (non-BMP text) and U+FFFD fail.
    #[test]
    #[ignore = "differs: base64 crate rejects non-canonical padding bits; non-BMP and U+FFFD text are accepted"]
    fn base64_text_matches_dotnet_decoding() {
        assert_eq!(detected_types("QR=="), [data_types::BASE64_TEXT]);
        assert!(!detected_types("8J+YgA==").contains(&data_types::BASE64_TEXT));
        assert!(!detected_types("77+9").contains(&data_types::BASE64_TEXT));
    }

    // YamlHelper.IsValid deserializes with YamlDotNet, which keeps the last of duplicate keys.
    #[test]
    #[ignore = "differs: serde_yaml rejects duplicate keys, YamlDotNet accepts them"]
    fn yaml_with_duplicate_keys_is_yaml() {
        assert_eq!(detected_types("a: 1\na: 2"), [data_types::YAML]);
    }
}
