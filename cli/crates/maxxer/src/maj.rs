//! `maxxer self-update` : remplace le binaire par la dernière release, seulement
//! si sa signature minisign vérifie contre une clé compilée ici (AD-22).

use std::io::Write;
use std::path::Path;

use minisign_verify::{PublicKey, Signature};

use crate::reseau::Depot;

/// Cible de ce binaire, fournie par `build.rs`.
const CIBLE: &str = env!("MAXXER_CIBLE");
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Les quatre cibles publiées par la CI de release.
const PUBLIEES: [&str; 4] = [
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
];

const DEPOT: &str = "https://github.com/Antttoine67/maxxer";
/// Clé principale, puis clé de secours gardée hors ligne.
const CLES: [&str; 2] = [
    include_str!("../maxxer.pub"),
    include_str!("../maxxer-secours.pub"),
];

const LIMITE_SIGNATURE: u64 = 4 * 1024;
const LIMITE_BINAIRE: u64 = 64 * 1024 * 1024;

/// Nom du binaire publié pour `cible` ; `None` si elle n'est pas publiée.
fn nom_publie(cible: &str) -> Option<String> {
    PUBLIEES.contains(&cible).then(|| {
        let ext = if cible.contains("windows") {
            ".exe"
        } else {
            ""
        };
        format!("maxxer-{cible}{ext}")
    })
}

/// Où chercher et avec quelles clés vérifier.
struct Source {
    depot: String,
    cles: Vec<String>,
    /// `http` vers la machine elle-même permis (binaire de test).
    local: bool,
}

impl Source {
    /// `MAXXER_UPDATE_URL` et `MAXXER_UPDATE_PUBKEY` ne comptent que si
    /// `surcharge_permise`, c'est-à-dire dans un binaire de test.
    fn choisir(surcharge_permise: bool, lire: impl Fn(&str) -> Option<String>) -> Source {
        let lire = |nom| lire(nom).filter(|v: &String| surcharge_permise && !v.is_empty());
        let url = lire("MAXXER_UPDATE_URL");
        Source {
            local: url.is_some(),
            depot: url.unwrap_or_else(|| DEPOT.to_owned()),
            cles: lire("MAXXER_UPDATE_PUBKEY")
                .map_or_else(|| CLES.map(str::to_owned).to_vec(), |c| vec![c]),
        }
    }
}

/// `x.y.z` en trois entiers.
fn version(texte: &str) -> Option<(u64, u64, u64)> {
    let mut parties = texte.split('.').map(|p| {
        (!p.is_empty() && p.bytes().all(|o| o.is_ascii_digit()))
            .then(|| p.parse().ok())
            .flatten()
    });
    let v = (parties.next()??, parties.next()??, parties.next()??);
    parties.next().is_none().then_some(v)
}

/// Clé publique : fichier `.pub` complet ou sa seule ligne base64.
fn cle(texte: &str) -> Result<PublicKey, String> {
    let texte = texte.trim();
    if texte.contains('\n') {
        PublicKey::decode(texte)
    } else {
        PublicKey::from_base64(texte)
    }
    .map_err(|e| format!("clé publique illisible : {e}"))
}

/// Vérifie `binaire` contre l'une des clés et rend le commentaire signé.
fn verifier(binaire: &[u8], signature: &[u8], cles: &[String]) -> Result<String, String> {
    let signature = std::str::from_utf8(signature)
        .ok()
        .and_then(|s| Signature::decode(s).ok())
        .ok_or("signature illisible : mise à jour refusée")?;
    let mut cle_connue = false;
    for texte in cles {
        let cle = cle(texte)?;
        // `false` : refuse l'ancien mode non prehashed.
        match cle.verify(binaire, &signature, false) {
            Ok(()) => return Ok(signature.trusted_comment().to_owned()),
            Err(minisign_verify::Error::UnexpectedKeyId) => {}
            Err(_) => cle_connue = true,
        }
    }
    Err(if cle_connue {
        "signature invalide pour ce binaire : mise à jour refusée"
    } else {
        "binaire signé par une clé inconnue : mise à jour refusée"
    }
    .to_owned())
}

/// Le commentaire signé doit être exactement `maxxer <tag sans v> <cible>`.
fn controler_commentaire(commentaire: &str, tag: &str, cible: &str) -> Result<(), String> {
    let attendu = format!("maxxer {} {cible}", &tag[1..]);
    if commentaire == attendu {
        return Ok(());
    }
    Err(format!(
        "la signature annonce « {commentaire} », attendu « {attendu} » : mise à jour refusée"
    ))
}

