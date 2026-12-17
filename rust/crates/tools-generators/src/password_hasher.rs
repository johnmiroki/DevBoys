use argon2::password_hash::{self, PasswordHasher as _, PasswordVerifier};
use argon2::{Argon2, PasswordHash};
use devtoys_api::{Icon, ToolEntry, ToolError, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "PasswordHasher",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F6C6}'),
        strings: "PasswordHasher",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "hash" => call(payload, |r: HashRequest| {
            hash(r.password.as_bytes(), r.algorithm, &r.settings).map_err(failed)
        }),
        "verify" => call(payload, |r: VerifyRequest| {
            verify(r.password.as_bytes(), &r.hash).map_err(failed)
        }),
        _ => unknown_operation(op),
    }
}

fn failed(key: &'static str) -> ToolError {
    ToolError::Failed(key.to_owned())
}

pub const INVALID_PARAMETERS: &str = "InvalidParameters";
pub const PARAMETERS_TOO_EXPENSIVE: &str = "ParametersTooExpensive";
pub const UNRECOGNIZED_HASH: &str = "UnrecognizedHash";
pub const INVALID_HASH: &str = "InvalidHash";
/// Warning given when bcrypt ignores the bytes of the password after the 72nd.
pub const PASSWORD_TRUNCATED: &str = "PasswordTruncated";

/// Upper bounds on the work and memory (1 GiB) of one request, which also applies to the parameters of a pasted hash.
pub const BCRYPT_COSTS: std::ops::RangeInclusive<u32> = 4..=16;
pub const BCRYPT_MAX_PASSWORD_BYTES: usize = 72;
pub const MAX_MEMORY_KIB: u32 = 1024 * 1024;
pub const ARGON2_MAX_ITERATIONS: u32 = 16;
pub const MAX_PARALLELISM: u32 = 16;
pub const SCRYPT_MAX_LOG_N: u8 = 20;
pub const SCRYPT_MAX_BLOCK_SIZE: u32 = 32;
pub const PBKDF2_ITERATIONS: std::ops::RangeInclusive<u32> = 1000..=10_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum PasswordHashAlgorithm {
    /// bcrypt, written as `$2b$`.
    Bcrypt,
    /// Argon2id (RFC 9106), the recommended variant.
    #[default]
    Argon2id,
    /// Argon2i (RFC 9106).
    Argon2i,
    /// Argon2d (RFC 9106).
    Argon2d,
    /// scrypt (RFC 7914), as a PHC string.
    Scrypt,
    /// PBKDF2 with HMAC-SHA-256, as a PHC string.
    #[value(name = "pbkdf2-sha256")]
    Pbkdf2Sha256,
    /// PBKDF2 with HMAC-SHA-512 and a 64-byte output, as a PHC string.
    #[value(name = "pbkdf2-sha512")]
    Pbkdf2Sha512,
}

/// Defaults follow the OWASP Password Storage Cheat Sheet.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HashSettings {
    pub cost: u32,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
    pub log_n: u8,
    pub block_size: u32,
    pub scrypt_parallelism: u32,
    pub pbkdf2_iterations: Option<u32>,
}

