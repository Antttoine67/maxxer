//! Usage Cursor. Les tokens ne sont pas sur le disque : `maxxer cursor on` les
//! télécharge depuis cursor.com dans un cache local de chiffres, lu ici. Les
//! messages humains viennent de `state.vscdb` (type et date seulement, extraits
//! par SQLite : le texte n'est jamais chargé). Ce module ne lit pas le jeton de
//! session et ne fait aucun réseau (AD-19).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use releve::{Empreinte128, MAX_TOKENS, Modele, Outil, Releve};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::commun::{
    Humain, Instant, Reponse, Sante, Usage, assembler, dossier_personnel, dossiers_de,
};

/// Version du parser Cursor (`parser.version`).
pub const PARSER_VERSION: u32 = 1;

/// Un appel au modèle tel que gardé dans le cache : des chiffres seulement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evenement {
    /// Millisecondes Unix.
    pub ms: i64,
    pub modele: String,
    pub entree: u64,
    pub sortie: u64,
    pub cache_lu: u64,
    pub cache_ecrit: u64,
}

/// Événements téléchargés, par empreinte en hexadécimal.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Cache {
    pub evenements: BTreeMap<String, Evenement>,
}

impl Cache {
    pub fn lire(chemin: &Path) -> io::Result<Cache> {
        serde_json::from_slice(&fs::read(chemin)?).map_err(io::Error::from)
    }
}

/// Empreinte Cursor : 128 premiers bits de
/// SHA-256("maxxer:v1:cursor:" + identifiant d'événement) (AD-17).
pub fn empreinte(identifiant: &str) -> Empreinte128 {
    let somme = Sha256::digest(format!("maxxer:v1:cursor:{identifiant}"));
    let mut out = [0u8; 16];
    out.copy_from_slice(&somme[..16]);
    Empreinte128(out)
}

/// Les `state.vscdb` présents : sous `$MAXXER_CURSOR_DIR` (dossiers de données
/// de Cursor séparés par des virgules), sinon à l'emplacement du système.
pub fn bases_par_defaut() -> Vec<PathBuf> {
    let dossiers = dossiers_de("MAXXER_CURSOR_DIR").unwrap_or_else(|| {
        let maison = dossier_personnel();
        let config = if cfg!(windows) {
            std::env::var_os("APPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            maison.map(|h| h.join("Library/Application Support"))
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .or_else(|| maison.map(|h| h.join(".config")))
        };
        config.map(|c| c.join("Cursor")).into_iter().collect()
    });
    dossiers
        .iter()
        .map(|d| d.join("User/globalStorage/state.vscdb"))
        .filter(|b| b.is_file())
        .collect()
}

/// Un relevé par jour UTC, du plus ancien au plus récent.
pub fn lire(cache: &Path, bases: &[PathBuf]) -> io::Result<Vec<Releve>> {
    let cache = Cache::lire(cache)?;
    let mut sante = Sante::new();
    let mut reponses = Vec::new();
    for (id, e) in &cache.evenements {
        let instant = Instant::de_unix(e.ms.div_euclid(1000));
        let identifiant = Empreinte128::try_from(id.clone()).ok();
        let (Some(i), Some(empreinte)) = (instant, identifiant) else {
            continue;
        };
        let Ok(modele) =
            Modele::try_from(e.modele.as_str()).or_else(|_| Modele::try_from("unknown"))
        else {
            continue;
        };
        let s = sante.entry(i.jour).or_default();
        s.fichiers = 1;
        s.lignes_lues = s.lignes_lues.saturating_add(1);
        reponses.push(Reponse {
            jour: i.jour,
            heure: Some(i.heure),
            unix: i.unix,
            modele,
            usage: Usage {
                input: e.entree.min(MAX_TOKENS),
                output: e.sortie.min(MAX_TOKENS),
                cache_read: e.cache_lu.min(MAX_TOKENS),
                cache_write: e.cache_ecrit.min(MAX_TOKENS),
                reasoning: 0,
            },
            sous_agent: false,
            empreinte: Some(empreinte),
        });
    }

    let mut humains = Vec::new();
    let mut vus = BTreeSet::new();
    for base in bases {
        // Base verrouillée ou d'un autre format : les tokens comptent quand même.
        for (cle, ms) in messages(base).unwrap_or_default() {
            if !vus.insert(cle.clone()) {
                continue;
            }
            let Some(i) = Instant::de_unix(ms.div_euclid(1000)) else {
                continue;
            };
            humains.push(Humain {
                jour: i.jour,
                instant: Some(i),
                // `bubbleId:<conversation>:<message>`.
                session: cle.split(':').nth(1).unwrap_or("").to_owned(),
            });
        }
    }

    let par_jour = assembler(Outil::Cursor, PARSER_VERSION, &sante, reponses, &humains);
    Ok(par_jour.into_values().collect())
}

/// (clé, millisecondes) des messages de l'utilisateur.
fn messages(base: &Path) -> rusqlite::Result<Vec<(String, i64)>> {
    let base = Connection::open_with_flags(
        base,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    base.busy_timeout(std::time::Duration::from_secs(1))?;
    let mut requete = base.prepare(
        "SELECT key, json_extract(value, '$.createdAt') FROM cursorDiskKV
         WHERE key >= 'bubbleId:' AND key < 'bubbleId;'
           AND CASE WHEN json_valid(value) THEN json_extract(value, '$.type') END = 1",
    )?;
    let lignes = requete.query_map([], |l| {
        let cle: String = l.get(0)?;
        // Date en texte ISO ou en millisecondes selon les versions.
        let ms = match l.get_ref(1)? {
            rusqlite::types::ValueRef::Integer(n) => Some(n),
            rusqlite::types::ValueRef::Text(t) => std::str::from_utf8(t)
                .ok()
                .and_then(Instant::de_rfc3339)
                .map(|i| i.unix * 1000),
            _ => None,
        };
        Ok(ms.map(|ms| (cle, ms)))
    })?;
    Ok(lignes.filter_map(|l| l.ok().flatten()).collect())
}
