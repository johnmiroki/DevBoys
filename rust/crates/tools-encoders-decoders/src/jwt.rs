use std::fmt::Display;

use base64::Engine;
use base64::alphabet;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, STANDARD, URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Local, Months, TimeZone, Utc};
use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "JsonWebTokenEncoderDecoder",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0110}'),
        strings: "JsonWebTokenEncoderDecoder",
        accepted_data_types: &[devtoys_api::data_types::JSON_WEB_TOKEN],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "decode" => call(payload, |r: DecodeRequest| Ok(decode(&r, Utc::now(), &Local))),
        "encode" => call(payload, |r: EncodeRequest| Ok(encode(&r, Utc::now()))),
        "header" => call(payload, |r: HeaderRequest| {
            Ok(HeaderResponse {
                header: encoder_header(r.algorithm),
            })
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "UPPERCASE")]
pub enum JwtAlgorithm {
    #[default]
    #[value(name = "HS256")]
    Hs256,
    #[value(name = "HS384")]
    Hs384,
    #[value(name = "HS512")]
    Hs512,
    #[value(name = "RS256")]
    Rs256,
    #[value(name = "RS384")]
    Rs384,
    #[value(name = "RS512")]
    Rs512,
    #[value(name = "ES256")]
    Es256,
    #[value(name = "ES384")]
    Es384,
    #[value(name = "ES512")]
    Es512,
    #[value(name = "PS256")]
    Ps256,
    #[value(name = "PS384")]
    Ps384,
    #[value(name = "PS512")]
    Ps512,
}

impl JwtAlgorithm {
    pub const ALL: [JwtAlgorithm; 12] = [
        JwtAlgorithm::Hs256,
        JwtAlgorithm::Hs384,
        JwtAlgorithm::Hs512,
        JwtAlgorithm::Rs256,
        JwtAlgorithm::Rs384,
        JwtAlgorithm::Rs512,
        JwtAlgorithm::Es256,
        JwtAlgorithm::Es384,
        JwtAlgorithm::Es512,
        JwtAlgorithm::Ps256,
        JwtAlgorithm::Ps384,
        JwtAlgorithm::Ps512,
    ];

    pub fn name(self) -> &'static str {
        match self {
            JwtAlgorithm::Hs256 => "HS256",
            JwtAlgorithm::Hs384 => "HS384",
            JwtAlgorithm::Hs512 => "HS512",
            JwtAlgorithm::Rs256 => "RS256",
            JwtAlgorithm::Rs384 => "RS384",
            JwtAlgorithm::Rs512 => "RS512",
            JwtAlgorithm::Es256 => "ES256",
            JwtAlgorithm::Es384 => "ES384",
            JwtAlgorithm::Es512 => "ES512",
            JwtAlgorithm::Ps256 => "PS256",
            JwtAlgorithm::Ps384 => "PS384",
            JwtAlgorithm::Ps512 => "PS512",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }

    /// Whether the algorithm signs with a shared secret (HS*) rather than a key pair.
    pub fn is_symmetric(self) -> bool {
        matches!(self, JwtAlgorithm::Hs256 | JwtAlgorithm::Hs384 | JwtAlgorithm::Hs512)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Success,
    Warning,
    Error,
}

/// A message for the info bar: a resource key the UI translates, or text from the token library to show as is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Message {
    Key(&'static str),
    Text(String),
}

impl Message {
    /// The English text of the message, from the tool's resource strings.
    pub fn to_english(&self) -> String {
        match self {
            Message::Text(text) => text.clone(),
            Message::Key(key) => match *key {
                VALID_TOKEN => "Token Validated",
                TOKEN_NOT_VALIDATED => "Token not validated (no parameters selected)",
                INVALID_HEADER => "Unable to process the token header",
                INVALID_PAYLOAD => "Unable to process the token payload",
                INVALID_SIGNATURE => "Unable to process the token signature",
                INVALID_PRIVATE_KEY => "Private key is either null or empty",
                INVALID_PUBLIC_KEY => "Public key is either null or empty",
                INVALID_EXPIRATION => "Expiration Date is invalid",
                VALID_ISSUERS_EMPTY_ERROR => "Issuers are empty or invalid",
                VALID_AUDIENCES_EMPTY_ERROR => "Audiences are empty or invalid",
                UNKNOWN_ALGORITHM => "Unknown token algorithm",
                other => other,
            }
            .to_owned(),
        }
    }
}

pub const VALID_TOKEN: &str = "ValidToken";
pub const TOKEN_NOT_VALIDATED: &str = "TokenNotValidated";
pub const INVALID_HEADER: &str = "InvalidHeader";
pub const INVALID_PAYLOAD: &str = "InvalidPayload";
pub const INVALID_SIGNATURE: &str = "InvalidSignature";
pub const INVALID_PRIVATE_KEY: &str = "InvalidPrivateKey";
pub const INVALID_PUBLIC_KEY: &str = "InvalidPublicKey";
pub const INVALID_EXPIRATION: &str = "InvalidExpiration";
pub const VALID_ISSUERS_EMPTY_ERROR: &str = "ValidIssuersEmptyError";
pub const VALID_AUDIENCES_EMPTY_ERROR: &str = "ValidAudiencesEmptyError";
pub const UNKNOWN_ALGORITHM: &str = "AlgorithmInvalidEncodeTokenHasDefaultTimeTitle";

/// Claims whose meaning the resource file explains, under a key named after the claim.
const DESCRIBED_CLAIMS: &[&str] = &[
    "acr",
    "acrs",
    "aio",
    "alg",
    "amr",
    "appid",
    "appidacr",
    "aud",
    "azp",
    "azpacr",
    "exp",
    "groups",
    "groups:src1",
    "hasgroups",
    "iat",
    "idp",
    "iss",
    "jti",
    "kid",
    "name",
    "nbf",
    "oid",
    "preferred_username",
    "rh",
    "roles",
    "scp",
    "sub",
    "tid",
    "typ",
    "unique_name",
    "uti",
    "ver",
    "wids",
    "x5t",
    "xms_cc",
];

const DATE_CLAIMS: &[&str] = &["exp", "nbf", "iat", "auth_time", "updated_at"];

/// The clock skew .NET allows when it validates the token lifetime.
const CLOCK_SKEW_SECONDS: i64 = 300;
const DEFAULT_TOKEN_LIFETIME_MINUTES: i64 = 60;

/// Base64url as .NET `Base64UrlEncoder.Decode` reads it: padding optional, standard alphabet characters tolerated.
const LENIENT_BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

fn decode_base64_url(data: &str) -> Option<Vec<u8>> {
    let standard: String = data
        .chars()
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();
    LENIENT_BASE64.decode(standard).ok()
}

fn decode_base64(data: &str) -> Result<Vec<u8>, Message> {
    let compact: String = data.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    STANDARD.decode(compact).map_err(|_| {
        Message::Text(
            "The input is not a valid Base-64 string as it contains a non-base 64 character, more than two padding characters, or an illegal character among the padding characters.".into(),
        )
    })
}

/// Detects whether the text is a JSON web token, optionally preceded by `Authorization:` and `Bearer`.
pub fn is_valid(input: &str) -> bool {
    ParsedToken::parse(strip_authorization_prefix(input))
        .is_ok_and(|t| t.header_json.is_some() && t.payload_json.is_some())
}

fn strip_authorization_prefix(input: &str) -> &str {
    let mut token = input.trim();
    if let Some(rest) = token.strip_prefix("Authorization:") {
        token = rest.trim_start();
    }
    if let Some(rest) = token.strip_prefix("Bearer") {
        token = rest.trim_start();
    }
    token
}

struct ParsedToken<'a> {
    signing_input: &'a str,
    signature: &'a str,
    header_json: Option<json::JsonObject>,
    payload_json: Option<json::JsonObject>,
}

