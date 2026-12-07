//! `maxxer login` de bout en bout, contre un faux serveur de flux d'appareil.

mod commun;
mod serveur;

use std::fs;

use commun::{Temp, maxxer, nominal, texte};
use serde_json::{Value, json};
use serveur::Serveur;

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
        _ => Some((401, "{}".to_owned())),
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
    }

    // Déjà connectée : plus aucune requête.
    let encore = maxxer(&nominal(), &d.0, Some(&s.url), &["login"]);
    assert!(texte(&encore.stdout).contains("déjà connectée"));
    assert_eq!(s.recues().len(), recues.len());
}

#[test]
fn nouveau_login_apres_revocation_repart_de_zero() {
    let d = Temp::nouveau("relogin");
    fs::write(d.0.join("token"), "ancien").unwrap();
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
