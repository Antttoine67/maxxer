//! `install.sh` contre un faux dossier de release : installation dans le
//! dossier de l'utilisateur, refus d'une somme ou d'une signature fausse.
#![cfg(unix)]

#[allow(dead_code)]
mod commun;
#[allow(dead_code)]
mod serveur;

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use commun::{Temp, texte};
use minisign::{KeyAlgorithm, KeyPair};
use serveur::{Brute, Serveur};
use sha2::{Digest, Sha256};

const CIBLE: &str = env!("MAXXER_CIBLE");
const BINAIRE: &[u8] = b"#!/bin/sh\necho 'maxxer 9.9.9'\n";

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../install.sh")
}

fn hex(octets: &[u8]) -> String {
    Sha256::digest(octets)
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect()
}

struct Release {
    sommes: String,
    signature: String,
}

/// Faux `releases/latest/download/`.
fn servir(release: Release) -> Serveur {
    let nom = format!("maxxer-{CIBLE}");
    Serveur::brut(move |r| {
        Some(match r.route.trim_start_matches('/') {
            n if n == nom => Brute::ok(BINAIRE),
            n if n == format!("{nom}.minisig") => Brute::ok(release.signature.clone()),
            "SHA256SUMS" => Brute::ok(release.sommes.clone()),
            _ => Brute::statut(404),
        })
    })
}

fn signee(cle: &KeyPair, commentaire: &str) -> String {
    minisign::sign(
        Some(&cle.pk),
        &cle.sk,
        Cursor::new(BINAIRE),
        Some(commentaire),
        None,
    )
    .unwrap()
    .into_string()
}

fn sommes(somme: &str) -> String {
    format!(
        "{}  install.sh\n{somme}  maxxer-{CIBLE}\n{}  maxxer-autre\n",
        hex(b"x"),
        hex(b"y")
    )
}

fn installer(url: &str, maison: &Path, cle: &KeyPair) -> Output {
    Command::new("sh")
        .arg(script())
        .env("HOME", maison)
        .env_remove("MAXXER_INSTALL_DIR")
        .env("MAXXER_INSTALL_URL", url)
        .env("MAXXER_INSTALL_PUBKEY", cle.pk.to_base64())
        .output()
        .expect("lancement de install.sh")
}

/// La cible que le script trouvera sur cette machine est-elle publiée ?
fn publiee(sortie: &Output) -> bool {
    let publiees = [
        "x86_64-unknown-linux-gnu",
        "aarch64-apple-darwin",
        "x86_64-apple-darwin",
    ];
    if publiees.contains(&CIBLE) {
        return true;
    }
    assert!(!sortie.status.success());
    assert!(texte(&sortie.stderr).contains("aucun binaire publié"));
    false
}

fn minisign_present() -> bool {
    Command::new("sh")
        .args(["-c", "command -v minisign"])
        .output()
        .is_ok_and(|s| s.status.success())
}

#[test]
fn r9_installation_en_une_commande() {
    let cle = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
    let maison = Temp::nouveau("installation");
    let s = servir(Release {
        sommes: sommes(&hex(BINAIRE)),
        signature: signee(&cle, &format!("maxxer 9.9.9 {CIBLE}")),
    });
    let sortie = installer(&s.url, &maison.0, &cle);
    if !publiee(&sortie) {
        return;
    }
    let dit = texte(&sortie.stdout);
    assert!(sortie.status.success(), "{dit}{}", texte(&sortie.stderr));
    let installe = maison.0.join(".local/bin/maxxer");
    assert_eq!(fs::read(&installe).unwrap(), BINAIRE);
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        fs::metadata(&installe).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert!(dit.contains("maxxer 9.9.9 installé"), "{dit}");
    assert!(dit.contains("export PATH="), "{dit}");
    if minisign_present() {
        assert!(dit.contains("Signature vérifiée"), "{dit}");
    }
    // Rien d'autre dans le dossier d'installation.
    assert_eq!(installe.parent().unwrap().read_dir().unwrap().count(), 1);
}

#[test]
fn r9_installation_somme_fausse() {
    let cle = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
    for sommes in [
        sommes(&hex(b"autre")),
        format!("{}  install.sh\n", hex(b"x")),
    ] {
        let maison = Temp::nouveau("installation");
        let s = servir(Release {
            sommes,
            signature: signee(&cle, &format!("maxxer 9.9.9 {CIBLE}")),
        });
        let sortie = installer(&s.url, &maison.0, &cle);
        if !publiee(&sortie) {
            return;
        }
        assert!(!sortie.status.success());
        assert!(texte(&sortie.stderr).contains("rien n'est installé"));
        assert!(!maison.0.join(".local").exists());
    }
}

#[test]
fn r9_installation_signature_fausse() {
    if !minisign_present() {
        return;
    }
    let cle = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
    let autre = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
    for signature in [
        signee(&autre, &format!("maxxer 9.9.9 {CIBLE}")),
        signee(&cle, "maxxer 9.9.9 x86_64-pc-windows-msvc"),
    ] {
        let maison = Temp::nouveau("installation");
        let s = servir(Release {
            sommes: sommes(&hex(BINAIRE)),
            signature,
        });
        let sortie = installer(&s.url, &maison.0, &cle);
        if !publiee(&sortie) {
            return;
        }
        assert!(!sortie.status.success());
        assert!(texte(&sortie.stderr).contains("signature invalide"));
        assert!(!maison.0.join(".local").exists());
    }
}

#[test]
fn r9_installation_binaire_qui_ne_demarre_pas() {
    const CASSE: &[u8] = b"#!/bin/sh\nexit 1\n";
    let cle = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
    let signature = minisign::sign(
        Some(&cle.pk),
        &cle.sk,
        Cursor::new(CASSE),
        Some(&format!("maxxer 9.9.9 {CIBLE}")),
        None,
    )
    .unwrap()
    .into_string();
    let nom = format!("maxxer-{CIBLE}");
    let sommes = sommes(&hex(CASSE));
    let s = Serveur::brut(move |r| {
        Some(match r.route.trim_start_matches('/') {
            n if n == nom => Brute::ok(CASSE),
            n if n == format!("{nom}.minisig") => Brute::ok(signature.clone()),
            "SHA256SUMS" => Brute::ok(sommes.clone()),
            _ => Brute::statut(404),
        })
    });
    let maison = Temp::nouveau("installation");
    let dossier = maison.0.join(".local/bin");
    fs::create_dir_all(&dossier).unwrap();
    fs::write(dossier.join("maxxer"), b"ancien").unwrap();
    let sortie = installer(&s.url, &maison.0, &cle);
    if !publiee(&sortie) {
        return;
    }
    assert!(!sortie.status.success());
    assert!(texte(&sortie.stderr).contains("ne démarre pas"));
    assert_eq!(fs::read(dossier.join("maxxer")).unwrap(), b"ancien");
    assert_eq!(dossier.read_dir().unwrap().count(), 1);
}

#[test]
fn r9_installation_adresse_locale_stricte() {
    let cle = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
    let maison = Temp::nouveau("installation");
    for url in [
        "http://localhost:1@evil.example/x",
        "http://127.0.0.1:80x",
        "http://evil.example",
    ] {
        let sortie = installer(url, &maison.0, &cle);
        assert!(!sortie.status.success());
        let erreur = texte(&sortie.stderr);
        if publiee(&sortie) {
            assert!(erreur.contains("https://"), "{url} : {erreur}");
        }
    }
}
