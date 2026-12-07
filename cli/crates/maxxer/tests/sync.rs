//! `maxxer sync` de bout en bout, contre un faux serveur d'envoi.

mod commun;
mod serveur;

use std::collections::BTreeSet;
use std::fmt::Write;
use std::fs;
use std::path::Path;
use std::process::Output;
use std::sync::{Arc, Mutex};

use commun::{Temp, maxxer, nominal, texte};
use serde_json::{Value, json};
use serveur::{Reponse, Serveur};
use sha2::{Digest, Sha256};

const JETON: &str = "jeton-de-test";

fn accepte(corps: &[u8]) -> Reponse {
    let envoi: Value = serde_json::from_slice(corps).expect("envoi JSON");
    Some((200, json!({ "accepted_seq": envoi["seq"] }).to_string()))
}

/// Serveur dont le comportement se change en cours de test : `0` accepte, `1`
/// coupe la connexion, sinon répond ce statut.
fn pilotable() -> (Serveur, Arc<Mutex<u16>>) {
    let mode = Arc::new(Mutex::new(0));
    let m = Arc::clone(&mode);
    let s = Serveur::nouveau(move |r| match *m.lock().unwrap() {
        0 => accepte(&r.corps),
        1 => None,
        statut => Some((statut, "{}".to_owned())),
    });
    (s, mode)
}

fn connectee(nom: &str) -> Temp {
    let d = Temp::nouveau(nom);
    fs::write(d.0.join("token"), JETON).unwrap();
    d
}

fn sync(claude: &Path, donnees: &Path, s: &Serveur) -> Output {
    maxxer(claude, donnees, Some(&s.url), &["sync"])
}

fn ok(sortie: Output) -> Output {
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    sortie
}

/// Ajoute au transcript `nom` `n` réponses d'assistant datées du jour `jour`.
fn transcrire(claude: &Path, nom: &str, jour: &str, n: usize) {
    let mut lignes = String::new();
    for i in 0..n {
        writeln!(
            lignes,
            r#"{{"type":"assistant","uuid":"{nom}-{i}","sessionId":"s","version":"2.1.335","timestamp":"{jour}T08:00:00.000Z","requestId":"req_{nom}_{i}","message":{{"id":"msg_{nom}_{i}","model":"claude-opus-4-5","usage":{{"input_tokens":1,"output_tokens":2}}}}}}"#
        )
        .unwrap();
    }
    let dossier = claude.join("projects/p");
    fs::create_dir_all(&dossier).unwrap();
    fs::write(dossier.join(format!("{nom}.jsonl")), lignes).unwrap();
}

