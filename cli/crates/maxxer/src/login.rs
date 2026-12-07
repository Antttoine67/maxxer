//! `maxxer login` : flux d'appareil au format RFC 8628.

use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use releve::Client;
use serde_json::{Value, json};

use crate::etat::{self, Blocage, ErreurEtat, Etat};
use crate::file;
use crate::jeton::{Magasin, Rangement};
use crate::reseau::{self, Serveur};

/// ID machine du système. Il ne quitte jamais ce module en clair.
fn id_machine() -> Option<String> {
    let id = match std::env::consts::OS {
        "linux" => std::fs::read_to_string("/etc/machine-id")
            .or_else(|_| std::fs::read_to_string("/var/lib/dbus/machine-id"))
            .ok()?,
        "windows" => valeur_apres(
            &sortie(
                "reg",
                &[
                    "query",
                    r"HKLM\SOFTWARE\Microsoft\Cryptography",
                    "/v",
                    "MachineGuid",
                    "/reg:64",
                ],
            )?,
            "REG_SZ",
        )?,
        "macos" => valeur_apres(
            &sortie("ioreg", &["-rd1", "-c", "IOPlatformExpertDevice"])?,
            "\"IOPlatformUUID\" =",
        )?,
        _ => return None,
    };
    let id = id.trim().to_owned();
    (!id.is_empty()).then_some(id)
}

fn sortie(programme: &str, args: &[&str]) -> Option<String> {
    let s = Command::new(programme).args(args).output().ok()?;
    s.status
        .success()
        .then(|| String::from_utf8_lossy(&s.stdout).into_owned())
}

/// Reste de la ligne qui suit `repere`, sans guillemets.
fn valeur_apres(texte: &str, repere: &str) -> Option<String> {
    texte
        .lines()
        .find_map(|l| l.split_once(repere))
        .map(|(_, v)| v.trim().trim_matches('"').to_owned())
}

fn empreinte_machine() -> Result<String, String> {
    let id = id_machine().ok_or("identifiant de la machine introuvable")?;
    Ok(file::sha256(format!("maxxer:v1:machine:{id}").as_bytes()).to_string())
}

/// Texte venu du serveur, sans caractère de contrôle pour le terminal.
fn affichable(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    (!s.is_empty() && s.len() <= 200 && s.chars().all(|c| !c.is_control())).then(|| s.to_owned())
}

fn code_erreur(corps: &Value) -> Option<&str> {
    let e = &corps["error"];
    e.as_str().or_else(|| e["code"].as_str())
}

