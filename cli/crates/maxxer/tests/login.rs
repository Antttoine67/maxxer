//! `maxxer login` de bout en bout, contre un faux serveur de flux d'appareil.

mod commun;
#[allow(dead_code)]
mod serveur;

use std::fs;

use commun::{Temp, maxxer, nominal, texte};
use serde_json::{Value, json};
use serveur::Serveur;
use sha2::{Digest, Sha256};

/// Délivre le jeton à la deuxième question.
fn flux() -> Serveur {
    let mut questions = 0;
    Serveur::nouveau(move |r| match r.route.as_str() {
        "/api/v1/device/code" => Some((
            200,
            json!({
                "device_code": "appareil-1",
                "user_code": "ABCD-EFGH",
                "verification_uri": "https://maxxer.example/device",
                "interval": 1,
                "expires_in": 60,
            })
            .to_string(),
        )),
        "/api/v1/device/token" => {
            questions += 1;
            Some(if questions == 1 {
                (400, json!({ "error": "authorization_pending" }).to_string())
            } else {
                (200, json!({ "access_token": "jeton-neuf" }).to_string())
            })
        }
        _ => Some((
            401,
            json!({ "error": { "code": "token_revoked" } }).to_string(),
        )),
    })
}

#[test]
fn critere_2_login_par_flux_d_appareil() {
    let d = Temp::nouveau("login");
    let s = flux();
    let sortie = maxxer(&nominal(), &d.0, Some(&s.url), &["login"]);
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    let affiche = texte(&sortie.stdout) + &texte(&sortie.stderr);
    assert!(affiche.contains("ABCD-EFGH"));
    assert!(!affiche.contains("jeton-neuf"));
    assert!(texte(&sortie.stderr).contains("pas de trousseau"));
    assert_eq!(fs::read_to_string(d.0.join("token")).unwrap(), "jeton-neuf");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(d.0.join("token"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let recues = s.recues();
    assert!(recues.iter().all(|r| r.autorisation.is_none()));
    let demande: Value = serde_json::from_slice(&recues[0].corps).unwrap();
    let etat: Value = serde_json::from_slice(&fs::read(d.0.join("state.json")).unwrap()).unwrap();
    assert_eq!(demande["installation_id"], etat["installation_id"]);
    assert_eq!(demande["os_fingerprint"].as_str().unwrap().len(), 64);
    if let Ok(id) = fs::read_to_string("/etc/machine-id") {
        assert!(!texte(&recues[0].corps).contains(id.trim()));
        if !matches!(id.trim(), "" | "uninitialized") {
            let attendu: String =
                Sha256::digest(format!("maxxer:v1:machine:{}", id.trim()).as_bytes())
                    .iter()
                    .map(|o| format!("{o:02x}"))
                    .collect();
            assert_eq!(demande["os_fingerprint"], attendu);
        }
    }
    for r in &recues[1..] {
        assert_eq!(
            serde_json::from_slice::<Value>(&r.corps).unwrap(),
            json!({ "device_code": "appareil-1" })
        );
    }

    // Déjà connectée : plus aucune requête.
    let encore = maxxer(&nominal(), &d.0, Some(&s.url), &["login"]);
    assert!(texte(&encore.stdout).contains("déjà connectée"));
    assert!(texte(&encore.stderr).contains("pas de trousseau"));
    assert_eq!(s.recues().len(), recues.len());
}

#[test]
fn nouveau_login_apres_revocation_repart_de_zero() {
    let d = Temp::nouveau("relogin");
    fs::write(d.0.join("token"), "ancien").unwrap();
    fs::write(
        d.0.join("state.json"),
        r#"{"state_version":1,"installation_id":"installation-connue"}"#,
    )
    .unwrap();
    let s = flux();
    assert!(
        !maxxer(&nominal(), &d.0, Some(&s.url), &["sync"])
            .status
            .success()
    );
    assert!(d.0.join("outbox/1.json").exists());

    let sortie = maxxer(&nominal(), &d.0, Some(&s.url), &["login"]);
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert!(!d.0.join("outbox/1.json").exists());
    assert!(!d.0.join("sent").exists());
    let etat: Value = serde_json::from_slice(&fs::read(d.0.join("state.json")).unwrap()).unwrap();
    assert_eq!(etat["next_seq"], 1);
    assert_eq!(etat["blocage"], Value::Null);
    assert_eq!(etat["installation_id"], "installation-connue");
    let demande = s
        .recues()
        .into_iter()
        .find(|r| r.route.ends_with("device/code"))
        .unwrap();
    let demande: Value = serde_json::from_slice(&demande.corps).unwrap();
    assert_eq!(demande["installation_id"], "installation-connue");
}

#[test]
fn login_refuse_ne_range_rien() {
    let d = Temp::nouveau("refus");
    let s = Serveur::nouveau(|r| {
        Some(if r.route.ends_with("code") {
            (
                200,
                json!({ "device_code": "x", "user_code": "Y", "verification_uri": "https://m.example",
                        "interval": 1, "expires_in": 60 })
                .to_string(),
            )
        } else {
            (400, json!({ "error": "access_denied" }).to_string())
        })
    });
    assert!(
        !maxxer(&nominal(), &d.0, Some(&s.url), &["login"])
            .status
            .success()
    );
    assert!(!d.0.join("token").exists());
}

#[test]
fn login_sans_serveur_configure() {
    let d = Temp::nouveau("login-sans-serveur");
    let sortie = maxxer(&nominal(), &d.0, None, &["login"]);
    assert!(!sortie.status.success());
    assert!(texte(&sortie.stderr).contains("serveur non configuré"));
}

#[test]
fn login_repare_un_etat_corrompu() {
    let d = Temp::nouveau("corrompu");
    fs::write(d.0.join("token"), "ancien").unwrap();
    fs::write(d.0.join("state.json"), "{").unwrap();
    let s = flux();
    let sortie = maxxer(&nominal(), &d.0, Some(&s.url), &["login"]);
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert_eq!(fs::read_to_string(d.0.join("token")).unwrap(), "jeton-neuf");
}

#[test]
fn une_erreur_passagere_ne_perd_pas_le_code() {
    let d = Temp::nouveau("passagere");
    let mut questions = 0;
    let s = Serveur::nouveau(move |r| {
        if r.route.ends_with("code") {
            let code = json!({ "device_code": "x", "user_code": "Y",
                "verification_uri": "https://m.example", "interval": 1, "expires_in": 60 });
            return Some((200, code.to_string()));
        }
        questions += 1;
        Some(if questions == 1 {
            (503, "{}".to_owned())
        } else {
            (200, json!({ "access_token": "jeton-neuf" }).to_string())
        })
    });
    assert!(
        maxxer(&nominal(), &d.0, Some(&s.url), &["login"])
            .status
            .success()
    );
}

/// Sans service de secrets : le témoin fait échouer avant toute demande, sinon
/// le jeton va dans le fichier.
#[cfg(target_os = "linux")]
#[test]
fn trousseau_hors_de_portee() {
    let lancer = |donnees: &std::path::Path, url: &str, args: &[&str]| {
        let mut c = commun::binaire();
        c.args(args)
            .env_remove("MAXXER_TOKEN_STORE")
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/inexistant")
            .env("XDG_RUNTIME_DIR", "/inexistant")
            .env("CLAUDE_CONFIG_DIR", nominal())
            .env("CODEX_HOME", "/inexistant")
            .env("GEMINI_CLI_HOME", "/inexistant")
            .env("MAXXER_CURSOR_DIR", "/inexistant")
            .env("MAXXER_DATA_DIR", donnees)
            .env("MAXXER_API_URL", url);
        c.output().unwrap()
    };
    let d = Temp::nouveau("temoin");
    fs::write(d.0.join("trousseau"), "").unwrap();
    let s = flux();
    for commande in ["sync", "login"] {
        let sortie = lancer(&d.0, &s.url, &[commande]);
        assert!(!sortie.status.success(), "{commande}");
        let erreur = texte(&sortie.stderr);
        assert!(
            erreur.contains("trousseau du système inaccessible"),
            "{erreur}"
        );
        assert!(erreur.contains("supprime le fichier"), "{erreur}");
    }
    assert!(s.recues().is_empty());
    assert!(!d.0.join("token").exists());

    let d = Temp::nouveau("sans-temoin");
    let sortie = lancer(&d.0, &s.url, &["login"]);
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert_eq!(fs::read_to_string(d.0.join("token")).unwrap(), "jeton-neuf");
}

#[test]
fn login_vers_un_autre_serveur_delivre_un_nouveau_jeton() {
    let d = Temp::nouveau("autre-serveur");
    fs::write(d.0.join("token"), "ancien").unwrap();
    fs::write(
        d.0.join("state.json"),
        r#"{"state_version":1,"serveur":"https://ailleurs.example"}"#,
    )
    .unwrap();
    let s = flux();
    let sortie = maxxer(&nominal(), &d.0, Some(&s.url), &["login"]);
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    assert_eq!(fs::read_to_string(d.0.join("token")).unwrap(), "jeton-neuf");
    let etat: Value = serde_json::from_slice(&fs::read(d.0.join("state.json")).unwrap()).unwrap();
    assert_eq!(etat["serveur"], s.url.as_str());
}

/// `inspect` conseille `login` : il doit réparer, même sans blocage noté.
#[test]
fn login_repare_des_empreintes_tronquees() {
    let d = Temp::nouveau("fp-login");
    fs::write(d.0.join("token"), "ancien").unwrap();
    let dossier = d.0.join("sent/claude_code");
    fs::create_dir_all(&dossier).unwrap();
    fs::write(dossier.join("2026-11-20.fp"), "abc").unwrap();
    let s = flux();
    let inspect = maxxer(&nominal(), &d.0, None, &["inspect"]);
    assert!(!inspect.status.success());
    assert!(texte(&inspect.stderr).contains("maxxer login"));
    let sortie = maxxer(&nominal(), &d.0, Some(&s.url), &["login"]);
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    let inspect = maxxer(&nominal(), &d.0, None, &["inspect"]);
    assert!(inspect.status.success(), "{}", texte(&inspect.stderr));
}

#[test]
fn login_met_a_jour_le_serveur_de_la_synchro_automatique() {
    let d = Temp::nouveau("planifie-url");
    fs::write(
        d.0.join("planifie.json"),
        r#"{"env":{"MAXXER_API_URL":"https://ancien.example"},"hooks":[],"tache":true}"#,
    )
    .unwrap();
    let s = flux();
    let sortie = maxxer(&nominal(), &d.0, Some(&s.url), &["login"]);
    assert!(sortie.status.success(), "{}", texte(&sortie.stderr));
    let note: Value =
        serde_json::from_slice(&fs::read(d.0.join("planifie.json")).unwrap()).unwrap();
    assert_eq!(note["env"]["MAXXER_API_URL"], s.url.as_str());
    assert_eq!(note["tache"], true);
}
