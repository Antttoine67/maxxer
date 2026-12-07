//! Construction du prochain envoi à partir des relevés recalculés et de l'état
//! local : jamais en baisse (AD-16), empreintes en delta (AD-14).

use std::path::Path;

use releve::{
    Arch, Client, Envoi, Jour, MAX_EMPREINTES, MAX_RELEVES, Os, Releve, SchemaV1, Semver,
    fusion_max,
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

/// Rend le prochain envoi, ou `None` si aucun (jour, outil) n'a monté.
/// Les relevés partent du plus ancien au plus récent, 64 au plus.
pub fn construire(
    actuels: Vec<Releve>,
    etat: &Etat,
    dossier: Option<&Path>,
    filtre_jour: Option<&Jour>,
    client: Client,
) -> Result<Option<Envoi>, ErreurEtat> {
    let mut actuels = actuels;
    actuels.sort_by(|a, b| a.day.cmp(&b.day).then(a.tool.cmp(&b.tool)));

    let mut releves = Vec::new();
    for mut r in actuels {
        if filtre_jour.is_some_and(|j| *j != r.day) {
            continue;
        }
        if let Some(d) = dossier {
            let deja = etat::empreintes_envoyees(d, r.tool, &r.day)?;
            r.fingerprints.new.retain(|e| !deja.contains(e));
        }
        // Le reste partira dans un envoi suivant (découpage : story 1.3).
        r.fingerprints.new.truncate(MAX_EMPREINTES);
        let ancien = etat.last_sent.get(&r.tool).and_then(|m| m.get(&r.day));
        let r = match ancien {
            Some(a) => match fusion_max(a, &r) {
                Some(f) => f,
                None => continue,
            },
            None => r,
        };
        releves.push(r);
        if releves.len() == MAX_RELEVES {
            break;
        }
    }

    if releves.is_empty() {
        return Ok(None);
    }
    Ok(Some(Envoi {
        schema_version: SchemaV1,
        seq: etat.next_seq,
        prev_hash: etat.last_hash,
        client,
        releves,
    }))
}
