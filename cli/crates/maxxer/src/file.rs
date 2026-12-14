//! File d'envoi `outbox/<seq>.json` (AD-20). Les octets d'un envoi sont figés
//! sur disque avant tout réseau, puis relus et envoyés tels quels (AD-15).
//!
//! L'écriture de `state.json` valide le gel : un fichier dont le `seq` n'est pas
//! couvert par l'état n'a jamais pu partir et sera reconstruit.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use releve::{Client, Envoi, Releve, Sha256Hex};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};

use crate::envoi;
use crate::etat::{self, Blocage, ErreurEtat, Etat};
use crate::reseau::{self, Serveur};

pub fn sha256(octets: &[u8]) -> Sha256Hex {
    Sha256Hex(Sha256::digest(octets).into())
}

fn chemin(dossier: &Path, seq: u64) -> PathBuf {
    dossier.join("outbox").join(format!("{seq}.json"))
}

/// `seq` des envois en attente, dans l'ordre.
fn en_attente(dossier: &Path) -> io::Result<Vec<u64>> {
    let entrees = match fs::read_dir(dossier.join("outbox")) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut seqs = Vec::new();
    for entree in entrees {
        let nom = entree?.file_name();
        let seq = nom
            .to_str()
            .and_then(|n| n.strip_suffix(".json"))
            .and_then(|n| n.parse::<u64>().ok());
        seqs.extend(seq);
    }
    seqs.sort_unstable();
    Ok(seqs)
}

fn noter_empreintes(dossier: &Path, releves: &[Releve]) -> Result<(), ErreurEtat> {
    for r in releves {
        etat::ajouter_empreintes(dossier, r.tool, &r.day, &r.fingerprints.new)?;
    }
    Ok(())
}

/// Octets du plus ancien envoi en attente, s'il y en a un (lecture seule).
pub fn prochain(dossier: &Path, etat: &Etat) -> Result<Option<Vec<u8>>, ErreurEtat> {
    let seqs = en_attente(dossier).map_err(ErreurEtat::Lecture)?;
    match seqs.into_iter().find(|s| *s < etat.next_seq) {
        Some(seq) => fs::read(chemin(dossier, seq))
            .map(Some)
            .map_err(ErreurEtat::Lecture),
        None => Ok(None),
    }
}

/// Remet la file en ordre après un arrêt brutal. Un fichier abîmé bloque la
/// chaîne, pour que `login` puisse repartir.
pub fn reprendre(dossier: &Path, etat: &mut Etat) -> Result<(), ErreurEtat> {
    for seq in en_attente(dossier).map_err(ErreurEtat::Lecture)? {
        if seq >= etat.next_seq {
            fs::remove_file(chemin(dossier, seq)).map_err(ErreurEtat::Ecriture)?;
        } else {
            let octets = fs::read(chemin(dossier, seq)).map_err(ErreurEtat::Lecture)?;
            let Ok(envoi) = serde_json::from_slice::<Envoi>(&octets) else {
                etat.blocage = Some(Blocage::Conflit);
                return etat::enregistrer(dossier, etat).map_err(ErreurEtat::Ecriture);
            };
            noter_empreintes(dossier, &envoi.releves)?;
        }
    }
    Ok(())
}

/// Écrit les envois dans la file, puis avance l'état et `sent/`.
pub fn figer(
    dossier: &Path,
    etat: &mut Etat,
    lots: Vec<Vec<Releve>>,
    client: &Client,
) -> Result<(), ErreurEtat> {
    if lots.is_empty() {
        return Ok(());
    }
    let mut suivant = etat.clone();
    // Reprise incluse dans ces lots par `envoi::decouper`.
    suivant.reprise.clear();
    for lot in &lots {
        let envoi = envoi::envoi(
            suivant.next_seq,
            suivant.last_hash,
            client.clone(),
            lot.clone(),
        );
        let octets = releve::serialiser(&envoi);
        etat::ecrire_atomique(&chemin(dossier, envoi.seq), &octets)
            .map_err(ErreurEtat::Ecriture)?;
        suivant.next_seq += 1;
        suivant.last_hash = Some(sha256(&octets));
        for r in lot {
            let mut cumul = r.clone();
            cumul.fingerprints.new.clear();
            suivant
                .last_sent
                .entry(cumul.tool)
                .or_default()
                .insert(cumul.day.clone(), cumul);
        }
    }
    etat::enregistrer(dossier, &suivant).map_err(ErreurEtat::Ecriture)?;
    *etat = suivant;
    for lot in &lots {
        noter_empreintes(dossier, lot)?;
    }
    Ok(())
}

pub enum Issue {
    /// Toute la file est partie ; nombre d'envois acceptés.
    Vide(usize),
    /// Panne passagère : la file attend la prochaine synchro.
    Remise(String),
    /// Le serveur refuse sans bloquer la chaîne : réessayer ne suffira sans doute pas.
    Refus(u16),
    Bloque(Blocage),
}