impl Default for HashSettings {
    fn default() -> Self {
        HashSettings {
            cost: 12,
            memory_kib: argon2::Params::DEFAULT_M_COST,
            iterations: argon2::Params::DEFAULT_T_COST,
            parallelism: argon2::Params::DEFAULT_P_COST,
            log_n: scrypt::Params::RECOMMENDED_LOG_N,
            block_size: scrypt::Params::RECOMMENDED_R,
            scrypt_parallelism: scrypt::Params::RECOMMENDED_P,
            pbkdf2_iterations: None,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HashRequest {
    pub password: String,
    #[serde(default)]
    pub algorithm: PasswordHashAlgorithm,
    #[serde(flatten)]
    pub settings: HashSettings,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HashResponse {
    pub hash: String,
    pub warning: Option<&'static str>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyRequest {
    pub password: String,
    pub hash: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VerifyResponse {
    pub matches: bool,
    /// The algorithm read from the hash, such as `bcrypt` or `argon2id`.
    pub algorithm: String,
    pub warning: Option<&'static str>,
}

fn random_salt() -> [u8; 16] {
    rand::random()
}

pub fn hash(
    password: &[u8],
    algorithm: PasswordHashAlgorithm,
    settings: &HashSettings,
) -> Result<HashResponse, &'static str> {
    hash_with_salt(password, algorithm, settings, &random_salt())
}

pub fn hash_with_salt(
    password: &[u8],
    algorithm: PasswordHashAlgorithm,
    settings: &HashSettings,
    salt: &[u8],
) -> Result<HashResponse, &'static str> {
    let phc =
        |result: password_hash::Result<PasswordHash>| result.map(|h| h.to_string()).map_err(|_| INVALID_PARAMETERS);
    let hash = match algorithm {
        PasswordHashAlgorithm::Bcrypt => {
            check_bcrypt_cost(settings.cost)?;
            let salt: [u8; 16] = salt.try_into().map_err(|_| INVALID_PARAMETERS)?;
            let parts = bcrypt::hash_with_salt(password, settings.cost, salt).map_err(|_| INVALID_PARAMETERS)?;
            parts.format_for_version(bcrypt::Version::TwoB)
        }
        PasswordHashAlgorithm::Argon2id | PasswordHashAlgorithm::Argon2i | PasswordHashAlgorithm::Argon2d => {
            let variant = match algorithm {
                PasswordHashAlgorithm::Argon2i => argon2::Algorithm::Argon2i,
                PasswordHashAlgorithm::Argon2d => argon2::Algorithm::Argon2d,
                _ => argon2::Algorithm::Argon2id,
            };
            let params = argon2::Params::new(settings.memory_kib, settings.iterations, settings.parallelism, None)
                .map_err(|_| INVALID_PARAMETERS)?;
            check_argon2(&params)?;
            phc(Argon2::new(variant, argon2::Version::V0x13, params).hash_password_with_salt(password, salt))?
        }
        PasswordHashAlgorithm::Scrypt => {
            let params = scrypt::Params::new(settings.log_n, settings.block_size, settings.scrypt_parallelism)
                .map_err(|_| INVALID_PARAMETERS)?;
            check_scrypt(&params)?;
            phc(scrypt::Scrypt::new_with_params(params).hash_password_with_salt(password, salt))?
        }
        PasswordHashAlgorithm::Pbkdf2Sha256 | PasswordHashAlgorithm::Pbkdf2Sha512 => {
            let variant = if algorithm == PasswordHashAlgorithm::Pbkdf2Sha512 {
                pbkdf2::Algorithm::Pbkdf2Sha512
            } else {
                pbkdf2::Algorithm::Pbkdf2Sha256
            };
            let rounds = settings
                .pbkdf2_iterations
                .unwrap_or(pbkdf2::Params::recommended_for(variant).rounds());
            check_pbkdf2(rounds)?;
            let output_len = if variant == pbkdf2::Algorithm::Pbkdf2Sha512 {
                64
            } else {
                32
            };
            let params = pbkdf2::Params::new_with_output_len(rounds, output_len).map_err(|_| INVALID_PARAMETERS)?;
            phc(pbkdf2::Pbkdf2::new(variant, params).hash_password_with_salt(password, salt))?
        }
    };
    Ok(HashResponse {
        hash,
        warning: bcrypt_truncation(algorithm == PasswordHashAlgorithm::Bcrypt, password),
    })
}

fn bcrypt_truncation(is_bcrypt: bool, password: &[u8]) -> Option<&'static str> {
    (is_bcrypt && password.len() > BCRYPT_MAX_PASSWORD_BYTES).then_some(PASSWORD_TRUNCATED)
}

fn check_bcrypt_cost(cost: u32) -> Result<(), &'static str> {
    if cost < *BCRYPT_COSTS.start() {
        Err(INVALID_PARAMETERS)
    } else if cost > *BCRYPT_COSTS.end() {
        Err(PARAMETERS_TOO_EXPENSIVE)
    } else {
        Ok(())
    }
}

fn check_argon2(params: &argon2::Params) -> Result<(), &'static str> {
    let affordable = params.m_cost() <= MAX_MEMORY_KIB
        && params.t_cost() <= ARGON2_MAX_ITERATIONS
        && params.p_cost() <= MAX_PARALLELISM;
    affordable.then_some(()).ok_or(PARAMETERS_TOO_EXPENSIVE)
}

