//! `maxxer schedule` : une tâche horaire du système et un hook Claude Code de
//! fin de session, installés seulement si l'utilisateur les accepte (AD-10).
//! Les deux lancent `maxxer planifie`, qui retrouve les réglages notés à
//! l'installation puis lance `sync`. Le verrou de `sync` évite le double envoi.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::etat::ecrire_atomique;

/// Variables reprises à l'installation : la tâche et le hook n'ont pas
/// l'environnement du terminal.
const VARIABLES: [&str; 6] = [
    "MAXXER_API_URL",
    "MAXXER_DATA_DIR",
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "GEMINI_CLI_HOME",
    "MAXXER_CURSOR_DIR",
];
const TACHE: &str = "maxxer-sync";
const AGENT: &str = "fr.maxxer.sync";
/// Reconnaît nos hooks parmi ceux de l'utilisateur.
const MARQUE: &str = " planifie --detache ";

/// `planifie.json` : ce qu'il faut pour synchroniser et pour tout retirer.
#[derive(Default, Serialize, Deserialize)]
struct Reglages {
    env: BTreeMap<String, String>,
    /// Les `settings.json` où un hook a été ajouté.
    hooks: Vec<PathBuf>,
    tache: bool,
}

fn chemin_reglages(dossier: &Path) -> PathBuf {
    dossier.join("planifie.json")
}

fn lire_reglages(dossier: &Path) -> Result<Reglages, String> {
    match fs::read(chemin_reglages(dossier)) {
        Ok(o) => serde_json::from_slice(&o).map_err(|e| format!("planifie.json illisible : {e}")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Reglages::default()),
        Err(e) => Err(format!("planifie.json illisible : {e}")),
    }
}

fn noter(dossier: &Path, reglages: &Reglages) -> Result<(), String> {
    let octets = serde_json::to_vec_pretty(reglages).map_err(|e| e.to_string())?;
    ecrire_atomique(&chemin_reglages(dossier), &octets)
        .map_err(|e| format!("écriture de planifie.json impossible : {e}"))
}

fn accepte(question: &str) -> bool {
    eprint!("{question} [o/N] ");
    let _ = io::stderr().flush();
    let mut reponse = String::new();
    io::stdin().lock().read_line(&mut reponse).is_ok()
        && matches!(
            reponse.trim().to_lowercase().as_str(),
            "o" | "oui" | "y" | "yes"
        )
}

/// Chemin utilisable entre guillemets dans une commande.
fn citable(chemin: &Path) -> Result<String, String> {
    let texte = chemin.to_str().ok_or("chemin non pris en charge")?;
    if texte.contains(['"', '$', '`', '\n']) {
        return Err(format!("chemin non pris en charge : {texte}"));
    }
    Ok(texte.to_owned())
}

pub fn installer(dossier: &Path) -> Result<(), String> {
    let dossier = std::path::absolute(dossier).map_err(|e| e.to_string())?;
    let programme = std::env::current_exe().map_err(|e| e.to_string())?;
    let (programme, donnees) = (citable(&programme)?, citable(&dossier)?);
    let mut reglages = lire_reglages(&dossier)?;
    reglages.env = VARIABLES
        .iter()
        .filter_map(|v| Some(((*v).to_owned(), std::env::var(v).ok()?)))
        .collect();
    reglages
        .env
        .insert("MAXXER_DATA_DIR".into(), donnees.clone());

    eprintln!("Tâche horaire : le système lance « maxxer sync » toutes les heures.");
    if accepte("L'installer ?") {
        installer_tache(&programme, &donnees)?;
        reglages.tache = true;
        noter(&dossier, &reglages)?;
        eprintln!("Tâche horaire installée.");
    }

    let cibles = settings_claude();
    for cible in &cibles {
        eprintln!(
            "Hook Claude Code : synchro à la fin de chaque session, ajoutée à {}.",
            cible.display()
        );
        if accepte("L'ajouter ?") {
            // Barres obliques : Claude Code lance les hooks avec bash, même sous Windows.
            let commande = format!(
                "\"{}\"{MARQUE}\"{}\"",
                programme.replace('\\', "/"),
                donnees.replace('\\', "/")
            );
            // Noté avant d'écrire : `remove` sait toujours où regarder.
            if !reglages.hooks.contains(cible) {
                reglages.hooks.push(cible.clone());
            }
            noter(&dossier, &reglages)?;
            modifier_settings(cible, Some(&commande))?;
            eprintln!("Hook ajouté.");
        }
    }
    noter(&dossier, &reglages)
}

