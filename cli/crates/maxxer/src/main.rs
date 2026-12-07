//! maxxer : capteur open source de l'usage des outils IA de code.
//! N'envoie que des chiffres agrégés, jamais de contenu.

mod envoi;
mod etat;
#[cfg(test)]
#[path = "../tests/serveur/mod.rs"]
#[allow(dead_code)]
mod faux_serveur;
mod file;
mod jeton;
mod login;
mod reseau;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use releve::{Jour, Releve};
use sources::claude_code;

use crate::etat::Blocage;
use crate::jeton::Magasin;
use crate::reseau::Serveur;

#[derive(Parser)]
#[command(
    name = "maxxer",
    version,
    about = "Capteur maxxer : seulement des chiffres, jamais de contenu."
)]
struct Cli {
    #[command(subcommand)]
    commande: Commande,
}

#[derive(Subcommand)]
enum Commande {
    /// Affiche les octets exacts du prochain envoi, sans rien envoyer ni écrire.
    Inspect {
        /// Limite l'envoi à un jour UTC (AAAA-MM-JJ).
        #[arg(long, value_parser = jour)]
        day: Option<Jour>,
    },
    /// Connecte cette machine à ton compte.
    Login,
    /// Envoie les relevés nouveaux, dans l'ordre.
    Sync {
        /// Montre le prochain envoi sans rien envoyer ni écrire.
        #[arg(long)]
        dry_run: bool,
        /// N'affiche que les erreurs.
        #[arg(long)]
        quiet: bool,
    },
}

fn jour(s: &str) -> Result<Jour, String> {
    Jour::try_from(s).map_err(|_| "attendu : un jour au format AAAA-MM-JJ".to_owned())
}

fn main() -> ExitCode {
    let resultat = match Cli::parse().commande {
        Commande::Inspect { day } => inspect(day.as_ref()),
        Commande::Login => connexion(),
        Commande::Sync { dry_run: true, .. } => inspect(None),
        Commande::Sync { quiet, .. } => sync(quiet),
    };
    match resultat {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("maxxer : {e}");
            ExitCode::FAILURE
        }
    }
}

/// Relevés recalculés ; `None` sans dossier de transcripts.
fn lire_releves() -> Result<Option<Vec<Releve>>, String> {
    let emplacements = claude_code::Emplacements::par_defaut();
    if !emplacements.existe() {
        return Ok(None);
    }
    claude_code::lire(&emplacements)
        .map(Some)
        .map_err(|e| format!("lecture des transcripts Claude Code impossible : {e}"))
}

fn dossier() -> Result<PathBuf, String> {
    etat::dossier_donnees().ok_or_else(|| "dossier de données introuvable".to_owned())
}

fn afficher(octets: &[u8]) -> Result<(), String> {
    let mut sortie = std::io::stdout().lock();
    sortie
        .write_all(octets)
        .and_then(|()| sortie.flush())
        .map_err(|e| format!("écriture impossible : {e}"))
}

fn inspect(jour: Option<&Jour>) -> Result<(), String> {
    // Un envoi en file est le prochain à partir : ce sont ses octets qu'on montre.
    if let (None, Some(d)) = (jour, etat::dossier_donnees()) {
        let etat = etat::lire_etat(&d).map_err(|e| e.to_string())?;
        if let Some(octets) = file::prochain(&d, &etat).map_err(|e| e.to_string())? {
            eprintln!("Envoi déjà en file, pas encore accepté :");
            return afficher(&octets);
        }
    }
    let Some(releves) = lire_releves()? else {
        eprintln!("Aucun dossier de transcripts Claude Code trouvé : rien à envoyer.");
        return Ok(());
    };
    let dossier = etat::dossier_donnees();
    let etat = match dossier.as_deref() {
        Some(d) => etat::lire_etat(d).map_err(|e| e.to_string())?,
        None => etat::Etat::default(),
    };
    let envoi = envoi::construire(releves, &etat, dossier.as_deref(), jour, envoi::client()?)
        .map_err(|e| e.to_string())?;
    match envoi {
        None => eprintln!("Rien de nouveau à envoyer."),
        Some(envoi) => afficher(&releve::serialiser(&envoi))?,
    }
    Ok(())
}

const SANS_SERVEUR: &str = "serveur non configuré (MAXXER_API_URL) : rien n'est envoyé";

fn connexion() -> Result<(), String> {
    let serveur = Serveur::configure()?.ok_or(SANS_SERVEUR)?;
    let dossier = dossier()?;
    let magasin = jeton::Systeme::nouveau(&dossier);
    login::connecter(&dossier, &serveur, &magasin, &envoi::client()?)
}

fn message_blocage(blocage: Blocage) -> String {
    match blocage {
        Blocage::Conflit => "un envoi ne peut plus partir : plus rien n'est envoyé. Refais maxxer login pour repartir avec une nouvelle machine.",
        Blocage::Revoque => "cette machine n'est plus autorisée. Refais maxxer login.",
    }
    .to_owned()
}

fn sync(quiet: bool) -> Result<(), String> {
    let dire = |message: &str| {
        if !quiet {
            eprintln!("{message}");
        }
    };
    let Some(serveur) = Serveur::configure()? else {
        dire(&format!("maxxer : {SANS_SERVEUR}"));
        return Ok(());
    };
    let dossier = dossier()?;
    let magasin = jeton::Systeme::nouveau(&dossier);
    if magasin.lire()?.is_none() {
        if !quiet {
            inspect(None)?;
        }
        dire("Rien n'a été envoyé : lance maxxer login.");
        return Ok(());
    }
    let Some(_verrou) =
        etat::verrouiller(&dossier).map_err(|e| format!("verrou impossible : {e}"))?
    else {
        dire("Une autre synchro est en cours.");
        return Ok(());
    };
    // Relu sous le verrou : un `login` a pu changer le jeton entre-temps.
    let jeton = magasin
        .lire()?
        .ok_or("jeton introuvable ; refais maxxer login")?;
    let mut etat = etat::lire_etat(&dossier).map_err(|e| e.to_string())?;
    if let Some(blocage) = etat.blocage {
        return Err(message_blocage(blocage));
    }
    file::reprendre(&dossier, &mut etat).map_err(|e| e.to_string())?;
    if let Some(blocage) = etat.blocage {
        return Err(message_blocage(blocage));
    }
    etat::purger_empreintes(&dossier);
    if let Some(releves) = lire_releves()? {
        let client = envoi::client()?;
        let lots = envoi::decouper(releves, &etat, Some(&dossier), None, &client)
            .map_err(|e| e.to_string())?;
        file::figer(&dossier, &mut etat, lots, &client).map_err(|e| e.to_string())?;
    }
    match file::envoyer(&dossier, &mut etat, &serveur, &jeton).map_err(|e| e.to_string())? {
        file::Issue::Vide(0) => dire("Rien de nouveau à envoyer."),
        file::Issue::Vide(n) => dire(&format!("Envois acceptés : {n}.")),
        file::Issue::Remise(raison) => dire(&format!(
            "{raison} : les relevés partiront à la prochaine synchro."
        )),
        file::Issue::Bloque(blocage) => return Err(message_blocage(blocage)),
    }
    Ok(())
}
