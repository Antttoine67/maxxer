//! Critère 7 : `releve` et `sources` n'embarquent aucun crate réseau.

use std::path::Path;
use std::process::Command;

const INTERDITS: &[&str] = &[
    "hyper",
    "reqwest",
    "ureq",
    "http",
    "h2",
    "rustls",
    "native-tls",
    "openssl",
    "curl",
    "isahc",
    "tokio",
    "minreq",
    "attohttpc",
    "openssl-sys",
    "boring",
    "surf",
    "socket2",
];

#[test]
fn critere_7_releve_et_sources_sans_reseau() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let sortie = Command::new(cargo)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args([
            "tree",
            "-p",
            "releve",
            "-p",
            "sources",
            "-e",
            "normal,build",
            "--prefix",
            "none",
            "--format",
            "{p}",
            "--offline",
        ])
        .output()
        .expect("lancement de cargo tree");
    assert!(
        sortie.status.success(),
        "cargo tree : {}",
        String::from_utf8_lossy(&sortie.stderr)
    );
    let arbre = String::from_utf8(sortie.stdout).expect("UTF-8");

    let crates: Vec<&str> = arbre
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    assert!(crates.contains(&"serde_json"), "arbre inattendu : {arbre}");
    for c in &crates {
        assert!(
            !INTERDITS.contains(c),
            "crate réseau « {c} » dans releve ou sources"
        );
    }
}