/// scrypt needs 128 × r × N bytes.
fn check_scrypt(params: &scrypt::Params) -> Result<(), &'static str> {
    let memory_kib = 128 * u64::from(params.r()) * params.n() / 1024;
    let affordable = params.log_n() <= SCRYPT_MAX_LOG_N
        && params.r() <= SCRYPT_MAX_BLOCK_SIZE
        && params.p() <= MAX_PARALLELISM
        && memory_kib <= u64::from(MAX_MEMORY_KIB);
    affordable.then_some(()).ok_or(PARAMETERS_TOO_EXPENSIVE)
}

fn check_pbkdf2(rounds: u32) -> Result<(), &'static str> {
    if rounds < *PBKDF2_ITERATIONS.start() {
        Err(INVALID_PARAMETERS)
    } else if rounds > *PBKDF2_ITERATIONS.end() {
        Err(PARAMETERS_TOO_EXPENSIVE)
    } else {
        Ok(())
    }
}

/// Reads the algorithm and its parameters from the hash: bcrypt (`$2a$`, `$2b$`, `$2x$`, `$2y$`) or a PHC string
/// of Argon2, scrypt or PBKDF2.
pub fn verify(password: &[u8], hash: &str) -> Result<VerifyResponse, &'static str> {
    let hash = hash.trim();
    if let Some(rest) = hash.strip_prefix("$2") {
        if !matches!(rest.as_bytes().first(), Some(b'a' | b'b' | b'x' | b'y')) {
            return Err(UNRECOGNIZED_HASH);
        }
        let cost: u32 = hash.get(4..6).and_then(|cost| cost.parse().ok()).ok_or(INVALID_HASH)?;
        check_bcrypt_cost(cost)?;
        let matches = bcrypt::verify(password, hash).map_err(|_| INVALID_HASH)?;
        return Ok(VerifyResponse {
            matches,
            algorithm: "bcrypt".to_owned(),
            warning: bcrypt_truncation(true, password),
        });
    }

    let parsed = PasswordHash::new(hash).map_err(|_| UNRECOGNIZED_HASH)?;
    let algorithm = parsed.algorithm.as_str().to_owned();
    let result = match algorithm.as_str() {
        "argon2id" | "argon2i" | "argon2d" => {
            check_argon2(&argon2::Params::try_from(&parsed).map_err(|_| INVALID_HASH)?)?;
            Argon2::default().verify_password(password, &parsed)
        }
        "scrypt" => {
            check_scrypt(&scrypt::Params::try_from(&parsed).map_err(|_| INVALID_HASH)?)?;
            scrypt::Scrypt::new().verify_password(password, &parsed)
        }
        "pbkdf2-sha256" | "pbkdf2-sha512" => {
            check_pbkdf2(pbkdf2::Params::try_from(&parsed).map_err(|_| INVALID_HASH)?.rounds())?;
            pbkdf2::Pbkdf2::default().verify_password(password, &parsed)
        }
        _ => return Err(UNRECOGNIZED_HASH),
    };
    let matches = match result {
        Ok(()) => true,
        Err(password_hash::Error::PasswordInvalid) => false,
        Err(_) => return Err(INVALID_HASH),
    };
    Ok(VerifyResponse {
        matches,
        algorithm,
        warning: None,
    })
}

