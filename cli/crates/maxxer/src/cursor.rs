//! Option Cursor, désactivée par défaut. `maxxer cursor on` lit le jeton de
//! session que Cursor garde sur cette machine, l'envoie à cursor.com seulement,
//! et garde les chiffres d'usage dans `cursor.json`. Le jeton n'est jamais
//! écrit, affiché ni envoyé au serveur maxxer. La présence de `cursor.json`
//! vaut consentement.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use sources::cursor::{Cache, Evenement, bases_par_defaut, empreinte};

use crate::etat::ecrire_atomique;
use crate::reseau::{self, Cursor};

const PAGE: usize = 500;
const MAX_PAGES: usize = 500;
const JOUR_MS: i64 = 86_400_000;
/// Premier téléchargement : la durée de rétention des empreintes envoyées.
const PROFONDEUR_MS: i64 = 35 * JOUR_MS;

pub fn chemin_cache(dossier: &Path) -> PathBuf {
    dossier.join("cursor.json")
}

pub fn active(dossier: &Path) -> bool {
    chemin_cache(dossier).is_file()
}

/// Désactive : le cache est effacé, plus rien de Cursor n'est lu.
pub fn desactiver(dossier: &Path) -> Result<(), String> {
    match fs::remove_file(chemin_cache(dossier)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(format!("suppression impossible : {e}"))
        }
        _ => Ok(()),
    }
}

/// Télécharge l'usage récent et l'ajoute au cache ; rend le nombre d'événements
/// nouveaux. Aucune erreur ne cite le jeton.
pub fn telecharger(dossier: &Path) -> Result<usize, String> {
    let chemin = chemin_cache(dossier);
    let mut cache = match Cache::lire(&chemin) {
        Ok(c) => c,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Cache::default(),
        Err(e) => return Err(format!("cursor.json illisible : {e}")),
    };
    let sessions: Vec<String> = bases_par_defaut()
        .iter()
        .filter_map(|b| session(b))
        .collect();
    if sessions.is_empty() {
        return Err("aucune session Cursor sur cette machine : connecte-toi dans Cursor".into());
    }
    let maintenant = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .map_err(|_| "horloge du système invalide")?;
    // Une heure de recouvrement : Cursor complète parfois un événement récent.
    let depuis = cache
        .evenements
        .values()
        .map(|e| e.ms - 3_600_000)
        .max()
        .unwrap_or(maintenant - PROFONDEUR_MS);

    let serveur = Cursor::configure()?;
    let avant = cache.evenements.len();
    for session in &sessions {
        let mut recus = 0;
        for page in 1..=MAX_PAGES {
            let corps = json!({
                "startDate": depuis.to_string(),
                "endDate": maintenant.to_string(),
                "page": page,
                "pageSize": PAGE,
            });
            let reponse = serveur.usage(session, corps.to_string().as_bytes())?;
            match reponse.statut {
                200 => {}
                401 | 403 => {
                    return Err("Cursor refuse la demande : reconnecte-toi dans Cursor. Si ça persiste, cursor.com bloque maxxer.".into());
                }
                s => return Err(format!("cursor.com répond {s}")),
            }
            let valeur = reseau::json(&reponse.corps);
            let Some(liste) = valeur.get("usageEventsDisplay").and_then(Value::as_array) else {
                return Err("réponse de cursor.com non reconnue".into());
            };
            for (id, e) in liste.iter().filter_map(evenement) {
                cache.evenements.insert(id, e);
            }
            recus += liste.len();
            let total = nombre(valeur.get("totalUsageEventsCount"));
            if liste.is_empty() || recus as u64 >= total {
                break;
            }
        }
    }
    let octets = serde_json::to_vec(&cache).map_err(|e| e.to_string())?;
    fs::create_dir_all(dossier)
        .and_then(|()| ecrire_atomique(&chemin, &octets))
        .map_err(|e| format!("écriture de cursor.json impossible : {e}"))?;
    Ok(cache.evenements.len() - avant)
}

/// Cursor rend les nombres tantôt en JSON, tantôt en texte.
fn nombre(v: Option<&Value>) -> u64 {
    match v {
        Some(Value::String(s)) => s.parse().unwrap_or(0),
        Some(v) => v.as_u64().unwrap_or(0),
        None => 0,
    }
}

/// (empreinte, chiffres) d'un événement ; `None` s'il n'a ni date ni tokens.
/// Les autres champs (coût, conversation…) sont ignorés.
fn evenement(v: &Value) -> Option<(String, Evenement)> {
    let usage = v.get("tokenUsage")?;
    let ms = i64::try_from(nombre(v.get("timestamp"))).ok()?;
    let modele = v.get("model")?.as_str()?.trim();
    let [entree, sortie, cache_lu, cache_ecrit] = [
        "inputTokens",
        "outputTokens",
        "cacheReadTokens",
        "cacheWriteTokens",
    ]
    .map(|c| nombre(usage.get(c)));
    if ms == 0 || [entree, sortie, cache_lu, cache_ecrit] == [0; 4] {
        return None;
    }
    let identifiant = match v.get("usageEventId").and_then(Value::as_str) {
        Some(id) if !id.is_empty() => id.to_owned(),
        _ => format!("{ms}:{modele}:{entree}:{sortie}:{cache_lu}:{cache_ecrit}"),
    };
    Some((
        empreinte(&identifiant).to_string(),
        Evenement {
            ms,
            modele: modele.to_owned(),
            entree,
            sortie,
            cache_lu,
            cache_ecrit,
        },
    ))
}

/// Valeur du cookie `WorkosCursorSessionToken` : `<utilisateur>%3A%3A<jeton>`.
fn session(base: &Path) -> Option<String> {
    let base = Connection::open_with_flags(base, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let jeton: String = base
        .query_row(
            "SELECT value FROM ItemTable WHERE key = 'cursorAuth/accessToken'",
            [],
            |l| l.get(0),
        )
        .ok()?;
    // Rien qui puisse sortir de l'en-tête.
    if !jeton
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return None;
    }
    let charge = base64url(jeton.split('.').nth(1)?)?;
    let charge: Value = serde_json::from_slice(&charge).ok()?;
    let sujet = charge.get("sub")?.as_str()?;
    let utilisateur: String = sujet[sujet.find("user_")?..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    Some(format!("{utilisateur}%3A%3A{jeton}"))
}

fn base64url(texte: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut tampon, mut bits) = (0u32, 0);
    for c in texte.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        tampon = (tampon << 6 | u32::from(v)) & 0xffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((tampon >> bits) as u8);
        }
    }
    Some(out)
}