/// Lance le nouveau binaire avec `--version` : il doit répondre
/// `maxxer <version>` en quelques secondes (système trop ancien, sinon).
fn essayer(chemin: &Path, version: &str) -> Result<(), String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let refus = |detail: String| {
        format!(
            "la nouvelle version ne démarre pas sur ce système ({detail}) : mise à jour refusée, le binaire actuel n'a pas changé. Système trop ancien ? Compile maxxer depuis les sources (voir le README)."
        )
    };
    let mut enfant = Command::new(chemin)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| refus(e.to_string()))?;
    let debut = Instant::now();
    let statut = loop {
        match enfant.try_wait() {
            Ok(Some(statut)) => break statut,
            Ok(None) if debut.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Ok(None) => {
                let _ = enfant.kill();
                let _ = enfant.wait();
                return Err(refus("pas de réponse en 10 s".to_owned()));
            }
            Err(e) => return Err(refus(e.to_string())),
        }
    };
    let mut sortie = String::new();
    if let Some(mut flux) = enfant.stdout.take() {
        let _ = flux.read_to_string(&mut sortie);
    }
    let attendu = format!("maxxer {version}");
    if !statut.success() || sortie.trim() != attendu {
        return Err(refus(format!("{statut}, « {} »", sortie.trim())));
    }
    Ok(())
}

/// Écrit le binaire vérifié à côté de l'actuel, l'essaie, puis le remplace.
fn remplacer(binaire: &[u8], version: &str) -> Result<(), String> {
    let actuel = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .map_err(|e| format!("emplacement du binaire introuvable : {e}"))?;
    let dossier = actuel
        .parent()
        .ok_or("emplacement du binaire introuvable")?;
    let protege = |e: std::io::Error| droits_manquants(dossier, &e);
    // Création exclusive : jamais un fichier préparé par un autre.
    let mut fichier = tempfile::Builder::new()
        .prefix(".maxxer-maj-")
        .tempfile_in(dossier)
        .map_err(protege)?;
    fichier
        .write_all(binaire)
        .and_then(|()| fichier.as_file().sync_all())
        .map_err(protege)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fichier
            .as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o755))
            .map_err(protege)?;
    }
    // Fermé avant le remplacement ; supprimé à la fin, réussite ou échec.
    let temporaire = fichier.into_temp_path();
    essayer(&temporaire, version)?;
    self_replace::self_replace(&temporaire).map_err(|e| {
        // Sous Windows, l'ancien binaire est déplacé avant la copie du nouveau.
        if actuel.exists() {
            protege(e)
        } else {
            let commande = if cfg!(windows) {
                format!("irm {DEPOT}/releases/latest/download/install.ps1 | iex")
            } else {
                format!("curl -fsSL {DEPOT}/releases/latest/download/install.sh | sh")
            };
            format!(
                "remplacement interrompu dans {} : {e}. maxxer n'y est plus : réinstalle-le avec {commande}",
                dossier.display()
            )
        }
    })
}

fn droits_manquants(dossier: &Path, e: &std::io::Error) -> String {
    let conseil = if e.kind() == std::io::ErrorKind::PermissionDenied {
        " Il faut le droit d'écrire dans ce dossier : relance avec le compte propriétaire du binaire, ou réinstalle maxxer dans un dossier à toi."
    } else {
        ""
    };
    format!(
        "remplacement impossible dans {} : {e}. Le binaire actuel n'a pas changé.{conseil}",
        dossier.display()
    )
}

/// Met maxxer à jour depuis la dernière release signée.
pub fn mettre_a_jour() -> Result<(), String> {
    let source = Source::choisir(cfg!(debug_assertions), |n| std::env::var(n).ok());
    mettre_a_jour_depuis(&source, CIBLE)
}

