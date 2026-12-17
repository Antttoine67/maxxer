//! `maxxer self-update` contre un faux GitHub : une ligne de la matrice par test.
//! Chaque test met à jour une copie du binaire, jamais celui de cargo.

#[allow(dead_code)]
mod commun;
#[allow(dead_code)]
mod serveur;

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Output;

use commun::{Temp, binaire_en, texte};
use minisign::{KeyAlgorithm, KeyPair};
use serveur::{Brute, Requete, Serveur};

const CIBLE: &str = env!("MAXXER_CIBLE");
const VERSION: &str = env!("CARGO_PKG_VERSION");
const PUBLIEES: [&str; 4] = [
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
];

fn nom() -> String {
    let ext = if CIBLE.contains("windows") {
        ".exe"
    } else {
        ""
    };
    format!("maxxer-{CIBLE}{ext}")
}

/// Le binaire de test vient-il d'une cible publiée ? Sinon, `self-update` doit
/// refuser avant tout accès réseau, et le test s'arrête là.
fn cible_publiee(sortie: &Output, s: &Serveur) -> bool {
    if PUBLIEES.contains(&CIBLE) {
        return true;
    }
    assert!(!sortie.status.success());
    assert!(texte(&sortie.stderr).contains(&format!("aucun binaire publié pour {CIBLE}")));
    assert!(s.recues().is_empty());
    false
}

struct Cle(KeyPair);

impl Cle {
    fn nouvelle() -> Cle {
        Cle(KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).expect("clé de test"))
    }

    fn publique(&self) -> String {
        self.0.pk.to_base64()
    }

    fn signer(&self, octets: &[u8], commentaire: &str) -> Vec<u8> {
        minisign::sign(
            Some(&self.0.pk),
            &self.0.sk,
            Cursor::new(octets),
            Some(commentaire),
            None,
        )
        .expect("signature de test")
        .into_string()
        .into_bytes()
    }
}

/// Une copie du binaire de test, seule dans son dossier.
struct Installation {
    _dossier: Temp,
    chemin: PathBuf,
    origine: Vec<u8>,
}

impl Installation {
    fn nouvelle() -> Installation {
        let dossier = Temp::nouveau("maj");
        let chemin = dossier
            .0
            .join(format!("maxxer{}", std::env::consts::EXE_SUFFIX));
        fs::copy(env!("CARGO_BIN_EXE_maxxer"), &chemin).expect("copie du binaire");
        let origine = fs::read(&chemin).expect("lecture du binaire");
        Installation {
            _dossier: dossier,
            chemin,
            origine,
        }
    }

    fn lancer(&self, url: &str, cle: &str) -> Output {
        binaire_en(&self.chemin)
            .env("MAXXER_UPDATE_URL", url)
            .env("MAXXER_UPDATE_PUBKEY", cle)
            .arg("self-update")
            .output()
            .expect("lancement de la copie")
    }

