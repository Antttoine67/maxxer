//! maxxer : capteur open source de l'usage des outils IA de code.
//! N'envoie que des chiffres agrégés, jamais de contenu.

mod envoi;
mod etat;

use std::io::Write;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use releve::Jour;
use sources::claude_code;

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
}

fn jour(s: &str) -> Result<Jour, String> {
    Jour::try_from(s).map_err(|_| "attendu : un jour au format AAAA-MM-JJ".to_owned())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.commande {
        Commande::Inspect { day } => match inspect(day.as_ref()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("maxxer : {e}");
                ExitCode::FAILURE
            }
        },
    }
}

fn inspect(jour: Option<&Jour>) -> Result<(), String> {
    let emplacements = claude_code::Emplacements::par_defaut();
    if !emplacements.existe() {
        eprintln!("Aucun dossier de transcripts Claude Code trouvé : rien à envoyer.");
        return Ok(());
    }
    let dossier = etat::dossier_donnees();
    let etat = match dossier.as_deref() {
        Some(d) => etat::lire_etat(d).map_err(|e| e.to_string())?,
        None => etat::Etat::default(),
    };
    let releves = claude_code::lire(&emplacements)
        .map_err(|e| format!("lecture des transcripts Claude Code impossible : {e}"))?;
    let envoi = envoi::construire(releves, &etat, dossier.as_deref(), jour, envoi::client()?)
        .map_err(|e| e.to_string())?;
    match envoi {
        None => eprintln!("Rien de nouveau à envoyer."),
        Some(envoi) => {
            let octets = releve::serialiser(&envoi);
            let mut sortie = std::io::stdout().lock();
            sortie
                .write_all(&octets)
                .and_then(|()| sortie.flush())
                .map_err(|e| format!("écriture impossible : {e}"))?;
        }
    }
    Ok(())
}
