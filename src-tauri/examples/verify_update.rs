//! Checks a release the way installed apps do before updating: the installer must match
//! its `.sig` under the public key in tauri.conf.json, and a modified installer must not.
//!
//!   cargo run --example verify_update -- ../release/v1.0.0

use base64::Engine;
use minisign_verify::{PublicKey, Signature};

fn b64_text(s: &str) -> String {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(s.trim())
        .expect("base64");
    String::from_utf8(bytes).expect("utf-8")
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("release folder"));
    let conf: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string("tauri.conf.json").unwrap()).unwrap();
    let pubkey = conf["plugins"]["updater"]["pubkey"].as_str().unwrap();
    let pk = PublicKey::decode(&b64_text(pubkey)).expect("public key");

    let latest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("latest.json")).unwrap()).unwrap();
    let platform = &latest["platforms"]["windows-x86_64"];
    let url = platform["url"].as_str().unwrap();
    let name = url.rsplit('/').next().unwrap();
    let sig = Signature::decode(&b64_text(platform["signature"].as_str().unwrap())).unwrap();

    let data = std::fs::read(dir.join(name)).expect("installer next to latest.json");
    pk.verify(&data, &sig, true)
        .expect("signature does not match");
    println!("OK: {name} matches its signature ({} bytes)", data.len());

    let mut tampered = data.clone();
    let mid = tampered.len() / 2;
    tampered[mid] ^= 0xff;
    assert!(
        pk.verify(&tampered, &sig, true).is_err(),
        "a modified installer was accepted"
    );
    println!("OK: a modified installer is rejected");
    assert_eq!(
        std::fs::read(dir.join("Deckless-Setup.exe")).unwrap(),
        data,
        "Deckless-Setup.exe differs from the signed installer"
    );
    println!("OK: Deckless-Setup.exe is the same file");
}
