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
mod maj;
mod planification;
mod reseau;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use releve::{Jour, Outil, Releve};
use sources::{antigravity, claude_code, codex, cursor as cursor_local};

use crate::etat::{Blocage, ErreurEtat};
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
    /// Installe la dernière version de maxxer, après avoir vérifié sa signature.
    SelfUpdate,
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
    let commande = Cli::parse().commande;
    if matches!(
        commande,
        Commande::Inspect { .. }
            | Commande::Cursor { .. }
            | Commande::Schedule { .. }
            | Commande::Sync { dry_run: true, .. }
    ) {
        rappeler_echec();
    }
    let resultat = match commande {
        Commande::Planifie { detache, dossier } => {
            return planification::lancer(&dossier, detache);
        }
        Commande::Schedule { action } => planifier(&action),
        Commande::Inspect { day, tool } => inspect(day.as_ref(), tool),
        Commande::Cursor { etat } => option_cursor(&etat),
        Commande::Login => connexion(),
        Commande::Sync { dry_run: true, .. } => inspect(None, None),
        Commande::Sync { quiet, .. } => sync(quiet),
        Commande::SelfUpdate => maj::mettre_a_jour(),
    };
    match resultat {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("maxxer : {e}");
            ExitCode::FAILURE
        }
    }
}

/// Relevés recalculés de tous les outils présents (`None` si aucun) et lectures
/// ratées, déjà affichées.
fn lire_releves() -> (Option<Vec<Releve>>, Vec<String>) {
    let mut releves = Vec::new();
    let mut rates = Vec::new();
    let mut trouve = false;
    // Un outil illisible n'empêche pas les autres de partir.
    let mut ajouter = |nom: &str, lus: std::io::Result<Vec<Releve>>| {
        trouve = true;
        match lus {
            Ok(r) => releves.extend(r),
            Err(e) => {
                let raison = format!("lecture de {nom} impossible : {e}");
                eprintln!("maxxer : {raison}");
                rates.push(raison);
            }
        }
    };
    let e = claude_code::Emplacements::par_defaut();
    if e.existe() {
        ajouter("Claude Code", claude_code::lire(&e));
    }
    let e = codex::Emplacements::par_defaut();
    if e.existe() {
        ajouter("Codex", codex::lire(&e));
    }
    let e = antigravity::Emplacements::par_defaut();
    if e.existe() {
        ajouter("Antigravity", antigravity::lire(&e));
    }
    if let Some(d) = etat::dossier_donnees()
        && cursor::active(&d)
    {
        let bases = cursor_local::bases_par_defaut();
        ajouter(
            "Cursor",
            cursor_local::lire(&cursor::chemin_cache(&d), &bases),
        );
    }
    (trouve.then_some(releves), rates)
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
    let dossier = etat::dossier_donnees();
    let etat = match dossier.as_deref() {
        Some(d) => etat::lire_etat(d).map_err(|e| e.to_string())?,
        None => etat::Etat::default(),
    };
    let (lus, _) = lire_releves();
    if lus.is_none() && etat.reprise.is_empty() {
        eprintln!(
            "Aucune donnée de Claude Code, Codex, Antigravity ou Cursor trouvée : rien à envoyer."
        );
        return Ok(());
    }
    if jour.is_some() || outil.is_some() {
        eprintln!(
            "Aperçu filtré : maxxer sync enverra tous les jours et tous les outils ensemble."
        );
    }
    if dossier.as_deref().is_some_and(cursor::active) {
        eprintln!("maxxer sync télécharge d'abord les derniers chiffres de Cursor, absents ici.");
    }
    let envoi = envoi::construire(
        lus.unwrap_or_default(),
        &etat,
        dossier.as_deref(),
        envoi::Filtre { jour, outil },
        envoi::client()?,
    )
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
    if login::connecter(&dossier, &serveur, &magasin, &envoi::client()?)? {
        let _ = std::fs::remove_file(chemin_echec(&dossier));
    }
    planification::suivre_serveur(&dossier, serveur.adresse())?;
    Ok(())
}

fn message_blocage(blocage: Blocage) -> String {
    match blocage {
        Blocage::Conflit => "un envoi ne peut plus partir : plus rien n'est envoyé. Refais maxxer login pour repartir avec une nouvelle machine.",
        Blocage::Revoque => "cette machine n'est plus autorisée. Refais maxxer login.",
    }
    .to_owned()
}

/// Trace du dernier échec de `sync`, effacée par la synchro réussie suivante.
fn chemin_echec(dossier: &Path) -> PathBuf {
    dossier.join("dernier-echec")
}

/// La synchro automatique échoue sans témoin : on le dit à la commande suivante.
fn rappeler_echec() {
    let Some(d) = etat::dossier_donnees() else {
        return;
    };
    if let Ok(raison) = std::fs::read_to_string(chemin_echec(&d)) {
        eprintln!(
            "maxxer : problème à la dernière synchro : {}",
            raison.trim()
        );
        if let Some(jour) = file::dernier_accepte(&d) {
            eprintln!("Dernier envoi accepté : {jour}.");
        }
    }
}

