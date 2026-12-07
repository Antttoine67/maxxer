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
    ["http://127.0.0.1", "http://localhost", "http://[::1]"]
        .iter()
        .any(|p| {
            base.strip_prefix(p)
                .is_some_and(|r| r.is_empty() || r.starts_with(':') || r.starts_with('/'))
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
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .into();
        Ok(Some(Serveur { base, agent }))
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
    }
}
