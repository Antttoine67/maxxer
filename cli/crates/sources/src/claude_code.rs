//! Parser des transcripts Claude Code (`projects/**/*.jsonl`).
//!
//! Tolérant (AD-18) : champs inconnus ignorés, champs absents à zéro, ligne
//! illisible comptée dans `parser.lines_skipped`. Les règles de comptage sont
//! celles du plan de la story 1.1 (Design Notes).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

use releve::{
    Empreinte128, Jour, MAX_MODELES, MAX_TOKENS, Modele, Outil, Plan, PlanSource, PlanValeur,
    Releve, Semver, UsageModele, trier_versions,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Jour UTC (année, mois, jour), clé de regroupement interne.
type JourCle = (i32, u8, u8);

/// Version du parser Claude Code (`parser.version`).
pub const PARSER_VERSION: u32 = 1;

/// Modèle écrit par Claude Code pour ses messages internes, sans appel d'API.
const MODELE_SYNTHETIQUE: &str = "<synthetic>";

/// Où lire : dossiers `projects` et fichier de configuration `.claude.json`.
#[derive(Debug, Clone, Default)]
pub struct Emplacements {
    pub projets: Vec<PathBuf>,
    pub config: Option<PathBuf>,
}

impl Emplacements {
    /// `$CLAUDE_CONFIG_DIR` s'il est défini, sinon `~/.claude` et
    /// `~/.config/claude`.
    pub fn par_defaut() -> Self {
        if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()) {
            // Plusieurs dossiers possibles, séparés par des virgules.
            let dossiers: Vec<PathBuf> = dir
                .to_string_lossy()
                .split(',')
                .map(str::trim)
                .filter(|d| !d.is_empty())
                .map(PathBuf::from)
                .collect();
            return Emplacements {
                projets: dossiers.iter().map(|d| d.join("projects")).collect(),
                config: dossiers
                    .iter()
                    .map(|d| d.join(".claude.json"))
                    .find(|c| c.is_file()),
            };
        }
        let Some(home) = dossier_personnel() else {
            return Emplacements::default();
        };
        Emplacements {
            projets: vec![
                home.join(".claude").join("projects"),
                home.join(".config").join("claude").join("projects"),
            ],
            config: Some(home.join(".claude.json")),
        }
    }

    /// Au moins un dossier `projects` existe.
    pub fn existe(&self) -> bool {
        self.projets.iter().any(|p| p.is_dir())
    }
}

fn dossier_personnel() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Empreinte Claude Code : 128 premiers bits de
/// SHA-256("maxxer:v1:claude_code:" + message.id + ":" + requestId) (AD-17).
pub fn empreinte(message_id: &str, request_id: &str) -> Empreinte128 {
    let mut h = Sha256::new();
    h.update(b"maxxer:v1:claude_code:");
    h.update(message_id.as_bytes());
    h.update(b":");
    h.update(request_id.as_bytes());
    let somme = h.finalize();
    let mut out = [0u8; 16];
    out.copy_from_slice(&somme[..16]);
    Empreinte128(out)
}

/// Relit tous les fichiers et rend un relevé par jour UTC, du plus ancien au
/// plus récent, avec toutes les empreintes du jour (le filtrage des empreintes
/// déjà envoyées se fait dans le binaire).
pub fn lire(emplacements: &Emplacements) -> io::Result<Vec<Releve>> {
    let mut fichiers = Vec::new();
    for racine in &emplacements.projets {
        lister_jsonl(racine, &mut fichiers)?;
    }
    fichiers.sort();
    fichiers.dedup();

    let mut agg = Agregat::default();
    for f in &fichiers {
        match agg.lire_fichier(f) {
            // Fichier purgé par Claude Code entre le listage et la lecture.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            r => r?,
        }
    }
    let plan = emplacements.config.as_deref().and_then(lire_plan);
    Ok(agg.releves(plan))
}

fn lister_jsonl(dossier: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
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
            lister_jsonl(&chemin, out)?;
        } else if type_.is_file() && chemin.extension().is_some_and(|e| e == "jsonl") {
            out.push(chemin);
        }
    }
    Ok(())
}

/// `oauthAccount.organizationRateLimitTier` seulement ; rien d'autre n'est lu.
fn lire_plan(config: &Path) -> Option<Plan> {
    let octets = fs::read(config).ok()?;
    let v: Value = serde_json::from_slice(&octets).ok()?;
    let tier = v
        .get("oauthAccount")?
        .get("organizationRateLimitTier")?
        .as_str()?;
    Some(Plan {
        source: PlanSource::ClaudeOauth,
        value: PlanValeur::try_from(tier).ok()?,
    })
}

// ---------------------------------------------------------------------------
// Agrégation
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Instant {
    jour: JourCle,
    heure: u8,
    minute: u8,
    unix: i64,
}

fn instant(v: &Value) -> Option<Instant> {
    let t = OffsetDateTime::parse(v.get("timestamp")?.as_str()?, &Rfc3339)
        .ok()?
        .to_offset(time::UtcOffset::UTC);
    Some(Instant {
        jour: (t.year(), t.month() as u8, t.day()),
        heure: t.hour(),
        minute: t.minute(),
        unix: t.unix_timestamp(),
    })
}

