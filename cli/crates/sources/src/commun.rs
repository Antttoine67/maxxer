//! Ce que les parsers partagent : emplacements, dates UTC et assemblage des
//! relevés par jour.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use releve::{
    Empreinte128, Jour, MAX_TOKENS, Modele, Outil, Releve, Semver, UsageModele, plafonner_modeles,
    trier_versions,
};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Jour UTC (année, mois, jour), clé de regroupement interne.
pub(crate) type JourCle = (i32, u8, u8);

#[derive(Clone, Copy)]
pub(crate) struct Instant {
    pub jour: JourCle,
    pub heure: u8,
    pub minute: u8,
    pub unix: i64,
}

impl Instant {
    /// `None` si la date sort du calendrier une fois ramenée en UTC.
    fn de(t: OffsetDateTime) -> Option<Self> {
        let t = t.checked_to_offset(time::UtcOffset::UTC)?;
        Some(Instant {
            jour: (t.year(), t.month() as u8, t.day()),
            heure: t.hour(),
            minute: t.minute(),
            unix: t.unix_timestamp(),
        })
    }

    pub fn de_rfc3339(texte: &str) -> Option<Self> {
        OffsetDateTime::parse(texte, &Rfc3339)
            .ok()
            .and_then(Self::de)
    }

    pub fn de_unix(secondes: i64) -> Option<Self> {
        OffsetDateTime::from_unix_timestamp(secondes)
            .ok()
            .and_then(Self::de)
    }

    /// Date de modification du fichier, dernier recours pour dater.
    pub fn du_fichier(chemin: &Path) -> Option<Self> {
        fs::metadata(chemin)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| Self::de(OffsetDateTime::from(t)))
    }
}

#[derive(Default, Clone, Copy)]
pub(crate) struct Usage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub reasoning: u64,
}

impl Usage {
    pub fn max(self, o: Usage) -> Usage {
        Usage {
            input: self.input.max(o.input),
            output: self.output.max(o.output),
            cache_read: self.cache_read.max(o.cache_read),
            cache_write: self.cache_write.max(o.cache_write),
            reasoning: self.reasoning.max(o.reasoning),
        }
    }
}

/// Une réponse du modèle, déjà dédupliquée.
pub(crate) struct Reponse {
    pub jour: JourCle,
    pub heure: Option<u8>,
    pub unix: i64,
    pub modele: Modele,
    pub usage: Usage,
    pub sous_agent: bool,
    pub empreinte: Option<Empreinte128>,
}

/// Un message tapé par l'humain, déjà dédupliqué.
pub(crate) struct Humain {
    pub jour: JourCle,
    pub instant: Option<Instant>,
    pub session: String,
}

#[derive(Default)]
pub(crate) struct SanteJour {
    pub fichiers: u32,
    pub lignes_lues: u32,
    pub lignes_ignorees: u32,
    pub versions: BTreeSet<Semver>,
}

pub(crate) type Sante = BTreeMap<JourCle, SanteJour>;

/// Dossiers listés dans la variable `var`, séparés par des virgules.
pub(crate) fn dossiers_de(var: &str) -> Option<Vec<PathBuf>> {
    let valeur = std::env::var_os(var).filter(|v| !v.is_empty())?;
    Some(
        valeur
            .to_string_lossy()
            .split(',')
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .collect(),
    )
}

pub(crate) fn dossier_personnel() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Fichiers trouvés par [`Liste::ajouter`].
#[derive(Default)]
pub(crate) struct Liste {
    pub fichiers: Vec<PathBuf>,
    /// Fichiers et dossiers illisibles, sautés.
    pub illisibles: usize,
    /// Chemins réels déjà vus : ni boucle ni doublon avec les liens symboliques.
    vus: HashSet<PathBuf>,
}

impl Liste {
    /// Ajoute les fichiers retenus par `garder`, sous-dossiers et liens compris.
    /// Un élément illisible est compté, sans arrêter le reste.
    pub fn ajouter(&mut self, dossier: &Path, garder: &dyn Fn(&Path) -> bool) {
        let entrees = match fs::canonicalize(dossier).and_then(|reel| {
            if self.vus.insert(reel) {
                fs::read_dir(dossier).map(Some)
            } else {
                Ok(None)
            }
        }) {
            Ok(Some(e)) => e,
            Ok(None) => return,
            Err(e) => return self.noter(&e),
        };
        for entree in entrees {
            let chemin = match entree {
                Ok(e) => e.path(),
                Err(e) => {
                    self.noter(&e);
                    continue;
                }
            };
            // `metadata` suit les liens.
            match fs::metadata(&chemin) {
                Ok(m) if m.is_dir() => self.ajouter(&chemin, garder),
                Ok(m) if m.is_file() && garder(&chemin) => match fs::canonicalize(&chemin) {
                    Ok(reel) => {
                        if self.vus.insert(reel) {
                            self.fichiers.push(chemin);
                        }
                    }
                    Err(e) => self.noter(&e),
                },
                Ok(_) => {}
                Err(e) => self.noter(&e),
            }
        }
    }

    /// Un fichier disparu (purgé, lien mort) n'est pas une erreur.
    pub fn noter(&mut self, erreur: &io::Error) {
        if erreur.kind() != io::ErrorKind::NotFound {
            self.illisibles += 1;
        }
    }

