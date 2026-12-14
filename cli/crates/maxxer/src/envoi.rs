//! Construction du prochain envoi à partir des relevés recalculés et de l'état
//! local : jamais en baisse (AD-16), empreintes en delta (AD-14).

use std::path::Path;

use releve::{
    Arch, Client, Empreinte128, Envoi, Jour, MAX_EMPREINTES, MAX_RELEVES, Os, Outil, Releve,
    SchemaV1, Semver, Sha256Hex, fusion_max, fusionner,
};

use crate::etat::{self, ErreurEtat, Etat};

pub fn client() -> Result<Client, String> {
    let os = match std::env::consts::OS {
        "windows" => Os::Windows,
        "macos" => Os::Macos,
        "linux" => Os::Linux,
        autre => return Err(format!("système non pris en charge : {autre}")),
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => Arch::X86_64,
        "aarch64" => Arch::Aarch64,
        autre => return Err(format!("architecture non prise en charge : {autre}")),
    };
    let cli_version = Semver::try_from(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
    Ok(Client {
        cli_version,
        os,
        arch,
    })
}

/// Taille maximale du corps d'un envoi.
pub const MAX_OCTETS: usize = 1 << 20;

/// Rend le prochain envoi, ou `None` si aucun (jour, outil) n'a monté.
pub fn construire(
    actuels: Vec<Releve>,
    etat: &Etat,
    dossier: Option<&Path>,
    filtre: Filtre,
    client: Client,
) -> Result<Option<Envoi>, ErreurEtat> {
    let premier = decouper(actuels, etat, dossier, filtre, &client)?
        .into_iter()
        .next();
    Ok(premier.map(|releves| envoi(etat.next_seq, etat.last_hash, client, releves)))
}

pub fn envoi(
    seq: u64,
    prev_hash: Option<Sha256Hex>,
    client: Client,
    releves: Vec<Releve>,
) -> Envoi {
    Envoi {
        schema_version: SchemaV1,
        seq,
        prev_hash,
        client,
        releves,
    }
}

/// Limite un envoi à un jour ou à un outil (`inspect`).
#[derive(Default, Clone, Copy)]
pub struct Filtre<'a> {
    pub jour: Option<&'a Jour>,
    pub outil: Option<Outil>,
}

/// Fusionne `r` dans la liste : maximum des compteurs et union des empreintes si
/// ce (jour, outil) y est déjà.
pub fn reprendre(releves: &mut Vec<Releve>, mut r: Releve) {
    let Some(connu) = releves
        .iter_mut()
        .find(|c| c.day == r.day && c.tool == r.tool)
    else {
        r.fingerprints.new.sort_unstable();
        r.fingerprints.new.dedup();
        releves.push(r);
        return;
    };
    let mut empreintes = std::mem::take(&mut connu.fingerprints.new);
    empreintes.append(&mut r.fingerprints.new);
    empreintes.sort_unstable();
    empreintes.dedup();
    *connu = fusionner(&r, connu);
    connu.fingerprints.new = empreintes;
}

