//! Seul module qui parle au réseau.

use std::time::Duration;

use serde_json::Value;

pub struct Serveur {
    base: String,
    agent: ureq::Agent,
}

pub struct Reponse {
    pub statut: u16,
    pub corps: Vec<u8>,
}

/// `https` obligatoire, sauf vers la machine elle-même : le jeton ne circule
/// jamais en clair.
fn adresse_sure(base: &str) -> bool {
    if base.starts_with("https://") {
        return true;
    }
    boucle_locale(base)
}

/// `http` vers la machine elle-même, sans `utilisateur@` qui cacherait un autre hôte.
fn boucle_locale(base: &str) -> bool {
    ["http://127.0.0.1", "http://localhost", "http://[::1]"]
        .iter()
        .any(|p| {
            base.strip_prefix(p).is_some_and(|r| {
                let port = r.split('/').next().unwrap_or("");
                port.is_empty()
                    || port
                        .strip_prefix(':')
                        .is_some_and(|n| n.parse::<u16>().is_ok())
            })
        })
}

impl Serveur {
    /// Serveur désigné par `MAXXER_API_URL` ; `None` s'il n'y en a pas.
    pub fn configure() -> Result<Option<Serveur>, String> {
        let Ok(base) = std::env::var("MAXXER_API_URL") else {
            return Ok(None);
        };
        let base = base.trim_end_matches('/').to_owned();
        if base.is_empty() {
            return Ok(None);
        }
        if !adresse_sure(&base) {
            return Err("MAXXER_API_URL doit commencer par https://".to_owned());
        }
        let mut config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(30)))
            // Un envoi de 1 Mio doit passer sur une ligne lente.
            .timeout_global(Some(Duration::from_secs(300)));
        // En clair, rien ne doit passer par un proxy.
        if boucle_locale(&base) {
            config = config.proxy(None);
        }
        let agent = config.build().into();
        Ok(Some(Serveur { base, agent }))
    }

    pub fn adresse(&self) -> &str {
        &self.base
    }

    /// POST JSON. L'erreur ne cite ni l'adresse ni le jeton.
    pub fn post(&self, route: &str, jeton: Option<&str>, corps: &[u8]) -> Result<Reponse, String> {
        let injoignable = |_| "serveur injoignable".to_owned();
        let mut requete = self
            .agent
            .post(format!("{}{route}", self.base))
            .header("Content-Type", "application/json");
        if let Some(j) = jeton {
            requete = requete.header("Authorization", format!("Bearer {j}"));
        }
        let mut reponse = requete.send(corps).map_err(injoignable)?;
        let statut = reponse.status().as_u16();
        let corps = reponse.body_mut().read_to_vec().map_err(injoignable)?;
        Ok(Reponse { statut, corps })
    }
}

/// cursor.com, pour l'option Cursor seulement. `MAXXER_CURSOR_URL` ne peut
/// désigner que la machine elle-même (tests) : le jeton ne part pas ailleurs.
pub struct Cursor {
    base: String,
    agent: ureq::Agent,
}

impl Cursor {
    pub fn configure() -> Result<Cursor, String> {
        let mut config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            // Une redirection ne doit pas emporter le jeton ailleurs.
            .max_redirects(0)
            .user_agent(concat!("maxxer/", env!("CARGO_PKG_VERSION")))
            .timeout_global(Some(Duration::from_secs(30)));
        let base = match std::env::var("MAXXER_CURSOR_URL") {
            Ok(u) if !u.is_empty() => {
                if !boucle_locale(&u) {
                    return Err("MAXXER_CURSOR_URL ne peut désigner que cette machine".into());
                }
                config = config.proxy(None);
                u.trim_end_matches('/').to_owned()
            }
            _ => "https://cursor.com".to_owned(),
        };
        let agent = config.build().into();
        Ok(Cursor { base, agent })
    }

    /// Une page d'événements d'usage. L'erreur ne cite pas le jeton.
    pub fn usage(&self, session: &str, corps: &[u8]) -> Result<Reponse, String> {
        let injoignable = |_| "cursor.com injoignable".to_owned();
        let mut reponse = self
            .agent
            .post(format!(
                "{}/api/dashboard/get-filtered-usage-events",
                self.base
            ))
            .header("Content-Type", "application/json")
            // Exigé par le contrôle d'origine de cette route.
            .header("Origin", "https://cursor.com")
            .header("Cookie", format!("WorkosCursorSessionToken={session}"))
            .send(corps)
            .map_err(injoignable)?;
        let statut = reponse.status().as_u16();
        let corps = reponse.body_mut().read_to_vec().map_err(injoignable)?;
        Ok(Reponse { statut, corps })
    }
}

/// Code d'erreur du contrat : `{"error": "…"}` ou `{"error": {"code": "…"}}`.
pub fn code_erreur(corps: &Value) -> Option<&str> {
    let e = &corps["error"];
    e.as_str().or_else(|| e["code"].as_str())
}

/// Corps JSON d'une réponse ; `null` s'il est illisible.
pub fn json(corps: &[u8]) -> Value {
    serde_json::from_slice(corps).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::adresse_sure;

    #[test]
    fn pas_de_jeton_en_clair_sur_le_reseau() {
        assert!(adresse_sure("https://maxxer.example"));
        assert!(adresse_sure("http://127.0.0.1:8080"));
        assert!(!adresse_sure("http://maxxer.example"));
        assert!(!adresse_sure("http://localhost.example"));
        assert!(!adresse_sure("http://127.0.0.1@maxxer.example"));
        assert!(!adresse_sure("http://127.0.0.1:80@maxxer.example"));
        assert!(!adresse_sure("http://localhost:x@maxxer.example"));
    }
}
