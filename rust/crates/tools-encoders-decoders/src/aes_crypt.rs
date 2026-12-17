use std::path::PathBuf;

use aes_gcm::aead::consts::U12;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{AesGcm, Nonce};
use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit, StreamCipher};
use devtoys_api::{Icon, ToolEntry, ToolError, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::byte_formats::{HexStyle, format_base64, format_hex, parse_base64, parse_hex};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "AesEncryptorDecryptor",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E790}'),
        strings: "AesEncryptorDecryptor",
        accepted_data_types: &[],
    },
    invoke,
};

/// Length of the GCM authentication tag appended to the ciphertext.
pub const GCM_TAG_LENGTH: usize = 16;
/// Largest random value `generate` makes, in bytes.
pub const MAX_RANDOM_LENGTH: usize = 64;

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: CryptRequest| Ok(crypt_response(&r))),
        "deriveKey" => call(payload, |r: DeriveKeyRequest| derive_key_response(&r)),
        "generate" => call(payload, |r: GenerateRequest| generate(&r)),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum AesMode {
    /// Galois/Counter Mode with a 12-byte nonce; the 16-byte tag is appended to the ciphertext.
    #[default]
    Gcm,
    /// Cipher Block Chaining with PKCS#7 padding and a 16-byte IV.
    Cbc,
    /// Counter mode with a 16-byte initial counter block incremented as a 128-bit big-endian number.
    Ctr,
}

impl AesMode {
    pub fn iv_length(self) -> usize {
        match self {
            AesMode::Gcm => 12,
            AesMode::Cbc | AesMode::Ctr => 16,
        }
    }

    fn name(self) -> &'static str {
        match self {
            AesMode::Gcm => "GCM",
            AesMode::Cbc => "CBC",
            AesMode::Ctr => "CTR",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    #[default]
    Encrypt,
    Decrypt,
}

/// How keys, IVs, salts and ciphertext are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum BinaryFormat {
    #[default]
    Hex,
    Base64,
}

/// How plaintext and associated data are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum DataFormat {
    /// UTF-8 text.
    #[default]
    Text,
    Hex,
    Base64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
pub enum KeySize {
    #[serde(rename = "128")]
    #[value(name = "128")]
    Aes128,
    #[serde(rename = "192")]
    #[value(name = "192")]
    Aes192,
    #[default]
    #[serde(rename = "256")]
    #[value(name = "256")]
    Aes256,
}

impl KeySize {
    pub fn bytes(self) -> usize {
        match self {
            KeySize::Aes128 => 16,
            KeySize::Aes192 => 24,
            KeySize::Aes256 => 32,
        }
    }
}

/// An error as a string key of the tool's i18n namespace and the values of its `{0}` placeholders.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ErrorMessage {
    pub key: &'static str,
    pub args: Vec<String>,
}

impl ErrorMessage {
    fn new(key: &'static str) -> Self {
        ErrorMessage { key, args: Vec::new() }
    }

    fn with(key: &'static str, args: &[usize]) -> Self {
        ErrorMessage {
            key,
            args: args.iter().map(usize::to_string).collect(),
        }
    }

