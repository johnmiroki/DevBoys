use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use base64::Engine;
use blake2::Blake2b512;
use crc::{CRC_32_ISCSI, CRC_32_ISO_HDLC, CRC_64_XZ, Crc};
use devtoys_api::{BinaryInput, Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use hmac::digest::{FixedOutput, Update};
use hmac::{Hmac, KeyInit, SimpleHmac};
use md5::Md5;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::Sha1;
use sha2::{Sha256, Sha384, Sha512};
use sha3::{Sha3_224, Sha3_256, Sha3_384, Sha3_512};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "HashAndChecksumGenerator",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0125}'),
        strings: "HashAndChecksumGenerator",
        accepted_data_types: &[data_types::TEXT, data_types::FILE],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "hash" => call(payload, |r: HashRequest| Ok(hash(&r))),
        "verify" => call(payload, |r: VerifyRequest| {
            Ok(VerifyResponse {
                verification: verify_checksum(&r.hash, &r.checksum, r.encoding),
            })
        }),
        _ => unknown_operation(op),
    }
}

const BUFFER_SIZE: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum HashAlgorithm {
    #[default]
    #[value(name = "md5")]
    Md5,
    #[value(name = "sha1")]
    Sha1,
    #[value(name = "sha256")]
    Sha256,
    #[value(name = "sha384")]
    Sha384,
    #[value(name = "sha512")]
    Sha512,
    #[serde(rename = "sha3-224")]
    #[value(name = "sha3-224")]
    Sha3_224,
    #[serde(rename = "sha3-256")]
    #[value(name = "sha3-256")]
    Sha3_256,
    #[serde(rename = "sha3-384")]
    #[value(name = "sha3-384")]
    Sha3_384,
    #[serde(rename = "sha3-512")]
    #[value(name = "sha3-512")]
    Sha3_512,
    /// BLAKE2b with a 512-bit digest.
    #[serde(rename = "blake2b")]
    #[value(name = "blake2b")]
    Blake2b,
    /// BLAKE3 with its default 256-bit output.
    #[serde(rename = "blake3")]
    #[value(name = "blake3")]
    Blake3,
    /// CRC-32/ISO-HDLC, the CRC of zip, gzip, PNG and Ethernet.
    #[serde(rename = "crc32")]
    #[value(name = "crc32")]
    Crc32,
    /// CRC-32/ISCSI (Castagnoli).
    #[serde(rename = "crc32c")]
    #[value(name = "crc32c")]
    Crc32c,
    /// CRC-64/XZ, the CRC of xz and 7-Zip (Go's `crc64.ECMA` table).
    #[serde(rename = "crc64")]
    #[value(name = "crc64")]
    Crc64,
}

impl HashAlgorithm {
    pub fn supports_hmac(self) -> bool {
        !matches!(
            self,
            HashAlgorithm::Blake3 | HashAlgorithm::Crc32 | HashAlgorithm::Crc32c | HashAlgorithm::Crc64
        )
    }
}

