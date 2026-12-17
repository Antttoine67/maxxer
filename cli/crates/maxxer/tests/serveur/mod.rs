//! Faux serveur HTTP local : enregistre les requêtes et répond ce qu'on lui dit.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub struct Requete {
    pub route: String,
    pub autorisation: Option<String>,
    #[allow(dead_code)]
    pub cookie: Option<String>,
    pub corps: Vec<u8>,
}

/// `None` : la connexion est coupée sans réponse.
pub type Reponse = Option<(u16, String)>;

/// Réponse libre : en-têtes, corps binaire et longueur annoncée.
#[derive(Debug, Clone, Default)]
pub struct Brute {
    pub statut: u16,
    pub entetes: Vec<(String, String)>,
    pub corps: Vec<u8>,
    /// `Content-Length` annoncé s'il diffère du corps (réponse tronquée).
    pub longueur: Option<usize>,
}

impl Brute {
    pub fn ok(corps: impl Into<Vec<u8>>) -> Brute {
        Brute {
            statut: 200,
            corps: corps.into(),
            ..Brute::default()
        }
    }

    pub fn redirection(vers: &str) -> Brute {
        Brute {
            statut: 302,
            entetes: vec![("Location".to_owned(), vers.to_owned())],
            ..Brute::default()
        }
    }

    pub fn statut(statut: u16) -> Brute {
        Brute {
            statut,
            ..Brute::default()
        }
    }
}

pub struct Serveur {
    pub url: String,
    recues: Arc<Mutex<Vec<Requete>>>,
}

impl Serveur {
    pub fn nouveau(mut repondre: impl FnMut(&Requete) -> Reponse + Send + 'static) -> Serveur {
        Serveur::brut(move |r| {
            repondre(r).map(|(statut, texte)| Brute {
                statut,
                entetes: vec![("Content-Type".to_owned(), "application/json".to_owned())],
                corps: texte.into_bytes(),
                longueur: None,
            })
        })
    }

    pub fn brut(mut repondre: impl FnMut(&Requete) -> Option<Brute> + Send + 'static) -> Serveur {
        let ecoute = TcpListener::bind("127.0.0.1:0").expect("port local");
        let url = format!("http://{}", ecoute.local_addr().expect("adresse"));
        let recues = Arc::new(Mutex::new(Vec::new()));
        let journal = Arc::clone(&recues);
        thread::spawn(move || {
            for flux in ecoute.incoming() {
                let Ok(flux) = flux else { continue };
                let mut lecteur = BufReader::new(flux);
                let mut ligne = String::new();
                if lecteur.read_line(&mut ligne).is_err() {
                    continue;
                }
                let route = ligne.split(' ').nth(1).unwrap_or("").to_owned();
                let (mut taille, mut autorisation, mut cookie) = (0, None, None);
                loop {
                    let mut entete = String::new();
                    if lecteur.read_line(&mut entete).is_err() || entete.trim().is_empty() {
                        break;
                    }
                    if let Some((nom, valeur)) = entete.trim().split_once(": ") {
                        if nom.eq_ignore_ascii_case("content-length") {
                            taille = valeur.parse().unwrap_or(0);
                        } else if nom.eq_ignore_ascii_case("authorization") {
                            autorisation = Some(valeur.to_owned());
                        } else if nom.eq_ignore_ascii_case("cookie") {
                            cookie = Some(valeur.to_owned());
                        }
                    }
                }
                let mut corps = vec![0; taille];
                if lecteur.read_exact(&mut corps).is_err() {
                    continue;
                }
                let requete = Requete {
                    route,
                    autorisation,
                    cookie,
                    corps,
                };
                let reponse = repondre(&requete);
                journal.lock().expect("journal").push(requete);
                if let Some(r) = reponse {
                    let mut tete = format!("HTTP/1.1 {} X\r\n", r.statut);
                    for (nom, valeur) in &r.entetes {
                        tete.push_str(&format!("{nom}: {valeur}\r\n"));
                    }
                    tete.push_str(&format!(
                        "Content-Length: {}\r\nConnection: close\r\n\r\n",
                        r.longueur.unwrap_or(r.corps.len())
                    ));
                    let flux = lecteur.get_mut();
                    let _ = flux
                        .write_all(tete.as_bytes())
                        .and_then(|()| flux.write_all(&r.corps));
                }
            }
        });
        Serveur { url, recues }
    }

    pub fn recues(&self) -> Vec<Requete> {
        self.recues.lock().expect("journal").clone()
    }
}
