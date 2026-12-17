use std::path::PathBuf;

use chrono::{DateTime, Local, SecondsFormat, Utc};
use devtoys_api::cli;
use serde_json::{Map, Value, json};

use crate::jwt::{DecodeRequest, JwtAlgorithm, Severity, decode, sign_token};

const DATE_CLAIMS: &[&str] = &["exp", "nbf", "iat", "auth_time", "updated_at"];

/// Validation errors that are a verdict on the token: a signature that does not match, or a lifetime check that
/// fails. Any other error (no key, unreadable key, secret too short, unknown algorithm) means it could not be checked.
const VERDICT_CODES: &[&str] = &["IDX10511", "IDX10222", "IDX10223", "IDX10224", "IDX10225"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum JwtAction {
    /// Print the header and payload as JSON, with date claims (exp, nbf, iat...) also as ISO 8601 UTC dates.
    #[default]
    Decode,
    /// Check the signature with --secret or --key and print {algorithm, valid, message} as JSON; fails when the
    /// signature cannot be checked (missing or unusable key).
    Verify,
    /// Sign the payload JSON given as --input (and optional --header JSON) and print the token.
    Encode,
}

/// Decode a JSON Web Token, verify its signature (HS*, RS*, PS*, ES*), or sign a new token from header and payload JSON.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// decode/verify: the token (an 'Authorization: Bearer' prefix is allowed); encode: the payload JSON object.
    /// Or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// What to do: decode, verify the signature, or encode (sign) a token.
    #[arg(short, long, value_enum, default_value_t)]
    action: JwtAction,
    /// encode: header JSON object for extra fields such as kid; alg comes first and typ defaults to JWT.
    #[arg(long)]
    header: Option<String>,
    /// encode: signing algorithm. Defaults to the alg of --header, then HS256.
    #[arg(long, value_enum)]
    algorithm: Option<JwtAlgorithm>,
    /// verify/encode with HS256/384/512: the shared secret, at least as long as the hash (256, 384 or 512 bits),
    /// as .NET requires.
    #[arg(short, long)]
    secret: Option<String>,
    /// The --secret is Base64 rather than text.
    #[arg(long = "secretBase64")]
    secret_base64: bool,
    /// RS*/PS*/ES*: PEM public key to verify (a private key works too) or PEM private key to sign, or a path to a
    /// PEM file.
    #[arg(short, long)]
    key: Option<String>,
    /// verify: also check exp and nbf against the current time, allowing 5 minutes of clock skew.
    #[arg(long = "validateLifetime")]
    validate_lifetime: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let key = args
        .key
        .as_deref()
        .map(cli::read_input_text)
        .transpose()?
        .unwrap_or_default();
    let secret = args.secret.clone().unwrap_or_default();
    let result = match args.action {
        JwtAction::Decode => decode_json(&input, Utc::now()).map(|value| value.to_string()),
        JwtAction::Verify => verify_json(
            &input,
            &secret,
            args.secret_base64,
            &key,
            args.validate_lifetime,
            Utc::now(),
        )
        .map(|value| value.to_string()),
        JwtAction::Encode => sign_token(
            args.header.as_deref(),
            &input,
            args.algorithm,
            &secret,
            args.secret_base64,
            &key,
        )
        .map_err(|message| message.to_english()),
    };
    match result {
        Ok(output) => {
            cli::write_output_text(&output, args.output_file.as_deref())?;
            Ok(0)
        }
        Err(error) => {
            eprintln!("{error}");
            Ok(-1)
        }
    }
}

fn iso_date(timestamp: i64) -> Option<String> {
    DateTime::<Utc>::from_timestamp(timestamp, 0).map(|date| date.to_rfc3339_opts(SecondsFormat::Secs, true))
}

/// `{"header": {...}, "payload": {...}, "dates": {"exp": "2018-01-18T01:30:22Z", ...}}`.
pub fn decode_json(token: &str, now: DateTime<Utc>) -> Result<Value, String> {
    let request = DecodeRequest {
        token: token.trim().to_owned(),
        ..DecodeRequest::default()
    };
    let response = decode(&request, now, &Local);
    let (Some(header), Some(payload)) = (&response.header, &response.payload) else {
        return Err(response
            .message
            .map_or_else(|| "The token is empty.".to_owned(), |message| message.to_english()));
    };
    let header: Value = serde_json::from_str(header).map_err(|e| e.to_string())?;
    let payload: Value = serde_json::from_str(payload).map_err(|e| e.to_string())?;
    let dates: Map<String, Value> = DATE_CLAIMS
        .iter()
        .filter_map(|claim| {
            let timestamp = payload.get(*claim)?.as_i64()?;
            Some(((*claim).to_owned(), Value::String(iso_date(timestamp)?)))
        })
        .collect();
    Ok(json!({ "header": header, "payload": payload, "dates": dates }))
}

