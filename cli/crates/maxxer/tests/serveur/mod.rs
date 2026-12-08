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

pub struct Serveur {
    pub url: String,
    recues: Arc<Mutex<Vec<Requete>>>,
}

impl Serveur {
    pub fn nouveau(mut repondre: impl FnMut(&Requete) -> Reponse + Send + 'static) -> Serveur {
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
                if let Some((statut, texte)) = reponse {
                    let _ = write!(
                        lecteur.get_mut(),
                        "HTTP/1.1 {statut} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{texte}",
                        texte.len()
                    );
                }
            }
        });
        Serveur { url, recues }
    }

    pub fn recues(&self) -> Vec<Requete> {
        self.recues.lock().expect("journal").clone()
    }
}