impl<'a> ParsedToken<'a> {
    fn parse(token: &'a str) -> Result<Self, Message> {
        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() != 3 {
            return Err(Message::Text(format!(
                "IDX14100: JWT is not well formed, there are {} dots (.). The token needs to be in JWS or JWE Compact Serialization Format.",
                parts.len() - 1
            )));
        }
        let read_object = |part: &str| decode_base64_url(part).and_then(|bytes| json::JsonObject::parse(&bytes));
        Ok(ParsedToken {
            signing_input: &token[..parts[0].len() + 1 + parts[1].len()],
            signature: parts[2],
            header_json: read_object(parts[0]),
            payload_json: read_object(parts[1]),
        })
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DecodeRequest {
    pub token: String,
    /// "Token validation settings" switch. When off, the token is only decoded.
    pub validate_signature: bool,
    pub validate_issuer_signing_key: bool,
    /// Whether `signature` is Base64 rather than plain text. Used by HS* tokens.
    pub signature_in_base64: bool,
    /// Shared secret of HS* tokens.
    pub signature: String,
    /// PEM public key of RS*, PS* and ES* tokens. A private key works too.
    pub public_key: String,
    pub validate_issuers: bool,
    /// Valid issuers, separated by commas.
    pub issuers: String,
    pub validate_audiences: bool,
    /// Valid audiences, separated by commas.
    pub audiences: String,
    pub validate_lifetime: bool,
    pub validate_actors: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextSpan {
    /// Offset in UTF-16 code units, as JavaScript strings count.
    pub start: usize,
    pub length: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Claim {
    pub key: String,
    pub value: String,
    /// For date claims holding a Unix time: the local date followed by the raw value.
    pub formatted_value: Option<String>,
    /// For date claims holding a Unix time: the time in seconds, for the UI to format in its own culture.
    pub timestamp: Option<i64>,
    /// Resource key of the claim description, when the original has one.
    pub description_key: Option<&'static str>,
    /// Where the claim name is in the formatted payload.
    pub span: Option<TextSpan>,
    /// Where the claim value is in the formatted payload.
    pub value_span: Option<TextSpan>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeResponse {
    /// Algorithm named in the token header, `null` when it is not one the tool supports.
    /// The UI shows the signature input for HS* and the public key input otherwise.
    pub algorithm: Option<JwtAlgorithm>,
    /// `null` when the token is empty: the outputs are cleared and the info bar closed.
    pub severity: Option<Severity>,
    pub message: Option<Message>,
    /// Formatted header and payload; `null` on error.
    pub header: Option<String>,
    pub payload: Option<String>,
    pub claims: Vec<Claim>,
}

impl DecodeResponse {
    fn error(algorithm: Option<JwtAlgorithm>, message: Message) -> Self {
        DecodeResponse {
            algorithm,
            severity: Some(Severity::Error),
            message: Some(message),
            header: None,
            payload: None,
            claims: Vec::new(),
        }
    }
}

pub fn decode<Tz>(request: &DecodeRequest, now: DateTime<Utc>, tz: &Tz) -> DecodeResponse
where
    Tz: TimeZone,
    Tz::Offset: Display,
{
    let token = strip_authorization_prefix(&request.token);
    if token.is_empty() {
        return DecodeResponse {
            algorithm: None,
            severity: None,
            message: None,
            header: None,
            payload: None,
            claims: Vec::new(),
        };
    }
    let parsed = match ParsedToken::parse(token) {
        Ok(parsed) => parsed,
        Err(message) => return DecodeResponse::error(None, message),
    };
    let Some(header) = &parsed.header_json else {
        return DecodeResponse::error(None, Message::Key(INVALID_HEADER));
    };
    let algorithm = header
        .map
        .get("alg")
        .and_then(Value::as_str)
        .and_then(JwtAlgorithm::from_name);
    let Some(json::JsonObject {
        map: payload,
        text: payload_text,
    }) = &parsed.payload_json
    else {
        return DecodeResponse::error(algorithm, Message::Key(INVALID_PAYLOAD));
    };
    let header_text = header.text.clone();
    let payload_text = payload_text.clone();
    let claims = process_claims(&payload_text, payload, tz);

    let (severity, message) = if request.validate_signature {
        match validate(request, &parsed, algorithm, payload, now) {
            Ok(severity_and_message) => severity_and_message,
            Err(message) => return DecodeResponse::error(algorithm, message),
        }
    } else {
        (Severity::Success, Message::Key(VALID_TOKEN))
    };
    DecodeResponse {
        algorithm,
        severity: Some(severity),
        message: Some(message),
        header: Some(header_text),
        payload: Some(payload_text),
        claims,
    }
}

fn split_list(list: &str) -> Vec<&str> {
    list.split(',').map(str::trim).filter(|item| !item.is_empty()).collect()
}

/// Validates the token like `JsonWebTokenHandler.ValidateTokenAsync` with the options of the original tool,
/// in the same order: signature, lifetime, audience, issuer, actor.
fn validate(
    request: &DecodeRequest,
    token: &ParsedToken,
    algorithm: Option<JwtAlgorithm>,
    payload: &Map<String, Value>,
    now: DateTime<Utc>,
) -> Result<(Severity, Message), Message> {
    let issuers = split_list(&request.issuers);
    let audiences = split_list(&request.audiences);

    if request.validate_issuer_signing_key {
        let algorithm = algorithm.ok_or(Message::Key(UNKNOWN_ALGORITHM))?;
        let key = if algorithm.is_symmetric() {
            KeyMaterial::secret(&request.signature, request.signature_in_base64)?
        } else if request.public_key.trim().is_empty() {
            return Err(Message::Key(INVALID_PUBLIC_KEY));
        } else {
            KeyMaterial::Pem(request.public_key.trim())
        };
        let signature = decode_base64_url(token.signature).ok_or_else(|| {
            Message::Text("IDX10511: Signature validation failed. The signature is not valid Base64url.".into())
        })?;
        crypto::verify(algorithm, &key, token.signing_input.as_bytes(), &signature)?;
    }
    if request.validate_issuers && issuers.is_empty() {
        return Err(Message::Key(VALID_ISSUERS_EMPTY_ERROR));
    }
    if request.validate_audiences && audiences.is_empty() {
        return Err(Message::Key(VALID_AUDIENCES_EMPTY_ERROR));
    }
    if request.validate_lifetime {
        validate_lifetime(payload, now)?;
    }
    if request.validate_audiences {
        validate_audience(payload, &audiences)?;
    }
    if request.validate_issuers {
        validate_issuer(payload, &issuers)?;
    }
    if request.validate_actors {
        validate_actor(payload)?;
    }

    let nothing_validated = !request.validate_actors
        && !request.validate_lifetime
        && !request.validate_issuers
        && !request.validate_audiences
        && !request.validate_issuer_signing_key;
    Ok(if nothing_validated {
        (Severity::Warning, Message::Key(TOKEN_NOT_VALIDATED))
    } else {
        (Severity::Success, Message::Key(VALID_TOKEN))
    })
}

fn numeric_date(payload: &Map<String, Value>, claim: &str) -> Option<i64> {
    payload
        .get(claim)
        .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
}

fn utc_text(timestamp: i64) -> String {
    DateTime::<Utc>::from_timestamp(timestamp, 0)
        .map(|date| date.format("%-m/%-d/%Y %-I:%M:%S %p").to_string())
        .unwrap_or_default()
}

fn validate_lifetime(payload: &Map<String, Value>, now: DateTime<Utc>) -> Result<(), Message> {
    let Some(expires) = numeric_date(payload, "exp") else {
        return Err(Message::Text(
            "IDX10225: Lifetime validation failed. The token is missing an Expiration Time.".into(),
        ));
    };
    let now = now.timestamp();
    if let Some(not_before) = numeric_date(payload, "nbf") {
        if not_before > expires {
            return Err(Message::Text(format!(
                "IDX10224: Lifetime validation failed. The NotBefore (UTC): '{}' is after Expires (UTC): '{}'.",
                utc_text(not_before),
                utc_text(expires)
            )));
        }
        if not_before > now + CLOCK_SKEW_SECONDS {
            return Err(Message::Text(format!(
                "IDX10222: Lifetime validation failed. The token is not yet valid. ValidFrom (UTC): '{}', Current time (UTC): '{}'.",
                utc_text(not_before),
                utc_text(now)
            )));
        }
    }
    if expires < now - CLOCK_SKEW_SECONDS {
        return Err(Message::Text(format!(
            "IDX10223: Lifetime validation failed. The token is expired. ValidTo (UTC): '{}', Current time (UTC): '{}'.",
            utc_text(expires),
            utc_text(now)
        )));
    }
    Ok(())
}

fn validate_audience(payload: &Map<String, Value>, valid_audiences: &[&str]) -> Result<(), Message> {
    let token_audiences: Vec<&str> = match payload.get("aud") {
        Some(Value::String(audience)) => vec![audience.as_str()],
        Some(Value::Array(audiences)) => audiences.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if token_audiences.is_empty() {
        return Err(Message::Text(
            "IDX10206: Unable to validate audience. The 'audiences' parameter is empty.".into(),
        ));
    }
    let same = |a: &str, b: &str| a == b || a.trim_end_matches('/') == b.trim_end_matches('/');
    if token_audiences
        .iter()
        .any(|audience| valid_audiences.iter().any(|valid| same(audience, valid)))
    {
        return Ok(());
    }
    Err(Message::Text(format!(
        "IDX10214: Audience validation failed. Audiences: '{}'. Did not match: validationParameters.ValidAudience: 'null' or validationParameters.ValidAudiences: '{}'.",
        token_audiences.join(", "),
        valid_audiences.join(", ")
    )))
}

fn validate_issuer(payload: &Map<String, Value>, valid_issuers: &[&str]) -> Result<(), Message> {
    let issuer = payload.get("iss").and_then(Value::as_str).unwrap_or_default();
    if issuer.trim().is_empty() {
        return Err(Message::Text(
            "IDX10211: Unable to validate issuer. The 'issuer' parameter is null or whitespace".into(),
        ));
    }
    if valid_issuers.contains(&issuer) {
        return Ok(());
    }
    Err(Message::Text(format!(
        "IDX10205: Issuer validation failed. Issuer: '{issuer}'. Did not match: validationParameters.ValidIssuer: 'null' or validationParameters.ValidIssuers: '{}' or validationParameters.ConfigurationManager.CurrentConfiguration.Issuer: 'Null'.",
        valid_issuers.join(", ")
    )))
}

fn validate_actor(payload: &Map<String, Value>) -> Result<(), Message> {
    match payload.get("actort") {
        None => Ok(()),
        Some(Value::String(actor)) if is_valid(actor) => Ok(()),
        Some(_) => Err(Message::Text(
            "IDX14100: JWT is not well formed. The actor token ('actort' claim) cannot be read.".into(),
        )),
    }
}

fn process_claims<Tz>(payload_text: &str, payload: &Map<String, Value>, tz: &Tz) -> Vec<Claim>
where
    Tz: TimeZone,
    Tz::Offset: Display,
{
    let mut claims = Vec::new();
    for (key, value) in payload {
        let key_start = payload_text.find(&format!("\"{key}\":")).map(|index| index + 1);
        let values: Vec<String> = match value {
            Value::Array(items) => items.iter().map(claim_value).collect(),
            value => vec![claim_value(value)],
        };
        for value in values {
            let timestamp = DATE_CLAIMS
                .contains(&key.as_str())
                .then(|| value.parse::<i64>().ok())
                .flatten();
            let formatted_value = timestamp.and_then(|seconds| {
                DateTime::<Utc>::from_timestamp(seconds, 0).map(|date| {
                    let local = date.with_timezone(tz);
                    format!(
                        "{} {} ({value})",
                        local.format("%-m/%-d/%Y %-I:%M:%S %p"),
                        local.format("%:z")
                    )
                })
            });
            let value_span = key_start.and_then(|start| {
                let after_key = &payload_text[start..];
                after_key.find(value.as_str()).map(|offset| TextSpan {
                    start: utf16_len(&payload_text[..start + offset]),
                    length: utf16_len(&value),
                })
            });
            claims.push(Claim {
                key: key.clone(),
                formatted_value,
                timestamp,
                description_key: DESCRIBED_CLAIMS.iter().find(|c| **c == key).copied(),
                span: key_start.map(|start| TextSpan {
                    start: utf16_len(&payload_text[..start]),
                    length: utf16_len(key),
                }),
                value_span,
                value,
            });
        }
    }
    claims
}

/// The claim value as .NET `JsonWebToken.Claims` gives it: strings unquoted, other values as compact JSON.
fn claim_value(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

#[derive(Debug, Default, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpirationOffset {
    pub years: Option<i32>,
    pub months: Option<i32>,
    pub days: Option<i32>,
    pub hours: Option<i32>,
    pub minutes: Option<i32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EncodeRequest {
    /// JSON object of the claims.
    pub payload: String,
    pub algorithm: JwtAlgorithm,
    /// Shared secret of HS* algorithms.
    pub signature: String,
    pub signature_in_base64: bool,
    /// PEM private key of RS*, PS* and ES* algorithms.
    pub private_key: String,
    pub has_issuer: bool,
    /// Issuers separated by commas, written as one `iss` value.
    pub issuers: String,
    pub has_audience: bool,
    /// Audiences separated by commas, written as one `aud` value.
    pub audiences: String,
    pub has_expiration: bool,
    /// Time from now until the token expires. All five parts are required when `hasExpiration` is set.
    pub expiration: ExpirationOffset,
    /// Sets `exp` to one hour from now and adds `iat` and `nbf` when the payload has none.
    pub has_default_time: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodeResponse {
    /// The header the token gets, formatted for display.
    pub header: String,
    /// The token, or `null` when there is none: on error, or when the payload is empty.
    pub token: Option<String>,
    /// `Some(Error)` with a message on failure, `None` otherwise.
    pub severity: Option<Severity>,
    pub message: Option<Message>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeaderRequest {
    pub algorithm: JwtAlgorithm,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HeaderResponse {
    pub header: String,
}

pub fn encoder_header(algorithm: JwtAlgorithm) -> String {
    format!("{{\n  \"alg\": \"{}\",\n  \"typ\": \"JWT\"\n}}", algorithm.name())
}

pub fn encode(request: &EncodeRequest, now: DateTime<Utc>) -> EncodeResponse {
    let header = encoder_header(request.algorithm);
    if request.payload.trim().is_empty() {
        return EncodeResponse {
            header,
            token: None,
            severity: None,
            message: None,
        };
    }
    match generate_token(request, now) {
        Ok(token) => EncodeResponse {
            header,
            token: Some(token),
            severity: None,
            message: None,
        },
        Err(message) => EncodeResponse {
            header,
            token: None,
            severity: Some(Severity::Error),
            message: Some(message),
        },
    }
}

/// Creates a signed token like `JsonWebTokenHandler.CreateToken`: header `{"alg","typ"}`, then a payload starting
/// with the `aud`, `iss` and `exp` set by the options, followed by the payload claims in their order.
pub fn generate_token(request: &EncodeRequest, now: DateTime<Utc>) -> Result<String, Message> {
    let claims: Map<String, Value> = serde_json::from_str(request.payload.trim_start_matches('\u{FEFF}'))
        .map_err(|e| Message::Text(e.to_string()))?;
    let algorithm = request.algorithm;
    let key = if algorithm.is_symmetric() {
        KeyMaterial::secret(&request.signature, request.signature_in_base64)?
    } else if request.private_key.trim().is_empty() {
        return Err(Message::Key(INVALID_PRIVATE_KEY));
    } else {
        KeyMaterial::Pem(request.private_key.trim())
    };

    let issuer = if request.has_issuer {
        let issuer = split_list(&request.issuers).join(",");
        if issuer.is_empty() {
            return Err(Message::Key(VALID_ISSUERS_EMPTY_ERROR));
        }
        Some(issuer)
    } else {
        None
    };
    let audience = if request.has_audience {
        let audience = split_list(&request.audiences).join(",");
        if audience.is_empty() {
            return Err(Message::Key(VALID_AUDIENCES_EMPTY_ERROR));
        }
        Some(audience)
    } else {
        None
    };
    let mut expires = if request.has_expiration {
        Some(expiration_date(&request.expiration, now)?)
    } else {
        None
    };
    if request.has_default_time {
        expires = Some(now + Duration::hours(1));
    }

    let mut payload = Map::new();
    if let Some(audience) = audience {
        payload.insert("aud".into(), Value::String(audience));
    }
    if let Some(issuer) = issuer {
        payload.insert("iss".into(), Value::String(issuer));
    }
    if let Some(expires) = expires {
        payload.insert("exp".into(), Value::from(expires.timestamp()));
    }
    for (key, value) in claims {
        payload.entry(key).or_insert(value);
    }
    if request.has_default_time {
        let defaults = [
            ("exp", now.timestamp() + DEFAULT_TOKEN_LIFETIME_MINUTES * 60),
            ("iat", now.timestamp()),
            ("nbf", now.timestamp()),
        ];
        for (claim, value) in defaults {
            payload.entry(claim).or_insert(Value::from(value));
        }
    }

    let header = format!("{{\"alg\":\"{}\",\"typ\":\"JWT\"}}", algorithm.name());
    let payload = serde_json::to_string(&payload).expect("a JSON map serializes");
    let signing_input = format!("{}.{}", URL_SAFE_NO_PAD.encode(header), URL_SAFE_NO_PAD.encode(payload));
    let signature = crypto::sign(algorithm, &key, signing_input.as_bytes())?;
    Ok(format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

/// Signs a token whose header starts with `alg` set to the algorithm and `typ` (default `JWT`), followed by the other
/// fields of `header` (a JSON object), and whose payload is the `payload` JSON object as given. The algorithm is `algorithm`,
/// else the header's `alg`, else HS256.
pub fn sign_token(
    header: Option<&str>,
    payload: &str,
    algorithm: Option<JwtAlgorithm>,
    secret: &str,
    secret_in_base64: bool,
    private_key: &str,
) -> Result<String, Message> {
    let mut header: Map<String, Value> = match header {
        Some(text) => serde_json::from_str(text).map_err(|_| Message::Key(INVALID_HEADER))?,
        None => Map::new(),
    };
    let payload: Map<String, Value> =
        serde_json::from_str(payload.trim_start_matches('\u{FEFF}')).map_err(|e| Message::Text(e.to_string()))?;
    let algorithm = match (algorithm, header.get("alg")) {
        (Some(algorithm), _) => algorithm,
        (None, Some(alg)) => alg
            .as_str()
            .and_then(JwtAlgorithm::from_name)
            .ok_or(Message::Key(UNKNOWN_ALGORITHM))?,
        (None, None) => JwtAlgorithm::Hs256,
    };
    let key = if algorithm.is_symmetric() {
        KeyMaterial::secret(secret, secret_in_base64)?
    } else if private_key.trim().is_empty() {
        return Err(Message::Key(INVALID_PRIVATE_KEY));
    } else {
        KeyMaterial::Pem(private_key.trim())
    };
    let mut full_header = Map::new();
    full_header.insert("alg".into(), Value::String(algorithm.name().into()));
    full_header.insert(
        "typ".into(),
        header.remove("typ").unwrap_or_else(|| Value::String("JWT".into())),
    );
    header.remove("alg");
    full_header.extend(header);
    let encode_json =
        |map: &Map<String, Value>| URL_SAFE_NO_PAD.encode(serde_json::to_string(map).expect("a JSON map serializes"));
    let signing_input = format!("{}.{}", encode_json(&full_header), encode_json(&payload));
    let signature = crypto::sign(algorithm, &key, signing_input.as_bytes())?;
    Ok(format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

/// `now` plus the offset, added in the same order as the original: years, months, days, hours, minutes.
fn expiration_date(offset: &ExpirationOffset, now: DateTime<Utc>) -> Result<DateTime<Utc>, Message> {
    let (Some(years), Some(months), Some(days), Some(hours), Some(minutes)) =
        (offset.years, offset.months, offset.days, offset.hours, offset.minutes)
    else {
        return Err(Message::Key(INVALID_EXPIRATION));
    };
    let unrepresentable =
        || Message::Text("The added or subtracted value results in an un-representable DateTime.".into());
    let add_months = |date: DateTime<Utc>, months: i64| {
        let magnitude = Months::new(u32::try_from(months.unsigned_abs()).ok()?);
        if months >= 0 {
            date.checked_add_months(magnitude)
        } else {
            date.checked_sub_months(magnitude)
        }
    };
    let date = add_months(now, i64::from(years) * 12).ok_or_else(unrepresentable)?;
    let date = add_months(date, i64::from(months)).ok_or_else(unrepresentable)?;
    [
        Duration::days(i64::from(days)),
        Duration::hours(i64::from(hours)),
        Duration::minutes(i64::from(minutes)),
    ]
    .into_iter()
    .try_fold(date, |date, duration| date.checked_add_signed(duration))
    .filter(|date| date.timestamp() < 253_402_300_800)
    .ok_or_else(unrepresentable)
}

enum KeyMaterial<'a> {
    Secret(Vec<u8>),
    Pem(&'a str),
}

impl KeyMaterial<'_> {
    fn secret(signature: &str, in_base64: bool) -> Result<Self, Message> {
        if signature.trim().is_empty() {
            return Err(Message::Key(INVALID_SIGNATURE));
        }
        let bytes = if in_base64 {
            decode_base64(signature)?
        } else {
            signature.as_bytes().to_vec()
        };
        Ok(KeyMaterial::Secret(bytes))
    }
}

/// JSON objects read like the original's Newtonsoft-based `JsonHelper.FormatAsync`: numbers keep their text, so big
/// integers stay exact, and a repeated property keeps its first value.
mod json {
    use std::fmt::Write as _;

    use serde::Deserialize;
    use serde::de::{Deserializer, MapAccess, Visitor};
    use serde_json::value::RawValue;
    use serde_json::{Map, Value};

    enum Json {
        Literal(String),
        String(String),
        Array(Vec<Json>),
        Object(Vec<(String, Json)>),
    }

    pub struct JsonObject {
        /// The object for reading claims; numbers beyond what `Value` holds lose precision here only.
        pub map: Map<String, Value>,
        /// The object indented by two spaces.
        pub text: String,
    }

    impl JsonObject {
        pub fn parse(bytes: &[u8]) -> Option<Self> {
            let text = std::str::from_utf8(bytes).ok()?;
            let Json::Object(members) = Json::parse(text)? else {
                return None;
            };
            let map = members
                .iter()
                .map(|(key, value)| (key.clone(), value.to_value()))
                .collect();
            let mut text = String::new();
            Json::Object(members).write_pretty(0, &mut text);
            Some(JsonObject { map, text })
        }
    }

    struct FirstMembers(Vec<(String, Box<RawValue>)>);

    impl<'de> Deserialize<'de> for FirstMembers {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct MembersVisitor;

            impl<'de> Visitor<'de> for MembersVisitor {
                type Value = FirstMembers;

                fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                    formatter.write_str("a JSON object")
                }

                fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<FirstMembers, A::Error> {
                    let mut members: Vec<(String, Box<RawValue>)> = Vec::new();
                    while let Some((key, value)) = map.next_entry::<String, Box<RawValue>>()? {
                        if !members.iter().any(|(existing, _)| *existing == key) {
                            members.push((key, value));
                        }
                    }
                    Ok(FirstMembers(members))
                }
            }

            deserializer.deserialize_map(MembersVisitor)
        }
    }

    impl Json {
        fn parse(text: &str) -> Option<Self> {
            let raw: Box<RawValue> = serde_json::from_str(text).ok()?;
            Self::from_raw(&raw)
        }

        fn from_raw(raw: &RawValue) -> Option<Self> {
            let text = raw.get();
            Some(match text.as_bytes().first()? {
                b'{' => Json::Object(
                    serde_json::from_str::<FirstMembers>(text)
                        .ok()?
                        .0
                        .into_iter()
                        .map(|(key, value)| Some((key, Self::from_raw(&value)?)))
                        .collect::<Option<_>>()?,
                ),
                b'[' => Json::Array(
                    serde_json::from_str::<Vec<Box<RawValue>>>(text)
                        .ok()?
                        .iter()
                        .map(|value| Self::from_raw(value))
                        .collect::<Option<_>>()?,
                ),
                b'"' => Json::String(serde_json::from_str(text).ok()?),
                _ => Json::Literal(Self::number_text(text)?),
            })
        }

        /// Integers keep their digits as Newtonsoft keeps them as `BigInteger`; other numbers are read as doubles.
        fn number_text(text: &str) -> Option<String> {
            let value: Value = serde_json::from_str(text).ok()?;
            if !value.is_number() || text.contains(['.', 'e', 'E']) {
                return Some(value.to_string());
            }
            let digits = text.trim_start_matches('-');
            Some(if digits.bytes().all(|b| b == b'0') {
                "0".to_owned()
            } else {
                text.to_owned()
            })
        }

        fn to_value(&self) -> Value {
            match self {
                Json::Literal(text) => serde_json::from_str(text).unwrap_or(Value::Null),
                Json::String(text) => Value::String(text.clone()),
                Json::Array(items) => Value::Array(items.iter().map(Json::to_value).collect()),
                Json::Object(members) => Value::Object(
                    members
                        .iter()
                        .map(|(key, value)| (key.clone(), value.to_value()))
                        .collect(),
                ),
            }
        }

        fn write_pretty(&self, indent: usize, out: &mut String) {
            let quote = |text: &str| serde_json::to_string(text).expect("a string serializes");
            match self {
                Json::Literal(text) => out.push_str(text),
                Json::String(text) => out.push_str(&quote(text)),
                Json::Array(items) if items.is_empty() => out.push_str("[]"),
                Json::Object(members) if members.is_empty() => out.push_str("{}"),
                Json::Array(items) => {
                    out.push('[');
                    for (index, item) in items.iter().enumerate() {
                        out.push_str(if index == 0 { "\n" } else { ",\n" });
                        let _ = write!(out, "{:width$}", "", width = indent + 2);
                        item.write_pretty(indent + 2, out);
                    }
                    let _ = write!(out, "\n{:indent$}]", "");
                }
                Json::Object(members) => {
                    out.push('{');
                    for (index, (key, value)) in members.iter().enumerate() {
                        out.push_str(if index == 0 { "\n" } else { ",\n" });
                        let _ = write!(out, "{:width$}{}: ", "", quote(key), width = indent + 2);
                        value.write_pretty(indent + 2, out);
                    }
                    let _ = write!(out, "\n{:indent$}}}", "");
                }
            }
        }
    }
}

mod crypto {
    use hmac::{Hmac, KeyInit, Mac};
    use rsa::pkcs1::{DecodeRsaPrivateKey, DecodeRsaPublicKey};
    use rsa::pkcs8::{DecodePrivateKey, DecodePublicKey};
    use rsa::signature::{SignatureEncoding, Signer, Verifier};
    use rsa::{PrivateKey, PublicKey};
    use sha2::{Sha256, Sha384, Sha512};

    use super::{JwtAlgorithm, KeyMaterial, Message};

    const NO_SUPPORTED_KEY: &str = "No supported key formats were found. Check that the input represents the contents of a PEM-encoded key file, not the path to such a file.";

    macro_rules! ecdsa_signing_key {
        ($curve:ident, $pem:expr) => {{
            use $curve::pkcs8::DecodePrivateKey as _;
            let mut found = Err(Message::Text(NO_SUPPORTED_KEY.into()));
            for (label, der) in pem_blocks($pem) {
                found = match label.as_str() {
                    "EC PRIVATE KEY" => $curve::SecretKey::from_sec1_der(&der)
                        .map($curve::ecdsa::SigningKey::from)
                        .map_err(text),
                    "PRIVATE KEY" => $curve::ecdsa::SigningKey::from_pkcs8_der(&der).map_err(text),
                    "PUBLIC KEY" => Err(Message::Text(
                        "The key is a public key: signing needs a private key.".into(),
                    )),
                    _ => continue,
                };
                break;
            }
            found
        }};
    }

    macro_rules! ecdsa_sign {
        ($curve:ident, $pem:expr, $message:expr) => {{
            let key = ecdsa_signing_key!($curve, $pem)?;
            let signature: $curve::ecdsa::Signature = key.try_sign($message).map_err(text)?;
            Ok(signature.to_bytes().to_vec())
        }};
    }

    macro_rules! ecdsa_verify {
        ($curve:ident, $pem:expr, $message:expr, $signature:expr) => {{
            use $curve::pkcs8::DecodePublicKey as _;
            let mut key = Err(Message::Text(NO_SUPPORTED_KEY.into()));
            for (label, der) in pem_blocks($pem) {
                key = match label.as_str() {
                    "PUBLIC KEY" => $curve::ecdsa::VerifyingKey::from_public_key_der(&der).map_err(text),
                    "EC PRIVATE KEY" | "PRIVATE KEY" => {
                        ecdsa_signing_key!($curve, $pem).map(|k: $curve::ecdsa::SigningKey| *k.verifying_key())
                    }
                    _ => continue,
                };
                break;
            }
            let key = key?;
            let signature = $curve::ecdsa::Signature::from_slice($signature).map_err(|_| signature_failed())?;
            key.verify($message, &signature).map_err(|_| signature_failed())
        }};
    }

    fn text(error: impl std::fmt::Display) -> Message {
        Message::Text(error.to_string())
    }

    fn signature_failed() -> Message {
        Message::Text(
            "IDX10511: Signature validation failed. The signature does not match the token content and key.".into(),
        )
    }

    pub(super) fn sign(algorithm: JwtAlgorithm, key: &KeyMaterial, message: &[u8]) -> Result<Vec<u8>, Message> {
        match (algorithm, key) {
            (_, KeyMaterial::Secret(secret)) => hmac_sign(algorithm, secret, message),
            (JwtAlgorithm::Rs256 | JwtAlgorithm::Rs384 | JwtAlgorithm::Rs512, KeyMaterial::Pem(pem)) => {
                let key = rsa_private_key(pem)?;
                match algorithm {
                    JwtAlgorithm::Rs256 => rsa_sign(rsa::pkcs1v15::SigningKey::<Sha256>::new(key), message),
                    JwtAlgorithm::Rs384 => rsa_sign(rsa::pkcs1v15::SigningKey::<Sha384>::new(key), message),
                    _ => rsa_sign(rsa::pkcs1v15::SigningKey::<Sha512>::new(key), message),
                }
            }
            (JwtAlgorithm::Ps256 | JwtAlgorithm::Ps384 | JwtAlgorithm::Ps512, KeyMaterial::Pem(pem)) => {
                let key = rsa_private_key(pem)?;
                match algorithm {
                    JwtAlgorithm::Ps256 => rsa_sign(rsa::pss::SigningKey::<Sha256>::new(key), message),
                    JwtAlgorithm::Ps384 => rsa_sign(rsa::pss::SigningKey::<Sha384>::new(key), message),
                    _ => rsa_sign(rsa::pss::SigningKey::<Sha512>::new(key), message),
                }
            }
            (JwtAlgorithm::Es256, KeyMaterial::Pem(pem)) => ecdsa_sign!(p256, pem, message),
            (JwtAlgorithm::Es384, KeyMaterial::Pem(pem)) => ecdsa_sign!(p384, pem, message),
            (JwtAlgorithm::Es512, KeyMaterial::Pem(pem)) => ecdsa_sign!(p521, pem, message),
            (_, KeyMaterial::Pem(_)) => unreachable!("HS algorithms use a secret"),
        }
    }

    pub(super) fn verify(
        algorithm: JwtAlgorithm,
        key: &KeyMaterial,
        message: &[u8],
        signature: &[u8],
    ) -> Result<(), Message> {
        match (algorithm, key) {
            (_, KeyMaterial::Secret(secret)) => {
                let expected = hmac_sign(algorithm, secret, message)?;
                if expected.len() == signature.len()
                    && expected.iter().zip(signature).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
                {
                    Ok(())
                } else {
                    Err(signature_failed())
                }
            }
            (JwtAlgorithm::Rs256 | JwtAlgorithm::Rs384 | JwtAlgorithm::Rs512, KeyMaterial::Pem(pem)) => {
                let key = rsa_public_key(pem)?;
                match algorithm {
                    JwtAlgorithm::Rs256 => {
                        rsa_verify(rsa::pkcs1v15::VerifyingKey::<Sha256>::new(key), message, signature)
                    }
                    JwtAlgorithm::Rs384 => {
                        rsa_verify(rsa::pkcs1v15::VerifyingKey::<Sha384>::new(key), message, signature)
                    }
                    _ => rsa_verify(rsa::pkcs1v15::VerifyingKey::<Sha512>::new(key), message, signature),
                }
            }
            (JwtAlgorithm::Ps256 | JwtAlgorithm::Ps384 | JwtAlgorithm::Ps512, KeyMaterial::Pem(pem)) => {
                let key = rsa_public_key(pem)?;
                match algorithm {
                    JwtAlgorithm::Ps256 => rsa_verify(
                        rsa::pss::VerifyingKey::<Sha256>::new_with_auto_salt_len(key),
                        message,
                        signature,
                    ),
                    JwtAlgorithm::Ps384 => rsa_verify(
                        rsa::pss::VerifyingKey::<Sha384>::new_with_auto_salt_len(key),
                        message,
                        signature,
                    ),
                    _ => rsa_verify(
                        rsa::pss::VerifyingKey::<Sha512>::new_with_auto_salt_len(key),
                        message,
                        signature,
                    ),
                }
            }
            (JwtAlgorithm::Es256, KeyMaterial::Pem(pem)) => ecdsa_verify!(p256, pem, message, signature),
            (JwtAlgorithm::Es384, KeyMaterial::Pem(pem)) => ecdsa_verify!(p384, pem, message, signature),
            (JwtAlgorithm::Es512, KeyMaterial::Pem(pem)) => ecdsa_verify!(p521, pem, message, signature),
            (_, KeyMaterial::Pem(_)) => unreachable!("HS algorithms use a secret"),
        }
    }

    /// HMAC with the key size rule of Microsoft.IdentityModel 7: a key longer than the hash block is hashed first,
    /// and the key used must be at least as long as the hash.
    fn hmac_sign(algorithm: JwtAlgorithm, secret: &[u8], message: &[u8]) -> Result<Vec<u8>, Message> {
        let (block_size, hash_size) = match algorithm {
            JwtAlgorithm::Hs256 => (64, 32),
            JwtAlgorithm::Hs384 => (128, 48),
            _ => (128, 64),
        };
        let key_bits = if secret.len() > block_size {
            hash_size
        } else {
            secret.len()
        } * 8;
        if key_bits < hash_size * 8 {
            return Err(Message::Text(format!(
                "IDX10720: Unable to create KeyedHashAlgorithm for algorithm '{}', the key size must be greater than: '{}' bits, key has '{key_bits}' bits.",
                algorithm.name(),
                hash_size * 8
            )));
        }
        macro_rules! mac {
            ($hash:ty) => {{
                let mut mac = <Hmac<$hash> as KeyInit>::new_from_slice(secret).map_err(text)?;
                mac.update(message);
                mac.finalize().into_bytes().to_vec()
            }};
        }
        Ok(match algorithm {
            JwtAlgorithm::Hs256 => mac!(Sha256),
            JwtAlgorithm::Hs384 => mac!(Sha384),
            _ => mac!(Sha512),
        })
    }

    fn rsa_sign<S, Sig>(key: S, message: &[u8]) -> Result<Vec<u8>, Message>
    where
        S: Signer<Sig>,
        Sig: SignatureEncoding,
    {
        key.try_sign(message).map(|s| s.to_vec()).map_err(text)
    }

    fn rsa_verify<V, Sig>(key: V, message: &[u8], signature: &[u8]) -> Result<(), Message>
    where
        V: Verifier<Sig>,
        Sig: SignatureEncoding,
    {
        let signature = Sig::try_from(signature).map_err(|_| signature_failed())?;
        key.verify(message, &signature).map_err(|_| signature_failed())
    }

    /// PEM blocks of the text as (label, DER bytes), like the input of .NET `ImportFromPem`.
    pub(super) fn pem_blocks(text: &str) -> Vec<(String, Vec<u8>)> {
        let mut blocks = Vec::new();
        let mut rest = text;
        while let Some(begin) = rest.find("-----BEGIN ") {
            let after_begin = &rest[begin + "-----BEGIN ".len()..];
            let Some(label_end) = after_begin.find("-----") else {
                break;
            };
            let label = &after_begin[..label_end];
            let body = &after_begin[label_end + "-----".len()..];
            let end_marker = format!("-----END {label}-----");
            let Some(end) = body.find(&end_marker) else {
                break;
            };
            if let Ok(der) = super::decode_base64(&body[..end]) {
                blocks.push((label.to_owned(), der));
            }
            rest = &body[end + end_marker.len()..];
        }
        blocks
    }

    fn rsa_private_key(pem: &str) -> Result<PrivateKey, Message> {
        for (label, der) in pem_blocks(pem) {
            match label.as_str() {
                "RSA PRIVATE KEY" => return PrivateKey::from_pkcs1_der(&der).map_err(text),
                "PRIVATE KEY" => return PrivateKey::from_pkcs8_der(&der).map_err(text),
                "PUBLIC KEY" | "RSA PUBLIC KEY" => {
                    return Err(Message::Text(
                        "The key is a public key: signing needs a private key.".into(),
                    ));
                }
                _ => {}
            }
        }
        Err(Message::Text(NO_SUPPORTED_KEY.into()))
    }

    fn rsa_public_key(pem: &str) -> Result<PublicKey, Message> {
        for (label, der) in pem_blocks(pem) {
            match label.as_str() {
                "PUBLIC KEY" => return PublicKey::from_public_key_der(&der).map_err(text),
                "RSA PUBLIC KEY" => return PublicKey::from_pkcs1_der(&der).map_err(text),
                "RSA PRIVATE KEY" | "PRIVATE KEY" => return rsa_private_key(pem).map(|key| key.to_public_key()),
                _ => {}
            }
        }
        Err(Message::Text(NO_SUPPORTED_KEY.into()))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    const TOOL_DATA: &str = "tests/data/JsonWebTokenEncoderDecoder";

    fn read(path: &str) -> String {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(TOOL_DATA).join(path)).unwrap();
        text.trim_start_matches('\u{FEFF}').to_owned()
    }

    fn prefix(algorithm: JwtAlgorithm) -> &'static str {
        &algorithm.name()[..2]
    }

    fn algorithm_file(algorithm: JwtAlgorithm, file: &str) -> String {
        read(&format!("{}/_{}/{file}", prefix(algorithm), &algorithm.name()[2..]))
    }

    fn shared_file(algorithm: JwtAlgorithm, file: &str) -> String {
        read(&format!("{}/{file}", prefix(algorithm)))
    }

    fn token(algorithm: JwtAlgorithm) -> String {
        algorithm_file(algorithm, "Token.txt")
    }

    fn header(algorithm: JwtAlgorithm) -> String {
        algorithm_file(algorithm, "Header.json")
    }

    fn signing_key(algorithm: JwtAlgorithm, file: &str) -> String {
        if prefix(algorithm) == "ES" {
            algorithm_file(algorithm, file)
        } else {
            shared_file(algorithm, file)
        }
    }

    const ASYMMETRIC: [JwtAlgorithm; 9] = [
        JwtAlgorithm::Rs256,
        JwtAlgorithm::Rs384,
        JwtAlgorithm::Rs512,
        JwtAlgorithm::Es256,
        JwtAlgorithm::Es384,
        JwtAlgorithm::Es512,
        JwtAlgorithm::Ps256,
        JwtAlgorithm::Ps384,
        JwtAlgorithm::Ps512,
    ];

    const HMAC: [JwtAlgorithm; 3] = [JwtAlgorithm::Hs256, JwtAlgorithm::Hs384, JwtAlgorithm::Hs512];

    fn now() -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(1_700_000_000, 0).unwrap()
    }

    fn run_decode(request: &DecodeRequest) -> DecodeResponse {
        decode(request, now(), &Utc)
    }

    const VALID: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
    const TWO_PARTS: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ";

    #[test]
    fn detects_tokens() {
        let cases = [
            (String::new(), false),
            (" ".into(), false),
            (VALID.into(), true),
            (TWO_PARTS.into(), false),
            (format!("Bearer {VALID}"), true),
            (format!("Bearer {TWO_PARTS}"), false),
            (format!("Authorization: Bearer {VALID}"), true),
            (format!("Authorization: Bearer {TWO_PARTS}"), false),
        ];
        for (input, expected) in cases {
            assert_eq!(is_valid(&input), expected, "{input:?}");
        }
    }

    #[test]
    fn decode_invalid_token_returns_error() {
        let response = run_decode(&DecodeRequest {
            token: "eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ".into(),
            ..Default::default()
        });
        assert_eq!(response.severity, Some(Severity::Error));
    }

    #[test]
    fn decode_with_missing_public_key_returns_error() {
        let response = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Rs256),
            validate_signature: true,
            validate_issuer_signing_key: true,
            ..Default::default()
        });
        assert_eq!(response.severity, Some(Severity::Error));
        assert_eq!(response.message, Some(Message::Key(INVALID_PUBLIC_KEY)));
    }

    #[test]
    fn decode_with_missing_signature_returns_error() {
        let response = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Hs256),
            validate_signature: true,
            validate_issuer_signing_key: true,
            ..Default::default()
        });
        assert_eq!(response.severity, Some(Severity::Error));
        assert_eq!(response.message, Some(Message::Key(INVALID_SIGNATURE)));
    }

    #[test]
    fn decode_with_empty_issuers_returns_error() {
        let response = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Hs256),
            signature: shared_file(JwtAlgorithm::Hs256, "Signature.txt"),
            validate_signature: true,
            validate_issuers: true,
            ..Default::default()
        });
        assert_eq!(response.severity, Some(Severity::Error));
        assert_eq!(response.message, Some(Message::Key(VALID_ISSUERS_EMPTY_ERROR)));
    }