/// CRCs are encoded as their value in big-endian byte order, which is how check values are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum OutputEncoding {
    #[default]
    Hex,
    Base64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum HashInput {
    Text { text: String },
    Binary(BinaryInput),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HashRequest {
    pub input: HashInput,
    #[serde(default)]
    pub algorithm: HashAlgorithm,
    #[serde(default)]
    pub uppercase: bool,
    #[serde(default)]
    pub hmac_secret_key: String,
    #[serde(default)]
    pub checksum: String,
    #[serde(default)]
    pub encoding: OutputEncoding,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HashResponse {
    pub hash: String,
    /// Read or hashing failure, shown by the original in place of the hash.
    pub error: Option<String>,
    pub verification: Option<ChecksumVerification>,
}

/// Compares an already computed hash, so that editing the checksum does not hash the input again.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyRequest {
    pub hash: String,
    pub checksum: String,
    #[serde(default)]
    pub encoding: OutputEncoding,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VerifyResponse {
    pub verification: Option<ChecksumVerification>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChecksumVerification {
    pub matches: bool,
    /// `HashesMatch` or `HashesMismatch`.
    pub message: &'static str,
}

pub fn hash(request: &HashRequest) -> HashResponse {
    let secret = request.hmac_secret_key.as_str();
    let result = match &request.input {
        HashInput::Text { text } => {
            compute_digest(request.algorithm, secret, text.as_bytes()).map_err(|e| e.to_string())
        }
        HashInput::Binary(BinaryInput::Path { path }) => File::open(path)
            .and_then(|file| compute_digest(request.algorithm, secret, file))
            .map_err(|e| e.to_string()),
        HashInput::Binary(binary) => binary
            .read()
            .map_err(|e| e.to_string())
            .and_then(|bytes| compute_digest(request.algorithm, secret, bytes.as_slice()).map_err(|e| e.to_string())),
    };
    let (hash, error) = match result {
        Ok(digest) => (encode_digest(&digest, request.encoding, request.uppercase), None),
        Err(message) => (String::new(), Some(message)),
    };
    let verification = verify_checksum(&hash, &request.checksum, request.encoding);
    HashResponse {
        hash,
        error,
        verification,
    }
}

/// The info bar of the original appears only when both the hash and the checksum to compare are non-empty.
/// Hexadecimal compares case-insensitively; Base64 is case-sensitive.
pub fn verify_checksum(hash: &str, checksum: &str, encoding: OutputEncoding) -> Option<ChecksumVerification> {
    if hash.is_empty() || checksum.is_empty() {
        return None;
    }
    let matches = checksums_match(hash, checksum, encoding);
    Some(ChecksumVerification {
        matches,
        message: if matches { "HashesMatch" } else { "HashesMismatch" },
    })
}

fn checksums_match(hash: &str, checksum: &str, encoding: OutputEncoding) -> bool {
    match encoding {
        OutputEncoding::Hex => hash.eq_ignore_ascii_case(checksum),
        OutputEncoding::Base64 => hash == checksum,
    }
}

fn apply_casing(hex: String, uppercase: bool) -> String {
    if uppercase { hex } else { hex.to_ascii_lowercase() }
}

pub fn encode_digest(digest: &[u8], encoding: OutputEncoding, uppercase: bool) -> String {
    match encoding {
        OutputEncoding::Hex => apply_casing(to_upper_hex(digest), uppercase),
        OutputEncoding::Base64 => base64::engine::general_purpose::STANDARD.encode(digest),
    }
}

/// Error message of a secret key given to an algorithm without HMAC; also the i18n key the page shows.
pub const HMAC_NOT_SUPPORTED: &str = "HmacNotSupported";

/// Returns the uppercase hexadecimal hash, as .NET's `BitConverter.ToString` does. An empty secret means no HMAC.
pub fn compute_hash(algorithm: HashAlgorithm, hmac_secret_key: &str, reader: impl Read) -> io::Result<String> {
    compute_digest(algorithm, hmac_secret_key, reader).map(|digest| to_upper_hex(&digest))
}

pub fn compute_digest(algorithm: HashAlgorithm, hmac_secret_key: &str, reader: impl Read) -> io::Result<Vec<u8>> {
    let key = hmac_secret_key.as_bytes();
    let hmac = !key.is_empty();
    if hmac && !algorithm.supports_hmac() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, HMAC_NOT_SUPPORTED));
    }
    let hasher: Box<dyn Hasher> = match algorithm {
        HashAlgorithm::Md5 if hmac => Box::new(new_hmac::<Md5>(key)),
        HashAlgorithm::Sha1 if hmac => Box::new(new_hmac::<Sha1>(key)),
        HashAlgorithm::Sha256 if hmac => Box::new(new_hmac::<Sha256>(key)),
        HashAlgorithm::Sha384 if hmac => Box::new(new_hmac::<Sha384>(key)),
        HashAlgorithm::Sha512 if hmac => Box::new(new_hmac::<Sha512>(key)),
        HashAlgorithm::Sha3_224 if hmac => Box::new(new_simple_hmac::<Sha3_224>(key)),
        HashAlgorithm::Sha3_256 if hmac => Box::new(new_simple_hmac::<Sha3_256>(key)),
        HashAlgorithm::Sha3_384 if hmac => Box::new(new_simple_hmac::<Sha3_384>(key)),
        HashAlgorithm::Sha3_512 if hmac => Box::new(new_simple_hmac::<Sha3_512>(key)),
        HashAlgorithm::Blake2b if hmac => Box::new(new_simple_hmac::<Blake2b512>(key)),
        HashAlgorithm::Md5 => Box::new(Md5::default()),
        HashAlgorithm::Sha1 => Box::new(Sha1::default()),
        HashAlgorithm::Sha256 => Box::new(Sha256::default()),
        HashAlgorithm::Sha384 => Box::new(Sha384::default()),
        HashAlgorithm::Sha512 => Box::new(Sha512::default()),
        HashAlgorithm::Sha3_224 => Box::new(Sha3_224::default()),
        HashAlgorithm::Sha3_256 => Box::new(Sha3_256::default()),
        HashAlgorithm::Sha3_384 => Box::new(Sha3_384::default()),
        HashAlgorithm::Sha3_512 => Box::new(Sha3_512::default()),
        HashAlgorithm::Blake2b => Box::new(Blake2b512::default()),
        HashAlgorithm::Blake3 => Box::new(Blake3Hasher(blake3::Hasher::new())),
        HashAlgorithm::Crc32 => Box::new(Crc32Hasher(CRC_32.digest())),
        HashAlgorithm::Crc32c => Box::new(Crc32Hasher(CRC_32C.digest())),
        HashAlgorithm::Crc64 => Box::new(Crc64Hasher(CRC_64.digest())),
    };
    feed(hasher, reader)
}