/// Synchronise et garde la trace d'un échec.
fn sync(quiet: bool) -> Result<(), String> {
    let resultat = synchroniser(quiet);
    let echec = match &resultat {
        Ok(Bilan::Reussi) => None,
        Ok(Bilan::SansEffet) => return Ok(()),
        Ok(Bilan::Remis(raison) | Bilan::Incomplet(raison)) => Some(raison),
        Err(raison) => Some(raison),
    };
    // Au mieux : une trace manquante ne change pas le résultat de la synchro.
    if let Some(d) = etat::dossier_donnees().filter(|d| d.is_dir()) {
        let chemin = chemin_echec(&d);
        let _ = match echec {
            Some(raison) => etat::ecrire_atomique(&chemin, raison.as_bytes()),
            None => std::fs::remove_file(&chemin),
        };
    }
    resultat.map(|_| ())
}

enum Bilan {
    Reussi,
    /// Rien à faire ici : pas de serveur, pas de jeton ou synchro déjà en cours.
    SansEffet,
    /// Envoyé, mais sans les chiffres d'un outil.
    Incomplet(String),
    /// Panne passagère, la file attend.
    Remis(String),
}

/// Un fichier d'empreintes abîmé bloque la chaîne, pour que `login` répare.
fn noter_abime(dossier: &Path, etat: &mut etat::Etat, erreur: ErreurEtat) -> String {
    if matches!(erreur, ErreurEtat::EmpreintesIllisibles(_)) {
        etat.blocage = Some(Blocage::Conflit);
        if let Err(e) = etat::enregistrer(dossier, etat) {
            return ErreurEtat::Ecriture(e).to_string();
        }
    }
    erreur.to_string()
}

fn synchroniser(quiet: bool) -> Result<Bilan, String> {
    let dire = |message: &str| {
        if !quiet {
            eprintln!("{message}");
        }
    };
    let Some(serveur) = Serveur::configure()? else {
        dire(&format!("maxxer : {SANS_SERVEUR}"));
        return Ok(Bilan::SansEffet);
    };
    let dossier = dossier()?;
    let magasin = jeton::Systeme::nouveau(&dossier);
    if magasin.lire()?.is_none() {
        if !quiet {
            inspect(None, None)?;
        }
        dire("Rien n'a été envoyé : lance maxxer login.");
        return Ok(Bilan::SansEffet);
    }
    let Some(_verrou) =
        etat::verrouiller(&dossier).map_err(|e| format!("verrou impossible : {e}"))?
    else {
        dire("Une autre synchro est en cours.");
        return Ok(Bilan::SansEffet);
    };
    // Relu sous le verrou : un `login` a pu changer le jeton entre-temps.
    let jeton = magasin
        .lire()?
        .ok_or("jeton introuvable ; refais maxxer login")?;
    let mut etat = etat::lire_etat(&dossier).map_err(|e| e.to_string())?;
    if let Some(blocage) = etat.blocage {
        return Err(message_blocage(blocage));
    }
    match &etat.serveur {
        Some(s) if s != serveur.adresse() => {
            return Err(format!(
                "cette machine est connectée à {s}, pas au serveur de MAXXER_API_URL : rien n'est envoyé. Refais maxxer login pour changer de serveur."
            ));
        }
        Some(_) => {}
        // État d'avant ce contrôle : le serveur actuel est retenu.
        None => {
            etat.serveur = Some(serveur.adresse().to_owned());
            etat::enregistrer(&dossier, &etat).map_err(|e| ErreurEtat::Ecriture(e).to_string())?;
        }
    }
    if let Err(e) = file::reprendre(&dossier, &mut etat) {
        return Err(noter_abime(&dossier, &mut etat, e));
    }
    if let Some(blocage) = etat.blocage {
        return Err(message_blocage(blocage));
    }
    etat::purger_empreintes(&dossier);
    // Ce qui manque à cette synchro sans l'arrêter.
    let mut problemes = Vec::new();
    // En cas d'échec, les chiffres déjà téléchargés partent quand même.
    if cursor::active(&dossier)
        && let Err(e) = cursor::telecharger(&dossier)
    {
        let raison = format!("Cursor : {e}");
        eprintln!("maxxer : {raison}");
        problemes.push(raison);
    }
    let client = envoi::client()?;
    let (releves, rates) = lire_releves();
    problemes.extend(rates);
    let fige = envoi::decouper(
        releves.unwrap_or_default(),
        &etat,
        Some(&dossier),
        envoi::Filtre::default(),
        &client,
    )
    .and_then(|lots| file::figer(&dossier, &mut etat, lots, &client));
    if let Err(e) = fige {
        return Err(noter_abime(&dossier, &mut etat, e));
    }
    match file::envoyer(&dossier, &mut etat, &serveur, &jeton).map_err(|e| e.to_string())? {
        file::Issue::Vide(0) => dire("Rien de nouveau à envoyer."),
        file::Issue::Vide(n) => dire(&format!("Envois acceptés : {n}.")),
        file::Issue::Remise(raison) => {
            dire(&format!(
                "{raison} : les relevés partiront à la prochaine synchro."
            ));
            return Ok(Bilan::Remis(raison));
        }
        file::Issue::Refus(statut) => {
            return Err(format!(
                "le serveur refuse l'envoi ({statut}) ; les relevés restent en file. Vérifie MAXXER_API_URL ou mets maxxer à jour."
            ));
        }
        file::Issue::Bloque(blocage) => return Err(message_blocage(blocage)),
    }
    if problemes.is_empty() {
        Ok(Bilan::Reussi)
    } else {
        Ok(Bilan::Incomplet(problemes.join(" ; ")))
    }
}
