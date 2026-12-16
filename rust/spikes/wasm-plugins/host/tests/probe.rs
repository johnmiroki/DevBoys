//! Runs operations of the other group crates inside wasm (the group-probe component) next to the native
//! code, to find what compiles but behaves differently in the sandbox. Build the probe first:
//! `build-plugins.sh`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use devtoys_api::ToolEntry;
use plugin_host::{PluginHost, PluginInstance, ToolError};
use serde_json::{Value, json};

fn probe(host: &PluginHost) -> PluginInstance {
    host.instantiate(&host.compile(&probe_wasm()).unwrap()).unwrap()
}

fn probe_wasm() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/wasm32-wasip2/release/group_probe_plugin.wasm");
    std::fs::read(&path).unwrap_or_else(|_| panic!("run build-plugins.sh first: {} is missing", path.display()))
}

fn native(tool_id: &str) -> &'static ToolEntry {
    [
        tools_converters::TOOLS,
        tools_encoders_decoders::TOOLS,
        tools_formatters::TOOLS,
        tools_generators::TOOLS,
        tools_graphic::TOOLS,
        tools_text::TOOLS,
        tools_testers::TOOLS,
    ]
    .into_iter()
    .flatten()
    .find(|tool| tool.info.id == tool_id)
    .unwrap()
}

fn both(wasm: &mut PluginInstance, tool_id: &str, op: &str, payload: Value) -> (Result<Value, String>, Result<Value, String>) {
    let in_wasm = wasm
        .invoke(&format!("{tool_id}/{op}"), &payload, vec![])
        .unwrap_or_else(|trap| panic!("{tool_id}/{op} trapped: {trap:#}\n{}", wasm.stderr()))
        .map_err(|error| match error {
            ToolError::Failed(message) | ToolError::InvalidPayload(message) | ToolError::UnknownOperation(message) => message,
        });
    let in_native = (native(tool_id).invoke)(op, payload).map_err(|error| error.to_string());
    (in_wasm, in_native)
}

fn report(label: &str, (wasm, native): &(Result<Value, String>, Result<Value, String>)) -> bool {
    let same = wasm == native;
    let short = |r: &Result<Value, String>| {
        let text = match r {
            Ok(value) => value.to_string(),
            Err(message) => format!("ERROR {message}"),
        };
        text.chars().take(160).collect::<String>()
    };
    println!("{label}: {}", if same { "same" } else { "DIFFERENT" });
    if !same {
        println!("    wasm:   {}\n    native: {}", short(wasm), short(native));
    }
    same
}

#[test]
fn pure_operations_match_native() {
    let host = PluginHost::new().unwrap();
    let mut wasm = probe(&host);
    let cases = [
        ("JsonFormatter", "format", json!({"input": "{\"b\":1,\"a\":[1,2]}", "indentation": "fourSpaces", "sortProperties": true})),
        ("RegExTester", "match", json!({"pattern": "(?<word>\\w+)@(\\w+)", "text": "a@b c@d é@f", "ecmaScript": false, "cultureInvariant": false, "ignoreCase": false, "ignoreWhitespace": false, "singleline": false, "multiline": false, "rightToLeft": false})),
        ("TextAnalyzerAndUtilities", "analyzeText", json!({"text": "Hello world. Hello DevBoys!\nSecond line é"})),
        ("TextAnalyzerAndUtilities", "transform", json!({"text": "b\nÉ\na\nB", "action": "sortLinesAlphabetically"})),
        ("HashAndChecksumGenerator", "hash", json!({"input": {"text": "abc"}, "algorithm": "sha256"})),
    ];
    let mut all_same = true;
    for (tool, op, payload) in cases {
        all_same &= report(&format!("{tool}/{op}"), &both(&mut wasm, tool, op, payload));
    }
    assert!(all_same);
}

/// Operations that read the clock, the time zone, randomness or the filesystem.
#[test]
fn environment_dependent_operations() {
    let host = PluginHost::new().unwrap();
    let mut wasm = probe(&host);

    let state = both(&mut wasm, "DateConverter", "initialState", json!({}));
    assert_eq!(state.0.as_ref().unwrap()["localTimeZone"], "Etc/UTC", "WASI has no time zone API");
    println!(
        "DateConverter/initialState localTimeZone: wasm {} / native {}",
        state.0.as_ref().map(|v| v["localTimeZone"].clone()).unwrap_or_default(),
        state.1.as_ref().map(|v| v["localTimeZone"].clone()).unwrap_or_default()
    );

    report(
        "CronParser/parse (next runs in the local zone)",
        &both(&mut wasm, "CronParser", "parse", json!({"expression": "0 12 * * MON", "dateFormat": "yyyy-MM-dd HH:mm zzz", "includeSeconds": false, "outputCount": 2})),
    );

    let jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
    let decoded = both(
        &mut wasm,
        "JsonWebTokenEncoderDecoder",
        "decode",
        json!({"token": jwt, "validateSignature": false, "validateIssuerSigningKey": false, "signatureInBase64": false, "signature": "", "publicKey": "", "validateIssuers": false, "issuers": "", "validateAudiences": false, "audiences": "", "validateLifetime": false, "validateActors": false}),
    );
    let iat = |r: &Result<Value, String>| {
        r.as_ref().ok().and_then(|v| v["claims"].as_array().and_then(|c| c.iter().find(|c| c["key"] == "iat").map(|c| c["formattedValue"].clone())))
    };
    println!("JWT/decode iat formatted: wasm {:?} / native {:?}", iat(&decoded.0), iat(&decoded.1));

    let uuids = wasm
        .invoke("UUIDGenerator/generate", &json!({"version": "four", "hyphens": true, "uppercase": false, "count": 3}), vec![])
        .unwrap()
        .unwrap();
    println!("UUIDGenerator/generate in wasm: {uuids}");
    let passwords = wasm
        .invoke("PasswordGenerator/generate", &json!({"length": 16, "uppercase": true, "lowercase": true, "digits": true, "specialCharacters": true, "count": 2}), vec![])
        .unwrap()
        .unwrap();
    println!("PasswordGenerator/generate in wasm: {passwords}");

    let file = env!("CARGO_MANIFEST_DIR").to_owned() + "/Cargo.toml";
    let hashed = both(&mut wasm, "HashAndChecksumGenerator", "hash", json!({"input": {"path": file}, "algorithm": "sha256"}));
    report("HashAndChecksumGenerator/hash of a file by path", &hashed);
    assert!(hashed.0.unwrap()["error"].as_str().unwrap().contains("No such file or directory"));
    assert!(hashed.1.unwrap()["error"].is_null());
    assert_eq!(uuids["output"].as_str().unwrap().lines().count(), 3);
}