    #[test]
    fn decode_with_empty_audiences_returns_error() {
        let response = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Hs256),
            signature: shared_file(JwtAlgorithm::Hs256, "Signature.txt"),
            validate_signature: true,
            validate_audiences: true,
            ..Default::default()
        });
        assert_eq!(response.severity, Some(Severity::Error));
        assert_eq!(response.message, Some(Message::Key(VALID_AUDIENCES_EMPTY_ERROR)));
    }

    fn assert_error_starts_with(response: &DecodeResponse, expected: &str) {
        assert_eq!(response.severity, Some(Severity::Error));
        assert_eq!(response.header, None);
        assert_eq!(response.payload, None);
        match &response.message {
            Some(Message::Text(text)) => assert!(text.starts_with(expected), "{text}"),
            other => panic!("unexpected message {other:?}"),
        }
    }

    #[test]
    fn decode_expired_token_returns_error() {
        let response = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Hs256),
            signature: shared_file(JwtAlgorithm::Hs256, "Signature.txt"),
            validate_signature: true,
            validate_lifetime: true,
            ..Default::default()
        });
        assert_error_starts_with(&response, "IDX10223: Lifetime validation failed.");
    }

    #[test]
    fn decode_with_wrong_issuer_returns_error() {
        let response = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Hs256),
            signature: shared_file(JwtAlgorithm::Hs256, "Signature.txt"),
            validate_signature: true,
            validate_issuers: true,
            issuers: "Someone".into(),
            ..Default::default()
        });
        assert_error_starts_with(&response, "IDX10205: Issuer validation failed.");
    }

    #[test]
    fn decode_with_wrong_audience_returns_error() {
        let response = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Hs256),
            signature: shared_file(JwtAlgorithm::Hs256, "Signature.txt"),
            validate_signature: true,
            validate_audiences: true,
            audiences: "Someone".into(),
            ..Default::default()
        });
        assert_error_starts_with(&response, "IDX10214: Audience validation failed.");
    }

    #[test]
    fn decode_with_wrong_key_returns_error() {
        let mut tampered = token(JwtAlgorithm::Hs256);
        tampered.pop();
        tampered.push('A');
        let response = run_decode(&DecodeRequest {
            token: tampered,
            signature: shared_file(JwtAlgorithm::Hs256, "Signature.txt"),
            validate_signature: true,
            validate_issuer_signing_key: true,
            ..Default::default()
        });
        assert_error_starts_with(&response, "IDX10511: Signature validation failed.");

        let response = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Es256),
            public_key: algorithm_file(JwtAlgorithm::Es384, "PublicKey.txt"),
            validate_signature: true,
            validate_issuer_signing_key: true,
            ..Default::default()
        });
        assert_eq!(response.severity, Some(Severity::Error));
    }

    fn assert_decoded(response: &DecodeResponse, algorithm: JwtAlgorithm) {
        assert_eq!(response.message, Some(Message::Key(VALID_TOKEN)));
        assert_eq!(response.severity, Some(Severity::Success));
        assert_eq!(response.algorithm, Some(algorithm));
        assert_eq!(response.header.as_deref(), Some(header(algorithm).as_str()));
        assert_eq!(response.payload.as_deref(), Some(read("ComplexPayload.json").as_str()));
    }

    #[test]
    fn decode_asymmetric_tokens_with_public_key() {
        for algorithm in ASYMMETRIC {
            let response = run_decode(&DecodeRequest {
                token: token(algorithm),
                public_key: signing_key(algorithm, "PublicKey.txt"),
                validate_signature: true,
                validate_issuer_signing_key: true,
                validate_issuers: true,
                issuers: "DevToys".into(),
                validate_audiences: true,
                audiences: "DevToys".into(),
                ..Default::default()
            });
            assert_decoded(&response, algorithm);
        }
    }

    #[test]
    fn decode_hmac_tokens_with_signature() {
        for algorithm in HMAC {
            let response = run_decode(&DecodeRequest {
                token: token(algorithm),
                signature: shared_file(algorithm, "Signature.txt"),
                validate_signature: true,
                validate_issuer_signing_key: true,
                validate_issuers: true,
                issuers: "DevToys".into(),
                validate_audiences: true,
                audiences: "DevToys".into(),
                validate_actors: true,
                ..Default::default()
            });
            assert_decoded(&response, algorithm);
        }
    }

    #[test]
    fn decode_with_base64_signature() {
        let response = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Hs512),
            signature: shared_file(JwtAlgorithm::Hs256, "Signature-Base64.txt"),
            signature_in_base64: true,
            validate_signature: true,
            validate_issuer_signing_key: true,
            ..Default::default()
        });
        assert_decoded(&response, JwtAlgorithm::Hs512);
    }

    #[test]
    fn decode_without_validation() {
        let response = run_decode(&DecodeRequest {
            token: format!("Bearer {}", token(JwtAlgorithm::Ps512)),
            ..Default::default()
        });
        assert_decoded(&response, JwtAlgorithm::Ps512);

        let warning = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Ps512),
            validate_signature: true,
            ..Default::default()
        });
        assert_eq!(warning.severity, Some(Severity::Warning));
        assert_eq!(warning.message, Some(Message::Key(TOKEN_NOT_VALIDATED)));
        assert!(warning.payload.is_some());
    }

    #[test]
    fn decode_empty_token_clears_output() {
        let response = run_decode(&DecodeRequest {
            token: "  ".into(),
            ..Default::default()
        });
        assert_eq!(response.severity, None);
        assert_eq!(response.payload, None);
    }

    #[test]
    fn decode_lifetime_rules() {
        let payload = |claims: &str| {
            let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"none"}"#);
            format!("{header}.{}.", URL_SAFE_NO_PAD.encode(claims))
        };
        let check = |claims: &str| {
            run_decode(&DecodeRequest {
                token: payload(claims),
                validate_signature: true,
                validate_lifetime: true,
                ..Default::default()
            })
        };
        assert_eq!(check(r#"{"exp":1700000000}"#).severity, Some(Severity::Success));
        assert_eq!(check(r#"{"exp":1699999800}"#).severity, Some(Severity::Success));
        assert_error_starts_with(&check(r#"{"exp":1699999600}"#), "IDX10223");
        assert_error_starts_with(&check(r#"{"sub":"x"}"#), "IDX10225");
        assert_error_starts_with(&check(r#"{"exp":1800000000,"nbf":1700000400}"#), "IDX10222");
        assert_error_starts_with(&check(r#"{"exp":1700000000,"nbf":1800000000}"#), "IDX10224");
    }

    #[test]
    fn decode_explains_claims() {
        let response = run_decode(&DecodeRequest {
            token: token(JwtAlgorithm::Hs256),
            ..Default::default()
        });
        let payload = response.payload.unwrap();
        let utf16: Vec<u16> = payload.encode_utf16().collect();
        let slice = |span: TextSpan| String::from_utf16(&utf16[span.start..span.start + span.length]).unwrap();

        let iat = response.claims.iter().find(|c| c.key == "iat").unwrap();
        assert_eq!(iat.value, "1711862568");
        assert_eq!(iat.timestamp, Some(1_711_862_568));
        assert_eq!(
            iat.formatted_value.as_deref(),
            Some("3/31/2024 5:22:48 AM +00:00 (1711862568)")
        );
        assert_eq!(iat.description_key, Some("iat"));
        assert_eq!(slice(iat.span.unwrap()), "iat");
        assert_eq!(slice(iat.value_span.unwrap()), "1711862568");

        let object = response.claims.iter().find(|c| c.key == "object").unwrap();
        assert_eq!(object.value, r#"{"ObjectProperty":"object value"}"#);
        assert_eq!(object.description_key, None);
        assert_eq!(object.formatted_value, None);

        let truthy = response.claims.iter().find(|c| c.key == "true").unwrap();
        assert_eq!(truthy.value, "true");
        assert_eq!(response.claims.iter().filter(|c| c.key == "array").count(), 1);
    }

    fn hmac_request(algorithm: JwtAlgorithm, payload: &str) -> EncodeRequest {
        EncodeRequest {
            payload: read(payload),
            algorithm,
            signature: shared_file(JwtAlgorithm::Hs256, "Signature.txt"),
            ..Default::default()
        }
    }

    #[test]
    fn encode_invalid_payload_returns_error() {
        let response = encode(
            &EncodeRequest {
                payload: "xxx".into(),
                ..Default::default()
            },
            now(),
        );
        assert_eq!(response.severity, Some(Severity::Error));
        assert_eq!(response.token, None);
        assert_eq!(response.header, header(JwtAlgorithm::Hs256));
        assert!(matches!(response.message, Some(Message::Text(_))));
    }

    #[test]
    fn encode_without_signature_returns_error() {
        let request = EncodeRequest {
            payload: read("BasicPayload.json"),
            algorithm: JwtAlgorithm::Hs256,
            ..Default::default()
        };
        assert_eq!(generate_token(&request, now()), Err(Message::Key(INVALID_SIGNATURE)));
    }

    #[test]
    fn encode_without_private_key_returns_error() {
        let request = EncodeRequest {
            payload: read("BasicPayload.json"),
            algorithm: JwtAlgorithm::Es256,
            ..Default::default()
        };
        assert_eq!(generate_token(&request, now()), Err(Message::Key(INVALID_PRIVATE_KEY)));
    }

    #[test]
    fn encode_with_empty_issuers_returns_error() {
        let request = EncodeRequest {
            has_issuer: true,
            ..hmac_request(JwtAlgorithm::Hs256, "BasicPayload.json")
        };
        assert_eq!(
            generate_token(&request, now()),
            Err(Message::Key(VALID_ISSUERS_EMPTY_ERROR))
        );
    }

    #[test]
    fn encode_with_empty_audiences_returns_error() {
        let request = EncodeRequest {
            has_audience: true,
            ..hmac_request(JwtAlgorithm::Hs256, "BasicPayload.json")
        };
        assert_eq!(
            generate_token(&request, now()),
            Err(Message::Key(VALID_AUDIENCES_EMPTY_ERROR))
        );
    }

    #[test]
    fn encode_with_incomplete_expiration_returns_error() {
        let request = EncodeRequest {
            has_expiration: true,
            ..hmac_request(JwtAlgorithm::Hs256, "BasicPayload.json")
        };
        assert_eq!(generate_token(&request, now()), Err(Message::Key(INVALID_EXPIRATION)));
    }

    #[test]
    fn encode_asymmetric_tokens() {
        for algorithm in ASYMMETRIC {
            let request = EncodeRequest {
                payload: read("ComplexPayload.json"),
                algorithm,
                private_key: signing_key(algorithm, "PrivateKey.txt"),
                issuers: "DevToys".into(),
                audiences: "DevToys".into(),
                ..Default::default()
            };
            let generated = generate_token(&request, now()).unwrap();
            let expected = token(algorithm);
            let last_dot = expected.rfind('.').unwrap();
            assert_eq!(generated[..last_dot], expected[..last_dot], "{algorithm:?}");

            let verified = run_decode(&DecodeRequest {
                token: generated,
                public_key: signing_key(algorithm, "PublicKey.txt"),
                validate_signature: true,
                validate_issuer_signing_key: true,
                ..Default::default()
            });
            assert_eq!(
                verified.severity,
                Some(Severity::Success),
                "{algorithm:?}: {:?}",
                verified.message
            );
        }
    }

    #[test]
    fn encode_hmac_tokens() {
        for algorithm in HMAC {
            for in_base64 in [false, true] {
                let signature_file = if in_base64 {
                    "Signature-Base64.txt"
                } else {
                    "Signature.txt"
                };
                let request = EncodeRequest {
                    signature: shared_file(JwtAlgorithm::Hs256, signature_file),
                    signature_in_base64: in_base64,
                    has_issuer: true,
                    issuers: "DevToys".into(),
                    has_audience: true,
                    audiences: "DevToys".into(),
                    ..hmac_request(algorithm, "ComplexPayload.json")
                };
                assert_eq!(
                    generate_token(&request, now()).unwrap(),
                    token(algorithm),
                    "{algorithm:?} {in_base64}"
                );
            }
        }
    }

    #[test]
    fn encode_rejects_short_hmac_key() {
        let request = EncodeRequest {
            signature: "secret".into(),
            ..hmac_request(JwtAlgorithm::Hs256, "BasicPayload.json")
        };
        match generate_token(&request, now()) {
            Err(Message::Text(text)) => assert!(text.starts_with("IDX10720"), "{text}"),
            other => panic!("unexpected {other:?}"),
        }
        let forty_bytes = "0123456789012345678901234567890123456789";
        let hs256 = EncodeRequest {
            signature: forty_bytes.into(),
            ..hmac_request(JwtAlgorithm::Hs256, "BasicPayload.json")
        };
        assert!(generate_token(&hs256, now()).is_ok());
        let hs512 = EncodeRequest {
            algorithm: JwtAlgorithm::Hs512,
            ..hs256
        };
        assert!(matches!(generate_token(&hs512, now()), Err(Message::Text(_))));
    }

    fn payload_of(token: &str) -> Map<String, Value> {
        ParsedToken::parse(token).unwrap().payload_json.unwrap().map
    }

    #[test]
    fn encode_with_expiration_and_default_time() {
        let request = EncodeRequest {
            has_expiration: true,
            expiration: ExpirationOffset {
                years: Some(1),
                months: Some(1),
                days: Some(1),
                hours: Some(1),
                minutes: Some(1),
            },
            ..hmac_request(JwtAlgorithm::Hs256, "BasicPayload.json")
        };
        let payload = payload_of(&generate_token(&request, now()).unwrap());
        let expected = DateTime::parse_from_rfc3339("2024-12-15T23:14:20Z")
            .unwrap()
            .timestamp();
        assert_eq!(payload.keys().next().map(String::as_str), Some("exp"));
        assert_eq!(payload["exp"], Value::from(expected));

        let request = EncodeRequest {
            has_default_time: true,
            ..hmac_request(JwtAlgorithm::Hs256, "BasicPayload.json")
        };
        let payload = payload_of(&generate_token(&request, now()).unwrap());
        assert_eq!(payload["exp"], Value::from(now().timestamp() + 3600));
        assert_eq!(payload["iat"], Value::from(now().timestamp()));
        assert_eq!(payload["nbf"], Value::from(now().timestamp()));
    }

    #[test]
    fn gui_encode_invalid_issuers_and_audiences() {
        let response = invoke(
            "encode",
            serde_json::json!({
                "payload": read("ComplexPayload.json"),
                "algorithm": "HS256",
                "signature": shared_file(JwtAlgorithm::Hs256, "Signature.txt"),
                "hasIssuer": true,
                "issuers": "",
            }),
        )
        .unwrap();
        assert_eq!(response["token"], Value::Null);
        assert_eq!(response["header"], header(JwtAlgorithm::Hs256));
        assert_eq!(response["severity"], "error");
        assert_eq!(
            response["message"],
            serde_json::json!({"key": "ValidIssuersEmptyError"})
        );

        let response = invoke(
            "encode",
            serde_json::json!({
                "payload": read("BasicPayload.json"),
                "algorithm": "HS256",
                "signature": shared_file(JwtAlgorithm::Hs256, "Signature.txt"),
                "hasAudience": true,
            }),
        )
        .unwrap();
        assert_eq!(
            response["message"],
            serde_json::json!({"key": "ValidAudiencesEmptyError"})
        );
    }

    #[test]
    fn gui_encode_valid_tokens() {
        for (algorithm, key) in [
            (JwtAlgorithm::Hs256, "signature"),
            (JwtAlgorithm::Rs256, "privateKey"),
            (JwtAlgorithm::Ps384, "privateKey"),
            (JwtAlgorithm::Es512, "privateKey"),
        ] {
            let key_value = if algorithm.is_symmetric() {
                shared_file(algorithm, "Signature.txt")
            } else {
                signing_key(algorithm, "PrivateKey.txt")
            };
            let response = invoke(
                "encode",
                serde_json::json!({
                    "payload": read("ComplexPayload.json"),
                    "algorithm": algorithm.name(),
                    key: key_value,
                    "hasIssuer": true,
                    "issuers": "DevToys",
                    "hasAudience": true,
                    "audiences": "DevToys",
                }),
            )
            .unwrap();
            assert!(!response["token"].as_str().unwrap().is_empty(), "{algorithm:?}");
            assert_eq!(response["header"], header(algorithm));
            assert_eq!(response["severity"], Value::Null);
        }
    }

    #[test]
    fn gui_decode_round_trips_json() {
        let response = invoke(
            "decode",
            serde_json::json!({
                "token": token(JwtAlgorithm::Rs256),
                "validateSignature": true,
                "validateIssuerSigningKey": true,
                "validateIssuers": true,
                "issuers": "DevToys",
                "validateAudiences": true,
                "audiences": "DevToys",
                "validateActors": true,
                "publicKey": signing_key(JwtAlgorithm::Rs256, "PublicKey.txt"),
            }),
        )
        .unwrap();
        assert_eq!(response["severity"], "success");
        assert_eq!(response["message"], serde_json::json!({"key": "ValidToken"}));
        assert_eq!(response["algorithm"], "RS256");
        assert_eq!(response["payload"], read("ComplexPayload.json"));
        assert_eq!(response["header"], header(JwtAlgorithm::Rs256));
    }

    #[test]
    fn gui_header_follows_algorithm() {
        let response = invoke("header", serde_json::json!({"algorithm": "ES384"})).unwrap();
        assert_eq!(response["header"], header(JwtAlgorithm::Es384));
    }

    fn token_with_payload(payload: &str) -> String {
        format!(
            "{}.{}.c2ln",
            URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#),
            URL_SAFE_NO_PAD.encode(payload)
        )
    }

    #[test]
    fn decode_reads_base64url_characters_and_astral_text() {
        let response = run_decode(&DecodeRequest {
            token: token_with_payload(r#"{"u":"é😀","s":"<?>"}"#),
            ..Default::default()
        });
        assert_eq!(response.severity, Some(Severity::Success));
        assert_eq!(
            response.payload.as_deref(),
            Some("{\n  \"u\": \"é😀\",\n  \"s\": \"<?>\"\n}")
        );
    }

    #[test]
    fn decode_keeps_big_integers() {
        let response = run_decode(&DecodeRequest {
            token: token_with_payload(r#"{"big":12345678901234567890123}"#),
            ..Default::default()
        });
        assert_eq!(
            response.payload.as_deref(),
            Some("{\n  \"big\": 12345678901234567890123\n}")
        );
    }

    #[test]
    fn decode_keeps_first_duplicate_claim() {
        let response = run_decode(&DecodeRequest {
            token: token_with_payload(r#"{"a":1,"a":2}"#),
            ..Default::default()
        });
        assert_eq!(response.payload.as_deref(), Some("{\n  \"a\": 1\n}"));
    }

    #[test]
    fn decode_formats_payload_from_its_own_text() {
        let response = run_decode(&DecodeRequest {
            token: token_with_payload(r#" {"n":-0,"f":1.50,"e":[],"o":{},"x":[1,{"y":null,"s":"a\"b"}]} "#),
            ..Default::default()
        });
        assert_eq!(
            response.payload.as_deref(),
            Some(concat!(
                "{\n  \"n\": 0,\n  \"f\": 1.5,\n  \"e\": [],\n  \"o\": {},\n  \"x\": [\n    1,\n",
                "    {\n      \"y\": null,\n      \"s\": \"a\\\"b\"\n    }\n  ]\n}"
            ))
        );
        let not_an_object = run_decode(&DecodeRequest {
            token: token_with_payload("[1]"),
            ..Default::default()
        });
        assert_eq!(not_an_object.message, Some(Message::Key(INVALID_PAYLOAD)));
    }
}
