//! Ce que les parsers partagent : emplacements, dates UTC et assemblage des
//! relevés par jour.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use releve::{
    Empreinte128, Jour, MAX_MODELES, MAX_TOKENS, Modele, Outil, Releve, Semver, UsageModele,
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
    fn de(t: OffsetDateTime) -> Self {
        let t = t.to_offset(time::UtcOffset::UTC);
        Instant {
            jour: (t.year(), t.month() as u8, t.day()),
            heure: t.hour(),
            minute: t.minute(),
            unix: t.unix_timestamp(),
        }
    }

    pub fn de_rfc3339(texte: &str) -> Option<Self> {
        OffsetDateTime::parse(texte, &Rfc3339).ok().map(Self::de)
    }

    pub fn de_unix(secondes: i64) -> Option<Self> {
        OffsetDateTime::from_unix_timestamp(secondes)
            .ok()
            .map(Self::de)
    }

    /// Date de modification du fichier, dernier recours pour dater.
    pub fn du_fichier(chemin: &Path) -> Option<Self> {
        fs::metadata(chemin)
            .and_then(|m| m.modified())
            .ok()
            .map(|t| Self::de(OffsetDateTime::from(t)))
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

/// Ajoute à `out` les fichiers retenus par `garder`, sous-dossiers compris.
pub(crate) fn lister(
    dossier: &Path,
    garder: &dyn Fn(&Path) -> bool,
    out: &mut Vec<PathBuf>,
) -> io::Result<()> {
    let entrees = match fs::read_dir(dossier) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entree in entrees {
        let entree = entree?;
        let type_ = match entree.file_type() {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        let chemin = entree.path();
        if type_.is_dir() {
            lister(&chemin, garder, out)?;
        } else if type_.is_file() && garder(&chemin) {
            out.push(chemin);
        }
    }
    Ok(())
}

fn jour_de(j: JourCle) -> Option<Jour> {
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
            r.models = m.into_values().take(MAX_MODELES).collect();
        }
        if let Some(e) = empreintes.remove(j) {
            r.fingerprints.new = e.into_iter().collect();
        }
    }
    par_jour
}
