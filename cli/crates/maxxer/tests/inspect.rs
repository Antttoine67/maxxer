//! Tests de bout en bout de `maxxer inspect` : le binaire est lancé sur les
//! fixtures synthétiques de `sources` (jamais de vrais transcripts), avec un
//! dossier de données temporaire propre à chaque test.
//!
//! Fixture `nominal` : 2026-11-20 (5 humains, 4 assistants, 4 empreintes) et
//! 2026-11-21 (2 empreintes). Détail des totaux : `sources/tests/claude_code.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Value, json};

/// Chaînes présentes dans les fixtures qui ne doivent jamais ressortir.
const PIEGES: &[&str] = &[
    "SECRET",
    "thomas@example.com",
    "secret-branch",
    "fixture",
    "msg_",
    "req_",
    "proj-a",
    "proj-b",
];

const HASH: &str = "abababababababababababababababababababababababababababababababab";

fn racine_workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(nom: &str) -> PathBuf {
    racine_workspace()
        .join("crates/sources/tests/fixtures/claude_code")
        .join(nom)
}

/// Dossier temporaire unique, vidé à la destruction.
struct Temp(PathBuf);

impl Temp {
    fn nouveau(nom: &str) -> Temp {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!(
            "maxxer-test-{}-{}-{nom}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("création du dossier temporaire");
        Temp(d)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn inspect(claude: &Path, donnees: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_maxxer"))
        .arg("inspect")
        .args(args)
        .env("CLAUDE_CONFIG_DIR", claude)
        .env("MAXXER_CURSOR_DIR", claude.join("sans-cursor"))
        .env("CODEX_HOME", claude.join("sans-codex"))
        .env("GEMINI_CLI_HOME", claude.join("sans-gemini"))
        .env("MAXXER_DATA_DIR", donnees)
        .output()
        .expect("lancement de maxxer")
}

fn inspect_nominal(donnees: &Path, args: &[&str]) -> Output {
    inspect(&fixture("nominal"), donnees, args)
}

fn envoi(sortie: &Output) -> Value {
    assert!(
        sortie.status.success(),
        "échec : {}",
        String::from_utf8_lossy(&sortie.stderr)
    );
    serde_json::from_slice(&sortie.stdout).expect("stdout est un JSON")
}

fn releve<'a>(envoi: &'a Value, jour: &str) -> Option<&'a Value> {
    envoi["releves"]
        .as_array()
        .expect("releves")
        .iter()
        .find(|r| r["day"] == jour)
}

fn jours(envoi: &Value) -> Vec<String> {
    envoi["releves"]
        .as_array()
        .expect("releves")
        .iter()
        .map(|r| r["day"].as_str().expect("day").to_owned())
        .collect()
}

fn ecrire_etat(donnees: &Path, next_seq: u64, last_hash: Option<&str>, mut last_sent: Value) {
    // Format de state.json : relevés de `last_sent` sans empreintes.
    for r in last_sent.as_object_mut().expect("last_sent").values_mut() {
        r.as_object_mut().expect("relevé").remove("fingerprints");
    }
    let etat = json!({
        "state_version": 1,
        "next_seq": next_seq,
        "last_hash": last_hash,
        "last_sent": { "claude_code": last_sent },
    });
    fs::write(
        donnees.join("state.json"),
        serde_json::to_vec(&etat).expect("état"),
    )
    .expect("écriture de state.json");
}

fn valider(envoi: &Value) {
    let schema: Value = serde_json::from_slice(
        &fs::read(racine_workspace().join("../contracts/releve.v1.schema.json"))
            .expect("lecture du schéma"),
    )
    .expect("schéma JSON");
    let validateur = jsonschema::validator_for(&schema).expect("schéma valide");
    let erreurs: Vec<String> = validateur
        .iter_errors(envoi)
        .map(|e| e.to_string())
        .collect();
    assert!(erreurs.is_empty(), "hors contrat : {erreurs:?}");
}

/// Critère 1 : l'envoi valide contre le contrat, sans aucun contenu de transcript.
#[test]
fn critere_1_envoi_valide_et_sans_contenu() {
    let d = Temp::nouveau("c1");
    let sortie = inspect_nominal(&d.0, &[]);
    let e = envoi(&sortie);

    valider(&e);

    // Les types Rust refusent toute clé inconnue : relecture stricte.
    let _: releve::Envoi = serde_json::from_slice(&sortie.stdout).expect("relecture stricte");

    assert_eq!(e["seq"], 1);
    assert!(e["prev_hash"].is_null());
    assert_eq!(jours(&e), ["2026-11-20", "2026-11-21"]);

    let texte = String::from_utf8(sortie.stdout.clone()).expect("UTF-8");
    for piege in PIEGES {
        assert!(!texte.contains(piege), "« {piege} » ressort dans l'envoi");
    }
    let erreur = String::from_utf8_lossy(&sortie.stderr);
    for piege in PIEGES {
        assert!(!erreur.contains(piege), "« {piege} » ressort sur stderr");
    }
}

/// Deux exécutions sur les mêmes données donnent les mêmes octets.
#[test]
fn sortie_deterministe() {
    let d = Temp::nouveau("det");
    let a = inspect_nominal(&d.0, &[]);
    let b = inspect_nominal(&d.0, &[]);
    assert!(a.status.success() && b.status.success());
    assert!(!a.stdout.is_empty());
    assert_eq!(a.stdout, b.stdout);
}

/// Critère 4 (purge) : un cumul déjà envoyé plus haut retire le jour de l'envoi.
#[test]
fn critere_4_purge_jour_deja_plus_haut() {
    let d = Temp::nouveau("purge");
    let e = envoi(&inspect_nominal(&d.0, &[]));
    let mut ancien = releve(&e, "2026-11-20").expect("2026-11-20").clone();
    ancien["human_messages"] = json!(99);
    ecrire_etat(&d.0, 5, Some(HASH), json!({ "2026-11-20": ancien }));

    let e = envoi(&inspect_nominal(&d.0, &[]));
    assert_eq!(jours(&e), ["2026-11-21"]);
    assert_eq!(e["seq"], 5);
    assert_eq!(e["prev_hash"], HASH);
}

/// Hausse partielle : un compteur plus haut dans l'état, un autre plus bas.
#[test]
fn hausse_partielle_max_champ_par_champ() {
    let d = Temp::nouveau("partielle");
    let e = envoi(&inspect_nominal(&d.0, &[]));
    let mut ancien = releve(&e, "2026-11-20").expect("2026-11-20").clone();
    ancien["human_messages"] = json!(99);
    ancien["assistant_messages"] = json!(0);
    ecrire_etat(&d.0, 2, Some(HASH), json!({ "2026-11-20": ancien }));

    let e = envoi(&inspect_nominal(&d.0, &[]));
    let r = releve(&e, "2026-11-20").expect("2026-11-20 renvoyé");
    assert_eq!(r["human_messages"], 99);
    assert_eq!(r["assistant_messages"], 4);
}

/// Empreintes déjà envoyées : retirées de `fingerprints.new`.
#[test]
fn empreintes_deja_envoyees_retirees() {
    let d = Temp::nouveau("fp");
    let dossier = d.0.join("sent/claude_code");
    fs::create_dir_all(&dossier).expect("dossier sent");
    let deja = sources::claude_code::empreinte("msg_001", "req_001");
    fs::write(dossier.join("2026-11-20.fp"), deja.0).expect("écriture .fp");

    let e = envoi(&inspect_nominal(&d.0, &[]));
    let r = releve(&e, "2026-11-20").expect("2026-11-20");
    assert_eq!(r["fingerprints"]["new"].as_array().expect("new").len(), 3);
    let autre = releve(&e, "2026-11-21").expect("2026-11-21");
    assert_eq!(
        autre["fingerprints"]["new"].as_array().expect("new").len(),
        2
    );
}

/// Rien de neuf : stdout vide, code 0.
#[test]
fn rien_de_neuf() {
    let d = Temp::nouveau("rien");
    let e = envoi(&inspect_nominal(&d.0, &[]));
    let mut last_sent = serde_json::Map::new();
    for r in e["releves"].as_array().expect("releves") {
        last_sent.insert(r["day"].as_str().expect("day").to_owned(), r.clone());
    }
    ecrire_etat(&d.0, 3, Some(HASH), Value::Object(last_sent));

    let sortie = inspect_nominal(&d.0, &[]);
    assert!(sortie.status.success());
    assert!(sortie.stdout.is_empty());
    assert!(!sortie.stderr.is_empty(), "un message explique pourquoi");
}

/// État illisible : erreur claire, fichier intact.
#[test]
fn etat_corrompu_erreur_sans_rien_effacer() {
    let d = Temp::nouveau("corrompu");
    let chemin = d.0.join("state.json");
    let contenu = b"{ pas du json";
    fs::write(&chemin, contenu).expect("écriture");

    let sortie = inspect_nominal(&d.0, &[]);
    assert!(!sortie.status.success());
    assert!(sortie.stdout.is_empty());
    assert!(String::from_utf8_lossy(&sortie.stderr).contains("state.json"));
    assert_eq!(fs::read(&chemin).expect("relecture"), contenu);
}

/// Pas de Claude Code : stdout vide, code 0.
#[test]
fn pas_de_claude_code() {
    let claude = Temp::nouveau("vide");
    let d = Temp::nouveau("donnees");
    let sortie = inspect(&claude.0, &d.0, &[]);
    assert!(sortie.status.success());
    assert!(sortie.stdout.is_empty());
    assert!(!sortie.stderr.is_empty());
}

/// `--day` filtre sur un jour ; un jour mal formé est refusé.
#[test]
fn option_day() {
    let d = Temp::nouveau("day");
    let e = envoi(&inspect_nominal(&d.0, &["--day", "2026-11-21"]));
    assert_eq!(jours(&e), ["2026-11-21"]);

    let sortie = inspect_nominal(&d.0, &["--day", "foo"]);
    assert!(!sortie.status.success());
    assert!(sortie.stdout.is_empty());
}

/// Un jour sans activité : rien à envoyer.
#[test]
fn option_day_sans_activite() {
    let d = Temp::nouveau("day-vide");
    let sortie = inspect_nominal(&d.0, &["--day", "2026-01-01"]);
    assert!(sortie.status.success());
    assert!(sortie.stdout.is_empty());
}

#[test]
fn plusieurs_dossiers_separes_par_des_virgules() {
    let d = Temp::nouveau("virgules");
    let liste = format!(
        "{},{}",
        fixture("machine_a").display(),
        fixture("machine_b").display()
    );
    let e = envoi(&inspect(Path::new(&liste), &d.0, &[]));
    let n: usize = e["releves"]
        .as_array()
        .expect("releves")
        .iter()
        .map(|r| r["fingerprints"]["new"].as_array().expect("new").len())
        .sum();
    let seul = envoi(&inspect(&fixture("machine_a"), &d.0, &[]));
    let n_seul = seul["releves"][0]["fingerprints"]["new"]
        .as_array()
        .expect("new")
        .len();
    assert!(n > n_seul);
}

#[test]
fn option_tool() {
    let d = Temp::nouveau("tool");
    let sortie = inspect_nominal(&d.0, &["--tool", "claude_code"]);
    assert_eq!(jours(&envoi(&sortie)), ["2026-11-20", "2026-11-21"]);
    assert!(String::from_utf8_lossy(&sortie.stderr).contains("Aperçu filtré"));

    let sortie = inspect_nominal(&d.0, &["--tool", "codex"]);
    assert!(sortie.status.success());
    assert!(sortie.stdout.is_empty());
    assert!(!inspect_nominal(&d.0, &["--tool", "foo"]).status.success());
}

/// Un relevé Codex avec limites et plan respecte aussi le contrat.
#[test]
fn releve_codex_valide() {
    let (claude, d) = (Temp::nouveau("codex"), Temp::nouveau("codex-donnees"));
    let dossier = claude.0.join("sans-codex/sessions/2026/11/20");
    fs::create_dir_all(&dossier).unwrap();
    let ligne = |genre: &str, charge: Value| {
        json!({ "timestamp": "2026-11-20T10:00:00Z", "type": genre, "payload": charge }).to_string()
            + "\n"
    };
    let usage = json!({ "input_tokens": 10, "output_tokens": 5, "total_tokens": 15 });
    let texte = ligne(
        "session_meta",
        json!({ "id": "s", "cli_version": "0.80.0" }),
    ) + &ligne("turn_context", json!({ "model": "gpt-5-codex" }))
        + &ligne(
            "event_msg",
            json!({
                "type": "token_count",
                "info": { "total_token_usage": usage },
                "rate_limits": {
                    "primary": { "used_percent": 12.5, "window_minutes": 300, "resets_at": 1795000000 },
                    "plan_type": "pro"
                }
            }),
        );
    fs::write(dossier.join("rollout-s.jsonl"), texte).unwrap();
    let e = envoi(&inspect(&claude.0, &d.0, &[]));
    valider(&e);
    let r = releve(&e, "2026-11-20").unwrap();
    assert_eq!(r["tool"], "codex");
    assert_eq!(r["rate_limits"]["primary"]["used_percent"], 12.5);
    assert_eq!(r["plan"]["source"], "codex_rate_limits");
}