static CRC_32: Crc<u32> = Crc::<u32>::new(&CRC_32_ISO_HDLC);
static CRC_32C: Crc<u32> = Crc::<u32>::new(&CRC_32_ISCSI);
static CRC_64: Crc<u64> = Crc::<u64>::new(&CRC_64_XZ);

struct Blake3Hasher(blake3::Hasher);
struct Crc32Hasher(crc::Digest<'static, u32>);
struct Crc64Hasher(crc::Digest<'static, u64>);

fn new_hmac<D>(key: &[u8]) -> Hmac<D>
where
    D: hmac::EagerHash,
    Hmac<D>: KeyInit,
{
    <Hmac<D> as KeyInit>::new_from_slice(key).expect("HMAC accepts keys of any length")
}

fn new_simple_hmac<D: hmac::digest::Digest + hmac::digest::block_api::BlockSizeUser>(key: &[u8]) -> SimpleHmac<D> {
    <SimpleHmac<D> as KeyInit>::new_from_slice(key).expect("HMAC accepts keys of any length")
}

trait Hasher {
    fn update(&mut self, data: &[u8]);
    fn finish(self: Box<Self>) -> Vec<u8>;
}

impl<T: Update + FixedOutput> Hasher for T {
    fn update(&mut self, data: &[u8]) {
        Update::update(self, data);
    }

    fn finish(self: Box<Self>) -> Vec<u8> {
        self.finalize_fixed().to_vec()
    }
}

impl Hasher for Blake3Hasher {
    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finish(self: Box<Self>) -> Vec<u8> {
        self.0.finalize().as_bytes().to_vec()
    }
}

impl Hasher for Crc32Hasher {
    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finish(self: Box<Self>) -> Vec<u8> {
        self.0.finalize().to_be_bytes().to_vec()
    }
}

impl Hasher for Crc64Hasher {
    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finish(self: Box<Self>) -> Vec<u8> {
        self.0.finalize().to_be_bytes().to_vec()
    }
}

fn feed(mut hasher: Box<dyn Hasher>, mut reader: impl Read) -> io::Result<Vec<u8>> {
    let mut buffer = vec![0u8; BUFFER_SIZE];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buffer[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(hasher.finish())
}

fn to_upper_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum CliHashAlgorithm {
    #[value(name = "none")]
    None,
    #[default]
    #[value(name = "md5")]
    Md5,
    #[value(name = "sha1")]
    Sha1,
    #[value(name = "sha256")]
    Sha256,
    #[value(name = "sha384")]
    Sha384,
    #[value(name = "sha512")]
    Sha512,
    #[value(name = "sha3-224")]
    Sha3_224,
    #[value(name = "sha3-256")]
    Sha3_256,
    #[value(name = "sha3-384")]
    Sha3_384,
    #[value(name = "sha3-512")]
    Sha3_512,
    /// BLAKE2b-512.
    #[value(name = "blake2b")]
    Blake2b,
    /// BLAKE3, 256-bit output.
    #[value(name = "blake3")]
    Blake3,
    /// CRC-32/ISO-HDLC (zip, gzip, PNG).
    #[value(name = "crc32")]
    Crc32,
    /// CRC-32C/ISCSI (Castagnoli).
    #[value(name = "crc32c")]
    Crc32c,
    /// CRC-64/XZ (xz, 7-Zip).
    #[value(name = "crc64")]
    Crc64,
}

impl CliHashAlgorithm {
    fn algorithm(self) -> Option<HashAlgorithm> {
        match self {
            CliHashAlgorithm::None => None,
            CliHashAlgorithm::Md5 => Some(HashAlgorithm::Md5),
            CliHashAlgorithm::Sha1 => Some(HashAlgorithm::Sha1),
            CliHashAlgorithm::Sha256 => Some(HashAlgorithm::Sha256),
            CliHashAlgorithm::Sha384 => Some(HashAlgorithm::Sha384),
            CliHashAlgorithm::Sha512 => Some(HashAlgorithm::Sha512),
            CliHashAlgorithm::Sha3_224 => Some(HashAlgorithm::Sha3_224),
            CliHashAlgorithm::Sha3_256 => Some(HashAlgorithm::Sha3_256),
            CliHashAlgorithm::Sha3_384 => Some(HashAlgorithm::Sha3_384),
            CliHashAlgorithm::Sha3_512 => Some(HashAlgorithm::Sha3_512),
            CliHashAlgorithm::Blake2b => Some(HashAlgorithm::Blake2b),
            CliHashAlgorithm::Blake3 => Some(HashAlgorithm::Blake3),
            CliHashAlgorithm::Crc32 => Some(HashAlgorithm::Crc32),
            CliHashAlgorithm::Crc32c => Some(HashAlgorithm::Crc32c),
            CliHashAlgorithm::Crc64 => Some(HashAlgorithm::Crc64),
        }
    }
}

/// Calculate hash from text or binary data.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Text or path to a file to hash ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// The type of hash to generate.
    #[arg(short, long, value_enum, ignore_case = true, default_value_t)]
    algorithm: CliHashAlgorithm,
    /// Whether the generated hash should be in uppercase or not.
    #[arg(short, long, num_args = 0..=1, default_value_t = false, default_missing_value = "true", action = clap::ArgAction::Set)]
    uppercase: bool,
    /// Secret key to use to generate a HMAC hash (not available for BLAKE3 and the CRCs).
    #[arg(short = 'm', long = "hmac")]
    hmac: Option<String>,
    /// How the hash is written: hexadecimal or Base64 (CRCs as big-endian bytes).
    #[arg(short, long, value_enum, ignore_case = true, default_value_t)]
    encoding: OutputEncoding,
    /// A text or file containing a checksum to verify data integrity.
    #[arg(short, long)]
    checksum: Option<String>,
    /// Hides the progress of the hashing operation.
    #[arg(short, long, num_args = 0..=1, default_value_t = false, default_missing_value = "true", action = clap::ArgAction::Set)]
    silent: bool,
}

pub struct CliOutcome {
    pub exit_code: i32,
    pub stdout: Option<String>,
    pub stderr: Option<String>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let outcome = execute(&args);
    if let Some(text) = &outcome.stdout {
        println!("{text}");
    }
    if let Some(text) = &outcome.stderr {
        eprintln!("{text}");
    }
    Ok(outcome.exit_code)
}

pub fn execute(args: &Args) -> CliOutcome {
    let failure = |stderr: Option<&str>| CliOutcome {
        exit_code: -1,
        stdout: None,
        stderr: stderr.map(str::to_owned),
    };
    let Some(algorithm) = args.algorithm.algorithm() else {
        return failure(None);
    };
    let secret = args.hmac.as_deref().unwrap_or_default();
    let digest = if Path::new(&args.input).is_file() {
        let Ok(file) = File::open(&args.input) else {
            return failure(Some("Please specify an input text or an input file"));
        };
        compute_digest(algorithm, secret, file)
    } else {
        let Ok(input) = cli::read_input_bytes(&args.input) else {
            return failure(Some("Please specify an input text or an input file"));
        };
        compute_digest(algorithm, secret, input.as_slice())
    };
    let digest = match digest {
        Ok(digest) => digest,
        Err(e) if e.to_string() == HMAC_NOT_SUPPORTED => {
            return failure(Some("This algorithm does not support HMAC"));
        }
        Err(_) => return failure(None),
    };
    let hash = encode_digest(&digest, args.encoding, true);

    if let Some(checksum) = &args.checksum {
        let matches =
            cli::read_input_text(checksum).is_ok_and(|expected| checksums_match(&hash, &expected, args.encoding));
        return CliOutcome {
            exit_code: if matches { 0 } else { -1 },
            stdout: Some(if matches { "OK" } else { "FAILED" }.to_owned()),
            stderr: None,
        };
    }

    CliOutcome {
        exit_code: 0,
        stdout: Some(encode_digest(&digest, args.encoding, args.uppercase)),
        stderr: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    const LOREM: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. Nam cursus nec metus vel sagittis. Donec auctor nulla tortor. Praesent pretium, nunc vel porttitor tempor, metus eros pharetra orci, vitae lobortis ligula massa eu libero. Maecenas faucibus dolor ante, non ullamcorper urna blandit nec. Maecenas at pulvinar neque, a fermentum sapien. Curabitur mattis massa leo, a hendrerit lectus condimentum eget. Etiam nec scelerisque tellus. Quisque ligula erat, porttitor quis mi id, vehicula feugiat est.";

    fn test_data(name: &str) -> String {
        format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))
    }

    fn hash_text(algorithm: HashAlgorithm, text: &str) -> String {
        compute_hash(algorithm, "", text.as_bytes()).unwrap()
    }

    fn assert_hashes(algorithm: HashAlgorithm, cases: [(&str, &str); 4], large_file: &str) {
        for (input, expected) in cases {
            assert_eq!(hash_text(algorithm, input), expected, "{algorithm:?} {input:?}");
        }
        let two_mb = vec![1u8; 1024 * 1024 * 2];
        assert_eq!(compute_hash(algorithm, "", two_mb.as_slice()).unwrap(), large_file);
    }

    #[test]
    fn md5() {
        assert_hashes(
            HashAlgorithm::Md5,
            [
                ("", "D41D8CD98F00B204E9800998ECF8427E"),
                (" ", "7215EE9C7D9DC229D2921A40E899EC5F"),
                ("Hello World", "B10A8DB164E0754105B7A99BE72E3FE5"),
                (LOREM, "02868AD2F0787EF5323B221DBD14BAB2"),
            ],
            "9F05E7ADB91551CA82CF646CA371344A",
        );
    }

    #[test]
    fn sha1() {
        assert_hashes(
            HashAlgorithm::Sha1,
            [
                ("", "DA39A3EE5E6B4B0D3255BFEF95601890AFD80709"),
                (" ", "B858CB282617FB0956D960215C8E84D1CCF909C6"),
                ("Hello World", "0A4D55A8D778E5022FAB701977C5D840BBC486D0"),
                (LOREM, "DBFE62B3C0817383AC870AACC61DD016BC599689"),
            ],
            "F613FCBB54EF5E04D50D734FB0457B245833702B",
        );
    }

    #[test]
    fn sha256() {
        assert_hashes(
            HashAlgorithm::Sha256,
            [
                ("", "E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855"),
                (" ", "36A9E7F1C95B82FFB99743E0C5C4CE95D83C9A430AAC59F84EF3CBFAB6145068"),
                (
                    "Hello World",
                    "A591A6D40BF420404A011733CFB7B190D62C65BF0BCDA32B57B277D9AD9F146E",
                ),
                (
                    LOREM,
                    "FD5800A6B0C7EE959AFE2CC011DFD9E9A48E9E4FB80828412F7AFC77A3A97782",
                ),
            ],
            "6D75695D93DEB1BF5805617CFBA166466CF60DC0A99A8014FA58893F358F33B8",
        );
    }

    #[test]
    fn sha384() {
        assert_hashes(
            HashAlgorithm::Sha384,
            [
                (
                    "",
                    "38B060A751AC96384CD9327EB1B1E36A21FDB71114BE07434C0CC7BF63F6E1DA274EDEBFE76F65FBD51AD2F14898B95B",
                ),
                (
                    " ",
                    "588016EB10045DD85834D67D187D6B97858F38C58C690320C4A64E0C2F92EEBD9F1BD74DE256E8268815905159449566",
                ),
                (
                    "Hello World",
                    "99514329186B2F6AE4A1329E7EE6C610A729636335174AC6B740F9028396FCC803D0E93863A7C3D90F86BEEE782F4F3F",
                ),
                (
                    LOREM,
                    "D775DFC327D966FE31F96B82A618A3F41CBB5FD9A05106CCD60F433D8079B8EA67546E6BA0501E29A6C9D6355A11A00C",
                ),
            ],
            "DBC3E43FA05876C686A500F648D815B4CEEE99C1761C58EFB031C8E439884D0C4363C8BC56A9F9AD5343B4E8EFDE6D37",
        );
    }

    #[test]
    fn sha512() {
        assert_hashes(
            HashAlgorithm::Sha512,
            [
                (
                    "",
                    "CF83E1357EEFB8BDF1542850D66D8007D620E4050B5715DC83F4A921D36CE9CE47D0D13C5D85F2B0FF8318D2877EEC2F63B931BD47417A81A538327AF927DA3E",
                ),
                (
                    " ",
                    "F90DDD77E400DFE6A3FCF479B00B1EE29E7015C5BB8CD70F5F15B4886CC339275FF553FC8A053F8DDC7324F45168CFFAF81F8C3AC93996F6536EEF38E5E40768",
                ),
                (
                    "Hello World",
                    "2C74FD17EDAFD80E8447B0D46741EE243B7EB74DD2149A0AB1B9246FB30382F27E853D8585719E0E67CBDA0DAA8F51671064615D645AE27ACB15BFB1447F459B",
                ),
                (
                    LOREM,
                    "9BE8DB4FE9A776337D500BAA2E99A23C41CDEA2E0D0F445EB72DC8C6BEFAADF9FB5FA4C14BA81E93716F24C004477F08ABF684B3E50F0365C63AE602136E56B5",
                ),
            ],
            "417E836E280AEF701556B6135CA4B690819F82B4CF82EAD3B493B5BBC41174B9A868A68F13C90FA1A9DCDCA72BFB6268ABC061C702450BD1F838F59E33E9686D",
        );
    }

    #[test]
    fn hmac_variants() {
        assert_eq!(
            compute_hash(HashAlgorithm::Md5, "secret", "Hello".as_bytes()).unwrap(),
            "F386803B6309719E8ADAD577A10D77C3"
        );
        assert_eq!(
            compute_hash(
                HashAlgorithm::Sha256,
                "key",
                "The quick brown fox jumps over the lazy dog".as_bytes()
            )
            .unwrap(),
            "F7BC83F430538424B13298E6AA6FB143EF4D59A14946175997479DBC2D1A3CD8"
        );
    }

    #[derive(Debug, Parser)]
    struct TestCli {
        #[command(flatten)]
        args: Args,
    }

    fn execute_cli(arguments: &[&str]) -> CliOutcome {
        let cli = TestCli::try_parse_from(std::iter::once("checksum").chain(arguments.iter().copied())).unwrap();
        execute(&cli.args)
    }

    #[test]
    fn cli_hash_text() {
        let outcome = execute_cli(&["-i", "hello", "-s"]);
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(outcome.stdout.as_deref(), Some("5d41402abc4b2a76b9719d911017c592"));
    }

    #[test]
    fn cli_hash_file() {
        let outcome = execute_cli(&["-i", &test_data("File.txt")]);
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(outcome.stdout.as_deref(), Some("3e25960a79dbc69b674cd4ec67a72c62"));
    }

    #[test]
    fn cli_hash_no_algorithm() {
        let outcome = execute_cli(&["-i", "Hello", "--algorithm", "None"]);
        assert_eq!(outcome.exit_code, -1);
        assert!(outcome.stdout.is_none());
    }

    #[test]
    fn cli_hash_uppercase() {
        let outcome = execute_cli(&["-i", "Hello", "-u"]);
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(outcome.stdout.as_deref(), Some("8B1A9953C4611296A827ABF8C47804D7"));
        let outcome = execute_cli(&["-i", "Hello", "--uppercase", "false"]);
        assert_eq!(outcome.stdout.as_deref(), Some("8b1a9953c4611296a827abf8c47804d7"));
    }

    #[test]
    fn cli_hash_hmac() {
        let outcome = execute_cli(&["-i", "Hello", "--hmac", "secret"]);
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(outcome.stdout.as_deref(), Some("f386803b6309719e8adad577a10d77c3"));
    }

    #[test]
    fn cli_hash_checksum() {
        let outcome = execute_cli(&["-i", "Hello", "-c", "8B1A9953C4611296A827ABF8C47804D7"]);
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(outcome.stdout.as_deref(), Some("OK"));

        let outcome = execute_cli(&["-i", "Hello", "-c", "foo"]);
        assert_eq!(outcome.exit_code, -1);
        assert_eq!(outcome.stdout.as_deref(), Some("FAILED"));

        let outcome = execute_cli(&["-i", "Hello", "-c", &test_data("Checksum.txt")]);
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(outcome.stdout.as_deref(), Some("OK"));
    }

    /// Text is hashed as UTF-8 with line endings kept, and the HMAC key is UTF-8 too (HashingHelper.cs:103).
    /// Expected value from `openssl dgst -sha256 -hmac`.
    #[test]
    fn hmac_with_non_ascii_key_and_crlf_text() {
        assert_eq!(
            compute_hash(HashAlgorithm::Sha256, "ké", "héllo 😀\r\n".as_bytes()).unwrap(),
            "2D701A8487ED3765E5E1B18F2592928F1637F10368F8B23FDE79A7A88298F28A"
        );
    }

    /// The original reads a checksum file with `StreamReader`, which drops a UTF-8 byte order mark
    /// (DevToys.Api/Core/OneOfExtensions.cs `ReadAllTextAsync`).
    #[test]
    fn cli_checksum_file_with_utf8_bom_matches() {
        let path = std::env::temp_dir().join(format!("devtoys-checksum-bom-{}.txt", std::process::id()));
        std::fs::write(&path, b"\xEF\xBB\xBF8b1a9953c4611296a827abf8c47804d7").unwrap();
        let outcome = execute_cli(&["-i", "Hello", "-c", path.to_str().unwrap()]);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(outcome.stdout.as_deref(), Some("OK"));
        assert_eq!(outcome.exit_code, 0);
    }

    #[test]
    fn cli_algorithm_names_are_case_insensitive() {
        let outcome = execute_cli(&["-i", "", "-a", "Sha256"]);
        assert_eq!(
            outcome.stdout.as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
    }

    #[test]
    fn gui_hashes_text_and_verifies_checksum() {
        let response = invoke(
            "hash",
            serde_json::json!({
                "input": {"text": "Hello"},
                "algorithm": "md5",
                "uppercase": false,
                "hmacSecretKey": "",
                "checksum": "8B1A9953C4611296A827ABF8C47804D7",
            }),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({
                "hash": "8b1a9953c4611296a827abf8c47804d7",
                "error": null,
                "verification": {"matches": true, "message": "HashesMatch"},
            })
        );
    }

    #[test]
    fn gui_hashes_files_by_path_and_base64() {
        let request = |input| HashRequest {
            input,
            algorithm: HashAlgorithm::Md5,
            uppercase: true,
            hmac_secret_key: String::new(),
            checksum: "nope".into(),
            encoding: OutputEncoding::Hex,
        };
        let by_path = hash(&request(HashInput::Binary(BinaryInput::Path {
            path: test_data("File.txt"),
        })));
        assert_eq!(by_path.hash, "3E25960A79DBC69B674CD4EC67A72C62");
        assert_eq!(
            by_path.verification,
            Some(ChecksumVerification {
                matches: false,
                message: "HashesMismatch"
            })
        );
        let by_base64 = hash(&request(HashInput::Binary(BinaryInput::Base64 {
            base64: "SGVsbG8gd29ybGQ=".into(),
        })));
        assert_eq!(by_base64.hash, "3E25960A79DBC69B674CD4EC67A72C62");
    }

    #[test]
    fn gui_reports_unreadable_file() {
        let response = hash(&HashRequest {
            input: HashInput::Binary(BinaryInput::Path {
                path: test_data("DoesNotExist.txt"),
            }),
            algorithm: HashAlgorithm::Md5,
            uppercase: false,
            hmac_secret_key: String::new(),
            checksum: "abc".into(),
            encoding: OutputEncoding::Hex,
        });
        assert!(response.hash.is_empty());
        assert!(response.error.is_some());
        assert!(response.verification.is_none());
    }

    #[test]
    fn verify_operation_compares_case_insensitively() {
        let response = invoke("verify", serde_json::json!({"hash": "abc", "checksum": "ABD"})).unwrap();
        assert_eq!(
            response,
            serde_json::json!({"verification": {"matches": false, "message": "HashesMismatch"}})
        );
        let response = invoke("verify", serde_json::json!({"hash": "", "checksum": "ABD"})).unwrap();
        assert_eq!(response, serde_json::json!({"verification": null}));
    }

    #[test]
    fn verification_needs_both_values() {
        assert!(verify_checksum("", "abc", OutputEncoding::Hex).is_none());
        assert!(verify_checksum("abc", "", OutputEncoding::Hex).is_none());
        assert!(verify_checksum("abc", "ABC", OutputEncoding::Hex).unwrap().matches);
    }

    fn hex_of(algorithm: HashAlgorithm, secret: &str, input: &[u8]) -> String {
        compute_hash(algorithm, secret, input).unwrap().to_ascii_lowercase()
    }

    /// FIPS 202 examples for "abc" and the empty message (NIST CSRC "SHA3-224/256/384/512" example values),
    /// cross-checked with Python `hashlib.sha3_*`.
    #[test]
    fn sha3_matches_nist_examples() {
        let cases = [
            (
                HashAlgorithm::Sha3_224,
                "e642824c3f8cf24ad09234ee7d3c766fc9a3a5168d0c94ad73b46fdf",
                "6b4e03423667dbb73b6e15454f0eb1abd4597f9a1b078e3f5b5a6bc7",
            ),
            (
                HashAlgorithm::Sha3_256,
                "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532",
                "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a",
            ),
            (
                HashAlgorithm::Sha3_384,
                "ec01498288516fc926459f58e2c6ad8df9b473cb0fc08c2596da7cf0e49be4b298d88cea927ac7f539f1edf228376d25",
                "0c63a75b845e4f7d01107d852e4c2485c51a50aaaa94fc61995e71bbee983a2ac3713831264adb47fb6bd1e058d5f004",
            ),
            (
                HashAlgorithm::Sha3_512,
                "b751850b1a57168a5693cd924b6b096e08f621827444f70d884f5d0240d2712e10e116e9192af3c91a7ec57647e3934057340b4cf408d5a56592f8274eec53f0",
                "a69f73cca23a9ac5c8b567dc185a756e97c982164fe25859e0d1dcc1475c80a615b2123af1f5f94c11e3e9402c3ac558f500199d95b6d3e301758586281dcd26",
            ),
        ];
        for (algorithm, abc, empty) in cases {
            assert_eq!(hex_of(algorithm, "", b"abc"), abc, "{algorithm:?}");
            assert_eq!(hex_of(algorithm, "", b""), empty, "{algorithm:?}");
        }
    }

    /// BLAKE2b-512("abc") from RFC 7693 Appendix A; the empty message from Python `hashlib.blake2b`.
    #[test]
    fn blake2b_matches_rfc_7693() {
        assert_eq!(
            hex_of(HashAlgorithm::Blake2b, "", b"abc"),
            "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d17d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923"
        );
        assert_eq!(
            hex_of(HashAlgorithm::Blake2b, "", b""),
            "786a02f742015903c6c6fd852552d272912f4740e15847618a86e217f71f5419d25e1031afee585313896444934eb04b903a685b1448b755d56f701afe9be2ce"
        );
    }

    /// Official BLAKE3 test vectors (BLAKE3-team/BLAKE3 `test_vectors/test_vectors.json`, `hash` mode, first
    /// 32 bytes). The input is the repeating byte sequence 0..=250.
    #[test]
    fn blake3_matches_official_test_vectors() {
        let cases = [
            (0, "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"),
            (1, "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213"),
            (1023, "10108970eeda3eb932baac1428c7a2163b0e924c9a9e25b35bba72b28f70bd11"),
            (1024, "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7"),
            (1025, "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444"),
            (8192, "aae792484c8efe4f19e2ca7d371d8c467ffb10748d8a5a1ae579948f718a2a63"),
            (
                31744,
                "62b6960e1a44bcc1eb1a611a8d6235b6b4b78f32e7abc4fb4c6cdcce94895c47",
            ),
        ];
        for (length, expected) in cases {
            let input: Vec<u8> = (0..length).map(|i| (i % 251) as u8).collect();
            assert_eq!(hex_of(HashAlgorithm::Blake3, "", &input), expected, "length {length}");
        }
    }

    /// Check values (CRC of the ASCII string "123456789") from the CRC RevEng catalogue:
    /// CRC-32/ISO-HDLC cbf43926, CRC-32/ISCSI e3069283, CRC-64/XZ 995dc9bbdf1939fa.
    #[test]
    fn crcs_match_catalogue_check_values() {
        assert_eq!(hex_of(HashAlgorithm::Crc32, "", b"123456789"), "cbf43926");
        assert_eq!(hex_of(HashAlgorithm::Crc32c, "", b"123456789"), "e3069283");
        assert_eq!(hex_of(HashAlgorithm::Crc64, "", b"123456789"), "995dc9bbdf1939fa");
    }

    /// Python `hmac.new(b"key", message, "sha3_256")` and `hmac.new(b"key", message, hashlib.blake2b)`.
    #[test]
    fn hmac_with_sha3_and_blake2b() {
        let message = b"The quick brown fox jumps over the lazy dog";
        assert_eq!(
            hex_of(HashAlgorithm::Sha3_256, "key", message),
            "8c6e0683409427f8931711b10ca92a506eb1fafa48fadd66d76126f47ac2c333"
        );
        assert_eq!(
            hex_of(HashAlgorithm::Blake2b, "key", message),
            "92294f92c0dfb9b00ec9ae8bd94d7e7d8a036b885a499f149dfe2fd2199394aaaf6b8894a1730cccb2cd050f9bcf5062a38b51b0dab33207f8ef35ae2c9df51b"
        );
    }

    #[test]
    fn hmac_is_refused_for_blake3_and_crcs() {
        for algorithm in [
            HashAlgorithm::Blake3,
            HashAlgorithm::Crc32,
            HashAlgorithm::Crc32c,
            HashAlgorithm::Crc64,
        ] {
            let error = compute_hash(algorithm, "key", b"x".as_slice()).unwrap_err();
            assert_eq!(error.to_string(), HMAC_NOT_SUPPORTED);
        }
    }

    /// Python `base64.b64encode(hashlib.md5(b"Hello").digest())` and of `zlib.crc32(b"123456789")` in big-endian.
    #[test]
    fn gui_base64_output_is_exact_and_verified_case_sensitively() {
        let response = invoke(
            "hash",
            serde_json::json!({
                "input": {"text": "Hello"},
                "algorithm": "md5",
                "uppercase": true,
                "encoding": "base64",
                "checksum": "ixqZU8RhEpaoJ6v4xHgE1w==",
            }),
        )
        .unwrap();
        assert_eq!(response["hash"], "ixqZU8RhEpaoJ6v4xHgE1w==");
        assert_eq!(response["verification"]["matches"], true);

        let response = invoke(
            "verify",
            serde_json::json!({"hash": "ixqZU8RhEpaoJ6v4xHgE1w==", "checksum": "IXQZU8RHEPAOJ6V4XHGE1W==", "encoding": "base64"}),
        )
        .unwrap();
        assert_eq!(response["verification"]["matches"], false);

        let response = invoke(
            "hash",
            serde_json::json!({"input": {"text": "123456789"}, "algorithm": "crc32", "encoding": "base64"}),
        )
        .unwrap();
        assert_eq!(response["hash"], "y/Q5Jg==");
    }

    #[test]
    fn gui_reports_hmac_not_supported() {
        let response = invoke(
            "hash",
            serde_json::json!({"input": {"text": "x"}, "algorithm": "blake3", "hmacSecretKey": "k"}),
        )
        .unwrap();
        assert_eq!(response["hash"], "");
        assert_eq!(response["error"], HMAC_NOT_SUPPORTED);
    }

    #[test]
    fn cli_new_algorithms_and_encoding() {
        let outcome = execute_cli(&["-i", "123456789", "-a", "crc32c"]);
        assert_eq!(outcome.stdout.as_deref(), Some("e3069283"));
        let outcome = execute_cli(&["-i", "abc", "-a", "sha3-256", "-u"]);
        assert_eq!(
            outcome.stdout.as_deref(),
            Some("3A985DA74FE225B2045C172D6BD390BD855F086E3E9D525B46BFE24511431532")
        );
        let outcome = execute_cli(&["-i", "Hello", "--encoding", "base64", "-u"]);
        assert_eq!(outcome.stdout.as_deref(), Some("ixqZU8RhEpaoJ6v4xHgE1w=="));
        let outcome = execute_cli(&["-i", "Hello", "-e", "base64", "-c", "ixqZU8RhEpaoJ6v4xHgE1w=="]);
        assert_eq!(outcome.stdout.as_deref(), Some("OK"));
        let outcome = execute_cli(&["-i", "Hello", "-e", "base64", "-c", "IXQZU8RHEPAOJ6V4XHGE1W=="]);
        assert_eq!(outcome.stdout.as_deref(), Some("FAILED"));
        let outcome = execute_cli(&["-i", "x", "-a", "blake3", "-m", "k"]);
        assert_eq!(outcome.exit_code, -1);
        assert!(outcome.stderr.is_some());
    }
}