fn mettre_a_jour_depuis(source: &Source, cible: &str) -> Result<(), String> {
    // 1. Avant tout accès réseau.
    let nom = nom_publie(cible).ok_or_else(|| {
        format!(
            "aucun binaire publié pour {cible} : self-update n'est pas possible ici. Compile maxxer depuis les sources (voir le README)."
        )
    })?;
    let actuelle = version(VERSION).ok_or("version de ce binaire illisible")?;
    // 2. Tag résolu une seule fois : signature et binaire viennent de la même release.
    let depot = Depot::nouveau(&source.depot, source.local)?;
    let tag = depot.dernier_tag()?;
    let publiee = tag
        .strip_prefix('v')
        .and_then(version)
        .ok_or_else(|| format!("tag de release inattendu : {tag}"))?;
    if publiee <= actuelle {
        println!("maxxer {VERSION} est déjà à jour (dernière release : {tag}).");
        return Ok(());
    }
    eprintln!("Téléchargement de maxxer {tag} pour {cible}…");
    // 3. En mémoire.
    let signature = depot.telecharger(&tag, &format!("{nom}.minisig"), LIMITE_SIGNATURE)?;
    let binaire = depot.telecharger(&tag, &nom, LIMITE_BINAIRE)?;
    // 4. et 5. Le commentaire n'est lu qu'une fois la signature vérifiée.
    let commentaire = verifier(&binaire, &signature, &source.cles)?;
    controler_commentaire(&commentaire, &tag, cible)?;
    // 6. et 7.
    remplacer(&binaire, &tag[1..])?;
    println!("maxxer mis à jour : {VERSION} → {}.", &tag[1..]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quatre_cibles_publiees() {
        assert_eq!(
            nom_publie("x86_64-pc-windows-msvc").as_deref(),
            Some("maxxer-x86_64-pc-windows-msvc.exe")
        );
        assert_eq!(
            nom_publie("aarch64-apple-darwin").as_deref(),
            Some("maxxer-aarch64-apple-darwin")
        );
        assert_eq!(nom_publie("x86_64-unknown-linux-musl"), None);
        assert_eq!(nom_publie("aarch64-unknown-linux-gnu"), None);
    }

    #[test]
    fn cible_non_publiee_refusee_avant_le_reseau() {
        // Adresse injoignable : une requête donnerait une autre erreur.
        let source = Source {
            depot: "https://0.0.0.0:1".to_owned(),
            cles: Vec::new(),
            local: false,
        };
        let e = mettre_a_jour_depuis(&source, "x86_64-unknown-linux-musl").unwrap_err();
        assert!(
            e.contains("aucun binaire publié pour x86_64-unknown-linux-musl"),
            "{e}"
        );
    }

    #[test]
    fn versions_en_trois_entiers() {
        assert_eq!(version("0.10.2"), Some((0, 10, 2)));
        assert!(version("0.10.2") > version("0.9.9"));
        assert_eq!(version("1.2"), None);
        assert_eq!(version("1.2.3.4"), None);
        assert_eq!(version("1.2.x"), None);
        assert_eq!(version("1.2.+3"), None);
        assert_eq!(version("1.2.3-rc1"), None);
        assert_eq!(version(""), None);
    }

    #[test]
    fn binaire_de_production_sans_surcharge() {
        let env = |n: &str| match n {
            "MAXXER_UPDATE_URL" => Some("http://127.0.0.1:1".to_owned()),
            "MAXXER_UPDATE_PUBKEY" => Some("RWQ-autre".to_owned()),
            _ => None,
        };
        let prod = Source::choisir(false, env);
        assert_eq!(prod.depot, DEPOT);
        assert_eq!(prod.cles, CLES.map(str::to_owned).to_vec());
        assert!(!prod.local);
        let test = Source::choisir(true, env);
        assert_eq!(test.depot, "http://127.0.0.1:1");
        assert_eq!(test.cles, vec!["RWQ-autre".to_owned()]);
    }

    #[test]
    fn cles_compilees_lisibles_et_distinctes() {
        let a = cle(CLES[0]).unwrap();
        let b = cle(CLES[1]).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn commentaire_exact() {
        let cible = "x86_64-unknown-linux-gnu";
        assert!(
            controler_commentaire("maxxer 0.2.0 x86_64-unknown-linux-gnu", "v0.2.0", cible).is_ok()
        );
        for faux in [
            "maxxer 0.2.0 x86_64-pc-windows-msvc",
            "maxxer 0.1.9 x86_64-unknown-linux-gnu",
            "maxxer 0.2.0 x86_64-unknown-linux-gnu ",
            "timestamp:1\tfile:maxxer",
        ] {
            assert!(
                controler_commentaire(faux, "v0.2.0", cible).is_err(),
                "{faux}"
            );
        }
    }
}
