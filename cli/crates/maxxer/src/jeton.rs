//! Rangement du jeton machine : trousseau du système ; sur un Linux sans
//! trousseau, fichier `token` en 0600 dans le dossier de données.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const SERVICE: &str = "maxxer";
const COMPTE: &str = "jeton-machine";

/// Où le jeton a été rangé.
#[derive(Debug, PartialEq, Eq)]
pub enum Rangement {
    Trousseau,
    Fichier,
}

pub trait Magasin {
    fn lire(&self) -> Result<Option<String>, String>;
    fn ranger(&self, jeton: &str) -> Result<Rangement, String>;
    /// Le jeton est-il dans un fichier, faute de trousseau ?
    fn en_fichier(&self) -> bool {
        false
    }
}

pub struct Systeme {
    fichier: PathBuf,
    /// Témoin vide : le jeton a été rangé dans le trousseau.
    temoin: PathBuf,
    /// `MAXXER_TOKEN_STORE=file`, pour les tests : ignoré par un binaire de
    /// production.
    fichier_seul: bool,
}

/// Le repli fichier n'existe que sous Linux (et dans les binaires de test).
const REPLI: bool = cfg!(any(target_os = "linux", debug_assertions));

impl Systeme {
    pub fn nouveau(dossier: &Path) -> Systeme {
        let demande = std::env::var("MAXXER_TOKEN_STORE").is_ok_and(|v| v == "file");
        Systeme {
            fichier: dossier.join("token"),
            temoin: dossier.join("trousseau"),
            fichier_seul: cfg!(debug_assertions) && demande,
        }
    }

    fn ecrire_fichier(&self, jeton: &str) -> io::Result<()> {
        use std::io::Write;
        if let Some(parent) = self.fichier.parent() {
            fs::create_dir_all(parent)?;
        }
        // Temporaire puis renommage : jamais de jeton tronqué.
        let temporaire = self.fichier.with_extension("tmp");
        match fs::remove_file(&temporaire) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let mut options = fs::File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut fichier = options.open(&temporaire)?;
        fichier.write_all(jeton.as_bytes())?;
        fichier.sync_all()?;
        drop(fichier);
        fs::rename(&temporaire, &self.fichier)
    }
}

fn entree() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, COMPTE)
}

fn inaccessible(erreur: &keyring::Error) -> String {
    let remede = if cfg!(target_os = "linux") {
        " Déverrouille-le. S'il n'existe plus sur ce système, supprime le fichier « trousseau » du dossier de données de maxxer, puis refais maxxer login."
    } else {
        ""
    };
    format!("trousseau du système inaccessible : {erreur}.{remede}")
}

impl Magasin for Systeme {
    fn en_fichier(&self) -> bool {
        REPLI && self.fichier.exists()
    }

    fn lire(&self) -> Result<Option<String>, String> {
        if REPLI {
            match fs::read_to_string(&self.fichier) {
                Ok(j) => return Ok(Some(j)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("lecture du jeton impossible : {e}")),
            }
        }
        if self.fichier_seul {
            return Ok(None);
        }
        match entree().and_then(|e| e.get_password()) {
            Ok(j) => Ok(Some(j)),
            Err(keyring::Error::NoEntry) => Ok(None),
            // Linux sans service de secrets : pas de trousseau, donc pas de jeton.
            // Avec le témoin, le trousseau est seulement verrouillé ou hors de portée.
            Err(_) if cfg!(target_os = "linux") && !self.temoin.exists() => Ok(None),
            Err(e) => Err(inaccessible(&e)),
        }
    }

    fn ranger(&self, jeton: &str) -> Result<Rangement, String> {
        if !self.fichier_seul {
            match entree().and_then(|e| e.set_password(jeton)) {
                Ok(()) => {
                    // `lire` préfère ce fichier : un ancien jeton masquerait le nouveau.
                    match fs::remove_file(&self.fichier) {
                        Err(e) if e.kind() != io::ErrorKind::NotFound => {
                            return Err(format!("suppression de l'ancien jeton impossible : {e}"));
                        }
                        _ => {}
                    }
                    fs::write(&self.temoin, b"")
                        .map_err(|e| format!("écriture impossible : {e}"))?;
                    return Ok(Rangement::Trousseau);
                }
                Err(e) if !cfg!(target_os = "linux") || self.temoin.exists() => {
                    return Err(inaccessible(&e));
                }
                Err(_) => {}
            }
        }
        self.ecrire_fichier(jeton)
            .map_err(|e| format!("écriture du jeton impossible : {e}"))?;
        Ok(Rangement::Fichier)
    }
}