pub fn retirer(dossier: &Path) -> Result<(), String> {
    let reglages = lire_reglages(dossier)?;
    for cible in &reglages.hooks {
        modifier_settings(cible, None)?;
    }
    if reglages.tache {
        retirer_tache()?;
    }
    match fs::remove_file(chemin_reglages(dossier)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            return Err(format!("suppression impossible : {e}"));
        }
        _ => {}
    }
    eprintln!("Synchro automatique retirée.");
    Ok(())
}

/// Lancée par la tâche (attend la fin) ou par le hook (`detache`, rend la main
/// tout de suite pour ne pas retenir la fermeture de la session).
pub fn lancer(dossier: &Path, detache: bool) -> ExitCode {
    let lancement = || -> Result<ExitCode, String> {
        let reglages = lire_reglages(dossier)?;
        let programme = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut commande = Command::new(programme);
        commande.args(["sync", "--quiet"]);
        for v in VARIABLES {
            commande.env_remove(v);
        }
        commande.envs(&reglages.env);
        if !detache {
            let fin = commande.status().map_err(|e| e.to_string())?;
            return Ok(if fin.success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            });
        }
        commande
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut commande, 0);
        // CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut commande, 0x0800_0200);
        commande.spawn().map_err(|e| e.to_string())?;
        Ok(ExitCode::SUCCESS)
    };
    lancement().unwrap_or_else(|e| {
        eprintln!("maxxer : {e}");
        ExitCode::FAILURE
    })
}

// ---------------------------------------------------------------------------
// Hook Claude Code
// ---------------------------------------------------------------------------

/// Les `settings.json` des dossiers Claude Code de ce système.
fn settings_claude() -> Vec<PathBuf> {
    let dossiers: Vec<PathBuf> = match std::env::var("CLAUDE_CONFIG_DIR") {
        Ok(v) if !v.is_empty() => v.split(',').map(|d| PathBuf::from(d.trim())).collect(),
        _ => directories::BaseDirs::new()
            .map(|b| b.home_dir().join(".claude"))
            .into_iter()
            .collect(),
    };
    dossiers
        .into_iter()
        .filter(|d| d.is_dir())
        // Sous WSL, un Claude Code Windows ne peut pas lancer ce programme.
        .filter(|d| !(cfg!(target_os = "linux") && d.starts_with("/mnt")))
        .map(|d| d.join("settings.json"))
        .collect()
}

/// Retire nos hooks de `SessionEnd` puis ajoute `commande` s'il y en a une.
/// Tout le reste est gardé, dans le même ordre ; un fichier qui n'est pas du
/// JSON n'est pas touché.
fn modifier_settings(chemin: &Path, commande: Option<&str>) -> Result<(), String> {
    let illisible = || format!("{} non reconnu : laissé tel quel", chemin.display());
    let mut racine: Value = match fs::read(chemin) {
        Ok(o) => serde_json::from_slice(&o).map_err(|_| illisible())?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => match commande {
            Some(_) => json!({}),
            None => return Ok(()),
        },
        Err(e) => return Err(format!("lecture de {} impossible : {e}", chemin.display())),
    };
    let objet = racine.as_object_mut().ok_or_else(illisible)?;
    let hooks = objet
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(illisible)?;
    let groupes = hooks
        .entry("SessionEnd")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(illisible)?;
    groupes.retain_mut(|g| {
        let Some(liste) = g.get_mut("hooks").and_then(Value::as_array_mut) else {
            return true;
        };
        let avant = liste.len();
        liste.retain(|h| {
            !h.get("command")
                .and_then(Value::as_str)
                .is_some_and(|c| c.contains(MARQUE))
        });
        // Un groupe vidé par nous disparaît ; les autres restent.
        liste.len() == avant || !liste.is_empty()
    });
    if let Some(c) = commande {
        groupes.push(json!({"hooks": [{"type": "command", "command": c}]}));
    }
    if groupes.is_empty() {
        hooks.shift_remove("SessionEnd");
    }
    if hooks.is_empty() {
        objet.shift_remove("hooks");
    }

    let mut octets = serde_json::to_vec_pretty(&racine).map_err(|e| e.to_string())?;
    octets.push(b'\n');
    // Un lien symbolique et les droits du fichier sont conservés.
    let cible = fs::canonicalize(chemin).unwrap_or_else(|_| chemin.to_owned());
    let droits = fs::metadata(&cible).map(|m| m.permissions()).ok();
    ecrire_atomique(&cible, &octets)
        .and_then(|()| match droits {
            Some(d) => fs::set_permissions(&cible, d),
            None => Ok(()),
        })
        .map_err(|e| format!("écriture de {} impossible : {e}", chemin.display()))
}

