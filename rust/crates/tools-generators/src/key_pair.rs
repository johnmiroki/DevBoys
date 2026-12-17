use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use ed25519_dalek::SigningKey;
use p256::pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding};
use rand::TryRng;
use rand::rngs::SysRng;
use rsa::traits::{PrivateKeyParts, PublicKeyParts};
use rsa::{Generate, PrivateKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "KeyPairGenerator",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E745}'),
        strings: "KeyPairGenerator",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "generate" => call(payload, |r: GenerateRequest| Ok(generate(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum KeyAlgorithm {
    #[value(name = "rsa2048")]
    Rsa2048,
    #[value(name = "rsa3072")]
    Rsa3072,
    #[value(name = "rsa4096")]
    Rsa4096,
    #[value(name = "ecdsa-p256")]
    EcdsaP256,
    #[value(name = "ecdsa-p384")]
    EcdsaP384,
    #[default]
    #[value(name = "ed25519")]
    Ed25519,
    #[value(name = "x25519")]
    X25519,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum KeyFormat {
    /// PKCS#8 private key and SubjectPublicKeyInfo public key, PEM encoded.
    #[default]
    #[value(name = "pem")]
    Pem,
    /// OpenSSH private key file and authorized_keys public key line.
    #[value(name = "openssh")]
    OpenSsh,
    /// Base64 keys as `wg genkey` and `wg pubkey` print them (X25519 only).
    #[value(name = "wireguard")]
    WireGuard,
}

impl KeyAlgorithm {
    pub fn supports(self, format: KeyFormat) -> bool {
        match format {
            KeyFormat::Pem => true,
            KeyFormat::OpenSsh => self != KeyAlgorithm::X25519,
            KeyFormat::WireGuard => self == KeyAlgorithm::X25519,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    #[serde(default)]
    pub algorithm: KeyAlgorithm,
    #[serde(default)]
    pub format: KeyFormat,
    #[serde(default)]
    pub comment: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResponse {
    pub private_key: String,
    pub public_key: String,
    /// `UnsupportedFormat` or `GenerationFailed`.
    pub error: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct KeyPair {
    pub private_key: String,
    pub public_key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPairError {
    UnsupportedFormat,
    GenerationFailed,
}

impl KeyPairError {
    pub fn resource_key(self) -> &'static str {
        match self {
            KeyPairError::UnsupportedFormat => "UnsupportedFormat",
            KeyPairError::GenerationFailed => "GenerationFailed",
        }
    }
}

pub fn generate(request: &GenerateRequest) -> GenerateResponse {
    match generate_key_pair(request.algorithm, request.format, &request.comment) {
        Ok(pair) => GenerateResponse {
            private_key: pair.private_key,
            public_key: pair.public_key,
            error: None,
        },
        Err(error) => GenerateResponse {
            private_key: String::new(),
            public_key: String::new(),
            error: Some(error.resource_key()),
        },
    }
}

pub fn generate_key_pair(algorithm: KeyAlgorithm, format: KeyFormat, comment: &str) -> Result<KeyPair, KeyPairError> {
    if !algorithm.supports(format) {
        return Err(KeyPairError::UnsupportedFormat);
    }
    let failed = |_| KeyPairError::GenerationFailed;
    match algorithm {
        KeyAlgorithm::Rsa2048 => rsa_key_pair(2048, format, comment),
        KeyAlgorithm::Rsa3072 => rsa_key_pair(3072, format, comment),
        KeyAlgorithm::Rsa4096 => rsa_key_pair(4096, format, comment),
        KeyAlgorithm::EcdsaP256 => {
            let secret = p256::SecretKey::try_generate_from_rng(&mut SysRng).map_err(failed)?;
            match format {
                KeyFormat::OpenSsh => Ok(ecdsa_openssh(
                    "nistp256",
                    &secret.public_key().to_sec1_bytes(),
                    &secret.to_bytes(),
                    comment,
                )),
                _ => pem_pair(&secret, &secret.public_key()),
            }
        }
        KeyAlgorithm::EcdsaP384 => {
            let secret = p384::SecretKey::try_generate_from_rng(&mut SysRng).map_err(failed)?;
            match format {
                KeyFormat::OpenSsh => Ok(ecdsa_openssh(
                    "nistp384",
                    &secret.public_key().to_sec1_bytes(),
                    &secret.to_bytes(),
                    comment,
                )),
                _ => pem_pair(&secret, &secret.public_key()),
            }
        }
        KeyAlgorithm::Ed25519 => {
            let seed = random_bytes().map_err(failed)?;
            ed25519_key_pair(&seed, format, comment)
        }
        KeyAlgorithm::X25519 => {
            let private = clamp(random_bytes().map_err(failed)?);
            Ok(x25519_key_pair(&private, format))
        }
    }
}

fn random_bytes() -> Result<[u8; 32], rand::rngs::SysError> {
    let mut bytes = [0u8; 32];
    SysRng.try_fill_bytes(&mut bytes)?;
    Ok(bytes)
}

fn pem_pair(private: &impl EncodePrivateKey, public: &impl EncodePublicKey) -> Result<KeyPair, KeyPairError> {
    let private_key = private
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|_| KeyPairError::GenerationFailed)?;
    let public_key = public
        .to_public_key_pem(LineEnding::LF)
        .map_err(|_| KeyPairError::GenerationFailed)?;
    Ok(KeyPair {
        private_key: private_key.to_string(),
        public_key,
    })
}

fn rsa_key_pair(bits: usize, format: KeyFormat, comment: &str) -> Result<KeyPair, KeyPairError> {
    let key = PrivateKey::new(&mut SysRng, bits).map_err(|_| KeyPairError::GenerationFailed)?;
    match format {
        KeyFormat::OpenSsh => rsa_openssh(&key, comment),
        _ => pem_pair(&key, key.as_public_key()),
    }
}

fn rsa_openssh(key: &PrivateKey, comment: &str) -> Result<KeyPair, KeyPairError> {
    let [p, q] = key.primes() else {
        return Err(KeyPairError::GenerationFailed);
    };
    let iqmp = key.crt_coefficient().ok_or(KeyPairError::GenerationFailed)?;
    let n = key.n_bytes();
    let e = key.e_bytes();
    let mut public = SshWriter::default();
    public.string(b"ssh-rsa").mpint(&e).mpint(&n);
    let mut private = SshWriter::default();
    private
        .string(b"ssh-rsa")
        .mpint(&n)
        .mpint(&e)
        .mpint(&key.d().to_be_bytes())
        .mpint(&iqmp.to_be_bytes())
        .mpint(&p.to_be_bytes())
        .mpint(&q.to_be_bytes());
    Ok(openssh_pair("ssh-rsa", &public.0, &private.0, comment))
}

fn ecdsa_openssh(curve: &str, public_point: &[u8], scalar: &[u8], comment: &str) -> KeyPair {
    let key_type = format!("ecdsa-sha2-{curve}");
    let mut public = SshWriter::default();
    public
        .string(key_type.as_bytes())
        .string(curve.as_bytes())
        .string(public_point);
    let mut private = SshWriter::default();
    private
        .string(key_type.as_bytes())
        .string(curve.as_bytes())
        .string(public_point)
        .mpint(scalar);
    openssh_pair(&key_type, &public.0, &private.0, comment)
}

pub fn ed25519_key_pair(seed: &[u8; 32], format: KeyFormat, comment: &str) -> Result<KeyPair, KeyPairError> {
    let signing = SigningKey::from_bytes(seed);
    let verifying = signing.verifying_key();
    match format {
        KeyFormat::OpenSsh => {
            let public_bytes = verifying.to_bytes();
            let mut public = SshWriter::default();
            public.string(b"ssh-ed25519").string(&public_bytes);
            let mut private = SshWriter::default();
            private
                .string(b"ssh-ed25519")
                .string(&public_bytes)
                .string(&[seed.as_slice(), public_bytes.as_slice()].concat());
            Ok(openssh_pair("ssh-ed25519", &public.0, &private.0, comment))
        }
        _ => pem_pair(&signing, &verifying),
    }
}

const X25519_PKCS8_PREFIX: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x04, 0x22, 0x04, 0x20,
];
const X25519_SPKI_PREFIX: [u8; 12] = [0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x03, 0x21, 0x00];

pub fn clamp(mut scalar: [u8; 32]) -> [u8; 32] {
    scalar[0] &= 248;
    scalar[31] &= 127;
    scalar[31] |= 64;
    scalar
}

pub fn x25519_public_key(private: &[u8; 32]) -> [u8; 32] {
    x25519_dalek::x25519(*private, x25519_dalek::X25519_BASEPOINT_BYTES)
}

pub fn x25519_key_pair(private: &[u8; 32], format: KeyFormat) -> KeyPair {
    let public = x25519_public_key(private);
    match format {
        KeyFormat::WireGuard => KeyPair {
            private_key: STANDARD.encode(private),
            public_key: STANDARD.encode(public),
        },
        _ => KeyPair {
            private_key: pem("PRIVATE KEY", &[X25519_PKCS8_PREFIX.as_slice(), private].concat()),
            public_key: pem("PUBLIC KEY", &[X25519_SPKI_PREFIX.as_slice(), &public].concat()),
        },
    }
}

fn pem(label: &str, der: &[u8]) -> String {
    armor(label, der, 64)
}

fn armor(label: &str, bytes: &[u8], width: usize) -> String {
    let encoded = STANDARD.encode(bytes);
    let mut text = format!("-----BEGIN {label}-----\n");
    for line in encoded.as_bytes().chunks(width) {
        text.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
        text.push('\n');
    }
    text.push_str(&format!("-----END {label}-----\n"));
    text
}

#[derive(Default)]
struct SshWriter(Vec<u8>);

impl SshWriter {
    fn uint32(&mut self, value: u32) -> &mut Self {
        self.0.extend_from_slice(&value.to_be_bytes());
        self
    }

    fn string(&mut self, bytes: &[u8]) -> &mut Self {
        self.uint32(u32::try_from(bytes.len()).expect("SSH fields are shorter than 4 GiB"));
        self.0.extend_from_slice(bytes);
        self
    }

    fn mpint(&mut self, big_endian: &[u8]) -> &mut Self {
        let start = big_endian.iter().position(|&b| b != 0).unwrap_or(big_endian.len());
        let magnitude = &big_endian[start..];
        if magnitude.first().is_some_and(|&b| b & 0x80 != 0) {
            self.string(&[&[0u8], magnitude].concat())
        } else {
            self.string(magnitude)
        }
    }
}

/// Unencrypted `openssh-key-v1` container as described in OpenSSH's PROTOCOL.key.
fn openssh_pair(key_type: &str, public_blob: &[u8], private_fields: &[u8], comment: &str) -> KeyPair {
    let check = rand::random::<u32>();
    let mut section = SshWriter::default();
    section.uint32(check).uint32(check);
    section.0.extend_from_slice(private_fields);
    section.string(comment.as_bytes());
    let mut padding = 1u8;
    while section.0.len() % 8 != 0 {
        section.0.push(padding);
        padding += 1;
    }

    let mut container = SshWriter(b"openssh-key-v1\0".to_vec());
    container
        .string(b"none")
        .string(b"none")
        .string(b"")
        .uint32(1)
        .string(public_blob)
        .string(&section.0);

    let encoded_public = STANDARD.encode(public_blob);
    let public_key = if comment.is_empty() {
        format!("{key_type} {encoded_public}")
    } else {
        format!("{key_type} {encoded_public} {comment}")
    };
    KeyPair {
        private_key: armor("OPENSSH PRIVATE KEY", &container.0, 70),
        public_key,
    }
}

/// Generate an RSA, ECDSA, Ed25519 or X25519 (WireGuard) key pair and print the private key, then the public key.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Key algorithm.
    #[arg(short, long, value_enum, ignore_case = true, default_value_t)]
    algorithm: KeyAlgorithm,
    /// Output format: pem (PKCS#8 private and SPKI public), openssh (not for x25519) or wireguard (x25519 only).
    #[arg(short, long, value_enum, ignore_case = true, default_value_t)]
    format: KeyFormat,
    /// Comment stored in OpenSSH keys and appended to the OpenSSH public key line.
    #[arg(short, long, default_value = "")]
    comment: String,
    /// Print a compact JSON object {"privateKey": ..., "publicKey": ...} instead of the two keys as text.
    #[arg(short, long, action = clap::ArgAction::SetTrue)]
    json: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    match generate_key_pair(args.algorithm, args.format, &args.comment) {
        Ok(pair) => {
            println!("{}", render(&pair, args.json));
            Ok(0)
        }
        Err(KeyPairError::UnsupportedFormat) => {
            eprintln!(
                "The {:?} format is not available for {:?} keys.",
                args.format, args.algorithm
            );
            Ok(-1)
        }
        Err(KeyPairError::GenerationFailed) => {
            eprintln!("The key pair could not be generated.");
            Ok(-1)
        }
    }
}

fn render(pair: &KeyPair, json: bool) -> String {
    if json {
        serde_json::json!({"privateKey": pair.private_key, "publicKey": pair.public_key}).to_string()
    } else {
        format!("{}\n{}", pair.private_key.trim_end(), pair.public_key.trim_end())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    fn array(text: &str) -> [u8; 32] {
        hex(text).try_into().unwrap()
    }

    /// RFC 7748 section 6.1: Alice's and Bob's private keys and the public keys derived from them.
    const RFC7748: [(&str, &str); 2] = [
        (
            "77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a",
            "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a",
        ),
        (
            "5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb",
            "de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f",
        ),
    ];

    #[test]
    fn x25519_public_keys_match_rfc7748() {
        for (private, public) in RFC7748 {
            assert_eq!(x25519_public_key(&array(private)), array(public));
            assert_eq!(x25519_public_key(&clamp(array(private))), array(public));
        }
    }

    /// Expected private key: RFC 7748 Alice's scalar clamped as decodeScalar25519 does, Base64 encoded with python3.
    #[test]
    fn wireguard_keys_are_base64_of_clamped_scalar_and_public_key() {
        let private = clamp(array(RFC7748[0].0));
        let pair = x25519_key_pair(&private, KeyFormat::WireGuard);
        assert_eq!(pair.private_key, "cAdtCnMYpX08FsFyUbJmRd9ML4frwJkqsXf7pR25LGo=");
        assert_eq!(pair.public_key, STANDARD.encode(array(RFC7748[0].1)));
        assert_eq!(pair.public_key, "hSDwCYkwp1R0i33ctD73Wg2/Og0mOBr066SpjqqbTmo=");
    }

    #[test]
    fn generated_wireguard_private_keys_are_clamped() {
        for _ in 0..16 {
            let pair = generate_key_pair(KeyAlgorithm::X25519, KeyFormat::WireGuard, "").unwrap();
            let private: [u8; 32] = STANDARD.decode(&pair.private_key).unwrap().try_into().unwrap();
            assert_eq!(clamp(private), private);
            assert_eq!(pair.public_key, STANDARD.encode(x25519_public_key(&private)));
        }
    }

    #[test]
    fn unsupported_combinations_are_rejected() {
        assert_eq!(
            generate_key_pair(KeyAlgorithm::X25519, KeyFormat::OpenSsh, ""),
            Err(KeyPairError::UnsupportedFormat)
        );
        assert_eq!(
            generate_key_pair(KeyAlgorithm::Ed25519, KeyFormat::WireGuard, ""),
            Err(KeyPairError::UnsupportedFormat)
        );
        let response = invoke(
            "generate",
            serde_json::json!({"algorithm": "x25519", "format": "openSsh"}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"privateKey": "", "publicKey": "", "error": "UnsupportedFormat"})
        );
    }

    /// RFC 8032 section 7.1, TEST 1.
    const RFC8032_SECRET: &str = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60";
    const RFC8032_PUBLIC: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

    #[test]
    fn ed25519_rfc8032_key_in_openssh_and_spki() {
        let public = hex(RFC8032_PUBLIC);
        let mut blob = vec![0, 0, 0, 11];
        blob.extend_from_slice(b"ssh-ed25519");
        blob.extend_from_slice(&[0, 0, 0, 32]);
        blob.extend_from_slice(&public);
        let ssh = ed25519_key_pair(&array(RFC8032_SECRET), KeyFormat::OpenSsh, "test").unwrap();
        assert_eq!(ssh.public_key, format!("ssh-ed25519 {} test", STANDARD.encode(&blob)));

        let spki = [hex("302a300506032b6570032100"), public].concat();
        let pem_pair = ed25519_key_pair(&array(RFC8032_SECRET), KeyFormat::Pem, "").unwrap();
        assert_eq!(pem_pair.public_key, pem("PUBLIC KEY", &spki));

        if let Some(derived) = openssl_public_key(&pem_pair.private_key) {
            assert_eq!(derived, pem_pair.public_key);
        }
        if let Some(derived) = ssh_keygen_public_key(&ssh.private_key) {
            assert_eq!(derived, ssh.public_key);
        }
    }

    fn tool_exists(name: &str) -> bool {
        Command::new(name).arg("-h").output().is_ok()
    }

    fn temp_key_file(contents: &str) -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "devboys-keypair-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&path).unwrap();
        file.write_all(contents.as_bytes()).unwrap();
        if !contents.ends_with('\n') {
            file.write_all(b"\n").unwrap();
        }
        path
    }

    fn run_on_key_file(contents: &str, command: impl FnOnce(&Path) -> Command) -> String {
        let path = temp_key_file(contents);
        let output = command(&path).output().unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        // OpenSSL on Windows writes CRLF line endings.
        String::from_utf8(output.stdout).unwrap().replace("\r\n", "\n")
    }

    fn openssl_public_key(private_pem: &str) -> Option<String> {
        if !tool_exists("openssl") {
            eprintln!("openssl not found, skipping");
            return None;
        }
        Some(run_on_key_file(private_pem, |path| {
            let mut command = Command::new("openssl");
            command.arg("pkey").arg("-in").arg(path).arg("-pubout");
            command
        }))
    }

    fn ssh_keygen_public_key(private_key: &str) -> Option<String> {
        // Windows ssh-keygen rejects key files whose ACL it does not consider private.
        if cfg!(windows) || !tool_exists("ssh-keygen") {
            eprintln!("ssh-keygen not found, skipping");
            return None;
        }
        Some(
            run_on_key_file(private_key, |path| {
                let mut command = Command::new("ssh-keygen");
                command.arg("-y").arg("-f").arg(path);
                command
            })
            .trim_end()
            .to_owned(),
        )
    }

    fn ssh_keygen_signature_round_trip(private_key: &str, public_line: &str) {
        // Windows ssh-keygen rejects key files whose ACL it does not consider private.
        if cfg!(windows) || !tool_exists("ssh-keygen") {
            return;
        }
        let key = temp_key_file(private_key);
        let message = std::env::temp_dir().join(format!("{}.msg", key.display()));
        std::fs::write(&message, b"devboys").unwrap();
        let sign = Command::new("ssh-keygen")
            .args(["-Y", "sign", "-n", "file", "-f"])
            .arg(&key)
            .arg(&message)
            .output()
            .unwrap();
        assert!(sign.status.success(), "{}", String::from_utf8_lossy(&sign.stderr));
        let signers = temp_key_file(&format!("signer@devboys {public_line}"));
        let message_input = std::fs::File::open(&message).unwrap();
        let verify = Command::new("ssh-keygen")
            .args(["-Y", "verify", "-n", "file", "-I", "signer@devboys", "-f"])
            .arg(&signers)
            .args(["-s"])
            .arg(format!("{}.sig", message.display()))
            .stdin(message_input)
            .output()
            .unwrap();
        for path in [
            key,
            signers,
            message.clone(),
            PathBuf::from(format!("{}.sig", message.display())),
        ] {
            std::fs::remove_file(path).unwrap();
        }
        assert!(verify.status.success(), "{}", String::from_utf8_lossy(&verify.stderr));
    }

    fn without_comment(line: &str) -> String {
        line.split(' ').take(2).collect::<Vec<_>>().join(" ")
    }

    fn check_with_reference_tools(algorithm: KeyAlgorithm, expected_type: &str) {
        let pem_pair = generate_key_pair(algorithm, KeyFormat::Pem, "").unwrap();
        assert!(pem_pair.private_key.starts_with("-----BEGIN PRIVATE KEY-----\n"));
        assert!(pem_pair.public_key.starts_with("-----BEGIN PUBLIC KEY-----\n"));
        if let Some(derived) = openssl_public_key(&pem_pair.private_key) {
            assert_eq!(derived, pem_pair.public_key, "{algorithm:?}");
        }

        if algorithm == KeyAlgorithm::X25519 {
            return;
        }
        let ssh = generate_key_pair(algorithm, KeyFormat::OpenSsh, "me@devboys").unwrap();
        assert!(ssh.private_key.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----\n"));
        assert!(ssh.public_key.starts_with(&format!("{expected_type} ")));
        assert!(ssh.public_key.ends_with(" me@devboys"));
        if let Some(derived) = ssh_keygen_public_key(&ssh.private_key) {
            assert_eq!(
                without_comment(&derived),
                without_comment(&ssh.public_key),
                "{algorithm:?}"
            );
        }
        ssh_keygen_signature_round_trip(&ssh.private_key, &ssh.public_key);
    }

    #[test]
    fn rsa_2048_keys_parse_with_openssl_and_ssh_keygen() {
        check_with_reference_tools(KeyAlgorithm::Rsa2048, "ssh-rsa");
    }

    #[test]
    fn ecdsa_p256_keys_parse_with_openssl_and_ssh_keygen() {
        check_with_reference_tools(KeyAlgorithm::EcdsaP256, "ecdsa-sha2-nistp256");
    }

    #[test]
    fn ecdsa_p384_keys_parse_with_openssl_and_ssh_keygen() {
        check_with_reference_tools(KeyAlgorithm::EcdsaP384, "ecdsa-sha2-nistp384");
    }

    #[test]
    fn ed25519_keys_parse_with_openssl_and_ssh_keygen() {
        check_with_reference_tools(KeyAlgorithm::Ed25519, "ssh-ed25519");
    }

    #[test]
    fn x25519_pem_keys_parse_with_openssl() {
        check_with_reference_tools(KeyAlgorithm::X25519, "");
    }

    /// `openssl pkey -in x25519.pem -pubout` derives the SPKI public key from the RFC 7748 Alice private key.
    #[test]
    fn x25519_pem_of_rfc7748_key() {
        let pair = x25519_key_pair(&array(RFC7748[0].0), KeyFormat::Pem);
        assert_eq!(
            pair.public_key,
            pem(
                "PUBLIC KEY",
                &[hex("302a300506032b656e032100"), hex(RFC7748[0].1)].concat()
            )
        );
        if let Some(derived) = openssl_public_key(&pair.private_key) {
            assert_eq!(derived, pair.public_key);
        }
    }

    #[test]
    fn mpint_encoding_follows_rfc4251_examples() {
        let encode = |bytes: &[u8]| {
            let mut writer = SshWriter::default();
            writer.mpint(bytes);
            writer.0
        };
        assert_eq!(encode(&[]), hex("00000000"));
        assert_eq!(encode(&hex("0009a378f9b2e332a7")), hex("0000000809a378f9b2e332a7"));
        assert_eq!(encode(&hex("80")), hex("000000020080"));
    }

    #[test]
    fn gui_generates_requested_format() {
        let response = invoke(
            "generate",
            serde_json::json!({"algorithm": "ecdsaP256", "format": "openSsh", "comment": "c"}),
        )
        .unwrap();
        assert!(response["privateKey"].as_str().unwrap().contains("OPENSSH PRIVATE KEY"));
        assert!(
            response["publicKey"]
                .as_str()
                .unwrap()
                .starts_with("ecdsa-sha2-nistp256 ")
        );
        assert!(response["error"].is_null());
    }

    #[derive(Debug, clap::Parser)]
    struct TestCli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_parses_options_and_renders_json() {
        use clap::Parser;
        let cli = TestCli::try_parse_from(["keypair", "-a", "x25519", "-f", "wireguard", "--json"]).unwrap();
        let pair = generate_key_pair(cli.args.algorithm, cli.args.format, &cli.args.comment).unwrap();
        let rendered: Value = serde_json::from_str(&render(&pair, cli.args.json)).unwrap();
        assert_eq!(rendered["privateKey"], pair.private_key);
        assert_eq!(rendered["publicKey"], pair.public_key);
        let text = render(&pair, false);
        assert_eq!(text, format!("{}\n{}", pair.private_key, pair.public_key));
    }
}