pub fn connecter(
    dossier: &Path,
    serveur: &Serveur,
    magasin: &dyn Magasin,
    client: &Client,
) -> Result<(), String> {
    let ecriture = |e| format!("écriture de l'état local impossible : {e}");
    let _verrou = etat::verrouiller(dossier)
        .map_err(ecriture)?
        .ok_or("une synchro est en cours ; relance dans un instant")?;
    let mut etat = match etat::lire_etat(dossier) {
        Ok(etat) => etat,
        // Un état corrompu se répare par une nouvelle machine (AD-20).
        Err(ErreurEtat::Illisible(_)) => Etat {
            blocage: Some(Blocage::Conflit),
            ..Etat::default()
        },
        Err(e) => return Err(e.to_string()),
    };
    if etat.blocage.is_none() && magasin.lire()?.is_some() {
        println!("Cette machine est déjà connectée.");
        return Ok(());
    }
    let installation_id = match &etat.installation_id {
        Some(id) => id.clone(),
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            etat.installation_id = Some(id.clone());
            etat::enregistrer(dossier, &etat).map_err(ecriture)?;
            id
        }
    };

    let demande = json!({
        "installation_id": installation_id,
        "os_fingerprint": empreinte_machine()?,
        "client": client,
    });
    let reponse = serveur.post("/api/v1/device/code", None, demande.to_string().as_bytes())?;
    if reponse.statut != 200 {
        return Err(format!("le serveur a répondu {}", reponse.statut));
    }
    let code = reseau::json(&reponse.corps);
    let illisible = "réponse inattendue du serveur";
    let device_code = code["device_code"].as_str().ok_or(illisible)?;
    let user_code = affichable(&code["user_code"]).ok_or(illisible)?;
    let page = affichable(&code["verification_uri"]).ok_or(illisible)?;
    let mut intervalle = code["interval"].as_u64().unwrap_or(5).clamp(1, 60);
    let duree = code["expires_in"].as_u64().ok_or(illisible)?.min(3600);
    println!("Ouvre {page} et saisis le code {user_code}");

    let echeance = Instant::now() + Duration::from_secs(duree);
    let question = json!({ "device_code": device_code }).to_string();
    let jeton = loop {
        thread::sleep(Duration::from_secs(intervalle));
        if Instant::now() >= echeance {
            return Err("code expiré ; relance maxxer login".to_owned());
        }
        // Une coupure passagère ne fait pas perdre le code.
        let Ok(reponse) = serveur.post("/api/v1/device/token", None, question.as_bytes()) else {
            continue;
        };
        let corps = reseau::json(&reponse.corps);
        if reponse.statut == 200 {
            break corps["access_token"]
                .as_str()
                .filter(|j| !j.is_empty() && j.bytes().all(|b| b.is_ascii_graphic()))
                .ok_or(illisible)?
                .to_owned();
        }
        if reponse.statut == 429 || reponse.statut >= 500 {
            continue;
        }
        match code_erreur(&corps) {
            Some("authorization_pending") => {}
            Some("slow_down") => intervalle += 5,
            Some("expired_token") => return Err("code expiré ; relance maxxer login".to_owned()),
            Some("access_denied") => return Err("connexion refusée".to_owned()),
            _ => return Err(format!("le serveur a répondu {}", reponse.statut)),
        }
    };

    let rangement = magasin.ranger(&jeton)?;
    file::repartir_de_zero(dossier, &mut etat).map_err(ecriture)?;
    if rangement == Rangement::Fichier {
        eprintln!(
            "Attention : pas de trousseau sur ce système. Le jeton est dans le fichier « token » du dossier de maxxer, lisible par ton seul compte."
        );
    }
    println!("Machine connectée. Lance maxxer sync pour envoyer tes relevés.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;

    use super::*;

    use crate::faux_serveur as faux;

    /// Trousseau en mémoire.
    #[derive(Default)]
    struct Memoire(RefCell<Option<String>>);

    impl Magasin for Memoire {
        fn lire(&self) -> Result<Option<String>, String> {
            Ok(self.0.borrow().clone())
        }
        fn ranger(&self, jeton: &str) -> Result<Rangement, String> {
            *self.0.borrow_mut() = Some(jeton.to_owned());
            Ok(Rangement::Trousseau)
        }
    }

    #[test]
    fn critere_2_jeton_dans_le_trousseau_et_dans_aucun_fichier() {
        let dossier = std::env::temp_dir().join(format!("maxxer-trousseau-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dossier);
        let faux = faux::Serveur::nouveau(|r| {
            let corps = if r.route.ends_with("code") {
                json!({ "device_code": "x", "user_code": "Y", "verification_uri": "https://m.example",
                        "interval": 1, "expires_in": 60 })
            } else {
                json!({ "access_token": "jeton-secret" })
            };
            Some((200, corps.to_string()))
        });
        // SAFETY : seul test de ce binaire qui touche à cette variable.
        unsafe { std::env::set_var("MAXXER_API_URL", &faux.url) };
        let serveur = Serveur::configure().unwrap().unwrap();
        let magasin = Memoire::default();
        connecter(
            &dossier,
            &serveur,
            &magasin,
            &crate::envoi::client().unwrap(),
        )
        .unwrap();

        assert_eq!(magasin.0.borrow().as_deref(), Some("jeton-secret"));
        for entree in fs::read_dir(&dossier).unwrap() {
            let octets = fs::read(entree.unwrap().path()).unwrap();
            assert!(!String::from_utf8_lossy(&octets).contains("jeton-secret"));
        }
        fs::remove_dir_all(&dossier).unwrap();
    }
}
