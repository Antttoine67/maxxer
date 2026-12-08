//! maxxer : capteur open source de l'usage des outils IA de code.
//! N'envoie que des chiffres agrégés, jamais de contenu.

mod cursor;
mod envoi;
mod etat;
#[cfg(test)]
#[path = "../tests/serveur/mod.rs"]
#[allow(dead_code)]
mod faux_serveur;
mod file;
mod jeton;
mod login;
mod planification;
mod reseau;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use releve::{Jour, Outil, Releve};
use sources::{antigravity, claude_code, codex, cursor as cursor_local};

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
        /// Limite l'envoi à un outil : claude_code, codex, antigravity ou cursor.
        #[arg(long, value_parser = outil)]
        tool: Option<Outil>,
    },
    /// Active ou coupe la lecture de l'usage Cursor (désactivée par défaut).
    Cursor {
        /// `on` lit ton jeton de session Cursor, l'envoie à cursor.com
        /// seulement et télécharge tes chiffres ; `off` les efface.
        #[arg(value_parser = ["on", "off"])]
        etat: String,
    },
    /// Synchro automatique : tâche horaire et hook Claude Code.
    Schedule {
        /// `install` demande ton accord pour chacun ; `remove` retire tout.
        #[arg(value_parser = ["install", "remove"])]
        action: String,
    },
    /// Utilisée par la tâche horaire et le hook.
    #[command(hide = true)]
    Planifie {
        #[arg(long)]
        detache: bool,
        dossier: PathBuf,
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

fn outil(s: &str) -> Result<Outil, String> {
    [
        Outil::ClaudeCode,
        Outil::Codex,
        Outil::Antigravity,
        Outil::Cursor,
    ]
    .into_iter()
    .find(|o| o.nom() == s)
    .ok_or_else(|| "attendu : claude_code, codex, antigravity ou cursor".to_owned())
}

fn main() -> ExitCode {
    let resultat = match Cli::parse().commande {
        Commande::Planifie { detache, dossier } => {
            return planification::lancer(&dossier, detache);
        }
        Commande::Schedule { action } => planifier(&action),
        Commande::Inspect { day, tool } => inspect(day.as_ref(), tool),
        Commande::Cursor { etat } => option_cursor(&etat),
        Commande::Login => connexion(),
        Commande::Sync { dry_run: true, .. } => inspect(None, None),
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

/// Relevés recalculés de tous les outils présents ; `None` si aucun.
fn lire_releves() -> Result<Option<Vec<Releve>>, String> {
    let mut releves = Vec::new();
    let mut trouve = false;
    let mut ajouter = |nom: &str, lus: std::io::Result<Vec<Releve>>| {
        trouve = true;
        releves.extend(lus.map_err(|e| format!("lecture de {nom} impossible : {e}"))?);
        Ok::<(), String>(())
    };
    let e = claude_code::Emplacements::par_defaut();
    if e.existe() {
        ajouter("Claude Code", claude_code::lire(&e))?;
    }
    let e = codex::Emplacements::par_defaut();
    if e.existe() {
        ajouter("Codex", codex::lire(&e))?;
    }
    let e = antigravity::Emplacements::par_defaut();
    if e.existe() {
        ajouter("Antigravity", antigravity::lire(&e))?;
    }
    if let Some(d) = etat::dossier_donnees()
        && cursor::active(&d)
    {
        let bases = cursor_local::bases_par_defaut();
        ajouter(
            "Cursor",
            cursor_local::lire(&cursor::chemin_cache(&d), &bases),
        )?;
    }
    Ok(trouve.then_some(releves))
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

fn inspect(jour: Option<&Jour>, outil: Option<Outil>) -> Result<(), String> {
    // Un envoi en file est le prochain à partir : ce sont ses octets qu'on montre.
    if let (None, None, Some(d)) = (jour, outil, etat::dossier_donnees()) {
        let etat = etat::lire_etat(&d).map_err(|e| e.to_string())?;
        if let Some(octets) = file::prochain(&d, &etat).map_err(|e| e.to_string())? {
            eprintln!("Envoi déjà en file, pas encore accepté :");
            return afficher(&octets);
        }
    }
    let Some(mut releves) = lire_releves()? else {
        eprintln!(
            "Aucune donnée de Claude Code, Codex, Antigravity ou Cursor trouvée : rien à envoyer."
        );
        return Ok(());
    };
    releves.retain(|r| outil.is_none_or(|o| r.tool == o));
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

fn option_cursor(etat: &str) -> Result<(), String> {
    let dossier = dossier()?;
    let Some(_verrou) =
        etat::verrouiller(&dossier).map_err(|e| format!("verrou impossible : {e}"))?
    else {
        return Err("une synchro est en cours, réessaie".to_owned());
    };
    if etat == "off" {
        cursor::desactiver(&dossier)?;
        eprintln!("Cursor désactivé : les chiffres téléchargés sont effacés.");
        return Ok(());
    }
    eprintln!(
        "Lecture de ton jeton de session Cursor, envoyé à cursor.com seulement (jamais à maxxer)."
    );
    let nouveaux = cursor::telecharger(&dossier)?;
    eprintln!(
        "Cursor activé : {nouveaux} événements téléchargés. maxxer sync les mettra à jour ; maxxer cursor off pour arrêter."
    );
    Ok(())
}

fn planifier(action: &str) -> Result<(), String> {
    let dossier = dossier()?;
    if action == "remove" {
        return planification::retirer(&dossier);
    }
    Serveur::configure()?.ok_or(SANS_SERVEUR)?;
    if jeton::Systeme::nouveau(&dossier).lire()?.is_none() {
        return Err("lance d'abord maxxer login".to_owned());
    }
    planification::installer(&dossier)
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
            inspect(None, None)?;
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
    // En cas d'échec, les chiffres déjà téléchargés partent quand même.
    if cursor::active(&dossier)
        && let Err(e) = cursor::telecharger(&dossier)
    {
        eprintln!("maxxer : Cursor : {e}");
    }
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