/// Tout ce qui doit partir, réparti en envois d'au plus 64 relevés et 1 Mio,
/// du plus ancien au plus récent. Un relevé trop gros à lui seul est scindé :
/// même jour, mêmes cumuls, empreintes réparties sur des envois successifs.
pub fn decouper(
    mut actuels: Vec<Releve>,
    etat: &Etat,
    dossier: Option<&Path>,
    filtre: Filtre,
    client: &Client,
) -> Result<Vec<Vec<Releve>>, ErreurEtat> {
    for r in &etat.reprise {
        reprendre(&mut actuels, r.clone());
    }
    actuels.retain(|r| {
        filtre.jour.is_none_or(|j| *j == r.day) && filtre.outil.is_none_or(|o| o == r.tool)
    });
    actuels.sort_by(|a, b| a.day.cmp(&b.day).then(a.tool.cmp(&b.tool)));

    let mut lots = Vec::new();
    let mut lot: Vec<Releve> = Vec::new();
    for mut r in actuels {
        let mut deja_vide = true;
        if let Some(d) = dossier {
            let deja = etat::empreintes_envoyees(d, r.tool, &r.day)?;
            r.fingerprints.new.retain(|e| !deja.contains(e));
            deja_vide = deja.is_empty();
        }
        let ancien = etat.last_sent.get(&r.tool).and_then(|m| m.get(&r.day));
        let mut r = match ancien {
            Some(a) => {
                // Un jour déjà envoyé sans trace dans `sent/` (purgée à 35 jours) :
                // ses empreintes ne sont pas nouvelles, seule une hausse l'envoie.
                let empreintes = std::mem::take(&mut r.fingerprints.new);
                if !deja_vide {
                    r.fingerprints.new.clone_from(&empreintes);
                }
                match fusion_max(a, &r) {
                    Some(mut f) => {
                        f.fingerprints.new = empreintes;
                        f
                    }
                    None => continue,
                }
            }
            None => r,
        };
        let mut restantes = std::mem::take(&mut r.fingerprints.new);
        loop {
            if lot.len() == MAX_RELEVES {
                lots.push(std::mem::take(&mut lot));
            }
            if restantes.len() <= MAX_EMPREINTES {
                lot.push(avec(&r, &restantes));
                if taille(&lot, client) <= MAX_OCTETS {
                    break;
                }
                lot.pop();
            }
            if !lot.is_empty() {
                lots.push(std::mem::take(&mut lot));
                continue;
            }
            // Seul dans son envoi et encore trop gros : on le scinde.
            let n = capacite(&r, &restantes, client);
            let suite = restantes.split_off(n);
            lots.push(vec![avec(&r, &restantes)]);
            restantes = suite;
        }
    }
    if !lot.is_empty() {
        lots.push(lot);
    }
    Ok(lots)
}

fn avec(r: &Releve, empreintes: &[Empreinte128]) -> Releve {
    let mut r = r.clone();
    r.fingerprints.new = empreintes.to_vec();
    r
}

/// Taille sérialisée, avec le `seq` et le `prev_hash` les plus longs possibles.
fn taille(releves: &[Releve], client: &Client) -> usize {
    let pire = envoi(
        u64::MAX,
        Some(Sha256Hex([0; 32])),
        client.clone(),
        releves.to_vec(),
    );
    releve::serialiser(&pire).len()
}

/// Nombre d'empreintes que `r` peut porter seul dans un envoi (au moins 1).
fn capacite(r: &Releve, empreintes: &[Empreinte128], client: &Client) -> usize {
    let une = taille(&[avec(r, &empreintes[..1])], client);
    let deux = taille(&[avec(r, &empreintes[..2])], client);
    let n = 1 + MAX_OCTETS.saturating_sub(une) / (deux - une);
    n.min(MAX_EMPREINTES).min(empreintes.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Transcripts en partie purgés : les compteurs repris ne baissent pas, les
    /// versions lues à l'instant restent.
    #[test]
    fn reprise_garde_les_compteurs_et_les_versions_recentes() {
        let jour = Jour::try_from("2026-11-20").unwrap();
        let mut repris = Releve::vide(jour.clone(), Outil::ClaudeCode, 1);
        repris.human_messages = 9;
        repris.fingerprints.new = vec![Empreinte128([2; 16])];
        let mut lu = Releve::vide(jour, Outil::ClaudeCode, 2);
        lu.human_messages = 4;
        lu.fingerprints.new = vec![Empreinte128([1; 16]), Empreinte128([2; 16])];
        let mut releves = vec![lu];
        reprendre(&mut releves, repris);
        assert_eq!(releves.len(), 1);
        assert_eq!(releves[0].human_messages, 9);
        assert_eq!(releves[0].parser.version, 2);
        assert_eq!(releves[0].fingerprints.new.len(), 2);
    }
}
