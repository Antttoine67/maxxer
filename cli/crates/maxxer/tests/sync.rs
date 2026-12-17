//! `maxxer sync` de bout en bout, contre un faux serveur d'envoi.

mod commun;
#[allow(dead_code)]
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

fn erreur_du_contrat(statut: u16) -> String {
    let code = match statut {
        400 => "schema_invalid",
        401 => "token_revoked",
        409 => "seq_gap",
        _ => "autre",
    };
    json!({ "error": { "code": code } }).to_string()
}

/// Serveur dont le comportement se change en cours de test : `0` accepte, `1`
/// coupe la connexion, sinon répond ce statut.
fn pilotable() -> (Serveur, Arc<Mutex<u16>>) {
    let mode = Arc::new(Mutex::new(0));
    let m = Arc::clone(&mode);
    let s = Serveur::nouveau(move |r| match *m.lock().unwrap() {
        0 => accepte(&r.corps),
        1 => None,
        // Au-delà de 1000 : le même statut sans le code d'erreur du contrat.
        statut @ 1001.. => Some((statut - 1000, json!({ "error": "Bad Request" }).to_string())),
        statut => Some((statut, erreur_du_contrat(statut))),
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

fn etat(donnees: &Path) -> Value {
    serde_json::from_slice(&fs::read(donnees.join("state.json")).unwrap()).unwrap()
}

#[test]
fn un_proxy_ne_bloque_pas_la_chaine() {
    for statut in [1400, 1401, 1409] {
        let d = connectee("proxy");
        let (s, mode) = pilotable();
        *mode.lock().unwrap() = statut;
        ok(sync(&nominal(), &d.0, &s));
        assert_eq!(en_file(&d.0), ["1.json"]);
        *mode.lock().unwrap() = 0;
        ok(sync(&nominal(), &d.0, &s));
        assert!(en_file(&d.0).is_empty(), "statut {statut}");
    }
}

#[test]
fn une_erreur_definitive_se_voit_meme_en_silence() {
    for statut in [302, 403, 404, 413] {
        let d = connectee("definitive");
        let (s, mode) = pilotable();
        *mode.lock().unwrap() = statut;
        let sortie = maxxer(&nominal(), &d.0, Some(&s.url), &["sync", "--quiet"]);
        assert!(!sortie.status.success());
        assert!(texte(&sortie.stderr).contains(&statut.to_string()));
        assert_eq!(en_file(&d.0), ["1.json"]);

        // La commande suivante le rappelle, une synchro réussie l'efface.
        // Un `login` sans effet ne l'efface pas.
        let login = ok(maxxer(&nominal(), &d.0, Some(&s.url), &["login"]));
        assert!(texte(&login.stdout).contains("déjà connectée"));
        let rappel = ok(maxxer(&nominal(), &d.0, None, &["inspect"]));
        assert!(texte(&rappel.stderr).contains("problème à la dernière synchro"));
        *mode.lock().unwrap() = 0;
        ok(sync(&nominal(), &d.0, &s));
        let apres = ok(maxxer(&nominal(), &d.0, None, &["inspect"]));
        assert!(!texte(&apres.stderr).contains("problème"));
    }
}

#[test]
fn refus_de_http_hors_de_la_machine() {
    let d = connectee("http");
    let sortie = maxxer(&nominal(), &d.0, Some("http://maxxer.invalid"), &["sync"]);
    assert!(!sortie.status.success());
    assert!(texte(&sortie.stderr).contains("https://"));
    assert!(en_file(&d.0).is_empty());
}

#[test]
fn le_jeton_ne_part_pas_vers_un_autre_serveur() {
    let d = connectee("deux-serveurs");
    let ((a, _), (b, _)) = (pilotable(), pilotable());
    ok(sync(&nominal(), &d.0, &a));
    let sortie = sync(&nominal(), &d.0, &b);
    assert!(!sortie.status.success());
    assert!(texte(&sortie.stderr).contains("maxxer login"));
    assert!(b.recues().is_empty());
}

#[test]
fn etat_plus_recent_refuse_et_intact() {
    let d = connectee("version-3");
    let contenu = r#"{"state_version":3,"next_seq":"autre forme"}"#;
    fs::write(d.0.join("state.json"), contenu).unwrap();
    let (s, _) = pilotable();
    for commande in ["inspect", "sync", "login"] {
        let sortie = maxxer(&nominal(), &d.0, Some(&s.url), &[commande]);
        assert!(!sortie.status.success(), "{commande}");
        assert!(texte(&sortie.stderr).contains("mets maxxer à jour"));
        assert_eq!(fs::read_to_string(d.0.join("state.json")).unwrap(), contenu);
    }
    assert!(s.recues().is_empty());
}

#[test]
fn empreintes_tronquees_bloquent_jusqu_au_login() {
    let d = connectee("tronquees");
    let (s, _) = pilotable();
    let dossier = d.0.join("sent/claude_code");
    fs::create_dir_all(&dossier).unwrap();
    fs::write(dossier.join("2026-11-20.fp"), "abc").unwrap();
    let sortie = sync(&nominal(), &d.0, &s);
    assert!(!sortie.status.success());
    assert!(texte(&sortie.stderr).contains("maxxer login"));
    assert_eq!(etat(&d.0)["blocage"], "conflit");
}

#[test]
fn journal_abime_ne_retient_pas_la_file() {
    let d = connectee("journal");
    let (s, _) = pilotable();
    fs::write(d.0.join("sent.log"), [0xff, 0xfe, b'\n']).unwrap();
    ok(sync(&nominal(), &d.0, &s));
    assert!(en_file(&d.0).is_empty());
}

/// Les transcripts sont purgés entre le blocage et le nouveau `login` : les
/// relevés de la file partent quand même, avec toutes les empreintes du jour.
#[test]
fn login_apres_blocage_reprend_la_file() {
    for (statut, repris) in [(401, true), (409, true), (400, false)] {
        let (d, c) = (connectee("reprise"), Temp::nouveau("reprise-claude"));
        let panne = Arc::new(Mutex::new(0));
        let p = Arc::clone(&panne);
        let s = Serveur::nouveau(move |r| match (r.route.as_str(), *p.lock().unwrap()) {
            ("/api/v1/device/code", _) => Some((
                200,
                json!({ "device_code": "x", "user_code": "Y",
                    "verification_uri": "https://m.example", "interval": 1, "expires_in": 60 })
                .to_string(),
            )),
            ("/api/v1/device/token", _) => {
                Some((200, json!({ "access_token": "neuf" }).to_string()))
            }
            (_, 0) => accepte(&r.corps),
            (_, code) => Some((code, erreur_du_contrat(code))),
        });
        transcrire(&c.0, "a", "2026-11-20", 2);
        ok(sync(&c.0, &d.0, &s));
        *panne.lock().unwrap() = statut;
        transcrire(&c.0, "b", "2026-11-20", 3);
        assert!(!sync(&c.0, &d.0, &s).status.success());

        fs::remove_dir_all(c.0.join("projects")).unwrap();
        *panne.lock().unwrap() = 0;
        let login = ok(maxxer(&c.0, &d.0, Some(&s.url), &["login"]));
        assert_eq!(
            texte(&login.stderr).contains("n'ont pas pu être repris"),
            !repris
        );
        // Un binaire plus ancien refuse cet état au lieu de perdre la reprise.
        assert_eq!(etat(&d.0)["state_version"], if repris { 2 } else { 1 });
        let avant = s.recues().len();
        let montre = ok(maxxer(&c.0, &d.0, None, &["inspect"])).stdout;
        ok(sync(&c.0, &d.0, &s));
        let apres = s.recues().split_off(avant);
        if !repris {
            assert!(apres.is_empty(), "un relevé refusé ne repart pas");
            continue;
        }
        assert_eq!(apres.len(), 1, "statut {statut}");
        assert_eq!(apres[0].corps, montre);
        let e: Value = serde_json::from_slice(&apres[0].corps).unwrap();
        assert_eq!(e["seq"], 1);
        assert_eq!(e["releves"][0]["assistant_messages"], 5);
        let nouvelles = e["releves"][0]["fingerprints"]["new"].as_array();
        assert_eq!(nouvelles.unwrap().len(), 5);
        assert!(etat(&d.0).get("reprise").is_none());
        assert_eq!(etat(&d.0)["state_version"], 1);
        // Une seule fois.
        ok(sync(&c.0, &d.0, &s));
        assert_eq!(s.recues().len(), avant + 1);
    }
}

/// `sent/` purgé : un jour inchangé ne renvoie pas ses empreintes.
#[test]
fn jour_inchange_apres_purge_des_empreintes() {
    let d = connectee("purge-fp");
    let (s, _) = pilotable();
    ok(sync(&nominal(), &d.0, &s));
    fs::remove_dir_all(d.0.join("sent")).unwrap();
    ok(sync(&nominal(), &d.0, &s));
    assert_eq!(s.recues().len(), 1);
}

#[cfg(unix)]
#[test]
fn un_fichier_illisible_n_arrete_pas_le_reste() {
    use std::os::unix::fs::PermissionsExt;
    let (d, c) = (connectee("illisible"), Temp::nouveau("illisible-claude"));
    let (s, _) = pilotable();
    transcrire(&c.0, "a", "2026-11-20", 2);
    transcrire(&c.0, "b", "2026-11-21", 2);
    let b = c.0.join("projects/p/b.jsonl");
    fs::set_permissions(&b, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&b).is_ok() {
        return; // root lit tout
    }
    let sortie = ok(sync(&c.0, &d.0, &s));
    assert!(texte(&sortie.stderr).contains("1 fichier(s)"));
    assert_eq!(envois(&s)[0]["releves"].as_array().unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn dossier_de_donnees_prive_a_la_creation() {
    use std::os::unix::fs::PermissionsExt;
    let d = Temp::nouveau("prive");
    let donnees = d.0.join("donnees");
    let (s, _) = pilotable();
    // Échoue après avoir créé le dossier : le faux serveur n'a pas de login.
    let _ = maxxer(&nominal(), &donnees, Some(&s.url), &["login"]);
    let mode = fs::metadata(&donnees).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

/// Une lecture ratée n'arrête pas l'envoi, mais reste signalée ensuite.
#[test]
fn un_outil_illisible_est_rappele() {
    let d = connectee("cursor-abime");
    let (s, _) = pilotable();
    fs::write(d.0.join("cursor.json"), "{").unwrap();
    ok(sync(&nominal(), &d.0, &s));
    assert_eq!(s.recues().len(), 1);
    let rappel = ok(maxxer(&nominal(), &d.0, None, &["inspect"]));
    assert!(texte(&rappel.stderr).contains("problème à la dernière synchro"));
}