/// Envoie la file dans l'ordre et s'arrête au premier échec.
pub fn envoyer(
    dossier: &Path,
    etat: &mut Etat,
    serveur: &Serveur,
    jeton: &str,
) -> Result<Issue, ErreurEtat> {
    let mut acceptes = 0;
    for seq in en_attente(dossier).map_err(ErreurEtat::Lecture)? {
        let octets = fs::read(chemin(dossier, seq)).map_err(ErreurEtat::Lecture)?;
        let reponse = match serveur.post("/api/v1/reports", Some(jeton), &octets) {
            Ok(r) => r,
            Err(e) => return Ok(Issue::Remise(e)),
        };
        // Seul un code du contrat vient du serveur ; un proxy répond autre chose,
        // parfois aussi en JSON.
        let corps = reseau::json(&reponse.corps);
        let du_contrat = matches!(
            (reponse.statut, reseau::code_erreur(&corps)),
            (400, Some("schema_invalid"))
                | (401, Some("token_revoked"))
                | (409, Some("seq_gap" | "chain_mismatch"))
        );
        let blocage = match reponse.statut {
            // Un `200` sans le bon `accepted_seq` (portail captif…) ne vaut rien.
            200 if corps["accepted_seq"].as_u64() == Some(seq) => {
                fs::remove_file(chemin(dossier, seq)).map_err(ErreurEtat::Ecriture)?;
                // Simple trace : elle ne retient jamais la file.
                if let Err(e) = journaliser(dossier, seq, &sha256(&octets)) {
                    eprintln!("maxxer : écriture de sent.log impossible : {e}");
                }
                acceptes += 1;
                continue;
            }
            400 if du_contrat => {
                etat.refuse = Some(seq);
                Blocage::Conflit
            }
            409 if du_contrat => Blocage::Conflit,
            401 if du_contrat => Blocage::Revoque,
            200 | 400 | 401 | 409 => {
                return Ok(Issue::Remise("réponse inattendue du serveur".to_owned()));
            }
            s @ (408 | 429 | 500..) => {
                return Ok(Issue::Remise(format!("le serveur a répondu {s}")));
            }
            s => return Ok(Issue::Refus(s)),
        };
        etat.blocage = Some(blocage);
        etat::enregistrer(dossier, etat).map_err(ErreurEtat::Ecriture)?;
        return Ok(Issue::Bloque(blocage));
    }
    Ok(Issue::Vide(acceptes))
}

/// `sent.log` : une ligne `seq hash date` par envoi accepté, gardée 90 jours.
fn journaliser(dossier: &Path, seq: u64, hash: &Sha256Hex) -> io::Result<()> {
    let chemin = dossier.join("sent.log");
    let aujourd_hui = OffsetDateTime::now_utc().date();
    let limite = aujourd_hui.saturating_sub(Duration::days(90)).to_string();
    let ancien = match fs::read(&chemin) {
        Ok(o) => String::from_utf8_lossy(&o).into_owned(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut journal: String = ancien
        .lines()
        .filter(|l| l.rsplit(' ').next().is_some_and(|d| d >= limite.as_str()))
        .map(|l| format!("{l}\n"))
        .collect();
    journal.push_str(&format!("{seq} {hash} {aujourd_hui}\n"));
    etat::ecrire_atomique(&chemin, journal.as_bytes())
}

/// Jour du dernier envoi accepté, d'après `sent.log`.
pub fn dernier_accepte(dossier: &Path) -> Option<String> {
    let journal = fs::read(dossier.join("sent.log")).ok()?;
    let journal = String::from_utf8_lossy(&journal);
    let jour = journal.lines().last()?.rsplit(' ').next()?;
    releve::Jour::try_from(jour).ok().map(String::from)
}

/// Oublie la chaîne précédente : un nouveau `login` crée une nouvelle machine
/// (AD-20), et l'historique local lui sera renvoyé. Les relevés jamais acceptés
/// sont repris : leurs transcripts ont pu être purgés depuis. Rend le nombre
/// d'envois qui n'ont pas pu l'être.
pub fn repartir_de_zero(dossier: &Path, etat: &mut Etat) -> io::Result<usize> {
    let seqs = en_attente(dossier)?;
    let mut reprise = std::mem::take(&mut etat.reprise);
    let mut perdus = 0;
    for &seq in &seqs {
        let envoi = fs::read(chemin(dossier, seq))
            .ok()
            .and_then(|o| serde_json::from_slice::<Envoi>(&o).ok())
            .filter(|_| etat.refuse != Some(seq));
        let Some(envoi) = envoi else {
            perdus += 1;
            continue;
        };
        for mut r in envoi.releves {
            // Toutes les empreintes du jour : la nouvelle machine n'en a envoyé aucune.
            if let Ok(deja) = etat::empreintes_envoyees(dossier, r.tool, &r.day) {
                r.fingerprints.new.extend(deja);
            }
            envoi::reprendre(&mut reprise, r);
        }
    }
    match fs::remove_dir_all(dossier.join("sent")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    *etat = Etat {
        installation_id: etat.installation_id.take(),
        serveur: etat.serveur.take(),
        reprise,
        ..Etat::default()
    };
    etat::enregistrer(dossier, etat)?;
    for seq in seqs {
        fs::remove_file(chemin(dossier, seq))?;
    }
    Ok(perdus)
}