fn en_file(donnees: &Path) -> Vec<String> {
    let mut noms: Vec<String> = fs::read_dir(donnees.join("outbox"))
        .map(|d| {
            d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    noms.sort();
    noms
}

fn envois(s: &Serveur) -> Vec<Value> {
    s.recues()
        .iter()
        .map(|r| serde_json::from_slice(&r.corps).unwrap())
        .collect()
}

fn hex(octets: &[u8]) -> String {
    Sha256::digest(octets)
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect()
}

#[test]
fn critere_1_sans_jeton_rien_en_file_aucune_requete() {
    let d = Temp::nouveau("sans-jeton");
    let (s, _) = pilotable();
    let attendu = ok(maxxer(&nominal(), &d.0, None, &["inspect"])).stdout;
    let sortie = ok(sync(&nominal(), &d.0, &s));
    assert_eq!(sortie.stdout, attendu);
    assert!(texte(&sortie.stderr).contains("maxxer login"));
    assert!(s.recues().is_empty());
    assert_eq!(fs::read_dir(&d.0).unwrap().count(), 0);
}

#[test]
fn critere_3_corps_identique_a_inspect() {
    let d = connectee("identique");
    let (s, _) = pilotable();
    let attendu = ok(maxxer(&nominal(), &d.0, None, &["inspect"])).stdout;
    let dry = ok(maxxer(
        &nominal(),
        &d.0,
        Some(&s.url),
        &["sync", "--dry-run"],
    ))
    .stdout;
    assert_eq!(dry, attendu);
    assert!(s.recues().is_empty());

    let sortie = ok(sync(&nominal(), &d.0, &s));
    let recues = s.recues();
    assert_eq!(recues.len(), 1);
    assert_eq!(recues[0].route, "/api/v1/reports");
    assert_eq!(recues[0].corps, attendu);
    assert_eq!(
        recues[0].autorisation.as_deref(),
        Some("Bearer jeton-de-test")
    );
    assert!(!texte(&sortie.stderr).contains(JETON));
    assert!(en_file(&d.0).is_empty());
    assert!(
        fs::read_to_string(d.0.join("sent.log"))
            .unwrap()
            .starts_with(&format!("1 {} ", hex(&attendu)))
    );

    // Rien de nouveau : aucune requête de plus.
    ok(sync(&nominal(), &d.0, &s));
    assert_eq!(s.recues().len(), 1);
}

#[test]
fn critere_4_envois_chaines() {
    let (d, c) = (connectee("chaine"), Temp::nouveau("chaine-claude"));
    let (s, _) = pilotable();
    transcrire(&c.0, "a", "2026-11-20", 2);
    ok(sync(&c.0, &d.0, &s));
    transcrire(&c.0, "b", "2026-11-20", 3);
    ok(sync(&c.0, &d.0, &s));

    let (recus, e) = (s.recues(), envois(&s));
    assert_eq!(
        e[1]["seq"].as_u64().unwrap(),
        e[0]["seq"].as_u64().unwrap() + 1
    );
    assert_eq!(e[1]["prev_hash"], hex(&recus[0].corps));
    // Cumul du jour, empreintes en delta.
    assert_eq!(e[1]["releves"][0]["assistant_messages"], 5);
    let nouvelles = e[1]["releves"][0]["fingerprints"]["new"].as_array();
    assert_eq!(nouvelles.unwrap().len(), 3);
}

#[test]
fn critere_5_reprise_apres_coupure_sans_doublon() {
    for panne in [1, 500, 429] {
        let (d, c) = (connectee("coupure"), Temp::nouveau("coupure-claude"));
        let (s, mode) = pilotable();
        *mode.lock().unwrap() = panne;
        transcrire(&c.0, "a", "2026-11-20", 2);
        ok(sync(&c.0, &d.0, &s));
        transcrire(&c.0, "b", "2026-11-21", 2);
        ok(sync(&c.0, &d.0, &s));
        assert_eq!(en_file(&d.0), ["1.json", "2.json"], "panne {panne}");
        // Seul le premier de la file a été tenté, deux fois.
        assert!(envois(&s).iter().all(|e| e["seq"] == 1));

        let avant = s.recues().len();
        *mode.lock().unwrap() = 0;
        ok(sync(&c.0, &d.0, &s));
        let apres: Vec<Value> = envois(&s).split_off(avant);
        let seqs: Vec<u64> = apres.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
        assert_eq!(seqs, [1, 2]);
        assert!(en_file(&d.0).is_empty());
    }
}

#[test]
fn critere_6_arret_sur_conflit() {
    for statut in [409, 400] {
        let (d, c) = (connectee("conflit"), Temp::nouveau("conflit-claude"));
        let (s, mode) = pilotable();
        *mode.lock().unwrap() = statut;
        transcrire(&c.0, "a", "2026-11-20", 2);
        let sortie = sync(&c.0, &d.0, &s);
        assert!(!sortie.status.success());
        assert!(texte(&sortie.stderr).contains("maxxer login"));

        *mode.lock().unwrap() = 0;
        transcrire(&c.0, "b", "2026-11-21", 2);
        assert!(!sync(&c.0, &d.0, &s).status.success());
        assert_eq!(s.recues().len(), 1, "statut {statut}");
        assert_eq!(en_file(&d.0), ["1.json"]);
    }
}

#[test]
fn critere_7_jeton_revoque_garde_la_file() {
    let d = connectee("revoque");
    let (s, mode) = pilotable();
    *mode.lock().unwrap() = 401;
    let sortie = sync(&nominal(), &d.0, &s);
    assert!(!sortie.status.success());
    assert!(texte(&sortie.stderr).contains("maxxer login"));
    assert_eq!(en_file(&d.0), ["1.json"]);
}

#[test]
fn critere_8_historique_de_30_jours_decoupe() {
    let (d, c) = (connectee("historique"), Temp::nouveau("historique-claude"));
    let (s, _) = pilotable();
    for jour in 1..=30 {
        let n = if jour == 15 { 30_000 } else { 900 };
        transcrire(&c.0, &format!("j{jour}"), &format!("2026-11-{jour:02}"), n);
    }
    ok(sync(&c.0, &d.0, &s));

    let mut empreintes = BTreeSet::new();
    let mut total = 0;
    let mut parts_du_15 = 0;
    for (r, e) in s.recues().iter().zip(envois(&s)) {
        assert!(r.corps.len() <= 1 << 20, "{} octets", r.corps.len());
        let releves = e["releves"].as_array().unwrap();
        assert!(releves.len() <= 64);
        for releve in releves {
            if releve["day"] == "2026-11-15" {
                parts_du_15 += 1;
                assert_eq!(releve["assistant_messages"], 30_000);
            }
            for f in releve["fingerprints"]["new"].as_array().unwrap() {
                total += 1;
                empreintes.insert(f.as_str().unwrap().to_owned());
            }
        }
    }
    assert!(parts_du_15 >= 2);
    assert_eq!(total, 29 * 900 + 30_000);
    assert_eq!(empreintes.len(), total);
    assert!(en_file(&d.0).is_empty());
}

#[test]
fn critere_8_au_plus_64_releves_par_envoi() {
    let (d, c) = (connectee("64"), Temp::nouveau("64-claude"));
    let (s, _) = pilotable();
    for i in 0..70 {
        let jour = format!("2026-{:02}-{:02}", 1 + i / 28, 1 + i % 28);
        transcrire(&c.0, &format!("j{i}"), &jour, 1);
    }
    ok(sync(&c.0, &d.0, &s));
    let tailles: Vec<usize> = envois(&s)
        .iter()
        .map(|e| e["releves"].as_array().unwrap().len())
        .collect();
    assert_eq!(tailles, [64, 6]);
}

#[test]
fn arret_brutal_pendant_le_gel_sans_trou_dans_la_chaine() {
    let (d, c) = (connectee("brutal"), Temp::nouveau("brutal-claude"));
    let (s, mode) = pilotable();
    transcrire(&c.0, "a", "2026-11-20", 2);
    ok(sync(&c.0, &d.0, &s));

    // Tué avant la validation : fichier temporaire et envoi non couverts par l'état.
    fs::write(d.0.join("outbox/2.tmp"), "{\"sch").unwrap();
    fs::write(d.0.join("outbox/2.json"), "{\"sch").unwrap();
    transcrire(&c.0, "b", "2026-11-21", 2);
    *mode.lock().unwrap() = 1;
    ok(sync(&c.0, &d.0, &s));

    // Tué après la validation, avant l'écriture de `sent/`.
    fs::remove_dir_all(d.0.join("sent")).unwrap();
    transcrire(&c.0, "c", "2026-11-21", 1);
    *mode.lock().unwrap() = 0;
    ok(sync(&c.0, &d.0, &s));

    let recus = s.recues();
    let n = recus.len();
    let e = envois(&s);
    assert_eq!(e[n - 2]["seq"], 2);
    assert_eq!(e[n - 2]["prev_hash"], hex(&recus[0].corps));
    assert_eq!(e[n - 1]["seq"], 3);
    assert_eq!(e[n - 1]["prev_hash"], hex(&recus[n - 2].corps));
    let nouvelles = e[n - 1]["releves"][0]["fingerprints"]["new"].as_array();
    assert_eq!(nouvelles.unwrap().len(), 1);
}

#[test]
fn deux_sync_en_meme_temps() {
    let d = connectee("verrou");
    let (s, _) = pilotable();
    let verrou = fs::File::create(d.0.join("sync.lock")).unwrap();
    verrou.lock().unwrap();
    let sortie = ok(sync(&nominal(), &d.0, &s));
    assert!(texte(&sortie.stderr).contains("en cours"));
    assert!(s.recues().is_empty());
}

#[test]
fn un_200_sans_accepted_seq_ne_vide_pas_la_file() {
    let d = connectee("portail");
    let s = Serveur::nouveau(|_| Some((200, "<html>".to_owned())));
    ok(sync(&nominal(), &d.0, &s));
    assert_eq!(en_file(&d.0), ["1.json"]);
}

#[test]
fn sans_serveur_configure_rien_ne_part() {
    let d = connectee("sans-serveur");
    let sortie = ok(maxxer(&nominal(), &d.0, None, &["sync"]));
    assert!(texte(&sortie.stderr).contains("serveur non configuré"));
    assert!(en_file(&d.0).is_empty());
    let silence = ok(maxxer(&nominal(), &d.0, None, &["sync", "--quiet"]));
    assert!(silence.stdout.is_empty() && silence.stderr.is_empty());
}

#[test]
fn inspect_montre_l_envoi_en_file() {
    let d = connectee("en-file");
    let (s, mode) = pilotable();
    *mode.lock().unwrap() = 1;
    ok(sync(&nominal(), &d.0, &s));
    let montre = ok(maxxer(&nominal(), &d.0, None, &["inspect"])).stdout;
    assert_eq!(montre, s.recues()[0].corps);
}

#[test]
fn fichier_de_file_abime_bloque_jusqu_au_login() {
    let d = connectee("abime");
    let (s, mode) = pilotable();
    *mode.lock().unwrap() = 1;
    ok(sync(&nominal(), &d.0, &s));
    fs::write(d.0.join("outbox/1.json"), "{").unwrap();
    let sortie = sync(&nominal(), &d.0, &s);
    assert!(!sortie.status.success());
    assert!(texte(&sortie.stderr).contains("maxxer login"));
}