// ---------------------------------------------------------------------------
// Tâche horaire
// ---------------------------------------------------------------------------

fn executer(programme: &str, arguments: &[&str]) -> Result<(), String> {
    let fin = Command::new(programme)
        .args(arguments)
        .stdout(Stdio::null())
        .status()
        .map_err(|e| format!("{programme} introuvable : {e}"))?;
    if fin.success() {
        Ok(())
    } else {
        Err(format!("{programme} a échoué"))
    }
}

fn dossier_systemd() -> Result<PathBuf, String> {
    directories::BaseDirs::new()
        .map(|b| b.config_dir().join("systemd/user"))
        .ok_or_else(|| "dossier personnel introuvable".to_owned())
}

fn fichier_launchd() -> Result<PathBuf, String> {
    directories::BaseDirs::new()
        .map(|b| {
            b.home_dir()
                .join(format!("Library/LaunchAgents/{AGENT}.plist"))
        })
        .ok_or_else(|| "dossier personnel introuvable".to_owned())
}

fn ecrire(chemin: &Path, texte: &str) -> Result<(), String> {
    chemin
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| ecrire_atomique(chemin, texte.as_bytes()))
        .map_err(|e| format!("écriture de {} impossible : {e}", chemin.display()))
}

fn installer_tache(programme: &str, donnees: &str) -> Result<(), String> {
    if cfg!(windows) {
        let action = format!("\"{programme}\" planifie \"{donnees}\"");
        executer(
            "schtasks",
            &[
                "/Create", "/F", "/SC", "HOURLY", "/TN", TACHE, "/TR", &action,
            ],
        )
    } else if cfg!(target_os = "macos") {
        let xml = |t: &str| {
            t.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        };
        let chemin = fichier_launchd()?;
        ecrire(
            &chemin,
            &format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>Label</key><string>{AGENT}</string>
  <key>ProgramArguments</key>
  <array><string>{}</string><string>planifie</string><string>{}</string></array>
  <key>StartInterval</key><integer>3600</integer>
</dict></plist>
"#,
                xml(programme),
                xml(donnees)
            ),
        )?;
        executer("launchctl", &["load", "-w", &citable(&chemin)?])
    } else {
        // `%` est un préfixe de substitution pour systemd.
        let systemd = |t: &str| t.replace('\\', "\\\\").replace('%', "%%");
        let dossier = dossier_systemd()?;
        ecrire(
            &dossier.join(format!("{TACHE}.service")),
            &format!(
                "[Unit]\nDescription=maxxer sync\n\n[Service]\nType=oneshot\nExecStart=\"{}\" planifie \"{}\"\n",
                systemd(programme),
                systemd(donnees)
            ),
        )?;
        ecrire(
            &dossier.join(format!("{TACHE}.timer")),
            "[Unit]\nDescription=maxxer sync toutes les heures\n\n[Timer]\nOnCalendar=hourly\nPersistent=true\nRandomizedDelaySec=300\n\n[Install]\nWantedBy=timers.target\n",
        )?;
        executer("systemctl", &["--user", "daemon-reload"])?;
        executer(
            "systemctl",
            &["--user", "enable", "--now", "maxxer-sync.timer"],
        )
    }
}

fn retirer_tache() -> Result<(), String> {
    let supprimer = |chemin: &Path| match fs::remove_file(chemin) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(format!("suppression impossible : {e}"))
        }
        _ => Ok(()),
    };
    if cfg!(windows) {
        executer("schtasks", &["/Delete", "/F", "/TN", TACHE])
    } else if cfg!(target_os = "macos") {
        let chemin = fichier_launchd()?;
        if chemin.is_file() {
            executer("launchctl", &["unload", "-w", &citable(&chemin)?])?;
        }
        supprimer(&chemin)
    } else {
        let dossier = dossier_systemd()?;
        let minuteur = dossier.join(format!("{TACHE}.timer"));
        if minuteur.is_file() {
            executer(
                "systemctl",
                &["--user", "disable", "--now", "maxxer-sync.timer"],
            )?;
        }
        supprimer(&minuteur)?;
        supprimer(&dossier.join(format!("{TACHE}.service")))?;
        executer("systemctl", &["--user", "daemon-reload"])
    }
}
