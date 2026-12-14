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

use crate::etat::{ecrire_atomique, preparer_dossier, remplacer};

/// Variables reprises à l'installation : la tâche et le hook n'ont pas
/// l'environnement du terminal.
const VARIABLES: [&str; 2] = ["MAXXER_API_URL", "MAXXER_DATA_DIR"];
/// De même, mais ce sont des dossiers séparés par des virgules : rendus absolus,
/// car la tâche part d'un autre dossier.
const DOSSIERS: [&str; 4] = [
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "GEMINI_CLI_HOME",
    "MAXXER_CURSOR_DIR",
];
/// Notées pour la tâche horaire, qui ne les reçoit pas toujours du système.
const PROXYS: [&str; 8] = [
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "all_proxy",
    "no_proxy",
];
const XDG: &str = "XDG_CONFIG_HOME";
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
    let chemin = chemin_reglages(dossier);
    // Une adresse de proxy peut porter un mot de passe.
    #[cfg(unix)]
    let droits = Some(std::os::unix::fs::PermissionsExt::from_mode(0o600));
    #[cfg(not(unix))]
    let droits = None;
    preparer_dossier(dossier)
        .and_then(|()| remplacer(&chemin.with_extension("tmp"), &chemin, &octets, droits))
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
        .chain(&PROXYS)
        .chain([&XDG])
        .filter_map(|v| Some(((*v).to_owned(), std::env::var(v).ok()?)))
        .collect();
    for v in DOSSIERS {
        if let Ok(liste) = std::env::var(v) {
            reglages.env.insert(v.to_owned(), absolus(&liste)?);
        }
    }
    reglages
        .env
        .insert("MAXXER_DATA_DIR".into(), donnees.clone());

    eprintln!("Tâche horaire : le système lance « maxxer sync » toutes les heures.");
    if accepte("L'installer ?") {
        // Noté avant d'installer : `remove` nettoie même une installation ratée.
        reglages.tache = true;
        noter(&dossier, &reglages)?;
        installer_tache(&programme, &donnees)?;
        eprintln!("Tâche horaire installée.");
    }

    let cibles = settings_claude()?;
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

/// Après un `login` : la synchro automatique suit le serveur de la machine.
pub fn suivre_serveur(dossier: &Path, adresse: &str) -> Result<(), String> {
    let mut reglages = lire_reglages(dossier)?;
    match reglages.env.get_mut("MAXXER_API_URL") {
        Some(note) if note.trim_end_matches('/') != adresse => {
            *note = adresse.to_owned();
            noter(dossier, &reglages)
        }
        _ => Ok(()),
    }
}

