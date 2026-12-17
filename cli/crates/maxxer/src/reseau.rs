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

/// Releases GitHub de maxxer, pour `self-update`. TLS et la signature
/// protègent : le proxy du système reste permis.
pub struct Depot {
    base: String,
    agent: ureq::Agent,
    /// Binaire de test pointé sur la machine elle-même : `http` permis vers elle.
    local: bool,
}

/// Sauts de redirection suivis au plus.
const SAUTS: usize = 3;

/// Hôte d'une adresse `https://hôte[:443]/…`, en minuscules ; `None` sinon.
fn hote_https(url: &str) -> Option<String> {
    let reste = url.strip_prefix("https://")?;
    let autorite = reste.split(['/', '?', '#']).next()?;
    if autorite.contains(['@', '\\']) {
        return None;
    }
    let hote = match autorite.rsplit_once(':') {
        Some((h, "443")) => h,
        Some(_) => return None,
        None => autorite,
    };
    (!hote.is_empty()).then(|| hote.to_ascii_lowercase())
}

/// Redirection permise : `https` vers `github.com` ou un sous-domaine de
/// `githubusercontent.com`.
fn redirection_permise(url: &str) -> bool {
    hote_https(url).is_some_and(|h| h == "github.com" || h.ends_with(".githubusercontent.com"))
}

/// Origine `schéma://autorité` d'une adresse.
fn origine(url: &str) -> &str {
    let debut = url.find("://").map_or(0, |i| i + 3);
    let fin = url[debut..].find('/').map_or(url.len(), |i| debut + i);
    &url[..fin]
}

impl Depot {
    /// `base` : page du dépôt, par exemple `https://github.com/<compte>/maxxer`.
    /// `local_permis` : seulement dans un binaire de test.
    pub fn nouveau(base: &str, local_permis: bool) -> Result<Depot, String> {
        let base = base.trim_end_matches('/').to_owned();
        let local = local_permis && boucle_locale(&base);
        if !local && !base.starts_with("https://") {
            return Err("adresse des mises à jour en https:// obligatoire".to_owned());
        }
        let mut config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            // Suivies à la main, pour contrôler chaque hôte.
            .max_redirects(0)
            .https_only(!local)
            .user_agent(concat!("maxxer/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Some(Duration::from_secs(30)))
            // 64 Mio sur une ligne lente.
            .timeout_global(Some(Duration::from_secs(900)));
        if local {
            config = config.proxy(None);
        }
        let agent = config.build().into();
        Ok(Depot { base, agent, local })
    }

    /// Tag de la dernière release, lu dans la redirection de
    /// `releases/latest`, sans la suivre.
    pub fn dernier_tag(&self) -> Result<String, String> {
        let injoignable = |e: ureq::Error| format!("GitHub injoignable : {e}");
        let reponse = self
            .agent
            .get(format!("{}/releases/latest", self.base))
            .call()
            .map_err(injoignable)?;
        let statut = reponse.status().as_u16();
        if statut == 404 {
            return Err("aucune release publiée".to_owned());
        }
        if !(300..400).contains(&statut) {
            return Err(format!(
                "réponse inattendue de GitHub ({statut}) pour la dernière release"
            ));
        }
        let location = reponse
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let (_, tag) = location
            .rsplit_once("/releases/tag/")
            .ok_or("dernière release introuvable dans la réponse de GitHub")?;
        Ok(tag.to_owned())
    }

    /// Fichier `releases/download/<tag>/<nom>`, d'au plus `limite` octets.
    /// Redirections suivies à la main, vers GitHub seulement.
    pub fn telecharger(&self, tag: &str, nom: &str, limite: u64) -> Result<Vec<u8>, String> {
        let mut url = format!("{}/releases/download/{tag}/{nom}", self.base);
        for _ in 0..=SAUTS {
            let coupe = |e: ureq::Error| format!("téléchargement de {nom} interrompu : {e}");
            let mut reponse = self.agent.get(&url).call().map_err(coupe)?;
            let statut = reponse.status().as_u16();
            match statut {
                200 => {
                    let annoncee = reponse
                        .headers()
                        .get("content-length")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok());
                    let trop_gros = || format!("{nom} dépasse {limite} octets : refusé");
                    if annoncee.is_some_and(|n| n > limite) {
                        return Err(trop_gros());
                    }
                    return reponse
                        .body_mut()
                        .with_config()
                        .limit(limite)
                        .read_to_vec()
                        .map_err(|e| match e {
                            ureq::Error::BodyExceedsLimit(_) => trop_gros(),
                            e => coupe(e),
                        });
                }
                404 => return Err(format!("{nom} absent de la release {tag}")),
                300..400 => {
                    let location = reponse
                        .headers()
                        .get("location")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    let suivante = if location.starts_with('/') {
                        format!("{}{location}", origine(&url))
                    } else {
                        location.to_owned()
                    };
                    let locale = self.local && origine(&suivante) == origine(&self.base);
                    if !(locale || redirection_permise(&suivante)) {
                        return Err(format!(
                            "redirection refusée hors de GitHub ou sans https pour {nom}"
                        ));
                    }
                    url = suivante;
                }
                _ => {
                    return Err(format!(
                        "réponse inattendue de GitHub ({statut}) pour {nom}"
                    ));
                }
            }
        }
        Err(format!("trop de redirections pour {nom}"))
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
    use super::{adresse_sure, origine, redirection_permise};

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

    #[test]
    fn redirections_vers_github_seulement() {
        assert!(redirection_permise("https://github.com/a/b"));
        assert!(redirection_permise(
            "https://release-assets.githubusercontent.com/x?y=1"
        ));
        assert!(redirection_permise("https://GitHub.com:443/a"));
        assert!(!redirection_permise("http://github.com/a"));
        assert!(!redirection_permise("https://github.com.example/a"));
        assert!(!redirection_permise("https://githubusercontent.com/a"));
        assert!(!redirection_permise("https://evilgithubusercontent.com/a"));
        assert!(!redirection_permise("https://github.com@evil.example/a"));
        assert!(!redirection_permise("https://github.com:8443/a"));
        assert!(!redirection_permise("https://evil.example/github.com"));
        assert!(!redirection_permise("/relatif"));
        assert_eq!(origine("https://github.com/a/b"), "https://github.com");
        assert_eq!(origine("http://127.0.0.1:80"), "http://127.0.0.1:80");
    }
}
