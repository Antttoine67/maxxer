//! État local : `state.json`, `sent/`, verrou. Toute écriture est atomique
//! (AD-20) ; `inspect` n'appelle que les fonctions de lecture.
//!
//! Dossier : `$MAXXER_DATA_DIR`, sinon `%APPDATA%\maxxer`,
//! `~/Library/Application Support/maxxer` ou `~/.local/share/maxxer`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use releve::{Empreinte128, Jour, Outil, Releve, Sha256Hex};
use serde::{Deserialize, Serialize};

/// Version du format de `state.json` comprise par ce binaire.
pub const STATE_VERSION: u32 = 1;

pub fn dossier_donnees() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("MAXXER_DATA_DIR").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(d));
    }
    directories::BaseDirs::new().map(|b| b.data_dir().join("maxxer"))
}

/// `state.json`. Les champs inconnus (ajoutés par des stories suivantes) sont
/// ignorés ; un relevé mémorisé doit, lui, respecter le contrat v1.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Etat {
    pub state_version: u32,
    /// UUIDv4 aléatoire, créé au premier `login` (AD-21).
    #[serde(default)]
    pub installation_id: Option<String>,
    /// Pourquoi plus rien ne part, jusqu'au prochain `login`.
    #[serde(default)]
    pub blocage: Option<Blocage>,
    #[serde(default = "seq_initial")]
    pub next_seq: u64,
    #[serde(default)]
    pub last_hash: Option<Sha256Hex>,
    /// Dernier relevé accepté par (outil, jour).
    #[serde(default)]
    pub last_sent: BTreeMap<Outil, BTreeMap<Jour, Releve>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Blocage {
    /// `409` ou `400` : la chaîne ne peut plus avancer.
    Conflit,
    /// `401` : jeton révoqué.
    Revoque,
}

fn seq_initial() -> u64 {
    1
}

impl Default for Etat {
    fn default() -> Self {
        Etat {
            state_version: STATE_VERSION,
            installation_id: None,
            blocage: None,
            next_seq: 1,
            last_hash: None,
            last_sent: BTreeMap::new(),
        }
    }
}

#[derive(Debug)]
pub enum ErreurEtat {
    Lecture(io::Error),
    Ecriture(io::Error),
    Illisible(serde_json::Error),
    VersionInconnue(u32),
    /// Chemin relatif au dossier de données (`sent/<outil>/<jour>.fp`), jamais absolu.
    EmpreintesIllisibles(String),
}

impl std::fmt::Display for ErreurEtat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurEtat::Lecture(e) => write!(f, "lecture de l'état local impossible : {e}"),
            ErreurEtat::Ecriture(e) => write!(f, "écriture de l'état local impossible : {e}"),
            ErreurEtat::Illisible(e) => write!(
                f,
                "l'état local (state.json) est illisible ({e}) ; rien n'a été modifié"
            ),
            ErreurEtat::VersionInconnue(v) => write!(
                f,
                "l'état local est en version {v}, plus récente que ce binaire ({STATE_VERSION}) ; mets maxxer à jour"
            ),
            ErreurEtat::EmpreintesIllisibles(p) => write!(
                f,
                "fichier d'empreintes envoyées illisible : {p} ; rien n'a été modifié"
            ),
        }
    }
}

pub fn lire_etat(dossier: &Path) -> Result<Etat, ErreurEtat> {
    let chemin = dossier.join("state.json");
    let octets = match fs::read(&chemin) {
        Ok(o) => o,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Etat::default()),
        Err(e) => return Err(ErreurEtat::Lecture(e)),
    };
    let etat: Etat = serde_json::from_slice(&octets).map_err(ErreurEtat::Illisible)?;
    if etat.state_version > STATE_VERSION {
        return Err(ErreurEtat::VersionInconnue(etat.state_version));
    }
    Ok(etat)
}

/// Empreintes déjà envoyées pour (outil, jour) : `sent/<outil>/<jour>.fp`,
/// suite binaire d'empreintes de 16 octets.
pub fn empreintes_envoyees(
    dossier: &Path,
    outil: Outil,
    jour: &Jour,
) -> Result<BTreeSet<Empreinte128>, ErreurEtat> {
    let chemin = chemin_empreintes(dossier, outil, jour);
    let octets = match fs::read(&chemin) {
        Ok(o) => o,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(ErreurEtat::Lecture(e)),
    };
    let (blocs, reste) = octets.as_chunks::<16>();
    if !reste.is_empty() {
        return Err(ErreurEtat::EmpreintesIllisibles(format!(
            "sent/{}/{jour}.fp",
            outil.nom()
        )));
    }
    Ok(blocs.iter().map(|b| Empreinte128(*b)).collect())
}

fn chemin_empreintes(dossier: &Path, outil: Outil, jour: &Jour) -> PathBuf {
    dossier
        .join("sent")
        .join(outil.nom())
        .join(format!("{jour}.fp"))
}

/// Écrit dans un fichier temporaire voisin, puis renomme : le fichier visé est
/// toujours entier, ancien ou nouveau.
pub fn ecrire_atomique(chemin: &Path, octets: &[u8]) -> io::Result<()> {
    if let Some(parent) = chemin.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporaire = chemin.with_extension("tmp");
    let mut fichier = File::create(&temporaire)?;
    fichier.write_all(octets)?;
    fichier.sync_all()?;
    drop(fichier);
    fs::rename(&temporaire, chemin)
}

pub fn enregistrer(dossier: &Path, etat: &Etat) -> io::Result<()> {
    let octets = serde_json::to_vec_pretty(etat).map_err(io::Error::other)?;
    ecrire_atomique(&dossier.join("state.json"), &octets)
}

/// Ajoute des empreintes à `sent/<outil>/<jour>.fp` (union, donc rejouable).
pub fn ajouter_empreintes(
    dossier: &Path,
    outil: Outil,
    jour: &Jour,
    nouvelles: &[Empreinte128],
) -> Result<(), ErreurEtat> {
    if nouvelles.is_empty() {
        return Ok(());
    }
    let mut toutes = empreintes_envoyees(dossier, outil, jour)?;
    toutes.extend(nouvelles.iter().copied());
    let octets: Vec<u8> = toutes.iter().flat_map(|e| e.0).collect();
    ecrire_atomique(&chemin_empreintes(dossier, outil, jour), &octets).map_err(ErreurEtat::Ecriture)
}

/// Supprime les fichiers d'empreintes non modifiés depuis 35 jours.
pub fn purger_empreintes(dossier: &Path) {
    const RETENTION: Duration = Duration::from_secs(35 * 24 * 3600);
    let Ok(outils) = fs::read_dir(dossier.join("sent")) else {
        return;
    };
    for outil in outils.flatten() {
        let Ok(fichiers) = fs::read_dir(outil.path()) else {
            continue;
        };
        for fichier in fichiers.flatten() {
            let age = fichier
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.elapsed().ok());
            if age.is_some_and(|a| a > RETENTION) {
                let _ = fs::remove_file(fichier.path());
            }
        }
    }
}

/// Verrou exclusif de `sync` et `login`, relâché à la destruction du fichier.
/// `None` : un autre processus le tient.
pub fn verrouiller(dossier: &Path) -> io::Result<Option<File>> {
    fs::create_dir_all(dossier)?;
    let fichier = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dossier.join("sync.lock"))?;
    match fichier.try_lock() {
        Ok(()) => Ok(Some(fichier)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}