fn jour_de(j: JourCle) -> Option<Jour> {
    Jour::try_from(format!("{:04}-{:02}-{:02}", j.0, j.1, j.2)).ok()
}

#[derive(Default, Clone, Copy)]
struct Usage {
    input: u64,
    output: u64,
    cache_read: u64,
    cache_write: u64,
    reasoning: u64,
}

impl Usage {
    fn de(usage: Option<&Value>) -> Self {
        let n = |chemin: &[&str]| -> u64 {
            let mut v = match usage {
                Some(v) => v,
                None => return 0,
            };
            for c in chemin {
                v = match v.get(c) {
                    Some(x) => x,
                    None => return 0,
                };
            }
            v.as_u64().unwrap_or(0)
        };
        Usage {
            input: n(&["input_tokens"]),
            output: n(&["output_tokens"]),
            cache_read: n(&["cache_read_input_tokens"]),
            cache_write: n(&["cache_creation_input_tokens"]),
            reasoning: n(&["output_tokens_details", "thinking_tokens"]),
        }
    }

    fn max(self, o: Usage) -> Usage {
        Usage {
            input: self.input.max(o.input),
            output: self.output.max(o.output),
            cache_read: self.cache_read.max(o.cache_read),
            cache_write: self.cache_write.max(o.cache_write),
            reasoning: self.reasoning.max(o.reasoning),
        }
    }
}

struct Reponse {
    jour: JourCle,
    heure: Option<u8>,
    unix: i64,
    modele: Modele,
    usage: Usage,
    sous_agent: bool,
    empreinte: Option<Empreinte128>,
}

struct Humain {
    jour: JourCle,
    instant: Option<Instant>,
    session: String,
}

#[derive(Default)]
struct SanteJour {
    fichiers: u32,
    lignes_lues: u32,
    lignes_ignorees: u32,
    versions: BTreeSet<Semver>,
}

#[derive(Default)]
struct Agregat {
    /// Réponses dédupliquées par (message.id, requestId).
    reponses: HashMap<(String, String), Reponse>,
    /// Réponses sans clé de dédup, comptées chacune une fois.
    reponses_sans_cle: Vec<Reponse>,
    humains: Vec<Humain>,
    humains_vus: HashSet<String>,
    sante: BTreeMap<JourCle, SanteJour>,
}

enum Ligne {
    Vide,
    Illisible,
    Lue(Value),
}

impl Agregat {
    fn lire_fichier(&mut self, chemin: &Path) -> io::Result<()> {
        let sous_agent_fichier = chemin.components().any(|c| c.as_os_str() == "subagents");
        let mut lecteur = BufReader::new(File::open(chemin)?);
        let mut lignes = Vec::new();
        let mut tampon = Vec::new();
        loop {
            tampon.clear();
            if lecteur.read_until(b'\n', &mut tampon)? == 0 {
                break;
            }
            let texte = match std::str::from_utf8(&tampon) {
                Ok(t) => t.trim(),
                Err(_) => {
                    lignes.push(Ligne::Illisible);
                    continue;
                }
            };
            if texte.is_empty() {
                lignes.push(Ligne::Vide);
                continue;
            }
            match serde_json::from_str::<Value>(texte) {
                Ok(v) if v.is_object() => lignes.push(Ligne::Lue(v)),
                _ => lignes.push(Ligne::Illisible),
            }
        }

        // Rattachement de chaque ligne à un jour : le sien, sinon celui de la
        // ligne datée précédente, sinon de la suivante, sinon la date de
        // modification du fichier.
        let propres: Vec<Option<Instant>> = lignes
            .iter()
            .map(|l| match l {
                Ligne::Lue(v) => instant(v),
                _ => None,
            })
            .collect();
        let jour_fichier = fs::metadata(chemin)
            .and_then(|m| m.modified())
            .ok()
            .map(|t| {
                let t = OffsetDateTime::from(t);
                (t.year(), t.month() as u8, t.day())
            })
            .unwrap_or((1970, 1, 1));
        let premier = propres.iter().flatten().next().map(|i| i.jour);
        let mut courant = premier.unwrap_or(jour_fichier);

        let mut jours_du_fichier = BTreeSet::new();
        for (ligne, propre) in lignes.into_iter().zip(propres) {
            if let Some(i) = propre {
                courant = i.jour;
            }
            let jour = courant;
            match ligne {
                Ligne::Vide => continue,
                Ligne::Illisible => {
                    let s = self.sante.entry(jour).or_default();
                    s.lignes_ignorees = s.lignes_ignorees.saturating_add(1);
                }
                Ligne::Lue(v) => {
                    let lue = self.ligne(&v, jour, propre, sous_agent_fichier);
                    let s = self.sante.entry(jour).or_default();
                    if lue {
                        s.lignes_lues = s.lignes_lues.saturating_add(1);
                        if let Some(ver) = v
                            .get("version")
                            .and_then(Value::as_str)
                            .and_then(|s| Semver::try_from(s).ok())
                        {
                            s.versions.insert(ver);
                        }
                    } else {
                        s.lignes_ignorees = s.lignes_ignorees.saturating_add(1);
                    }
                }
            }
            jours_du_fichier.insert(jour);
        }
        for j in jours_du_fichier {
            let s = self.sante.entry(j).or_default();
            s.fichiers = s.fichiers.saturating_add(1);
        }
        Ok(())
    }

