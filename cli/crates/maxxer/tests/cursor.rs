//! Option Cursor : rien sans `cursor on`, jeton envoyé à la seule route
//! d'usage, jamais écrit ni affiché.

#[allow(dead_code)]
mod commun;
#[allow(dead_code)]
mod serveur;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use commun::{Temp, texte};
use rusqlite::Connection;
use serde_json::{Value, json};
use serveur::Serveur;

/// Faux JWT dont `sub` vaut `auth0|user_abc`.
const JETON: &str = "e30.eyJzdWIiOiJhdXRoMHx1c2VyX2FiYyJ9.signature";

fn maxxer(racine: &Path, url: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_maxxer"))
        .args(args)
        .env("CLAUDE_CONFIG_DIR", racine.join("sans-claude"))
        .env("CODEX_HOME", racine.join("sans-codex"))
        .env("GEMINI_CLI_HOME", racine.join("sans-gemini"))
        .env("MAXXER_CURSOR_DIR", racine.join("Cursor"))
        .env("MAXXER_CURSOR_URL", url)
        .env("MAXXER_DATA_DIR", racine.join("donnees"))
        .output()
        .expect("lancement de maxxer")
}

#[test]
fn activation_telechargement_et_arret() {
    let temp = Temp::nouveau("cursor");
    let racine = &temp.0;
    let globale = racine.join("Cursor/User/globalStorage");
    fs::create_dir_all(&globale).unwrap();
    let base = Connection::open(globale.join("state.vscdb")).unwrap();
    base.execute_batch(&format!(
        "CREATE TABLE ItemTable (key TEXT PRIMARY KEY, value BLOB);
         CREATE TABLE cursorDiskKV (key TEXT PRIMARY KEY, value BLOB);
         INSERT INTO ItemTable VALUES ('cursorAuth/accessToken', '{JETON}');
         INSERT INTO cursorDiskKV VALUES ('bubbleId:c:1',
           '{{\"type\":1,\"createdAt\":\"2026-11-20T09:00:00.000Z\",\"text\":\"secret\"}}');
         INSERT INTO cursorDiskKV VALUES ('bubbleId:c:2', '{{\"type\":2}}');
         INSERT INTO cursorDiskKV VALUES ('bubbleId:c:3', 'abîmé');"
    ))
    .unwrap();
    drop(base);

    let serveur = Serveur::nouveau(|_| {
        let evenement = json!({
            "usageEventId": "ev1", "timestamp": "1795165230000", "model": "composer-2",
            "tokenUsage": {"inputTokens": 100, "outputTokens": "20", "cacheReadTokens": 5},
        });
        let corps = json!({"totalUsageEventsCount": 2, "usageEventsDisplay": [evenement.clone(), evenement]});
        Some((200, corps.to_string()))
    });

    // Sans activation : Cursor n'est pas lu et rien ne part.
    let sortie = maxxer(racine, &serveur.url, &["inspect"]);
    assert!(sortie.stdout.is_empty());
    assert!(serveur.recues().is_empty());

    let sortie = maxxer(racine, &serveur.url, &["cursor", "on"]);
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert!(!texte(&sortie.stderr).contains(JETON));
    let recues = serveur.recues();
    assert_eq!(recues.len(), 1);
    assert_eq!(recues[0].route, "/api/dashboard/get-filtered-usage-events");
    assert_eq!(
        recues[0].cookie.as_deref(),
        Some(format!("WorkosCursorSessionToken=user_abc%3A%3A{JETON}").as_str())
    );
    let cache = fs::read_to_string(racine.join("donnees/cursor.json")).unwrap();
    assert!(!cache.contains(JETON));

    let sortie = maxxer(racine, &serveur.url, &["inspect"]);
    let affiche = texte(&sortie.stdout);
    assert!(!affiche.contains(JETON) && !affiche.contains("secret"));
    let envoi: Value = serde_json::from_str(&affiche).unwrap();
    let r = &envoi["releves"][0];
    assert_eq!(r["tool"], "cursor");
    assert_eq!(r["models"][0]["input_tokens"], 100);
    assert_eq!(r["models"][0]["output_tokens"], 20);
    assert_eq!(
        (&r["assistant_messages"], &r["human_messages"]),
        (&json!(1), &json!(1))
    );
    // `inspect` n'a rien demandé au réseau.
    assert_eq!(serveur.recues().len(), 1);

    assert!(
        maxxer(racine, &serveur.url, &["cursor", "off"])
            .status
            .success()
    );
    assert!(!racine.join("donnees/cursor.json").exists());

    // Le jeton ne peut pas être détourné vers un autre hôte.
    let sortie = maxxer(racine, "https://exemple.invalid", &["cursor", "on"]);
    assert!(!sortie.status.success());
}