    pub fn to_english(&self) -> String {
        let template = match self.key {
            "InvalidKeyFormat" => "The key is not valid hexadecimal or Base64.",
            "KeyLength" => "The key is {0} bytes; AES needs 16, 24 or 32 bytes (AES-128, AES-192, AES-256).",
            "InvalidIvFormat" => "The IV is not valid hexadecimal or Base64.",
            "IvLength" => "The IV or nonce must be {0} bytes for this mode; it is {1} bytes.",
            "InvalidInputFormat" => "The input is not valid in the chosen format.",
            "InvalidAadFormat" => "The associated data is not valid in the chosen format.",
            "CiphertextLength" => "The CBC ciphertext length must be a non-zero multiple of 16 bytes.",
            "CiphertextTooShort" => "The GCM ciphertext is shorter than its 16-byte tag.",
            "BadPadding" => "Decryption failed: the PKCS#7 padding is invalid (wrong key, IV or ciphertext).",
            "AuthenticationFailed" => {
                "Decryption failed: the GCM tag does not match (wrong key, nonce, associated data or ciphertext)."
            }
            "PlaintextNotUtf8" => "The decrypted bytes are not UTF-8 text; choose hexadecimal or Base64 output.",
            "InvalidSaltFormat" => "The salt is not valid hexadecimal or Base64.",
            "InvalidIterations" => "The iteration count must be at least 1.",
            _ => self.key,
        };
        self.args
            .iter()
            .enumerate()
            .fold(template.to_owned(), |text, (i, arg)| {
                text.replace(&format!("{{{i}}}"), arg)
            })
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CryptRequest {
    pub direction: Direction,
    pub mode: AesMode,
    pub key: String,
    pub key_format: BinaryFormat,
    pub iv: String,
    pub iv_format: BinaryFormat,
    /// Additional authenticated data, used by GCM only.
    #[serde(default)]
    pub aad: String,
    #[serde(default)]
    pub aad_format: DataFormat,
    pub input: String,
    pub plaintext_format: DataFormat,
    pub ciphertext_format: BinaryFormat,
}

#[derive(Debug, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CryptResponse {
    pub output: String,
    /// The algorithm used, such as `AES-256-GCM`.
    pub algorithm: Option<String>,
    pub error: Option<ErrorMessage>,
}

fn parse_binary(text: &str, format: BinaryFormat) -> Option<Vec<u8>> {
    match format {
        BinaryFormat::Hex => parse_hex(text),
        BinaryFormat::Base64 => parse_base64(text),
    }
}

fn format_binary(bytes: &[u8], format: BinaryFormat) -> String {
    match format {
        BinaryFormat::Hex => format_hex(bytes, HexStyle::Plain, false),
        BinaryFormat::Base64 => format_base64(bytes),
    }
}

fn parse_data(text: &str, format: DataFormat) -> Option<Vec<u8>> {
    match format {
        DataFormat::Text => Some(text.as_bytes().to_vec()),
        DataFormat::Hex => parse_hex(text),
        DataFormat::Base64 => parse_base64(text),
    }
}

fn format_data(bytes: Vec<u8>, format: DataFormat) -> Result<String, ErrorMessage> {
    match format {
        DataFormat::Text => String::from_utf8(bytes).map_err(|_| ErrorMessage::new("PlaintextNotUtf8")),
        DataFormat::Hex => Ok(format_hex(&bytes, HexStyle::Plain, false)),
        DataFormat::Base64 => Ok(format_base64(&bytes)),
    }
}

pub fn crypt_response(request: &CryptRequest) -> CryptResponse {
    if request.input.trim().is_empty() {
        return CryptResponse::default();
    }
    match crypt(request) {
        Ok((output, algorithm)) => CryptResponse {
            output,
            algorithm: Some(algorithm),
            error: None,
        },
        Err(error) => CryptResponse {
            error: Some(error),
            ..CryptResponse::default()
        },
    }
}

/// Encrypts or decrypts the request's input and names the algorithm used.
pub fn crypt(request: &CryptRequest) -> Result<(String, String), ErrorMessage> {
    let key = parse_binary(&request.key, request.key_format).ok_or(ErrorMessage::new("InvalidKeyFormat"))?;
    let iv = parse_binary(&request.iv, request.iv_format).ok_or(ErrorMessage::new("InvalidIvFormat"))?;
    let aad = match request.mode {
        AesMode::Gcm => parse_data(&request.aad, request.aad_format).ok_or(ErrorMessage::new("InvalidAadFormat"))?,
        AesMode::Cbc | AesMode::Ctr => Vec::new(),
    };
    let output = match request.direction {
        Direction::Encrypt => {
            let plaintext =
                parse_data(&request.input, request.plaintext_format).ok_or(ErrorMessage::new("InvalidInputFormat"))?;
            format_binary(
                &encrypt(request.mode, &key, &iv, &aad, &plaintext)?,
                request.ciphertext_format,
            )
        }
        Direction::Decrypt => {
            let ciphertext = parse_binary(&request.input, request.ciphertext_format)
                .ok_or(ErrorMessage::new("InvalidInputFormat"))?;
            format_data(
                decrypt(request.mode, &key, &iv, &aad, &ciphertext)?,
                request.plaintext_format,
            )?
        }
    };
    Ok((output, format!("AES-{}-{}", key.len() * 8, request.mode.name())))
}

fn check_lengths(mode: AesMode, key: &[u8], iv: &[u8]) -> Result<(), ErrorMessage> {
    if ![16, 24, 32].contains(&key.len()) {
        return Err(ErrorMessage::with("KeyLength", &[key.len()]));
    }
    if iv.len() != mode.iv_length() {
        return Err(ErrorMessage::with("IvLength", &[mode.iv_length(), iv.len()]));
    }
    Ok(())
}

/// Runs `$body` with `$aes` naming the AES type for the key length, which `check_lengths` has validated.
macro_rules! with_aes {
    ($key:expr, $aes:ident => $body:expr) => {
        match $key.len() {
            16 => {
                type $aes = aes::Aes128;
                $body
            }
            24 => {
                type $aes = aes::Aes192;
                $body
            }
            _ => {
                type $aes = aes::Aes256;
                $body
            }
        }
    };
}

/// Encrypts with AES in `mode`. GCM returns the ciphertext followed by its 16-byte tag.
pub fn encrypt(mode: AesMode, key: &[u8], iv: &[u8], aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, ErrorMessage> {
    check_lengths(mode, key, iv)?;
    let ciphertext = match mode {
        AesMode::Cbc => with_aes!(key, Aes => cbc::Encryptor::<Aes>::new_from_slices(key, iv)
            .expect("checked lengths")
            .encrypt_padded_vec::<Pkcs7>(plaintext)),
        AesMode::Ctr => with_aes!(key, Aes => {
            let mut buffer = plaintext.to_vec();
            ctr::Ctr128BE::<Aes>::new_from_slices(key, iv).expect("checked lengths").apply_keystream(&mut buffer);
            buffer
        }),
        AesMode::Gcm => with_aes!(key, Aes => AesGcm::<Aes, U12>::new_from_slice(key)
            .expect("checked lengths")
            .encrypt(&Nonce::<U12>::try_from(iv).expect("checked lengths"), Payload { msg: plaintext, aad })
            .expect("GCM encrypts any message the tool can hold")),
    };
    Ok(ciphertext)
}

pub fn decrypt(mode: AesMode, key: &[u8], iv: &[u8], aad: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, ErrorMessage> {
    check_lengths(mode, key, iv)?;
    match mode {
        AesMode::Cbc => {
            if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(16) {
                return Err(ErrorMessage::new("CiphertextLength"));
            }
            with_aes!(key, Aes => cbc::Decryptor::<Aes>::new_from_slices(key, iv)
                .expect("checked lengths")
                .decrypt_padded_vec::<Pkcs7>(ciphertext)
                .map_err(|_| ErrorMessage::new("BadPadding")))
        }
        AesMode::Ctr => encrypt(mode, key, iv, aad, ciphertext),
        AesMode::Gcm => {
            if ciphertext.len() < GCM_TAG_LENGTH {
                return Err(ErrorMessage::new("CiphertextTooShort"));
            }
            with_aes!(key, Aes => AesGcm::<Aes, U12>::new_from_slice(key)
                .expect("checked lengths")
                .decrypt(&Nonce::<U12>::try_from(iv).expect("checked lengths"), Payload { msg: ciphertext, aad })
                .map_err(|_| ErrorMessage::new("AuthenticationFailed")))
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeriveKeyRequest {
    pub password: String,
    pub salt: String,
    pub salt_format: BinaryFormat,
    pub iterations: u32,
    pub key_size: KeySize,
    pub key_format: BinaryFormat,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeriveKeyResponse {
    pub key: String,
    pub error: Option<ErrorMessage>,
}

/// PBKDF2-HMAC-SHA256 of the UTF-8 password (RFC 8018), as long as the AES key.
pub fn derive_key(password: &str, salt: &[u8], iterations: u32, key_size: KeySize) -> Result<Vec<u8>, ErrorMessage> {
    if iterations == 0 {
        return Err(ErrorMessage::new("InvalidIterations"));
    }
    let mut key = vec![0; key_size.bytes()];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(password.as_bytes(), salt, iterations, &mut key);
    Ok(key)
}

fn derive_key_response(request: &DeriveKeyRequest) -> ToolResult<DeriveKeyResponse> {
    let derived = parse_binary(&request.salt, request.salt_format)
        .ok_or(ErrorMessage::new("InvalidSaltFormat"))
        .and_then(|salt| derive_key(&request.password, &salt, request.iterations, request.key_size));
    Ok(match derived {
        Ok(key) => DeriveKeyResponse {
            key: format_binary(&key, request.key_format),
            error: None,
        },
        Err(error) => DeriveKeyResponse {
            key: String::new(),
            error: Some(error),
        },
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    pub length: usize,
    pub format: BinaryFormat,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResponse {
    pub value: String,
}

/// Random bytes from the operating system's generator, for keys, IVs, nonces and salts.
pub fn random_bytes(length: usize) -> ToolResult<Vec<u8>> {
    if length == 0 || length > MAX_RANDOM_LENGTH {
        return Err(ToolError::InvalidPayload(format!(
            "length must be 1 to {MAX_RANDOM_LENGTH}"
        )));
    }
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).map_err(|e| ToolError::Failed(e.to_string()))?;
    Ok(bytes)
}

fn generate(request: &GenerateRequest) -> ToolResult<GenerateResponse> {
    Ok(GenerateResponse {
        value: format_binary(&random_bytes(request.length)?, request.format),
    })
}

/// Encrypt or decrypt with AES-128/192/256 in GCM, CBC (PKCS#7) or CTR mode, with a raw key or one derived from a
/// password with PBKDF2-HMAC-SHA256. GCM output is the ciphertext followed by its 16-byte tag.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Plaintext to encrypt or ciphertext to decrypt, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// Whether to encrypt or decrypt.
    #[arg(short, long, value_enum, default_value_t)]
    direction: Direction,
    /// Block cipher mode.
    #[arg(short, long, value_enum, default_value_t)]
    mode: AesMode,
    /// AES key of 16, 24 or 32 bytes (AES-128/192/256). Required unless --password is given.
    #[arg(short, long)]
    key: Option<String>,
    /// How --key is written.
    #[arg(long = "keyFormat", value_enum, default_value_t)]
    key_format: BinaryFormat,
    /// Derive the key from this password with PBKDF2-HMAC-SHA256 instead of giving --key; prints the key to stderr.
    #[arg(short, long)]
    password: Option<String>,
    /// PBKDF2 salt, required with --password.
    #[arg(long)]
    salt: Option<String>,
    /// How --salt is written.
    #[arg(long = "saltFormat", value_enum, default_value_t)]
    salt_format: BinaryFormat,
    /// PBKDF2 iteration count.
    #[arg(long, default_value_t = 600_000, value_parser = clap::value_parser!(u32).range(1..))]
    iterations: u32,
    /// AES key size in bits of the key derived from --password.
    #[arg(long = "keySize", value_enum, default_value_t)]
    key_size: KeySize,
    /// IV (16 bytes for CBC and CTR) or nonce (12 bytes for GCM).
    #[arg(long, required = true)]
    iv: String,
    /// How --iv is written.
    #[arg(long = "ivFormat", value_enum, default_value_t)]
    iv_format: BinaryFormat,
    /// GCM additional authenticated data.
    #[arg(long, default_value = "")]
    aad: String,
    /// How --aad is written.
    #[arg(long = "aadFormat", value_enum, default_value_t)]
    aad_format: DataFormat,
    /// How the plaintext is written (input when encrypting, output when decrypting).
    #[arg(long = "plaintextFormat", value_enum, default_value_t)]
    plaintext_format: DataFormat,
    /// How the ciphertext is written (output when encrypting, input when decrypting).
    #[arg(long = "ciphertextFormat", value_enum, default_value_t = BinaryFormat::Base64)]
    ciphertext_format: BinaryFormat,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let (key, key_format) = match (&args.key, &args.password) {
        (Some(key), None) => (key.clone(), args.key_format),
        (None, Some(password)) => {
            let Some(salt) = args
                .salt
                .as_deref()
                .and_then(|salt| parse_binary(salt, args.salt_format))
            else {
                eprintln!("--password needs a valid --salt.");
                return Ok(-1);
            };
            let key = match derive_key(password, &salt, args.iterations, args.key_size) {
                Ok(key) => format_hex(&key, HexStyle::Plain, false),
                Err(error) => {
                    eprintln!("{}", error.to_english());
                    return Ok(-1);
                }
            };
            eprintln!("PBKDF2-HMAC-SHA256 key: {key}");
            (key, BinaryFormat::Hex)
        }
        _ => {
            eprintln!("Give either --key or --password.");
            return Ok(-1);
        }
    };
    let request = CryptRequest {
        direction: args.direction,
        mode: args.mode,
        key,
        key_format,
        iv: args.iv,
        iv_format: args.iv_format,
        aad: args.aad,
        aad_format: args.aad_format,
        input,
        plaintext_format: args.plaintext_format,
        ciphertext_format: args.ciphertext_format,
    };
    match crypt(&request) {
        Ok((output, _)) => {
            cli::write_output_text(&output, args.output_file.as_deref())?;
            Ok(0)
        }
        Err(error) => {
            eprintln!("{}", error.to_english());
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(text: &str) -> Vec<u8> {
        parse_hex(text).unwrap()
    }

    const NIST_PLAINTEXT: &str = "6bc1bee22e409f96e93d7e117393172aae2d8a571e03ac9c9eb76fac45af8e51\
                                  30c81c46a35ce411e5fbc1191a0a52eff69f2445df4f9b17ad2b417be66c3710";
    const NIST_KEYS: [&str; 3] = [
        "2b7e151628aed2a6abf7158809cf4f3c",
        "8e73b0f7da0e6452c810f32b809079e562f8ead2522c6b7b",
        "603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4",
    ];

    /// NIST SP 800-38A F.2.1, F.2.3 and F.2.5 (CBC-AES128/192/256.Encrypt). The vectors are unpadded, so the
    /// expected PKCS#7 output adds the final padding block that `openssl enc -aes-N-cbc -K key -iv iv` writes.
    #[test]
    fn cbc_matches_nist_sp800_38a() {
        let iv = hex("000102030405060708090a0b0c0d0e0f");
        for (key, expected) in NIST_KEYS.iter().zip([
            "7649abac8119b246cee98e9b12e9197d5086cb9b507219ee95db113a917678b273bed6b8e3c1743b7116e69e222295163ff1caa1681fac09120eca307586e1a7",
            "4f021db243bc633d7178183a9fa071e8b4d9ada9ad7dedf4e5e738763f69145a571b242012fb7ae07fa9baac3df102e008b0e27988598881d920a9e64f5615cd",
            "f58c4c04d6e5f1ba779eabfb5f7bfbd69cfc4e967edb808d679f777bc6702c7d39f23369a9d9bacfa530e26304231461b2eb05e2c39be9fcda6c19078c6a9d1b",
        ]) {
            let ciphertext = encrypt(AesMode::Cbc, &hex(key), &iv, &[], &hex(NIST_PLAINTEXT)).unwrap();
            assert_eq!(ciphertext[..64], hex(expected)[..], "{key}");
            assert_eq!(ciphertext.len(), 80);
            assert_eq!(decrypt(AesMode::Cbc, &hex(key), &iv, &[], &ciphertext).unwrap(), hex(NIST_PLAINTEXT));
        }
        let padded = encrypt(AesMode::Cbc, &hex(NIST_KEYS[2]), &iv, &[], &hex(NIST_PLAINTEXT)).unwrap();
        assert_eq!(padded[64..], hex("3f461796d6b0d6b2e0c2a72b4d80e644")[..]);
    }

    /// NIST SP 800-38A F.5.1, F.5.3 and F.5.5 (CTR-AES128/192/256.Encrypt).
    #[test]
    fn ctr_matches_nist_sp800_38a() {
        let counter = hex("f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff");
        for (key, expected) in NIST_KEYS.iter().zip([
            "874d6191b620e3261bef6864990db6ce9806f66b7970fdff8617187bb9fffdff5ae4df3edbd5d35e5b4f09020db03eab1e031dda2fbe03d1792170a0f3009cee",
            "1abc932417521ca24f2b0459fe7e6e0b090339ec0aa6faefd5ccc2c6f4ce8e941e36b26bd1ebc670d1bd1d665620abf74f78a7f6d29809585a97daec58c6b050",
            "601ec313775789a5b7a7f504bbf3d228f443e3ca4d62b59aca84e990cacaf5c52b0930daa23de94ce87017ba2d84988ddfc9c58db67aada613c2dd08457941a6",
        ]) {
            let ciphertext = encrypt(AesMode::Ctr, &hex(key), &counter, &[], &hex(NIST_PLAINTEXT)).unwrap();
            assert_eq!(ciphertext, hex(expected), "{key}");
            assert_eq!(decrypt(AesMode::Ctr, &hex(key), &counter, &[], &ciphertext).unwrap(), hex(NIST_PLAINTEXT));
        }
    }

    /// McGrew and Viega, "The Galois/Counter Mode of Operation (GCM)", test cases 2, 4, 10 and 16 (also reproduced
    /// with node `crypto.createCipheriv("aes-N-gcm")`). Output is ciphertext followed by the tag.
    #[test]
    fn gcm_matches_the_specification_test_cases() {
        let plaintext = "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39";
        let aad = hex("feedfacedeadbeeffeedfacedeadbeefabaddad2");
        let iv = hex("cafebabefacedbaddecaf888");
        let key = "feffe9928665731c6d6a8f9467308308feffe9928665731c6d6a8f9467308308";
        let zero = vec![0; 16];
        assert_eq!(
            encrypt(AesMode::Gcm, &zero, &zero[..12], &[], &zero).unwrap(),
            hex("0388dace60b6a392f328c2b971b2fe78ab6e47d42cec13bdf53a67b21257bddf")
        );
        for (key, expected) in [
            (
                &key[..32],
                "42831ec2217774244b7221b784d0d49ce3aa212f2c02a4e035c17e2329aca12e21d514b25466931c7d8f6a5aac84aa051ba30b396a0aac973d58e091 5bc94fbc3221a5db94fae95ae7121a47",
            ),
            (
                &key[..48],
                "3980ca0b3c00e841eb06fac4872a2757859e1ceaa6efd984628593b40ca1e19c7d773d00c144c525ac619d18c84a3f4718e2448b2fe324d9ccda2710 2519498e80f1478f37ba55bd6d27618c",
            ),
            (
                key,
                "522dc1f099567d07f47f37a32a84427d643a8cdcbfe5c0c97598a2bd2555d1aa8cb08e48590dbb3da7b08b1056828838c5f61e6393ba7a0abcc9f662 76fc6ece0f4e1768cddf8853bb2d551b",
            ),
        ] {
            let ciphertext = encrypt(AesMode::Gcm, &hex(key), &iv, &aad, &hex(plaintext)).unwrap();
            assert_eq!(ciphertext, hex(expected), "{key}");
            assert_eq!(
                decrypt(AesMode::Gcm, &hex(key), &iv, &aad, &ciphertext).unwrap(),
                hex(plaintext)
            );
            let mut tampered = ciphertext.clone();
            tampered[0] ^= 1;
            assert_eq!(
                decrypt(AesMode::Gcm, &hex(key), &iv, &aad, &tampered),
                Err(ErrorMessage::new("AuthenticationFailed"))
            );
            assert_eq!(
                decrypt(AesMode::Gcm, &hex(key), &iv, &[], &ciphertext),
                Err(ErrorMessage::new("AuthenticationFailed"))
            );
        }
    }

    /// `printf 'Hello, AES!' | openssl enc -aes-128-cbc -K 2b7e…4f3c -iv 0001…0e0f | base64` and the same with
    /// `-aes-128-ctr -iv f0f1…feff | xxd -p`.
    #[test]
    fn requests_match_openssl_enc() {
        let request = |direction, mode, iv: &str, input: &str, ciphertext_format| CryptRequest {
            direction,
            mode,
            key: NIST_KEYS[0].into(),
            key_format: BinaryFormat::Hex,
            iv: iv.into(),
            iv_format: BinaryFormat::Hex,
            aad: String::new(),
            aad_format: DataFormat::Text,
            input: input.into(),
            plaintext_format: DataFormat::Text,
            ciphertext_format,
        };
        let cbc_iv = "000102030405060708090a0b0c0d0e0f";
        let ctr_iv = "f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff";
        for (mode, iv, ciphertext, format) in [
            (AesMode::Cbc, cbc_iv, "RZXH6zoBSVGyPBv49EGZOA==", BinaryFormat::Base64),
            (AesMode::Ctr, ctr_iv, "a4e9b31ff74c5cf1b78137", BinaryFormat::Hex),
        ] {
            let encrypted = crypt_response(&request(Direction::Encrypt, mode, iv, "Hello, AES!", format));
            assert_eq!(encrypted.output, ciphertext);
            assert_eq!(
                encrypted.algorithm.as_deref(),
                Some(format!("AES-128-{}", mode.name()).as_str())
            );
            let decrypted = crypt_response(&request(Direction::Decrypt, mode, iv, ciphertext, format));
            assert_eq!(decrypted.output, "Hello, AES!");
        }
        let wrong_iv = crypt_response(&request(
            Direction::Decrypt,
            AesMode::Cbc,
            "00",
            "RZXH6zoBSVGyPBv49EGZOA==",
            BinaryFormat::Base64,
        ));
        assert_eq!(wrong_iv.error, Some(ErrorMessage::with("IvLength", &[16, 1])));
        // The first CTR keystream byte is 0xec (0x48 ^ 0xa4 above), so 0x6c decrypts to the lone byte 0x80.
        let not_utf8 = crypt_response(&request(
            Direction::Decrypt,
            AesMode::Ctr,
            ctr_iv,
            "6c",
            BinaryFormat::Hex,
        ));
        assert_eq!(not_utf8.error, Some(ErrorMessage::new("PlaintextNotUtf8")));
    }

    #[test]
    fn rejects_bad_lengths_and_padding() {
        let key = hex(NIST_KEYS[0]);
        let iv = [0; 16];
        assert_eq!(
            encrypt(AesMode::Cbc, &key[..15], &iv, &[], b"x"),
            Err(ErrorMessage::with("KeyLength", &[15]))
        );
        assert_eq!(
            encrypt(AesMode::Gcm, &key, &iv, &[], b"x"),
            Err(ErrorMessage::with("IvLength", &[12, 16]))
        );
        assert_eq!(
            decrypt(AesMode::Cbc, &key, &iv, &[], &[0; 15]),
            Err(ErrorMessage::new("CiphertextLength"))
        );
        assert_eq!(
            decrypt(AesMode::Cbc, &key, &iv, &[], &[0; 16]),
            Err(ErrorMessage::new("BadPadding"))
        );
        assert_eq!(
            decrypt(AesMode::Gcm, &key, &iv[..12], &[], &[0; 15]),
            Err(ErrorMessage::new("CiphertextTooShort"))
        );
        assert_eq!(
            ErrorMessage::with("IvLength", &[12, 16]).to_english(),
            "The IV or nonce must be 12 bytes for this mode; it is 16 bytes."
        );
    }

    /// RFC 7914 section 11 PBKDF2-HMAC-SHA256 vectors, truncated to the AES key length, and python3
    /// `hashlib.pbkdf2_hmac("sha256", b"correct horse", bytes(range(16)), 1000, 32)`.
    #[test]
    fn derive_key_matches_rfc7914_and_python() {
        assert_eq!(
            derive_key("passwd", b"salt", 1, KeySize::Aes256).unwrap(),
            hex("55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc")
        );
        assert_eq!(
            derive_key("Password", b"NaCl", 80000, KeySize::Aes128).unwrap(),
            hex("4ddcd8f60b98be21830cee5ef22701f9")
        );
        let response = derive_key_response(&DeriveKeyRequest {
            password: "correct horse".into(),
            salt: "000102030405060708090a0b0c0d0e0f".into(),
            salt_format: BinaryFormat::Hex,
            iterations: 1000,
            key_size: KeySize::Aes256,
            key_format: BinaryFormat::Hex,
        })
        .unwrap();
        assert_eq!(
            response.key,
            "c914cc4f06cc6e8f46d157e3a1b5aa7abceebb17bb0444cd4c4ac16ca2ae9864"
        );
        assert_eq!(
            derive_key("x", b"", 0, KeySize::Aes128),
            Err(ErrorMessage::new("InvalidIterations"))
        );
    }

    #[test]
    fn generates_random_values_of_the_requested_length() {
        let first = random_bytes(32).unwrap();
        assert_eq!(first.len(), 32);
        assert_ne!(first, random_bytes(32).unwrap());
        assert!(random_bytes(0).is_err());
        assert!(random_bytes(MAX_RANDOM_LENGTH + 1).is_err());
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "convert",
            serde_json::json!({
                "direction": "encrypt", "mode": "gcm", "key": "00000000000000000000000000000000", "keyFormat": "hex",
                "iv": "AAAAAAAAAAAAAAAA", "ivFormat": "base64", "input": "00000000000000000000000000000000",
                "plaintextFormat": "hex", "ciphertextFormat": "hex"
            }),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"output": "0388dace60b6a392f328c2b971b2fe78ab6e47d42cec13bdf53a67b21257bddf", "algorithm": "AES-128-GCM", "error": null})
        );
        let response = invoke("generate", serde_json::json!({"length": 12, "format": "base64"})).unwrap();
        assert_eq!(response["value"].as_str().unwrap().len(), 16);
        let response = invoke(
            "deriveKey",
            serde_json::json!({"password": "passwd", "salt": "c2FsdA==", "saltFormat": "base64", "iterations": 1, "keySize": "128", "keyFormat": "hex"}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"key": "55ac046e56e3089fec1691c22544b605", "error": null})
        );
        let response = invoke(
            "convert",
            serde_json::json!({
                "direction": "decrypt", "mode": "cbc", "key": "00", "keyFormat": "hex", "iv": "", "ivFormat": "hex",
                "input": "AA==", "plaintextFormat": "text", "ciphertextFormat": "base64"
            }),
        )
        .unwrap();
        assert_eq!(
            response["error"],
            serde_json::json!({"key": "KeyLength", "args": ["1"]})
        );
    }
}
