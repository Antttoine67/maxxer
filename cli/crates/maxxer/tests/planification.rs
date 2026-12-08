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

use commun::{Temp, nominal, texte};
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

fn maxxer(racine: &Path, url: &str, args: &[&str], saisie: &str) -> Output {
    let chemin = format!(
        "{}:{}",
        racine.join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    let mut enfant = Command::new(env!("CARGO_BIN_EXE_maxxer"))
        .args(args)
        .env("HOME", racine)
        .env("PATH", chemin)
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("CLAUDE_CONFIG_DIR")
        .env("MAXXER_DATA_DIR", racine.join("donnees"))
        .env("MAXXER_API_URL", url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("lancement de maxxer");
    enfant
        .stdin
        .take()
        .unwrap()
        .write_all(saisie.as_bytes())
        .unwrap();
    enfant.wait_with_output().unwrap()
}

#[test]
fn installation_sur_accord_synchro_et_retrait() {
    let temp = Temp::nouveau("planification");
    let racine = &temp.0;
    for d in ["bin", "donnees", ".claude"] {
        fs::create_dir_all(racine.join(d)).unwrap();
    }
    let faux = racine.join("bin/systemctl");
    fs::write(&faux, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&faux, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(racine.join("donnees/token"), "jeton").unwrap();
    // Les transcripts de test, à l'emplacement par défaut.
    let projets = racine.join(".claude/projects/p");
    fs::create_dir_all(&projets).unwrap();
    fs::write(
        projets.join("a.jsonl"),
        r#"{"type":"user","timestamp":"2026-11-20T09:00:00Z","message":{"content":"x"}}"#,
    )
    .unwrap();
    assert!(nominal().is_dir());
    let reglages = racine.join(".claude/settings.json");
    fs::write(&reglages, REGLAGES).unwrap();
    let serveur = Serveur::nouveau(|_| Some((200, r#"{"accepted_seq":1}"#.to_owned())));
    let minuteur = racine.join(".config/systemd/user/maxxer-sync.timer");

    // Refus : rien n'est installé.
    let sortie = maxxer(racine, &serveur.url, &["schedule", "install"], "n\n\n");
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert!(!minuteur.exists());
    assert_eq!(fs::read_to_string(&reglages).unwrap(), REGLAGES);

    // Accord, deux fois de suite : un seul hook.
    for _ in 0..2 {
        let sortie = maxxer(racine, &serveur.url, &["schedule", "install"], "o\no\n");
        assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    }
    assert!(minuteur.is_file());
    let modifies = fs::read_to_string(&reglages).unwrap();
    assert_eq!(modifies.matches(" planifie --detache ").count(), 1);
    assert!(modifies.contains("echo au revoir"));
    assert!(modifies.find("zeta") < modifies.find("alpha"));

    // Le hook rend la main puis la synchro part.
    let donnees = racine.join("donnees");
    let sortie = maxxer(
        racine,
        "",
        &["planifie", "--detache", donnees.to_str().unwrap()],
        "",
    );
    assert!(sortie.status.success());
    let debut = Instant::now();
    while serveur.recues().is_empty() {
        assert!(debut.elapsed() < Duration::from_secs(20), "aucune synchro");
        std::thread::sleep(Duration::from_millis(50));
    }

    let sortie = maxxer(racine, &serveur.url, &["schedule", "remove"], "");
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert!(!minuteur.exists());
    assert!(!donnees.join("planifie.json").exists());
    assert_eq!(fs::read_to_string(&reglages).unwrap(), REGLAGES);
}
