use std::fmt::Display;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, Local, TimeZone, Utc};
use devtoys_api::{BinaryInput, Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use p12_keystore::Pkcs12Archive;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};
use x509_parser::certificate::X509Certificate;
use x509_parser::extensions::{DistributionPointName, GeneralName, ParsedExtension, X509Extension};
use x509_parser::oid_registry::{OidRegistry, format_oid};
use x509_parser::x509::X509Name;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "CertificateDecoder",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0135}'),
        strings: "CertificateDecoder",
        accepted_data_types: &[data_types::CERTIFICATE],
    },
    invoke,
};

pub const INVALID_PASSWORD_ERROR: &str = "InvalidPasswordError";
pub const UNSUPPORTED_FORMAT_ERROR: &str = "UnsupportedFormatError";

const BEGIN_CERTIFICATE: &str = "BEGIN CERTIFICATE";
const BEGIN_CERTIFICATE_REQUEST: &str = "BEGIN CERTIFICATE REQUEST";

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "decode" => call(payload, |r: DecodeRequest| Ok(decode(&r))),
        "readFile" => call(payload, |r: ReadFileRequest| {
            Ok(ReadFileResponse {
                input: raw_certificate_string(&r.file.read()?),
            })
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeRequest {
    pub input: String,
    pub password: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DecodeResponse {
    /// The decoded certificate, empty when there is nothing to show.
    pub output: String,
    /// Resource key of the error shown instead of the output.
    pub error: Option<&'static str>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadFileRequest {
    pub file: BinaryInput,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReadFileResponse {
    /// The text to put in the input box: PEM text as it is, any other file as Base64.
    pub input: String,
}

/// Why a certificate could not be decoded. `Unreadable` is data that the original shows as an empty output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    InvalidPassword,
    UnsupportedFormat,
    Unreadable,
}

impl DecodeError {
    pub fn resource_key(self) -> Option<&'static str> {
        match self {
            DecodeError::InvalidPassword => Some(INVALID_PASSWORD_ERROR),
            DecodeError::UnsupportedFormat => Some(UNSUPPORTED_FORMAT_ERROR),
            DecodeError::Unreadable => None,
        }
    }

    fn english_text(self) -> &'static str {
        match self {
            DecodeError::InvalidPassword => "Incorrect password.",
            DecodeError::UnsupportedFormat => "Certificate Request format not currently supported.",
            DecodeError::Unreadable => "",
        }
    }
}

pub fn decode(request: &DecodeRequest) -> DecodeResponse {
    if request.input.trim().is_empty() {
        return DecodeResponse {
            output: String::new(),
            error: None,
        };
    }
    match decode_certificate(&request.input, request.password.as_deref(), &Local) {
        Ok(output) => DecodeResponse { output, error: None },
        Err(error) => DecodeResponse {
            output: String::new(),
            error: error.resource_key(),
        },
    }
}

/// The text the original puts in the input box for a certificate file: PEM text as is, anything else as Base64.
pub fn raw_certificate_string(data: &[u8]) -> String {
    let text = String::from_utf8_lossy(data);
    if text.to_ascii_uppercase().contains(BEGIN_CERTIFICATE) {
        return text.into_owned();
    }
    STANDARD.encode(data)
}

/// Decodes a PEM certificate, or Base64 DER or PKCS#12 data, into the text of .NET `X509Certificate2.ToString()`
/// followed by the certificate extensions. Dates are shown in the time zone `tz`.
pub fn decode_certificate<Tz>(input: &str, password: Option<&str>, tz: &Tz) -> Result<String, DecodeError>
where
    Tz: TimeZone,
    Tz::Offset: Display,
{
    let mut public_cert = input;
    if input.contains('-') {
        let parts: Vec<&str> = input.split('-').filter(|p| !p.is_empty()).collect();
        for (index, part) in parts.iter().enumerate() {
            if part.eq_ignore_ascii_case(BEGIN_CERTIFICATE) {
                public_cert = parts.get(index + 1).ok_or(DecodeError::UnsupportedFormat)?;
                break;
            }
            if part.eq_ignore_ascii_case(BEGIN_CERTIFICATE_REQUEST) {
                return Err(DecodeError::UnsupportedFormat);
            }
        }
    }
    let compact: String = public_cert.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let bytes = crate::DOTNET_BASE64
        .decode(compact)
        .map_err(|_| DecodeError::UnsupportedFormat)?;
    let der = certificate_der(&bytes, password.unwrap_or_default())?;
    let (_, certificate) = x509_parser::parse_x509_certificate(&der).map_err(|_| DecodeError::Unreadable)?;

    let mut decoded = describe(&certificate, &der, tz);
    if !certificate.extensions().is_empty() {
        decoded.push('\n');
        decoded.push_str(&describe_extensions(certificate.extensions()));
    }
    Ok(decoded)
}

/// Returns the DER certificate from DER certificate or PKCS#12 data. For PKCS#12, the certificate of the private key
/// is preferred, like .NET does.
fn certificate_der(bytes: &[u8], password: &str) -> Result<Vec<u8>, DecodeError> {
    if x509_parser::parse_x509_certificate(bytes).is_ok() {
        return Ok(bytes.to_vec());
    }
    let archive = Pkcs12Archive::from_pkcs12(bytes, password).map_err(|e| match e {
        p12_keystore::error::Error::MacError(_) | p12_keystore::error::Error::UnpadError => {
            DecodeError::InvalidPassword
        }
        _ => DecodeError::Unreadable,
    })?;
    let key_ids: Vec<&[u8]> = archive
        .keys
        .iter()
        .filter_map(|k| k.local_key_id.as_ref().map(|id| id.0.as_slice()))
        .collect();
    archive
        .certs
        .iter()
        .find(|c| c.local_key_id.as_deref().is_some_and(|id| key_ids.contains(&id)))
        .or_else(|| archive.certs.first())
        .map(|c| c.cert.as_der().to_vec())
        .ok_or(DecodeError::Unreadable)
}

fn describe<Tz>(certificate: &X509Certificate, der: &[u8], tz: &Tz) -> String
where
    Tz: TimeZone,
    Tz::Offset: Display,
{
    let validity = certificate.validity();
    let sections = [
        ("Subject", distinguished_name(certificate.subject())),
        ("Issuer", distinguished_name(certificate.issuer())),
        ("Serial Number", hex_upper(certificate.raw_serial(), "")),
        ("Not Before", format_date(validity.not_before.timestamp(), tz)),
        ("Not After", format_date(validity.not_after.timestamp(), tz)),
        ("Thumbprint", hex_upper(&Sha1::digest(der), "")),
    ];
    sections
        .iter()
        .map(|(title, value)| format!("[{title}]\n  {value}\n"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The date as .NET shows it in the en-US culture.
fn format_date<Tz>(timestamp: i64, tz: &Tz) -> String
where
    Tz: TimeZone,
    Tz::Offset: Display,
{
    DateTime::<Utc>::from_timestamp(timestamp, 0)
        .map(|date| date.with_timezone(tz).format("%-m/%-d/%Y %-I:%M:%S %p").to_string())
        .unwrap_or_default()
}

/// The name in the .NET format: relative distinguished names in reverse order, with Windows attribute names.
fn distinguished_name(name: &X509Name) -> String {
    let mut rdns: Vec<String> = name
        .iter()
        .map(|rdn| {
            rdn.iter()
                .map(|attribute| {
                    let oid = attribute.attr_type().to_id_string();
                    let key = attribute_short_name(&oid).map_or_else(|| format!("OID.{oid}"), str::to_owned);
                    let value = attribute
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|_| format!("#{}", hex_upper(attribute.attr_value().data, "")));
                    format!("{key}={}", quote_name_value(&value))
                })
                .collect::<Vec<_>>()
                .join(" + ")
        })
        .collect();
    rdns.reverse();
    rdns.join(", ")
}

fn attribute_short_name(oid: &str) -> Option<&'static str> {
    Some(match oid {
        "2.5.4.3" => "CN",
        "2.5.4.4" => "SN",
        "2.5.4.5" => "SERIALNUMBER",
        "2.5.4.6" => "C",
        "2.5.4.7" => "L",
        "2.5.4.8" => "S",
        "2.5.4.9" => "STREET",
        "2.5.4.10" => "O",
        "2.5.4.11" => "OU",
        "2.5.4.12" => "T",
        "2.5.4.13" => "Description",
        "2.5.4.17" => "PostalCode",
        "2.5.4.18" => "POBox",
        "2.5.4.20" => "Phone",
        "2.5.4.42" => "G",
        "2.5.4.43" => "I",
        "2.5.4.46" => "dnQualifier",
        "1.2.840.113549.1.9.1" => "E",
        "0.9.2342.19200300.100.1.25" => "DC",
        _ => return None,
    })
}

fn quote_name_value(value: &str) -> String {
    let needs_quotes = value.is_empty()
        || value.starts_with(' ')
        || value.ends_with(' ')
        || value.contains([',', '+', '=', '"', '\n', '\r', '<', '>', '#', ';']);
    if needs_quotes {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn hex_upper(bytes: &[u8], separator: &str) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(separator)
}

/// Extensions in the format .NET produces on Linux, which is OpenSSL's: `[name]` followed by indented lines.
fn describe_extensions(extensions: &[X509Extension]) -> String {
    let registry = OidRegistry::default().with_x509().with_crypto().with_kdf().with_pkcs9();
    let mut text = String::new();
    for extension in extensions {
        let oid = extension.oid.to_id_string();
        let name = extension_name(&oid)
            .map(str::to_owned)
            .unwrap_or_else(|| format_oid(&extension.oid, &registry));
        text.push_str(&format!("[{name}]\n"));
        for line in extension_value(extension).lines() {
            text.push_str(&format!("  {line}\n"));
        }
    }
    text.trim_end().to_owned()
}

fn extension_name(oid: &str) -> Option<&'static str> {
    Some(match oid {
        "2.5.29.14" => "X509v3 Subject Key Identifier",
        "2.5.29.15" => "X509v3 Key Usage",
        "2.5.29.17" => "X509v3 Subject Alternative Name",
        "2.5.29.18" => "X509v3 Issuer Alternative Name",
        "2.5.29.19" => "X509v3 Basic Constraints",
        "2.5.29.30" => "X509v3 Name Constraints",
        "2.5.29.31" => "X509v3 CRL Distribution Points",
        "2.5.29.32" => "X509v3 Certificate Policies",
        "2.5.29.35" => "X509v3 Authority Key Identifier",
        "2.5.29.36" => "X509v3 Policy Constraints",
        "2.5.29.37" => "X509v3 Extended Key Usage",
        "2.5.29.54" => "X509v3 Inhibit Any Policy",
        "1.3.6.1.5.5.7.1.1" => "Authority Information Access",
        "1.3.6.1.5.5.7.1.11" => "Subject Information Access",
        "1.3.6.1.4.1.11129.2.4.2" => "CT Precertificate SCTs",
        "2.16.840.1.113730.1.1" => "Netscape Cert Type",
        "2.16.840.1.113730.1.13" => "Netscape Comment",
        _ => return None,
    })
}

fn extension_value(extension: &X509Extension) -> String {
    match extension.parsed_extension() {
        ParsedExtension::SubjectKeyIdentifier(id) => hex_upper(id.0, ":"),
        ParsedExtension::AuthorityKeyIdentifier(aki) => {
            let mut lines = Vec::new();
            if let Some(id) = &aki.key_identifier {
                lines.push(hex_upper(id.0, ":"));
            }
            if let Some(issuer) = &aki.authority_cert_issuer {
                lines.extend(issuer.iter().map(general_name));
            }
            if let Some(serial) = aki.authority_cert_serial {
                lines.push(format!("serial:{}", hex_upper(serial, ":")));
            }
            lines.join("\n")
        }
        ParsedExtension::BasicConstraints(constraints) => {
            let ca = if constraints.ca { "CA:TRUE" } else { "CA:FALSE" };
            match constraints.path_len_constraint {
                Some(length) => format!("{ca}, pathlen:{length}"),
                None => ca.to_owned(),
            }
        }
        ParsedExtension::KeyUsage(usage) => {
            let names = [
                (usage.digital_signature(), "Digital Signature"),
                (usage.non_repudiation(), "Non Repudiation"),
                (usage.key_encipherment(), "Key Encipherment"),
                (usage.data_encipherment(), "Data Encipherment"),
                (usage.key_agreement(), "Key Agreement"),
                (usage.key_cert_sign(), "Certificate Sign"),
                (usage.crl_sign(), "CRL Sign"),
                (usage.encipher_only(), "Encipher Only"),
                (usage.decipher_only(), "Decipher Only"),
            ];
            names
                .iter()
                .filter(|(set, _)| *set)
                .map(|(_, name)| *name)
                .collect::<Vec<_>>()
                .join(", ")
        }
        ParsedExtension::ExtendedKeyUsage(usage) => {
            let mut names: Vec<String> = [
                (usage.any, "Any Extended Key Usage"),
                (usage.server_auth, "TLS Web Server Authentication"),
                (usage.client_auth, "TLS Web Client Authentication"),
                (usage.code_signing, "Code Signing"),
                (usage.email_protection, "E-mail Protection"),
                (usage.time_stamping, "Time Stamping"),
                (usage.ocsp_signing, "OCSP Signing"),
            ]
            .iter()
            .filter(|(set, _)| *set)
            .map(|(_, name)| (*name).to_owned())
            .collect();
            names.extend(usage.other.iter().map(|oid| oid.to_id_string()));
            names.join(", ")
        }
        ParsedExtension::SubjectAlternativeName(names) => general_names(&names.general_names),
        ParsedExtension::IssuerAlternativeName(names) => general_names(&names.general_names),
        ParsedExtension::CRLDistributionPoints(points) => points
            .iter()
            .flat_map(|point| match &point.distribution_point {
                Some(DistributionPointName::FullName(names)) => std::iter::once("Full Name:".to_owned())
                    .chain(names.iter().map(|n| format!("  {}", general_name(n))))
                    .collect(),
                _ => Vec::new(),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        ParsedExtension::AuthorityInfoAccess(access) => access
            .accessdescs
            .iter()
            .map(|description| {
                let method = match description.access_method.to_id_string().as_str() {
                    "1.3.6.1.5.5.7.48.1" => "OCSP".to_owned(),
                    "1.3.6.1.5.5.7.48.2" => "CA Issuers".to_owned(),
                    other => other.to_owned(),
                };
                format!("{method} - {}", general_name(&description.access_location))
            })
            .collect::<Vec<_>>()
            .join("\n"),
        ParsedExtension::CertificatePolicies(policies) => policies
            .iter()
            .map(|policy| format!("Policy: {}", policy.policy_id.to_id_string()))
            .collect::<Vec<_>>()
            .join("\n"),
        ParsedExtension::NsCertComment(comment) => (*comment).to_owned(),
        _ => hex_upper(extension.value, ""),
    }
}

fn general_names(names: &[GeneralName]) -> String {
    names.iter().map(general_name).collect::<Vec<_>>().join(", ")
}

fn general_name(name: &GeneralName) -> String {
    match name {
        GeneralName::DNSName(dns) => format!("DNS:{dns}"),
        GeneralName::RFC822Name(email) => format!("email:{email}"),
        GeneralName::URI(uri) => format!("URI:{uri}"),
        GeneralName::IPAddress(bytes) => format!("IP Address:{}", ip_address(bytes)),
        GeneralName::DirectoryName(name) => format!("DirName:{}", distinguished_name(name)),
        GeneralName::RegisteredID(oid) => format!("Registered ID:{}", oid.to_id_string()),
        GeneralName::OtherName(oid, _) => format!("othername:{}", oid.to_id_string()),
        _ => "<unsupported>".to_owned(),
    }
}

fn ip_address(bytes: &[u8]) -> String {
    match bytes.len() {
        4 => std::net::Ipv4Addr::from(<[u8; 4]>::try_from(bytes).expect("4 bytes")).to_string(),
        16 => std::net::Ipv6Addr::from(<[u8; 16]>::try_from(bytes).expect("16 bytes")).to_string(),
        _ => hex_upper(bytes, ":"),
    }
}

/// Decode a certificate.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Raw certificate text or path to a certificate file to decode.
    #[arg(short, long)]
    input: String,
    /// Certificate password.
    #[arg(short, long = "pwd")]
    pwd: Option<String>,
    /// Path to the output file.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let path = Path::new(&args.input);
    let input = if args.input == "-" {
        cli::read_input_text("-")?
    } else if path.is_file() {
        raw_certificate_string(&std::fs::read(path)?)
    } else {
        args.input.clone()
    };
    let result = if input.trim().is_empty() {
        Err(DecodeError::Unreadable)
    } else {
        decode_certificate(&input, args.pwd.as_deref(), &Local)
    };
    match result {
        Ok(decoded) => {
            cli::write_output_text(&decoded, args.output_file.as_deref())?;
            Ok(0)
        }
        Err(error) => {
            eprintln!("{}", error.english_text());
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_data_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data/CertificateDecoder")
            .join(name)
    }

    fn input_from(name: &str) -> String {
        let path = test_data_path(name);
        if name.ends_with(".pfx") {
            raw_certificate_string(&std::fs::read(path).unwrap())
        } else {
            std::fs::read_to_string(path).unwrap()
        }
    }

    /// Replaces the dates, which depend on the time zone and culture, like the original tests do.
    fn clean_date_times(text: &str) -> String {
        let mut cleaned = Vec::new();
        let mut previous = "";
        for line in text.lines() {
            if previous == "[Not Before]" || previous == "[Not After]" {
                cleaned.push("  <date>");
            } else {
                cleaned.push(line);
            }
            previous = line;
        }
        cleaned.join("\n")
    }

    fn expected(name: &str) -> String {
        clean_date_times(&std::fs::read_to_string(test_data_path(name)).unwrap())
    }

    #[test]
    fn decodes_certificates() {
        for (input, password, expected_file) in [
            ("PemCertPublic.txt", None, "CertDecoded.txt"),
            ("PemCertWithPrivateKey.txt", None, "CertDecoded.txt"),
            ("PfxNoPassword.pfx", None, "CertDecoded.txt"),
            ("PfxWithPassword.pfx", Some("test1234"), "CertDecoded.txt"),
            (
                "PemCertPublicWithExtensions.txt",
                None,
                "CertWithExtensionsDecoded-Linux.txt",
            ),
            (
                "PemCertWithPrivateKeyWithExtensions.txt",
                None,
                "CertWithExtensionsDecoded-Linux.txt",
            ),
            (
                "PfxWithExtensionsNoPassword.pfx",
                None,
                "CertWithExtensionsDecoded-Linux.txt",
            ),
        ] {
            let decoded = decode_certificate(&input_from(input), password, &Local).unwrap();
            assert_eq!(clean_date_times(&decoded), expected(expected_file), "{input}");
        }
    }

    #[test]
    fn formats_dates_like_dotnet() {
        let decoded = decode_certificate(&input_from("PemCertPublic.txt"), None, &Utc).unwrap();
        assert_eq!(
            decoded,
            std::fs::read_to_string(test_data_path("CertDecoded.txt")).unwrap()
        );
    }

    #[test]
    fn decode_certificate_errors() {
        assert_eq!(
            decode_certificate(&input_from("PfxWithPassword.pfx"), Some("wrong password!"), &Local),
            Err(DecodeError::InvalidPassword)
        );
        assert_eq!(
            decode_certificate(&input_from("CertificateRequest.txt"), None, &Local),
            Err(DecodeError::UnsupportedFormat)
        );
        assert_eq!(
            decode_certificate("hello", None, &Local),
            Err(DecodeError::UnsupportedFormat)
        );
        assert_eq!(
            decode_certificate("aGVsbG8=", None, &Local),
            Err(DecodeError::Unreadable)
        );
    }

    #[test]
    fn gui_reads_certificate_from_file() {
        let bytes = std::fs::read(test_data_path("PfxWithPassword.pfx")).unwrap();
        let input = invoke(
            "readFile",
            serde_json::json!({"file": {"base64": STANDARD.encode(bytes)}}),
        )
        .unwrap()["input"]
            .as_str()
            .unwrap()
            .to_owned();
        let without_password = decode(&DecodeRequest {
            input: input.clone(),
            password: None,
        });
        assert_eq!(
            without_password,
            DecodeResponse {
                output: String::new(),
                error: Some(INVALID_PASSWORD_ERROR)
            }
        );
        let with_password = decode(&DecodeRequest {
            input,
            password: Some("test1234".into()),
        });
        assert_eq!(clean_date_times(&with_password.output), expected("CertDecoded.txt"));
        assert_eq!(with_password.error, None);
    }

    #[test]
    fn gui_reads_certificate_from_text() {
        let response = invoke("decode", serde_json::json!({"input": input_from("PemCertPublic.txt")})).unwrap();
        assert_eq!(
            clean_date_times(response["output"].as_str().unwrap()),
            expected("CertDecoded.txt")
        );
        assert_eq!(response["error"], Value::Null);
    }

    #[test]
    fn gui_invalid_certificate() {
        let response = decode(&DecodeRequest {
            input: "hello".into(),
            password: None,
        });
        assert_eq!(response.error, Some(UNSUPPORTED_FORMAT_ERROR));
        assert_eq!(response.output, "");
    }

    #[test]
    fn raw_string_keeps_pem_text() {
        let pem = std::fs::read(test_data_path("PemCertPublic.txt")).unwrap();
        assert_eq!(raw_certificate_string(&pem), String::from_utf8(pem).unwrap());
        assert_eq!(raw_certificate_string(&[1, 2, 3]), "AQID");
    }

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("devtoys-certificate-{}-{name}", std::process::id()))
    }

    #[test]
    fn cli_reads_certificate_from_file() {
        let pfx = test_data_path("PfxWithPassword.pfx").to_string_lossy().into_owned();
        let code = run(Args {
            input: pfx.clone(),
            pwd: None,
            output_file: None,
        })
        .unwrap();
        assert_eq!(code, -1);

        let output = temp_path("from-file.txt");
        let code = run(Args {
            input: pfx,
            pwd: Some("test1234".into()),
            output_file: Some(output.clone()),
        })
        .unwrap();
        assert_eq!(code, 0);
        assert_eq!(
            clean_date_times(&std::fs::read_to_string(&output).unwrap()),
            expected("CertDecoded.txt")
        );
        std::fs::remove_file(output).unwrap();
    }

    #[test]
    fn cli_reads_certificate_from_text() {
        let output = temp_path("from-text.txt");
        let code = run(Args {
            input: input_from("PemCertPublic.txt"),
            pwd: None,
            output_file: Some(output.clone()),
        })
        .unwrap();
        assert_eq!(code, 0);
        assert_eq!(
            clean_date_times(&std::fs::read_to_string(&output).unwrap()),
            expected("CertDecoded.txt")
        );
        std::fs::remove_file(output).unwrap();
    }

    #[test]
    fn cli_invalid_certificate() {
        let code = run(Args {
            input: "hello".into(),
            pwd: None,
            output_file: None,
        })
        .unwrap();
        assert_eq!(code, -1);
    }
}