/// Hash a password with bcrypt, Argon2, scrypt or PBKDF2, or check a password against such a hash.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The password ('-' reads it from standard input, without its trailing line break).
    #[arg(short, long, required = true, allow_hyphen_values = true)]
    password: String,
    /// A hash to check the password against instead of hashing it: bcrypt ($2a$, $2b$, $2y$) or a PHC string ($argon2id$, $scrypt$, $pbkdf2-sha256$...). Prints OK or FAILED.
    #[arg(short, long, allow_hyphen_values = true)]
    verify: Option<String>,
    /// The hashing algorithm.
    #[arg(short, long, value_enum, default_value_t)]
    algorithm: PasswordHashAlgorithm,
    /// bcrypt cost: the number of rounds is 2^cost (4 to 16).
    #[arg(short, long, default_value_t = 12, value_parser = clap::value_parser!(u32).range(4..=16))]
    cost: u32,
    /// Argon2 memory in KiB (at least 8 × parallelism, at most 1048576).
    #[arg(short, long, default_value_t = argon2::Params::DEFAULT_M_COST, value_parser = clap::value_parser!(u32).range(8..=1048576))]
    memory: u32,
    /// Argon2 number of passes over the memory (1 to 16).
    #[arg(short = 't', long, default_value_t = argon2::Params::DEFAULT_T_COST, value_parser = clap::value_parser!(u32).range(1..=16))]
    iterations: u32,
    /// Argon2 number of lanes (1 to 16).
    #[arg(long, default_value_t = argon2::Params::DEFAULT_P_COST, value_parser = clap::value_parser!(u32).range(1..=16))]
    parallelism: u32,
    /// scrypt cost as log2(N) (1 to 20).
    #[arg(long, default_value_t = scrypt::Params::RECOMMENDED_LOG_N, value_parser = clap::value_parser!(u8).range(1..=20))]
    log_n: u8,
    /// scrypt block size r (1 to 32).
    #[arg(long, default_value_t = scrypt::Params::RECOMMENDED_R, value_parser = clap::value_parser!(u32).range(1..=32))]
    block_size: u32,
    /// scrypt parallelism p (1 to 16).
    #[arg(long, default_value_t = scrypt::Params::RECOMMENDED_P, value_parser = clap::value_parser!(u32).range(1..=16))]
    scrypt_parallelism: u32,
    /// PBKDF2 iterations (1000 to 10000000; default 600000 for SHA-256 and 210000 for SHA-512).
    #[arg(short, long, value_parser = clap::value_parser!(u32).range(1000..=10_000_000))]
    rounds: Option<u32>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let (exit_code, stdout, stderr) = execute(&args)?;
    if let Some(text) = stdout {
        println!("{text}");
    }
    if let Some(text) = stderr {
        eprintln!("{text}");
    }
    Ok(exit_code)
}

fn read_password(argument: &str) -> anyhow::Result<String> {
    if argument == "-" {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)?;
        return Ok(cli::clean_piped_text(&text).to_owned());
    }
    Ok(argument.to_owned())
}

fn message(key: &str) -> &'static str {
    match key {
        INVALID_PARAMETERS => "Invalid parameters for this algorithm.",
        PARAMETERS_TOO_EXPENSIVE => "The parameters exceed the allowed work or memory.",
        UNRECOGNIZED_HASH => "Not a bcrypt hash or a PHC string of Argon2, scrypt or PBKDF2.",
        INVALID_HASH => "The hash is malformed.",
        PASSWORD_TRUNCATED => "Warning: bcrypt uses only the first 72 bytes of the password.",
        _ => "Failed.",
    }
}

type Outcome = (i32, Option<String>, Option<String>);