pub fn retirer(dossier: &Path) -> Result<(), String> {
    let mut reglages = lire_reglages(dossier)?;
    if reglages.hooks.is_empty() && !reglages.tache {
        let _ = fs::remove_file(chemin_reglages(dossier));
        eprintln!(
            "Aucune synchro automatique notée dans {} : rien à retirer. Si tu l'as installée avec un autre MAXXER_DATA_DIR, relance avec celui-ci.",
            dossier.display()
        );
        return Ok(());
    }
    // Un retrait raté n'empêche pas les autres ; ce qui reste est gardé en note.
    let mut erreurs = Vec::new();
    reglages
        .hooks
        .retain(|cible| match modifier_settings(cible, None) {
            Ok(()) => false,
            Err(e) => {
                erreurs.push(e);
                true
            }
        });
    if reglages.tache {
        match retirer_tache() {
            Ok(()) => reglages.tache = false,
            Err(e) => erreurs.push(e),
        }
    }
    if !erreurs.is_empty() {
        noter(dossier, &reglages)?;
        return Err(format!(
            "retrait incomplet, relance après correction : {}",
            erreurs.join(" ; ")
        ));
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
        for v in VARIABLES.iter().chain(&DOSSIERS) {
            commande.env_remove(v);
        }
        // Le proxy du moment l'emporte sur celui de l'installation, qui n'est
        // peut-être plus joignable. Le hook a l'environnement de l'utilisateur :
        // il n'utilise jamais le proxy noté.
        let proxy_present = PROXYS.iter().any(|v| std::env::var_os(v).is_some());
        let garder = |v: &str| {
            if PROXYS.contains(&v) {
                !detache && !proxy_present
            } else {
                v != XDG || std::env::var_os(XDG).is_none()
            }
        };
        commande.envs(reglages.env.iter().filter(|(v, _)| garder(v)));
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

/// Dossiers séparés par des virgules, rendus absolus.
fn absolus(liste: &str) -> Result<String, String> {
    let chemins: Result<Vec<String>, String> = liste
        .split(',')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| {
            let absolu = std::path::absolute(d).map_err(|e| e.to_string())?;
            Ok(absolu.to_string_lossy().into_owned())
        })
        .collect();
    Ok(chemins?.join(","))
}

/// Les `settings.json` des dossiers Claude Code de ce système.
fn settings_claude() -> Result<Vec<PathBuf>, String> {
    let dossiers: Vec<PathBuf> = match std::env::var("CLAUDE_CONFIG_DIR") {
        Ok(v) if !v.is_empty() => absolus(&v)?.split(',').map(PathBuf::from).collect(),
        _ => directories::BaseDirs::new()
            .map(|b| b.home_dir().join(".claude"))
            .into_iter()
            .collect(),
    };
    Ok(dossiers
        .into_iter()
        .filter(|d| d.is_dir())
        // Sous WSL, un Claude Code Windows ne peut pas lancer ce programme.
        .filter(|d| !(cfg!(target_os = "linux") && d.starts_with("/mnt")))
        .map(|d| d.join("settings.json"))
        .collect())
}

/// Retire nos hooks de `SessionEnd` puis ajoute `commande` s'il y en a une.
/// Tout le reste est gardé, dans le même ordre ; un fichier qui n'est pas du
/// JSON n'est pas touché.
fn modifier_settings(chemin: &Path, commande: Option<&str>) -> Result<(), String> {
    let lire = || match fs::read(chemin) {
        Ok(o) => Ok(Some(o)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("lecture de {} impossible : {e}", chemin.display())),
    };
    let ecriture = |e| format!("écriture de {} impossible : {e}", chemin.display());
    // Claude Code ou l'utilisateur peut écrire pendant ce temps : on recommence.
    for _ in 0..5 {
        let avant = lire()?;
        if avant.is_none() && commande.is_none() {
            return Ok(());
        }
        let octets = nouveaux_settings(avant.as_deref(), commande)
            .ok_or_else(|| format!("{} non reconnu : laissé tel quel", chemin.display()))?;
        // Un lien symbolique et les droits du fichier sont conservés.
        let cible = fs::canonicalize(chemin).unwrap_or_else(|_| chemin.to_owned());
        let droits = fs::metadata(&cible).map(|m| m.permissions()).ok();
        let temporaire = cible.with_extension(format!("maxxer-{}.tmp", std::process::id()));
        if lire()? == avant {
            return remplacer(&temporaire, &cible, &octets, droits).map_err(ecriture);
        }
    }
    Err(format!(
        "{} change sans arrêt : laissé tel quel, réessaie",
        chemin.display()
    ))
}

/// Contenu modifié ; `None` si l'ancien n'a pas la forme attendue.
fn nouveaux_settings(avant: Option<&[u8]>, commande: Option<&str>) -> Option<Vec<u8>> {
    let mut racine: Value = match avant {
        Some(o) => serde_json::from_slice(o).ok()?,
        None => json!({}),
    };
    let objet = racine.as_object_mut()?;
    let hooks = objet
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()?;
    let groupes = hooks
        .entry("SessionEnd")
        .or_insert_with(|| json!([]))
        .as_array_mut()?;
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
    let mut octets = serde_json::to_vec_pretty(&racine).ok()?;
    octets.push(b'\n');
    Some(octets)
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

/// Commande de la tâche Windows.
fn action_windows(programme: &str, donnees: &str) -> String {
    format!("\"{programme}\" planifie \"{donnees}\"")
}

/// Agent launchd (macOS).
fn plist(programme: &str, donnees: &str) -> String {
    let xml = |t: &str| {
        t.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    format!(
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
    )
}

/// Service systemd lancé par [`MINUTEUR`].
fn service(programme: &str, donnees: &str) -> String {
    // `%` est un préfixe de substitution pour systemd.
    let systemd = |t: &str| t.replace('\\', "\\\\").replace('%', "%%");
    format!(
        "[Unit]\nDescription=maxxer sync\n\n[Service]\nType=oneshot\nExecStart=\"{}\" planifie \"{}\"\n",
        systemd(programme),
        systemd(donnees)
    )
}

const MINUTEUR: &str = "[Unit]\nDescription=maxxer sync toutes les heures\n\n[Timer]\nOnCalendar=hourly\nPersistent=true\nRandomizedDelaySec=300\n\n[Install]\nWantedBy=timers.target\n";

fn installer_tache(programme: &str, donnees: &str) -> Result<(), String> {
    if cfg!(windows) {
        executer(
            "schtasks",
            &[
                "/Create",
                "/F",
                "/SC",
                "HOURLY",
                "/TN",
                TACHE,
                "/TR",
                &action_windows(programme, donnees),
            ],
        )
    } else if cfg!(target_os = "macos") {
        let chemin = fichier_launchd()?;
        let texte = citable(&chemin)?;
        // Un agent déjà chargé garderait l'ancien programme ou dossier.
        if chemin.is_file() {
            let _ = executer("launchctl", &["unload", &texte]);
        }
        ecrire(&chemin, &plist(programme, donnees))?;
        executer("launchctl", &["load", "-w", &texte])
    } else {
        let dossier = dossier_systemd()?;
        ecrire(
            &dossier.join(format!("{TACHE}.service")),
            &service(programme, donnees),
        )?;
        ecrire(&dossier.join(format!("{TACHE}.timer")), MINUTEUR)?;
        executer("systemctl", &["--user", "daemon-reload"])?;
        executer(
            "systemctl",
            &["--user", "enable", "--now", "maxxer-sync.timer"],
        )
    }
}

fn retirer_tache() -> Result<(), String> {
    // Les fichiers partent même si le système ne connaît pas ou plus la tâche.
    let avertir = |r: Result<(), String>| {
        if let Err(e) = r {
            eprintln!("maxxer : arrêt de la tâche : {e}");
        }
    };
    let supprimer = |chemin: &Path| match fs::remove_file(chemin) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(format!("suppression impossible : {e}"))
        }
        _ => Ok(()),
    };
    if cfg!(windows) {
        // Déjà supprimée à la main : rien à faire.
        if executer("schtasks", &["/Query", "/TN", TACHE]).is_err() {
            return Ok(());
        }
        executer("schtasks", &["/Delete", "/F", "/TN", TACHE])
    } else if cfg!(target_os = "macos") {
        let chemin = fichier_launchd()?;
        if chemin.is_file() {
            avertir(executer("launchctl", &["unload", "-w", &citable(&chemin)?]));
        }
        supprimer(&chemin)
    } else {
        let dossier = dossier_systemd()?;
        let minuteur = dossier.join(format!("{TACHE}.timer"));
        if minuteur.is_file() {
            avertir(executer(
                "systemctl",
                &["--user", "disable", "--now", "maxxer-sync.timer"],
            ));
        }
        supprimer(&minuteur)?;
        supprimer(&dossier.join(format!("{TACHE}.service")))?;
        avertir(executer("systemctl", &["--user", "daemon-reload"]));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAMME: &str = "/opt/a b&c/50%/maxxer";
    const DONNEES: &str = "/home/x/données <1>";

    #[test]
    fn agent_launchd() {
        let p = plist(PROGRAMME, DONNEES);
        assert!(p.contains("<string>/opt/a b&amp;c/50%/maxxer</string><string>planifie</string><string>/home/x/données &lt;1&gt;</string>"));
        assert!(p.contains("<key>StartInterval</key><integer>3600</integer>"));
        assert!(p.contains("<key>Label</key><string>fr.maxxer.sync</string>"));
    }

    #[test]
    fn unites_systemd() {
        let s = service(PROGRAMME, DONNEES);
        assert!(
            s.contains("ExecStart=\"/opt/a b&c/50%%/maxxer\" planifie \"/home/x/données <1>\"\n")
        );
        assert!(s.contains("Type=oneshot"));
        assert!(MINUTEUR.contains("OnCalendar=hourly") && MINUTEUR.contains("timers.target"));
    }

    #[test]
    fn tache_windows() {
        assert_eq!(
            action_windows(r"C:\a b\maxxer.exe", r"C:\d"),
            r#""C:\a b\maxxer.exe" planifie "C:\d""#
        );
    }

    /// Le jeton peut être dans le trousseau alors que le dossier n'existe plus.
    #[test]
    fn noter_cree_le_dossier_de_donnees() {
        let racine = std::env::temp_dir().join(format!("maxxer-noter-{}", std::process::id()));
        let dossier = racine.join("donnees");
        noter(&dossier, &Reglages::default()).unwrap();
        assert!(chemin_reglages(&dossier).is_file());
        fs::remove_dir_all(&racine).unwrap();
    }

    #[test]
    fn dossiers_rendus_absolus() {
        let ici = std::env::current_dir().unwrap();
        let attendu = format!("{},{}", ici.join("a").display(), ici.join("b").display());
        assert_eq!(absolus("a, b,").unwrap(), attendu);
    }
}