fn jwt_data(path: &str) -> String {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../crates/tools-encoders-decoders/tests/data/JsonWebTokenEncoderDecoder");
    std::fs::read_to_string(directory.join(path)).unwrap().trim_start_matches('\u{feff}').trim().to_owned()
}

/// Signing and verifying with the pure-Rust RSA, ECDSA and HMAC backends.
#[test]
fn jwt_cryptography_matches_native() {
    let host = PluginHost::new().unwrap();
    let mut wasm = probe(&host);
    let payload = jwt_data("BasicPayload.json");
    let mut all_same = true;
    for (algorithm, key_field, key) in [
        ("HS256", "signature", jwt_data("HS/Signature.txt")),
        ("RS256", "privateKey", jwt_data("RS/PrivateKey.txt")),
        ("ES256", "privateKey", jwt_data("ES/_256/PrivateKey.txt")),
    ] {
        let mut request = json!({"payload": payload, "algorithm": algorithm, "signature": "", "signatureInBase64": false, "privateKey": "", "hasIssuer": false, "issuers": "", "hasAudience": false, "audiences": "", "hasExpiration": false, "expiration": {}, "hasDefaultTime": false});
        request[key_field] = json!(key);
        let encoded = both(&mut wasm, "JsonWebTokenEncoderDecoder", "encode", request);
        all_same &= report(&format!("JWT/encode {algorithm}"), &encoded);
        assert!(encoded.0.unwrap()["token"].is_string(), "{algorithm}");
    }
    for (directory, key_field, key) in [
        ("RS/_256", "publicKey", jwt_data("RS/PublicKey.txt")),
        ("ES/_256", "publicKey", jwt_data("ES/_256/PublicKey.txt")),
        ("PS/_256", "publicKey", jwt_data("PS/PublicKey.txt")),
        ("HS/_256", "signature", jwt_data("HS/Signature.txt")),
    ] {
        let mut request = json!({"token": jwt_data(&format!("{directory}/Token.txt")), "validateSignature": true, "validateIssuerSigningKey": true, "signatureInBase64": false, "signature": "", "publicKey": "", "validateIssuers": false, "issuers": "", "validateAudiences": false, "audiences": "", "validateLifetime": false, "validateActors": false});
        request[key_field] = json!(key);
        let (in_wasm, in_native) = both(&mut wasm, "JsonWebTokenEncoderDecoder", "decode", request);
        let verdict = |r: &Result<Value, String>| r.as_ref().map(|v| (v["severity"].clone(), v["message"].clone())).unwrap();
        println!("JWT/decode {directory} with signature validation: wasm {:?} / native {:?}", verdict(&in_wasm), verdict(&in_native));
        all_same &= verdict(&in_wasm) == verdict(&in_native);
    }
    assert!(all_same);
}

#[test]
fn host_interrupts_a_plugin_that_runs_too_long() {
    let host = PluginHost::with_limits(Duration::from_millis(300), plugin_host::MEMORY_LIMIT).unwrap();
    let mut wasm = probe(&host);
    let start = Instant::now();
    let trap = wasm.invoke_raw("spin", "", vec![]).expect_err("an endless loop is interrupted");
    println!("interrupted after {:?}: {trap:#}", start.elapsed());
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(format!("{trap:?}").contains("interrupt"), "{trap:?}");
}

#[test]
fn host_caps_plugin_memory() {
    let host = PluginHost::with_limits(plugin_host::CALL_TIMEOUT, 64 << 20).unwrap();
    let component = host.compile(&probe_wasm()).unwrap();
    let mut wasm = host.instantiate(&component).unwrap();
    assert_eq!(wasm.invoke_raw("allocate", "16", vec![]).unwrap().unwrap(), (16 << 20).to_string());
    let mut wasm = host.instantiate(&component).unwrap();
    let trap = wasm.invoke_raw("allocate", "128", vec![]).expect_err("128 MiB exceeds the 64 MiB limit");
    println!("allocation trap: {trap:#}\nguest stderr: {}", wasm.stderr());
    assert!(wasm.stderr().contains("memory allocation"), "{}", wasm.stderr());
}