fn execute(args: &Args) -> anyhow::Result<Outcome> {
    let password = read_password(&args.password)?;
    if let Some(hash) = &args.verify {
        return Ok(match verify(password.as_bytes(), hash) {
            Ok(response) => (
                if response.matches { 0 } else { -1 },
                Some(if response.matches { "OK" } else { "FAILED" }.to_owned()),
                response.warning.map(|key| message(key).to_owned()),
            ),
            Err(key) => (-1, None, Some(message(key).to_owned())),
        });
    }
    let settings = HashSettings {
        cost: args.cost,
        memory_kib: args.memory,
        iterations: args.iterations,
        parallelism: args.parallelism,
        log_n: args.log_n,
        block_size: args.block_size,
        scrypt_parallelism: args.scrypt_parallelism,
        pbkdf2_iterations: args.rounds,
    };
    Ok(match hash(password.as_bytes(), args.algorithm, &settings) {
        Ok(response) => (
            0,
            Some(response.hash),
            response.warning.map(|key| message(key).to_owned()),
        ),
        Err(key) => (-1, None, Some(message(key).to_owned())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use clap::Parser;

    fn fast() -> HashSettings {
        HashSettings {
            cost: 4,
            memory_kib: 64,
            iterations: 1,
            parallelism: 1,
            log_n: 4,
            block_size: 8,
            scrypt_parallelism: 1,
            pbkdf2_iterations: Some(1000),
        }
    }

    /// Vectors of the pyca/bcrypt test suite (tests/test_bcrypt.py), the `$2a$05$` ones being the OpenBSD and
    /// Openwall crypt_blowfish test vectors.
    const BCRYPT_VECTORS: [(&[u8], &str); 7] = [
        (
            b"Kk4DQuMMfZL9o",
            "$2b$04$cVWp4XaNU8a4v1uMRum2SO026BWLIoQMD/TXg5uZV.0P.uO8m3YEm",
        ),
        (
            b"9IeRXmnGxMYbs",
            "$2b$04$pQ7gRO7e6wx/936oXhNjrOUNOHL1D0h1N2IDbJZYs.1ppzSof6SPy",
        ),
        (b"U*U", "$2a$05$CCCCCCCCCCCCCCCCCCCCC.E5YPO9kmyuRGyh0XouQYb4YMJKvyOeW"),
        (b"U*U*", "$2a$05$CCCCCCCCCCCCCCCCCCCCC.VGOzA784oUp/Z0DY336zx7pLYAy0lwK"),
        (b"U*U*U", "$2a$05$XXXXXXXXXXXXXXXXXXXXXOAcXxm9kjPGEMsLznoKqmqw7tc8WCx4a"),
        (b"\xa3", "$2a$05$/OK.fbVrR/bpIqNJ5ianF.Sa7shbm4.OzKpvFnX1pQLmQW96oUlCq"),
        (b"\xa3", "$2y$05$/OK.fbVrR/bpIqNJ5ianF.Sa7shbm4.OzKpvFnX1pQLmQW96oUlCq"),
    ];

    fn bcrypt_salt(hash: &str) -> [u8; 16] {
        let engine = base64::engine::GeneralPurpose::new(
            &base64::alphabet::BCRYPT,
            base64::engine::GeneralPurposeConfig::new()
                .with_decode_padding_mode(base64::engine::DecodePaddingMode::RequireNone)
                .with_decode_allow_trailing_bits(true),
        );
        engine.decode(&hash[7..29]).unwrap().try_into().unwrap()
    }

    #[test]
    fn bcrypt_matches_published_vectors() {
        for (password, expected) in BCRYPT_VECTORS {
            let verified = verify(password, expected).unwrap();
            assert!(verified.matches, "{expected}");
            assert_eq!(verified.algorithm, "bcrypt");
            assert!(!verify(b"wrong", expected).unwrap().matches);

            let cost: u32 = expected[4..6].parse().unwrap();
            let settings = HashSettings { cost, ..fast() };
            let hashed = hash_with_salt(
                password,
                PasswordHashAlgorithm::Bcrypt,
                &settings,
                &bcrypt_salt(expected),
            )
            .unwrap();
            assert_eq!(hashed.hash[4..], expected[4..], "{expected}");
            assert!(hashed.hash.starts_with("$2b$"));
        }
    }

    /// A hash made by Apache `htpasswd -nbBC 5 user 'correct horse'` (`$2y$`), and our hash checked back with
    /// `htpasswd -vb` when it is installed. APR only knows the `$2y$` prefix, which is the same algorithm as `$2b$`.
    #[test]
    fn bcrypt_interoperates_with_htpasswd() {
        let from_htpasswd = "$2y$05$S74NinGLv6vpBLChRDAMJu1nJ9UX2evf/2DG5obYiSlEdlnRe3sAi";
        assert!(verify(b"correct horse", from_htpasswd).unwrap().matches);
        assert!(!verify(b"correct horse!", from_htpasswd).unwrap().matches);

        let Ok(output) = std::process::Command::new("htpasswd").arg("-h").output() else {
            return;
        };
        if output.stderr.is_empty() {
            return;
        }
        let ours = hash(
            b"correct horse",
            PasswordHashAlgorithm::Bcrypt,
            &HashSettings { cost: 5, ..fast() },
        )
        .unwrap()
        .hash;
        let file = std::env::temp_dir().join(format!("devboys-htpasswd-{}", std::process::id()));
        std::fs::write(&file, format!("user:$2y${}\n", &ours[4..])).unwrap();
        let status = std::process::Command::new("htpasswd")
            .args(["-vb", file.to_str().unwrap(), "user", "correct horse"])
            .output()
            .unwrap()
            .status;
        std::fs::remove_file(&file).unwrap();
        assert!(status.success(), "htpasswd rejected {ours}");
    }

    #[test]
    fn bcrypt_warns_about_truncation_and_limits_cost() {
        let long = [b'x'; 73];
        let response = hash(&long, PasswordHashAlgorithm::Bcrypt, &fast()).unwrap();
        assert_eq!(response.warning, Some(PASSWORD_TRUNCATED));
        assert!(verify(&long[..72], &response.hash).unwrap().matches);
        assert_eq!(
            hash(&[b'x'; 72], PasswordHashAlgorithm::Bcrypt, &fast())
                .unwrap()
                .warning,
            None
        );
        let too_costly = HashSettings { cost: 17, ..fast() };
        assert_eq!(
            hash(b"x", PasswordHashAlgorithm::Bcrypt, &too_costly),
            Err(PARAMETERS_TOO_EXPENSIVE)
        );
        assert_eq!(
            verify(b"x", "$2b$20$cVWp4XaNU8a4v1uMRum2SO026BWLIoQMD/TXg5uZV.0P.uO8m3YEm").map(|r| r.matches),
            Err(PARAMETERS_TOO_EXPENSIVE)
        );
    }

    /// RFC 9106 section 5 test vectors: password 32 × 0x01, salt 16 × 0x02, secret 8 × 0x03,
    /// associated data 12 × 0x04, m = 32 KiB, t = 3, p = 4, 32-byte tag.
    #[test]
    fn argon2_matches_rfc_9106() {
        let cases = [
            (
                argon2::Algorithm::Argon2d,
                "512b391b6f1162975371d30919734294f868e3be3984f3c1a13a4db9fabe4acb",
            ),
            (
                argon2::Algorithm::Argon2i,
                "c814d9d1dc7f37aa13f0d77f2494bda1c8de6b016dd388d29952a4c4672b6ce8",
            ),
            (
                argon2::Algorithm::Argon2id,
                "0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659",
            ),
        ];
        for (algorithm, expected) in cases {
            let params = argon2::ParamsBuilder::new()
                .m_cost(32)
                .t_cost(3)
                .p_cost(4)
                .data(argon2::AssociatedData::new(&[4; 12]).unwrap())
                .output_len(32)
                .build()
                .unwrap();
            let argon2 = Argon2::new_with_secret(&[3; 8], algorithm, argon2::Version::V0x13, params).unwrap();
            let mut tag = [0u8; 32];
            argon2.hash_password_into(&[1; 32], &[2; 16], &mut tag).unwrap();
            let hex: String = tag.iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(hex, expected, "{algorithm:?}");
        }
    }

    /// PHC strings from Python argon2-cffi:
    /// `argon2.low_level.hash_secret(b"password", b"somesaltsomesalt", time_cost=2, memory_cost=256,
    /// parallelism=2, hash_len=32, type=Type.ID / Type.I / Type.D)`.
    #[test]
    fn argon2_phc_strings_match_argon2_cffi() {
        let cases = [
            (
                PasswordHashAlgorithm::Argon2id,
                "$argon2id$v=19$m=256,t=2,p=2$c29tZXNhbHRzb21lc2FsdA$wRLS7mudUUQT+AYkMYeVIYbo8Zysq4DyCoI9VJ8RHSw",
            ),
            (
                PasswordHashAlgorithm::Argon2i,
                "$argon2i$v=19$m=256,t=2,p=2$c29tZXNhbHRzb21lc2FsdA$MQDO5xTPHJK3f5WKYkrSGTJt5h6/krVWUJI4FcKhq6I",
            ),
            (
                PasswordHashAlgorithm::Argon2d,
                "$argon2d$v=19$m=256,t=2,p=2$c29tZXNhbHRzb21lc2FsdA$t13GzjdJLu97jhRO8GwpZFfp75TLiguKy6zStiGfxFk",
            ),
        ];
        let settings = HashSettings {
            memory_kib: 256,
            iterations: 2,
            parallelism: 2,
            ..fast()
        };
        for (algorithm, expected) in cases {
            let hashed = hash_with_salt(b"password", algorithm, &settings, b"somesaltsomesalt").unwrap();
            assert_eq!(hashed.hash, expected);
            assert!(verify(b"password", expected).unwrap().matches);
            assert!(!verify(b"Password", expected).unwrap().matches);
        }
    }

    fn phc_output(hash: &str) -> Vec<u8> {
        let output = hash.rsplit('$').next().unwrap();
        base64::engine::general_purpose::STANDARD_NO_PAD.decode(output).unwrap()
    }

    fn phc_salt(hash: &str) -> Vec<u8> {
        let salt = hash.split('$').nth(3).unwrap();
        base64::engine::general_purpose::STANDARD_NO_PAD.decode(salt).unwrap()
    }

    /// RFC 7914 section 12, third vector (its first 32 bytes), also Python
    /// `hashlib.scrypt(b"pleaseletmein", salt=b"SodiumChloride", n=16384, r=8, p=1, dklen=32)`.
    #[test]
    fn scrypt_matches_hashlib() {
        let settings = HashSettings {
            log_n: 14,
            block_size: 8,
            scrypt_parallelism: 1,
            ..fast()
        };
        let hashed = hash_with_salt(
            b"pleaseletmein",
            PasswordHashAlgorithm::Scrypt,
            &settings,
            b"SodiumChloride",
        )
        .unwrap();
        assert!(hashed.hash.starts_with("$scrypt$ln=14,r=8,p=1$"));
        assert_eq!(phc_salt(&hashed.hash), b"SodiumChloride");
        let hex: String = phc_output(&hashed.hash).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "7023bdcb3afd7348461c06cd81fd38ebfda8fbba904f8e3ea9b543f6545da1f2");
        assert!(verify(b"pleaseletmein", &hashed.hash).unwrap().matches);
        assert!(!verify(b"pleaseletmeout", &hashed.hash).unwrap().matches);
    }

    /// Python `hashlib.pbkdf2_hmac("sha256" / "sha512", b"password", b"saltsaltsaltsalt", 1000)`.
    #[test]
    fn pbkdf2_matches_hashlib() {
        let cases = [
            (
                PasswordHashAlgorithm::Pbkdf2Sha256,
                "$pbkdf2-sha256$i=1000,l=32$",
                "f275fb870144cc807c68f6a325360af3078741ce4d833d2915500abd2bb88d00",
            ),
            (
                PasswordHashAlgorithm::Pbkdf2Sha512,
                "$pbkdf2-sha512$i=1000,l=64$",
                "ef5e6ba88af97573953e9061aaab2e825d37ef34f96d6253598999b4870af210678ac2a9c1f63b92892fc230eb347a87845e743dbecc0fa1ef909c220d0c38c3",
            ),
        ];
        for (algorithm, prefix, expected) in cases {
            let hashed = hash_with_salt(b"password", algorithm, &fast(), b"saltsaltsaltsalt").unwrap();
            assert!(hashed.hash.starts_with(prefix), "{}", hashed.hash);
            let hex: String = phc_output(&hashed.hash).iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(hex, expected, "{algorithm:?}");
            assert!(verify(b"password", &hashed.hash).unwrap().matches);
            assert!(!verify(b"passwore", &hashed.hash).unwrap().matches);
        }
    }

    #[test]
    fn defaults_follow_owasp() {
        let settings = HashSettings::default();
        assert_eq!(
            (settings.memory_kib, settings.iterations, settings.parallelism),
            (19456, 2, 1)
        );
        assert_eq!(
            (settings.log_n, settings.block_size, settings.scrypt_parallelism),
            (17, 8, 1)
        );
        let hashed = hash(b"x", PasswordHashAlgorithm::Pbkdf2Sha512, &HashSettings::default()).unwrap();
        assert!(hashed.hash.starts_with("$pbkdf2-sha512$i=210000,l=64$"));
    }

    #[test]
    fn rejects_unknown_and_too_expensive_hashes() {
        assert_eq!(
            verify(b"x", "5f4dcc3b5aa765d61d8327deb882cf99").map(|r| r.matches),
            Err(UNRECOGNIZED_HASH)
        );
        assert_eq!(verify(b"x", "$1$abc$def").map(|r| r.matches), Err(UNRECOGNIZED_HASH));
        assert_eq!(
            verify(
                b"x",
                "$argon2id$v=19$m=4194304,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$Hj5k1dvZLgxl0ZRANXFfzQ6UQ0SbGsuRAGtr9V4vI4A"
            )
            .map(|r| r.matches),
            Err(PARAMETERS_TOO_EXPENSIVE)
        );
        assert_eq!(
            verify(
                b"x",
                "$scrypt$ln=24,r=8,p=1$c29tZXNhbHQ$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
            )
            .map(|r| r.matches),
            Err(PARAMETERS_TOO_EXPENSIVE)
        );
        let huge_memory = HashSettings {
            memory_kib: MAX_MEMORY_KIB + 1,
            ..fast()
        };
        assert_eq!(
            hash(b"x", PasswordHashAlgorithm::Argon2id, &huge_memory),
            Err(PARAMETERS_TOO_EXPENSIVE)
        );
    }

    #[test]
    fn gui_operations() {
        let response = invoke(
            "hash",
            serde_json::json!({"password": "hunter2", "algorithm": "argon2i", "memoryKib": 64, "iterations": 1}),
        )
        .unwrap();
        let hashed = response["hash"].as_str().unwrap();
        assert!(hashed.starts_with("$argon2i$v=19$m=64,t=1,p=1$"));
        let response = invoke("verify", serde_json::json!({"password": "hunter2", "hash": hashed})).unwrap();
        assert_eq!(
            response,
            serde_json::json!({"matches": true, "algorithm": "argon2i", "warning": null})
        );
        let error = invoke("verify", serde_json::json!({"password": "x", "hash": "nope"})).unwrap_err();
        assert!(matches!(error, ToolError::Failed(key) if key == UNRECOGNIZED_HASH));
    }

    #[derive(Debug, Parser)]
    struct TestCli {
        #[command(flatten)]
        args: Args,
    }

    fn execute_cli(arguments: &[&str]) -> Outcome {
        let cli = TestCli::try_parse_from(std::iter::once("passwordhash").chain(arguments.iter().copied())).unwrap();
        execute(&cli.args).unwrap()
    }

    #[test]
    fn cli_hashes_and_verifies() {
        let (code, stdout, _) = execute_cli(&[
            "-p",
            "U*U",
            "-v",
            "$2a$05$CCCCCCCCCCCCCCCCCCCCC.E5YPO9kmyuRGyh0XouQYb4YMJKvyOeW",
        ]);
        assert_eq!((code, stdout.as_deref()), (0, Some("OK")));
        let (code, stdout, _) = execute_cli(&[
            "-p",
            "U*U*",
            "-v",
            "$2a$05$CCCCCCCCCCCCCCCCCCCCC.E5YPO9kmyuRGyh0XouQYb4YMJKvyOeW",
        ]);
        assert_eq!((code, stdout.as_deref()), (-1, Some("FAILED")));

        let (code, stdout, _) = execute_cli(&["-p", "pw", "-a", "scrypt", "--log-n", "4"]);
        assert_eq!(code, 0);
        let hashed = stdout.unwrap();
        assert!(hashed.starts_with("$scrypt$ln=4,r=8,p=1$"));
        let (code, _, _) = execute_cli(&["-p", "pw", "-v", &hashed]);
        assert_eq!(code, 0);

        let (code, stdout, _) = execute_cli(&["-p", "pw", "-a", "pbkdf2-sha256", "-r", "1000"]);
        assert_eq!(code, 0);
        assert!(stdout.unwrap().starts_with("$pbkdf2-sha256$i=1000,l=32$"));

        let (code, stdout, stderr) = execute_cli(&["-p", "pw", "-v", "garbage"]);
        assert_eq!((code, stdout), (-1, None));
        assert!(stderr.is_some());

        assert!(TestCli::try_parse_from(["passwordhash", "-p", "x", "-c", "31"]).is_err());
    }
}