    /// Prévient sans citer de chemin.
    pub fn signaler(&self, outil: &str) {
        if self.illisibles > 0 {
            eprintln!(
                "maxxer : {outil} : {} fichier(s) ou dossier(s) illisible(s), ignoré(s).",
                self.illisibles
            );
        }
    }
}

/// Rien avant 2000 : le serveur refuserait tout l'envoi (horloge ou date fausse).
fn jour_de(j: JourCle) -> Option<Jour> {
    if j.0 < 2000 {
        return None;
    }
    Jour::try_from(format!("{:04}-{:02}-{:02}", j.0, j.1, j.2)).ok()
}

/// Un relevé par jour UTC, sans plan ni limites de débit.
pub(crate) fn assembler(
    outil: Outil,
    version_parser: u32,
    sante: &Sante,
    reponses: impl IntoIterator<Item = Reponse>,
    humains: &[Humain],
) -> BTreeMap<JourCle, Releve> {
    let mut par_jour: BTreeMap<JourCle, Releve> = BTreeMap::new();
    let nouveau = |j: JourCle, par_jour: &mut BTreeMap<_, Releve>| {
        if !par_jour.contains_key(&j)
            && let Some(jour) = jour_de(j)
        {
            par_jour.insert(j, Releve::vide(jour, outil, version_parser));
        }
    };

    for (j, s) in sante {
        nouveau(*j, &mut par_jour);
        if let Some(r) = par_jour.get_mut(j) {
            r.parser.files_read = s.fichiers;
            r.parser.lines_parsed = s.lignes_lues;
            r.parser.lines_skipped = s.lignes_ignorees;
            r.tool_versions = trier_versions(s.versions.iter().cloned().collect());
        }
    }

    let mut modeles: BTreeMap<JourCle, BTreeMap<Modele, UsageModele>> = BTreeMap::new();
    let mut empreintes: BTreeMap<JourCle, BTreeSet<Empreinte128>> = BTreeMap::new();
    for rep in reponses {
        nouveau(rep.jour, &mut par_jour);
        let Some(r) = par_jour.get_mut(&rep.jour) else {
            continue;
        };
        r.assistant_messages = r.assistant_messages.saturating_add(1);
        if rep.sous_agent {
            r.subagent_messages = r.subagent_messages.saturating_add(1);
        }
        if let Some(h) = rep.heure {
            let h = &mut r.hours[h as usize];
            h.assistant_messages = h.assistant_messages.saturating_add(1);
        }
        let m = modeles
            .entry(rep.jour)
            .or_default()
            .entry(rep.modele.clone())
            .or_insert_with(|| UsageModele {
                model: rep.modele,
                input_tokens: 0,
                output_tokens: 0,
                cache_read_tokens: 0,
                cache_write_tokens: 0,
                reasoning_tokens: 0,
                assistant_messages: 0,
            });
        let ajoute = |a: u64, b: u64| a.saturating_add(b).min(MAX_TOKENS);
        m.input_tokens = ajoute(m.input_tokens, rep.usage.input);
        m.output_tokens = ajoute(m.output_tokens, rep.usage.output);
        m.cache_read_tokens = ajoute(m.cache_read_tokens, rep.usage.cache_read);
        m.cache_write_tokens = ajoute(m.cache_write_tokens, rep.usage.cache_write);
        m.reasoning_tokens = ajoute(m.reasoning_tokens, rep.usage.reasoning);
        m.assistant_messages = m.assistant_messages.saturating_add(1);
        if let Some(e) = rep.empreinte {
            empreintes.entry(rep.jour).or_default().insert(e);
        }
    }

    // Rythme humain : compteurs, minutes actives, écarts par session.
    let mut minutes: HashSet<(JourCle, u8, u8)> = HashSet::new();
    let mut sessions: BTreeMap<(JourCle, &str), Vec<i64>> = BTreeMap::new();
    for h in humains {
        nouveau(h.jour, &mut par_jour);
        let Some(r) = par_jour.get_mut(&h.jour) else {
            continue;
        };
        r.human_messages = r.human_messages.saturating_add(1);
        if let Some(i) = h.instant {
            let heure = &mut r.hours[i.heure as usize];
            heure.human_messages = heure.human_messages.saturating_add(1);
            if minutes.insert((h.jour, i.heure, i.minute)) {
                heure.active_minutes = heure.active_minutes.saturating_add(1).min(60);
            }
            sessions
                .entry((h.jour, h.session.as_str()))
                .or_default()
                .push(i.unix);
        }
    }
    for ((jour, _), mut instants) in sessions {
        instants.sort_unstable();
        if let Some(r) = par_jour.get_mut(&jour) {
            for paire in instants.windows(2) {
                r.human_gaps.ajouter(paire[1] - paire[0]);
            }
        }
    }

    for (j, r) in par_jour.iter_mut() {
        if let Some(m) = modeles.remove(j) {
            r.models = plafonner_modeles(m, &BTreeSet::new());
        }
        if let Some(e) = empreintes.remove(j) {
            r.fingerprints.new = e.into_iter().collect();
        }
    }
    par_jour
}
