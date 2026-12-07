//! État local, lu ici en lecture seule. La story 1.3 (`sync`) l'écrira.
//!
//! Dossier : `$MAXXER_DATA_DIR`, sinon `%APPDATA%\maxxer`,
//! `~/Library/Application Support/maxxer` ou `~/.local/share/maxxer`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use releve::{Empreinte128, Jour, Outil, Releve, Sha256Hex};
use serde::Deserialize;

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
#[derive(Debug, Deserialize)]
pub struct Etat {
    pub state_version: u32,
    #[serde(default = "seq_initial")]
    pub next_seq: u64,
    #[serde(default)]
    pub last_hash: Option<Sha256Hex>,
    /// Dernier relevé accepté par (outil, jour).
    #[serde(default)]
    pub last_sent: BTreeMap<Outil, BTreeMap<Jour, Releve>>,
}

fn seq_initial() -> u64 {
    1
}

impl Default for Etat {
    fn default() -> Self {
        Etat {
            state_version: STATE_VERSION,
            next_seq: 1,
            last_hash: None,
            last_sent: BTreeMap::new(),
        }
    }
}

#[derive(Debug)]
pub enum ErreurEtat {
    Lecture(io::Error),
    Illisible(serde_json::Error),
    VersionInconnue(u32),
    /// Chemin relatif au dossier de données (`sent/<outil>/<jour>.fp`), jamais absolu.
    EmpreintesIllisibles(String),
}

impl std::fmt::Display for ErreurEtat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurEtat::Lecture(e) => write!(f, "lecture de l'état local impossible : {e}"),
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
    let chemin = dossier
        .join("sent")
        .join(outil.nom())
        .join(format!("{jour}.fp"));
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