    /// Ancien binaire identique octet pour octet, aucun fichier temporaire laissé.
    fn intact(&self) {
        assert!(
            fs::read(&self.chemin).unwrap() == self.origine,
            "binaire modifié"
        );
        let fichiers: Vec<_> = fs::read_dir(self.chemin.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(fichiers.len(), 1, "fichiers laissés : {fichiers:?}");
    }
}

/// Faux GitHub : `latest` → `tag`, fichiers servis après une redirection
/// vers `/actifs/…` sur le même hôte.
struct Github {
    tag: String,
    binaire: Option<Brute>,
    signature: Option<Brute>,
}

impl Github {
    fn servir(self) -> Serveur {
        let base = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let adresse = std::sync::Arc::clone(&base);
        let nom = nom();
        let s = Serveur::brut(move |r: &Requete| {
            let base = adresse.lock().unwrap().clone();
            let telechargement = format!("/releases/download/{}/", self.tag);
            Some(match r.route.as_str() {
                "/releases/latest" => {
                    Brute::redirection(&format!("{base}/releases/tag/{}", self.tag))
                }
                route if route.starts_with(&telechargement) => {
                    let fichier = &route[telechargement.len()..];
                    Brute::redirection(&format!("{base}/actifs/{fichier}"))
                }
                route if route == format!("/actifs/{nom}") => {
                    self.binaire.clone().unwrap_or(Brute::statut(404))
                }
                route if route == format!("/actifs/{nom}.minisig") => {
                    self.signature.clone().unwrap_or(Brute::statut(404))
                }
                _ => Brute::statut(404),
            })
        });
        *base.lock().unwrap() = s.url.clone();
        s
    }
}

/// Nouveau binaire : sous Unix, un script qui répond comme maxxer 9.9.9.
fn nouveau_binaire() -> Vec<u8> {
    b"#!/bin/sh\necho 'maxxer 9.9.9'\n".to_vec()
}

fn release_signee(cle: &Cle, commentaire: &str) -> Github {
    let binaire = nouveau_binaire();
    Github {
        tag: "v9.9.9".to_owned(),
        signature: Some(Brute::ok(cle.signer(&binaire, commentaire))),
        binaire: Some(Brute::ok(binaire)),
    }
}

fn commentaire() -> String {
    format!("maxxer 9.9.9 {CIBLE}")
}

/// Échec attendu : sortie en erreur, cause expliquée, binaire intact.
fn refus(github: Github, cle: &Cle, cause: &str) {
    let i = Installation::nouvelle();
    let s = github.servir();
    let sortie = i.lancer(&s.url, &cle.publique());
    if !cible_publiee(&sortie, &s) {
        return;
    }
    assert!(!sortie.status.success(), "{}", texte(&sortie.stdout));
    let erreur = texte(&sortie.stderr);
    assert!(
        erreur.contains(cause),
        "attendu « {cause} », reçu : {erreur}"
    );
    i.intact();
}

#[test]
fn r9_mise_a_jour_valide() {
    let cle = Cle::nouvelle();
    let i = Installation::nouvelle();
    let s = release_signee(&cle, &commentaire()).servir();
    let sortie = i.lancer(&s.url, &cle.publique());
    if !cible_publiee(&sortie, &s) {
        return;
    }
    // Sous Windows, le script de test ne peut pas démarrer : l'essai le refuse.
    if cfg!(windows) {
        assert!(!sortie.status.success());
        assert!(texte(&sortie.stderr).contains("ne démarre pas"));
        i.intact();
        return;
    }
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert!(texte(&sortie.stdout).contains("9.9.9"));
    assert_eq!(fs::read(&i.chemin).unwrap(), nouveau_binaire());
    let fichiers = fs::read_dir(i.chemin.parent().unwrap()).unwrap().count();
    assert_eq!(fichiers, 1, "fichier temporaire laissé");
    let routes: Vec<String> = s.recues().into_iter().map(|r| r.route).collect();
    let nom = nom();
    assert_eq!(
        routes,
        [
            "/releases/latest".to_owned(),
            format!("/releases/download/v9.9.9/{nom}.minisig"),
            format!("/actifs/{nom}.minisig"),
            format!("/releases/download/v9.9.9/{nom}"),
            format!("/actifs/{nom}"),
        ]
    );
    #[cfg(unix)]
    {
        let version = std::process::Command::new(&i.chemin)
            .arg("--version")
            .output()
            .unwrap();
        assert_eq!(texte(&version.stdout).trim(), "maxxer 9.9.9");
    }
}

#[test]
fn r9_deja_a_jour() {
    let cle = Cle::nouvelle();
    let i = Installation::nouvelle();
    for tag in [format!("v{VERSION}"), "v0.0.1".to_owned()] {
        let s = Github {
            tag,
            binaire: None,
            signature: None,
        }
        .servir();
        let sortie = i.lancer(&s.url, &cle.publique());
        if !cible_publiee(&sortie, &s) {
            return;
        }
        assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
        assert!(texte(&sortie.stdout).contains("déjà à jour"));
        assert_eq!(s.recues().len(), 1, "binaire téléchargé");
        i.intact();
    }
}

#[test]
fn r9_signature_alteree() {
    let cle = Cle::nouvelle();
    // Signature d'un autre fichier.
    let mut github = release_signee(&cle, &commentaire());
    github.signature = Some(Brute::ok(cle.signer(b"autre fichier", &commentaire())));
    refus(github, &cle, "signature invalide");
    // Binaire modifié après signature.
    let mut github = release_signee(&cle, &commentaire());
    github.binaire = Some(Brute::ok(b"#!/bin/sh\necho pirate\n".to_vec()));
    refus(github, &cle, "signature invalide");
    // Commentaire changé après signature.
    let mut github = release_signee(&cle, &format!("maxxer 9.9.8 {CIBLE}"));
    let signee = texte(&github.signature.unwrap().corps).replace("9.9.8", "9.9.9");
    github.signature = Some(Brute::ok(signee));
    refus(github, &cle, "signature invalide");
    // Pas une signature.
    let mut github = release_signee(&cle, &commentaire());
    github.signature = Some(Brute::ok("n'importe quoi"));
    refus(github, &cle, "signature illisible");
}

#[test]
fn r9_signature_absente() {
    let cle = Cle::nouvelle();
    let mut github = release_signee(&cle, &commentaire());
    github.signature = None;
    refus(github, &cle, ".minisig absent de la release v9.9.9");
}

#[test]
fn r9_cle_inconnue() {
    let cle = Cle::nouvelle();
    let autre = Cle::nouvelle();
    refus(release_signee(&autre, &commentaire()), &cle, "clé inconnue");
}

#[test]
fn r9_autre_cible_ou_retour_en_arriere() {
    let cle = Cle::nouvelle();
    let autre = if CIBLE == "x86_64-pc-windows-msvc" {
        "x86_64-unknown-linux-gnu"
    } else {
        "x86_64-pc-windows-msvc"
    };
    for faux in [
        format!("maxxer 9.9.9 {autre}"),
        format!("maxxer 0.0.1 {CIBLE}"),
        format!("maxxer 9.9.8 {CIBLE}"),
        "timestamp:1\tfile:maxxer".to_owned(),
    ] {
        refus(release_signee(&cle, &faux), &cle, "attendu « maxxer 9.9.9");
    }
}

#[test]
fn r9_redirection_etrangere() {
    let cle = Cle::nouvelle();
    for vers in [
        "https://evil.example/maxxer",
        "http://github.com/maxxer",
        "https://github.com.evil.example/maxxer",
        "http://192.0.2.1/maxxer",
    ] {
        let mut github = release_signee(&cle, &commentaire());
        github.binaire = Some(Brute::redirection(vers));
        refus(github, &cle, "redirection refusée");
    }
}

#[test]
fn r9_trop_de_redirections() {
    let cle = Cle::nouvelle();
    let mut github = release_signee(&cle, &commentaire());
    github.binaire = Some(Brute::redirection(&format!("/actifs/{}", nom())));
    refus(github, &cle, "trop de redirections");
}

#[test]
fn r9_trop_gros_ou_coupe() {
    let cle = Cle::nouvelle();
    // Annoncé au-delà de 64 Mio.
    let mut github = release_signee(&cle, &commentaire());
    github.binaire = Some(Brute {
        longueur: Some(64 * 1024 * 1024 + 1),
        ..Brute::ok(nouveau_binaire())
    });
    refus(github, &cle, "dépasse");
    // Signature de plus de 4 Kio.
    let mut github = release_signee(&cle, &commentaire());
    github.signature = Some(Brute::ok(vec![b'a'; 4097]));
    refus(github, &cle, "dépasse");
    // Réponse tronquée.
    let mut github = release_signee(&cle, &commentaire());
    github.binaire = Some(Brute {
        longueur: Some(1000),
        ..Brute::ok(nouveau_binaire())
    });
    refus(github, &cle, "interrompu");
    // Réseau coupé.
    let i = Installation::nouvelle();
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", ecoute.local_addr().unwrap());
    drop(ecoute);
    let sortie = i.lancer(&url, &cle.publique());
    assert!(!sortie.status.success());
    if PUBLIEES.contains(&CIBLE) {
        assert!(texte(&sortie.stderr).contains("injoignable"));
    }
    i.intact();
}

/// Binaire signé qui ne démarre pas ici (glibc trop ancienne…) ou qui ne
/// répond pas `maxxer 9.9.9` : refusé avant le remplacement.
#[cfg(unix)]
#[test]
fn r9_nouveau_binaire_qui_ne_demarre_pas() {
    let cle = Cle::nouvelle();
    for script in [
        "#!/bin/sh\necho 'maxxer 9.9.9'\nexit 1\n",
        "#!/bin/sh\necho 'maxxer 1.0.0'\n",
        "#!/bin/sh\nexit 127\n",
    ] {
        let binaire = script.as_bytes().to_vec();
        let github = Github {
            tag: "v9.9.9".to_owned(),
            signature: Some(Brute::ok(cle.signer(&binaire, &commentaire()))),
            binaire: Some(Brute::ok(binaire)),
        };
        refus(github, &cle, "ne démarre pas sur ce système");
    }
}

#[cfg(unix)]
#[test]
fn r9_dossier_protege() {
    use std::os::unix::fs::PermissionsExt;
    let cle = Cle::nouvelle();
    let i = Installation::nouvelle();
    let dossier = i.chemin.parent().unwrap().to_owned();
    fs::set_permissions(&dossier, fs::Permissions::from_mode(0o555)).unwrap();
    // root écrit partout : le cas ne se teste pas.
    if fs::write(dossier.join("essai"), b"").is_ok() {
        fs::set_permissions(&dossier, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let s = release_signee(&cle, &commentaire()).servir();
    let sortie = i.lancer(&s.url, &cle.publique());
    fs::set_permissions(&dossier, fs::Permissions::from_mode(0o755)).unwrap();
    if !cible_publiee(&sortie, &s) {
        return;
    }
    assert!(!sortie.status.success());
    let erreur = texte(&sortie.stderr);
    assert!(
        erreur.contains("droit d'écrire dans ce dossier"),
        "{erreur}"
    );
    i.intact();
}

/// Les clés écrites dans les scripts sont celles compilées dans maxxer.
#[test]
fn scripts_avec_les_cles_compilees() {
    let racine = Path::new(env!("CARGO_MANIFEST_DIR"));
    for script in ["../../../install.sh", "../../../install.ps1"] {
        let contenu = fs::read_to_string(racine.join(script)).unwrap();
        for pub_ in ["maxxer.pub", "maxxer-secours.pub"] {
            let cle = fs::read_to_string(racine.join(pub_)).unwrap();
            let cle = cle.lines().nth(1).unwrap().trim();
            assert!(contenu.contains(cle), "{pub_} absente de {script}");
        }
    }
}
