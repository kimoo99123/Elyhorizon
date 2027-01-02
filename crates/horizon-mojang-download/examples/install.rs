//! Downloads Minecraft 26.3 from Mojang into a folder given on the command line.
//! Usage: cargo run -p horizon-mojang-download --example install -- <game-dir>

use horizon_mojang_download::sources::{self, Pins};
use horizon_mojang_download::{downloads, mojang};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

const VERSION: &str = "26.3";
const VERSION_MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

fn main() {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: install <game-dir>"),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let list = downloads::get_bytes(VERSION_MANIFEST).expect("version list");
    let list: serde_json::Value = serde_json::from_slice(&list).unwrap();
    let entry = list["versions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"].as_str() == Some(VERSION))
        .expect("26.3 entry")
        .clone();
    let url = entry["url"].as_str().unwrap();
    let sha1 = entry["sha1"].as_str().unwrap();
    let json = downloads::get_bytes(url).expect("version json");
    let actual = sources::sha1_hex(&json);
    assert!(actual.eq_ignore_ascii_case(sha1), "version json sha1 mismatch");
    let manifest_path = dir.join("versions").join(VERSION).join(format!("{VERSION}.json"));
    sources::write_file(&manifest_path, &json).unwrap();

    let pins = Pins::for_version(VERSION, sha1);
    let cancel = AtomicBool::new(false);
    let fetch = |url: String| downloads::get_bytes(&url);
    let log = |message: String| eprintln!("{message}");
    mojang::download_http(
        &pins,
        &dir,
        "linux",
        mojang::JOBS,
        fetch,
        &cancel,
        &log,
    )
    .expect("download Minecraft 26.3");
    println!("installed into {}", dir.display());
}