    /// Traite une ligne JSON. Rend `false` si elle est au format inconnu.
    fn ligne(
        &mut self,
        v: &Value,
        jour: JourCle,
        instant: Option<Instant>,
        sous_agent_fichier: bool,
    ) -> bool {
        let vrai = |cle: &str| v.get(cle).and_then(Value::as_bool).unwrap_or(false);
        let message = v.get("message");
        match v.get("type").and_then(Value::as_str) {
            Some("assistant") => {
                let Some(modele) = message.and_then(|m| m.get("model")).and_then(Value::as_str)
                else {
                    return false;
                };
                if modele == MODELE_SYNTHETIQUE {
                    return true;
                }
                let Ok(modele) = Modele::try_from(modele) else {
                    return false;
                };
                let usage = Usage::de(message.and_then(|m| m.get("usage")));
                let id = message.and_then(|m| m.get("id")).and_then(Value::as_str);
                let req = v.get("requestId").and_then(Value::as_str);
                let reponse = Reponse {
                    jour,
                    heure: instant.map(|i| i.heure),
                    unix: instant.map(|i| i.unix).unwrap_or(i64::MAX),
                    modele,
                    usage,
                    sous_agent: sous_agent_fichier || vrai("isSidechain"),
                    empreinte: None,
                };
                match (id, req) {
                    (Some(id), Some(req)) => {
                        let cle = (id.to_owned(), req.to_owned());
                        match self.reponses.get_mut(&cle) {
                            Some(r) => {
                                r.usage = r.usage.max(reponse.usage);
                                r.sous_agent |= reponse.sous_agent;
                                if reponse.unix < r.unix {
                                    r.jour = reponse.jour;
                                    r.heure = reponse.heure;
                                    r.unix = reponse.unix;
                                }
                            }
                            None => {
                                let e = empreinte(id, req);
                                self.reponses.insert(
                                    cle,
                                    Reponse {
                                        empreinte: Some(e),
                                        ..reponse
                                    },
                                );
                            }
                        }
                    }
                    _ => self.reponses_sans_cle.push(reponse),
                }
                true
            }
            Some("user") => {
                if est_humain(v, sous_agent_fichier) {
                    let nouveau = match v.get("uuid").and_then(Value::as_str) {
                        Some(u) => self.humains_vus.insert(u.to_owned()),
                        None => true,
                    };
                    if nouveau {
                        self.humains.push(Humain {
                            jour,
                            instant,
                            session: v
                                .get("sessionId")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_owned(),
                        });
                    }
                }
                true
            }
            // Autres types (résumés, instantanés, système…) : lus, sans effet.
            _ => true,
        }
    }

    fn releves(self, plan: Option<Plan>) -> Vec<Releve> {
        let mut par_jour: BTreeMap<JourCle, Releve> = BTreeMap::new();
        let nouveau = |j: JourCle, par_jour: &mut BTreeMap<_, Releve>| {
            if !par_jour.contains_key(&j)
                && let Some(jour) = jour_de(j)
            {
                par_jour.insert(j, Releve::vide(jour, Outil::ClaudeCode, PARSER_VERSION));
            }
        };

        for (j, s) in &self.sante {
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
        for rep in self.reponses.into_values().chain(self.reponses_sans_cle) {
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
        for h in &self.humains {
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
            r.plan = plan.clone();
        }
        par_jour.into_values().collect()
    }
}

/// Message tapé par l'humain : `user` hors sous-agent, hors méta, hors résumé
/// de compaction, dont le contenu est une chaîne ou contient un bloc `text` et
/// aucun `tool_result`. Seul le type des blocs est examiné, jamais leur texte.
fn est_humain(v: &Value, sous_agent_fichier: bool) -> bool {
    let vrai = |cle: &str| v.get(cle).and_then(Value::as_bool).unwrap_or(false);
    if sous_agent_fichier || vrai("isSidechain") || vrai("isMeta") || vrai("isCompactSummary") {
        return false;
    }
    match v.get("message").and_then(|m| m.get("content")) {
        Some(Value::String(_)) => true,
        Some(Value::Array(blocs)) => {
            let type_ = |b: &Value| b.get("type").and_then(Value::as_str).map(str::to_owned);
            let types: Vec<Option<String>> = blocs.iter().map(type_).collect();
            types.iter().any(|t| t.as_deref() == Some("text"))
                && !types.iter().any(|t| t.as_deref() == Some("tool_result"))
        }
        _ => false,
    }
}
