//! `schedule install` et `remove`, avec un faux `systemctl` (story 1.4).
#![cfg(target_os = "linux")]

#[allow(dead_code)]
mod commun;
#[allow(dead_code)]
mod serveur;

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use commun::{Temp, texte};
use serveur::Serveur;

const REGLAGES: &str = r#"{
  "zeta": 1,
  "hooks": {
    "SessionEnd": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "echo au revoir"
          }
        ]
      }
    ]
  },
  "alpha": true
}
"#;

fn commande(racine: &Path, url: &str, args: &[&str]) -> Command {
    let chemin = format!(
        "{}:{}",
        racine.join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    let mut c = commun::binaire();
    c.args(args)
        .current_dir(racine)
        .env("HOME", racine)
        .env("PATH", chemin)
        .env_remove("CLAUDE_CONFIG_DIR")
        .env("CODEX_HOME", racine.join("sans-codex"))
        .env("GEMINI_CLI_HOME", racine.join("sans-gemini"))
        .env("MAXXER_CURSOR_DIR", racine.join("sans-cursor"))
        .env("MAXXER_DATA_DIR", racine.join("donnees"))
        .env("MAXXER_API_URL", url);
    c
}

fn lancer(mut c: Command, saisie: &str) -> Output {
    let mut enfant = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("lancement de maxxer");
    // Un programme qui ne lit pas l'entrée peut déjà être fini.
    let _ = enfant.stdin.take().unwrap().write_all(saisie.as_bytes());
    enfant.wait_with_output().unwrap()
}

fn maxxer(racine: &Path, url: &str, args: &[&str], saisie: &str) -> Output {
    lancer(commande(racine, url, args), saisie)
}

/// Machine connectée, avec un transcript et un faux `systemctl` qui note ses
/// arguments dans `systemctl.log` puis rend `code`.
fn machine(nom: &str, code: u8) -> Temp {
    let temp = Temp::nouveau(nom);
    let racine = &temp.0;
    for d in ["bin", "donnees", ".claude/projects/p"] {
        fs::create_dir_all(racine.join(d)).unwrap();
    }
    let faux = racine.join("bin/systemctl");
    let journal = racine.join("systemctl.log");
    fs::write(
        &faux,
        format!(
            "#!/bin/sh\necho \"$@\" >> '{}'\nexit {code}\n",
            journal.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&faux, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(racine.join("donnees/token"), "jeton").unwrap();
    fs::write(
        racine.join(".claude/projects/p/a.jsonl"),
        "{\"type\":\"user\",\"timestamp\":\"2026-11-20T09:00:00Z\",\"message\":{\"content\":\"x\"}}\n",
    )
    .unwrap();
    fs::write(racine.join(".claude/settings.json"), REGLAGES).unwrap();
    temp
}

fn accepte() -> Serveur {
    Serveur::nouveau(|_| Some((200, r#"{"accepted_seq":1}"#.to_owned())))
}

fn attendre(quoi: &str, condition: impl Fn() -> bool) {
    let debut = Instant::now();
    while !condition() {
        assert!(debut.elapsed() < Duration::from_secs(20), "{quoi}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn mode(chemin: &Path) -> u32 {
    fs::metadata(chemin).unwrap().permissions().mode() & 0o777
}

#[test]
fn installation_sur_accord_synchro_et_retrait() {
    let temp = machine("planification", 0);
    let racine = &temp.0;
    let reglages = racine.join(".claude/settings.json");
    let serveur = accepte();
    let unites = racine.join(".config/systemd/user");
    let minuteur = unites.join("maxxer-sync.timer");
    let service = unites.join("maxxer-sync.service");
    let journal = || fs::read_to_string(racine.join("systemctl.log")).unwrap_or_default();

    // Refus : rien n'est installé.
    let sortie = maxxer(racine, &serveur.url, &["schedule", "install"], "n\n\n");
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert!(!minuteur.exists());
    assert!(journal().is_empty());
    assert_eq!(fs::read_to_string(&reglages).unwrap(), REGLAGES);

    // Accord, deux fois de suite : un seul hook.
    for _ in 0..2 {
        let sortie = maxxer(racine, &serveur.url, &["schedule", "install"], "o\no\n");
        assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    }
    assert!(
        fs::read_to_string(&minuteur)
            .unwrap()
            .contains("OnCalendar=hourly")
    );
    assert!(journal().contains("--user enable --now maxxer-sync.timer"));
    let modifies = fs::read_to_string(&reglages).unwrap();
    assert_eq!(modifies.matches(" planifie --detache ").count(), 1);
    assert!(modifies.contains("echo au revoir"));
    assert!(modifies.find("zeta") < modifies.find("alpha"));

    // La commande du service, telle qu'écrite, envoie les relevés.
    let unite = fs::read_to_string(&service).unwrap();
    let ligne = unite
        .lines()
        .find_map(|l| l.strip_prefix("ExecStart="))
        .unwrap();
    let statut = Command::new("sh")
        .args(["-c", ligne])
        .env("HOME", racine)
        .env("MAXXER_TOKEN_STORE", "file")
        .status()
        .unwrap();
    assert!(statut.success());
    assert_eq!(serveur.recues().len(), 1);

    let donnees = racine.join("donnees");
    let sortie = maxxer(racine, &serveur.url, &["schedule", "remove"], "");
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert!(journal().contains("--user disable --now maxxer-sync.timer"));
    assert!(!minuteur.exists() && !service.exists());
    assert!(!donnees.join("planifie.json").exists());
    assert_eq!(fs::read_to_string(&reglages).unwrap(), REGLAGES);

    // Plus rien de noté : on ne prétend pas avoir retiré quelque chose.
    let sortie = maxxer(racine, &serveur.url, &["schedule", "remove"], "");
    assert!(sortie.status.success());
    assert!(texte(&sortie.stderr).contains("rien à retirer"));
}

/// Le hook, lancé tel qu'écrit, rend la main alors que le serveur n'a pas
/// encore répondu.
#[test]
fn le_hook_n_attend_pas_la_synchro() {
    let temp = machine("hook", 0);
    let racine = &temp.0;
    let (liberer, attente) = std::sync::mpsc::channel::<()>();
    let serveur = Serveur::nouveau(move |_| {
        let _ = attente.recv_timeout(Duration::from_secs(20));
        Some((200, r#"{"accepted_seq":1}"#.to_owned()))
    });
    let sortie = maxxer(racine, &serveur.url, &["schedule", "install"], "n\no\n");
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    let reglages: serde_json::Value =
        serde_json::from_slice(&fs::read(racine.join(".claude/settings.json")).unwrap()).unwrap();
    let hook = reglages["hooks"]["SessionEnd"][1]["hooks"][0]["command"]
        .as_str()
        .unwrap();

    let statut = Command::new("bash")
        .args(["-c", hook])
        .env("HOME", racine)
        .env("MAXXER_TOKEN_STORE", "file")
        .status()
        .unwrap();
    assert!(statut.success());
    // Une requête n'est notée qu'une fois la réponse prête : aucune pour l'instant.
    assert!(serveur.recues().is_empty());
    liberer.send(()).unwrap();
    attendre("aucune synchro", || !serveur.recues().is_empty());
    attendre("envoi non retiré de la file", || {
        racine.join("donnees/sent.log").exists()
    });
}

#[test]
fn settings_lien_droits_et_groupe_partage() {
    let temp = machine("settings", 0);
    let racine = &temp.0;
    let serveur = accepte();
    let lien = racine.join(".claude/settings.json");
    let vrai = racine.join("dotfiles.json");
    fs::rename(&lien, &vrai).unwrap();
    fs::set_permissions(&vrai, fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&vrai, &lien).unwrap();

    let sortie = maxxer(racine, &serveur.url, &["schedule", "install"], "n\no\n");
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert!(fs::symlink_metadata(&lien).unwrap().is_symlink());
    assert_eq!(mode(&vrai), 0o600);
    assert_eq!(mode(&racine.join("donnees/planifie.json")), 0o600);

    // L'utilisateur range son hook dans le même groupe que le nôtre.
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&vrai).unwrap()).unwrap();
    let groupes = v["hooks"]["SessionEnd"].as_array_mut().unwrap();
    let sien = groupes.remove(0)["hooks"][0].clone();
    groupes[0]["hooks"]
        .as_array_mut()
        .unwrap()
        .push(sien.clone());
    fs::write(&vrai, v.to_string()).unwrap();
    let sortie = maxxer(racine, &serveur.url, &["schedule", "remove"], "");
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    let v: serde_json::Value = serde_json::from_slice(&fs::read(&vrai).unwrap()).unwrap();
    assert_eq!(
        v["hooks"]["SessionEnd"],
        serde_json::json!([{ "hooks": [sien] }])
    );
    // Aucun fichier temporaire oublié à côté.
    assert!(
        fs::read_dir(racine).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp"))
    );
}

#[test]
fn settings_invalide_intact_et_tache_retiree_quand_meme() {
    let temp = machine("invalide", 0);
    let racine = &temp.0;
    let serveur = accepte();
    let reglages = racine.join(".claude/settings.json");
    let minuteur = racine.join(".config/systemd/user/maxxer-sync.timer");
    let sortie = maxxer(racine, &serveur.url, &["schedule", "install"], "o\no\n");
    assert!(sortie.status.success());

    let casse = "{ \"a\": 1, } // à moi";
    fs::write(&reglages, casse).unwrap();
    let sortie = maxxer(racine, &serveur.url, &["schedule", "remove"], "");
    assert!(!sortie.status.success());
    assert!(texte(&sortie.stderr).contains("retrait incomplet"));
    assert_eq!(fs::read_to_string(&reglages).unwrap(), casse);
    assert!(!minuteur.exists());

    // Une fois le fichier réparé, le retrait se termine.
    fs::write(&reglages, REGLAGES).unwrap();
    let sortie = maxxer(racine, &serveur.url, &["schedule", "remove"], "");
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert!(!racine.join("donnees/planifie.json").exists());

    // À l'installation aussi, un fichier invalide reste tel quel.
    fs::write(&reglages, casse).unwrap();
    let sortie = maxxer(racine, &serveur.url, &["schedule", "install"], "n\no\n");
    assert!(!sortie.status.success());
    assert_eq!(fs::read_to_string(&reglages).unwrap(), casse);
}

#[test]
fn une_installation_ratee_se_retire() {
    let temp = machine("ratee", 1);
    let racine = &temp.0;
    let serveur = accepte();
    let sortie = maxxer(racine, &serveur.url, &["schedule", "install"], "o\n");
    assert!(!sortie.status.success());
    let unites = racine.join(".config/systemd/user");
    assert!(unites.join("maxxer-sync.service").exists());
    let sortie = maxxer(racine, &serveur.url, &["schedule", "remove"], "");
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert_eq!(fs::read_dir(&unites).unwrap().count(), 0);
}

#[test]
fn proxy_et_chemins_absolus_notes() {
    let temp = machine("env", 0);
    let racine = &temp.0;
    let serveur = accepte();
    let mut c = commande(racine, &serveur.url, &["schedule", "install"]);
    c.env("CLAUDE_CONFIG_DIR", ".claude")
        .env("HTTPS_PROXY", "http://proxy.example:3128");
    let sortie = lancer(c, "n\no\n");
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    let note: serde_json::Value =
        serde_json::from_slice(&fs::read(racine.join("donnees/planifie.json")).unwrap()).unwrap();
    let absolu = racine.join(".claude");
    assert_eq!(note["env"]["CLAUDE_CONFIG_DIR"], absolu.to_str().unwrap());
    assert_eq!(note["env"]["HTTPS_PROXY"], "http://proxy.example:3128");
    assert_eq!(
        note["hooks"][0],
        absolu.join("settings.json").to_str().unwrap()
    );
}

/// Le proxy noté ne sert qu'à la tâche horaire, et seulement s'il n'y en a pas
/// d'autre : ici il est injoignable.
#[test]
fn le_hook_ignore_le_proxy_note() {
    let temp = machine("proxy-hook", 0);
    let racine = &temp.0;
    // L'environnement reçu par la synchro se lit dans /proc pendant que le
    // serveur la fait attendre.
    let (liberer, attente) = std::sync::mpsc::channel::<()>();
    let serveur = Serveur::nouveau(move |_| {
        let _ = attente.recv_timeout(Duration::from_secs(20));
        Some((200, r#"{"accepted_seq":1}"#.to_owned()))
    });
    let mut c = commande(racine, &serveur.url, &["schedule", "install"]);
    c.env("HTTPS_PROXY", "http://proxy.invalid:1");
    assert!(lancer(c, "n\no\n").status.success());

    let donnees = racine.join("donnees");
    let environnement = || {
        fs::read_dir("/proc").unwrap().flatten().find_map(|p| {
            let ligne = fs::read(p.path().join("cmdline")).ok()?;
            let env = texte(&fs::read(p.path().join("environ")).ok()?);
            (texte(&ligne).contains("sync\0--quiet")
                && env.contains(&format!("MAXXER_DATA_DIR={}\0", donnees.display())))
            .then_some(env)
        })
    };
    let dossier = donnees.to_str().unwrap();
    for (args, attendu) in [
        (vec!["planifie", "--detache", dossier], false),
        (vec!["planifie", dossier], true),
    ] {
        let _ = fs::remove_file(donnees.join("state.json"));
        let mut enfant = commande(racine, "", &args).spawn().unwrap();
        attendre("synchro introuvable", || environnement().is_some());
        let env = environnement().unwrap();
        assert_eq!(env.contains("proxy.invalid"), attendu, "{args:?}");
        liberer.send(()).unwrap();
        enfant.wait().unwrap();
        attendre("synchro trop longue", || environnement().is_none());
    }
}