/// `{"algorithm": "HS256", "valid": true, "message": "Token Validated"}`. A token that cannot be read, or whose
/// signature cannot be checked with the given secret or key, is an error.
pub fn verify_json(
    token: &str,
    secret: &str,
    secret_in_base64: bool,
    key: &str,
    validate_lifetime: bool,
    now: DateTime<Utc>,
) -> Result<Value, String> {
    decode_json(token, now)?;
    let request = DecodeRequest {
        token: token.trim().to_owned(),
        validate_signature: true,
        validate_issuer_signing_key: true,
        signature_in_base64: secret_in_base64,
        signature: secret.to_owned(),
        public_key: key.to_owned(),
        validate_lifetime,
        ..DecodeRequest::default()
    };
    let response = decode(&request, now, &Local);
    let valid = response.severity == Some(Severity::Success);
    let message = response.message.map(|message| message.to_english()).unwrap_or_default();
    if !valid && !VERDICT_CODES.iter().any(|code| message.starts_with(code)) {
        return Err(message);
    }
    Ok(json!({
        "algorithm": response.algorithm.map(JwtAlgorithm::name),
        "valid": valid,
        "message": message,
    }))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// The example token of jwt.io, which python3 reproduces with `hmac.new(bSECRET, signing_input,
    /// hashlib.sha256)` over the base64url header and payload.
    const JWT_IO: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.xTauSR2dlM1bJuIiwlRHy0Sj-66g5_7qL2RKWT2u5J4";
    const SECRET: &str = "a-string-secret-at-least-256-bits-long";
    const JWT_IO_PAYLOAD: &str = r#"{"sub":"1234567890","name":"John Doe","iat":1516239022}"#;

    /// RFC 7515 appendix A.1: an HS256 JWS with the key `AyM1…CAow` (base64url) and a CRLF-formatted header.
    const RFC7515_A1: &str = "eyJ0eXAiOiJKV1QiLA0KICJhbGciOiJIUzI1NiJ9.eyJpc3MiOiJqb2UiLA0KICJleHAiOjEzMDA4MTkzODAsDQogImh0dHA6Ly9leGFtcGxlLmNvbS9pc19yb290Ijp0cnVlfQ.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    const RFC7515_A1_KEY_BASE64: &str =
        "AyM1SysPpbyDfgZld3umj1qzKObwVMkoqQ+EstJQLr/T+1qS0gZH75aKtMN3Yj0iPS4hcgUuTwjAzZr1Z9CAow==";

    fn now() -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(1_700_000_000, 0).unwrap()
    }

    /// Dates from python3 `datetime.fromtimestamp(1516239022, timezone.utc).isoformat()` and likewise 1300819380.
    #[test]
    fn decode_prints_header_payload_and_iso_dates() {
        let decoded = decode_json(&format!("Bearer {JWT_IO}"), now()).unwrap();
        assert_eq!(
            decoded,
            json!({
                "header": {"alg": "HS256", "typ": "JWT"},
                "payload": {"sub": "1234567890", "name": "John Doe", "iat": 1516239022},
                "dates": {"iat": "2018-01-18T01:30:22Z"}
            })
        );
        let rfc = decode_json(RFC7515_A1, now()).unwrap();
        assert_eq!(rfc["dates"], json!({"exp": "2011-03-22T18:43:00Z"}));
        assert_eq!(rfc["payload"]["http://example.com/is_root"], json!(true));
        assert!(decode_json("not a token", now()).is_err());
    }

    #[test]
    fn verify_reports_the_algorithm_and_validity() {
        assert_eq!(
            verify_json(JWT_IO, SECRET, false, "", false, now()).unwrap(),
            json!({"algorithm": "HS256", "valid": true, "message": "Token Validated"})
        );
        assert_eq!(
            verify_json(RFC7515_A1, RFC7515_A1_KEY_BASE64, true, "", false, now()).unwrap()["valid"],
            json!(true)
        );
        let short_secret = verify_json(JWT_IO, "your-256-bit-secret", false, "", false, now()).unwrap_err();
        assert!(short_secret.starts_with("IDX10720"), "{short_secret}");
        assert!(verify_json(JWT_IO, "", false, "", false, now()).is_err());
        let wrong = verify_json(
            JWT_IO,
            "another-secret-of-at-least-256-bits-long",
            false,
            "",
            false,
            now(),
        )
        .unwrap();
        assert_eq!(wrong["valid"], json!(false));
        assert!(
            wrong["message"]
                .as_str()
                .unwrap()
                .contains("Signature validation failed")
        );
        let expired = verify_json(RFC7515_A1, RFC7515_A1_KEY_BASE64, true, "", true, now()).unwrap();
        assert_eq!(expired["valid"], json!(false));
    }

    /// The `kid` token is python3's HMAC-SHA256 over the header `{"alg":"HS256","typ":"JWT","kid":"k1"}`.
    #[test]
    fn encode_signs_header_and_payload() {
        assert_eq!(
            sign_token(None, JWT_IO_PAYLOAD, None, SECRET, false, "").unwrap(),
            JWT_IO
        );
        assert_eq!(
            sign_token(Some(r#"{"kid":"k1"}"#), JWT_IO_PAYLOAD, None, SECRET, false, "").unwrap(),
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6ImsxIn0.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.OgpkzARq8Y_Ic7R72BZCv1PWsHUSHIPrvHF9gZxMU5Y"
        );
        assert!(sign_token(Some(r#"{"alg":"XX"}"#), JWT_IO_PAYLOAD, None, "s", false, "").is_err());
        assert!(sign_token(None, JWT_IO_PAYLOAD, Some(JwtAlgorithm::Rs256), "", false, "").is_err());
    }

    #[test]
    fn rs256_token_signed_with_the_private_key_verifies_with_the_public_key() {
        let keys = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/JsonWebTokenEncoderDecoder/RS");
        let private_key = std::fs::read_to_string(keys.join("PrivateKey.txt")).unwrap();
        let public_key = std::fs::read_to_string(keys.join("PublicKey.txt")).unwrap();
        let token = sign_token(None, JWT_IO_PAYLOAD, Some(JwtAlgorithm::Rs256), "", false, &private_key).unwrap();
        assert_eq!(
            verify_json(&token, "", false, &public_key, false, now()).unwrap(),
            json!({"algorithm": "RS256", "valid": true, "message": "Token Validated"})
        );
    }
}
