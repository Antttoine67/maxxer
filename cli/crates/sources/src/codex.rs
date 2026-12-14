//! Parser des rollouts Codex (`sessions/**` et `archived_sessions/`, en
//! `.jsonl` ou `.jsonl.zst`). Tolérant comme celui de Claude Code (AD-18).
//!
//! `total_token_usage` est un cumul par fil : on compte les différences. Un fork
//! recopie l'historique de sa parente, avec la date de la copie. Les événements
//! identiques d'une même famille de fils ne sont donc comptés qu'une fois, à
//! leur date la plus ancienne. Le texte des messages n'est jamais lu.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use releve::{
    Empreinte128, FenetreDebit, Modele, Outil, Plan, PlanSource, PlanValeur, RateLimits, Releve,
    ResetsAt, Semver,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::commun::{
    Humain, Instant, JourCle, Liste, Reponse, Sante, Usage, assembler, dossier_personnel,
    dossiers_de,
};

/// Version du parser Codex (`parser.version`).
pub const PARSER_VERSION: u32 = 1;

/// Modèle supposé des anciens rollouts sans `turn_context`.
const MODELE_PAR_DEFAUT: &str = "gpt-5";

/// Où lire : les dossiers `CODEX_HOME`.
#[derive(Debug, Clone, Default)]
pub struct Emplacements {
    pub racines: Vec<PathBuf>,
}

impl Emplacements {
    /// `$CODEX_HOME` (plusieurs dossiers séparés par des virgules), sinon
    /// `~/.codex`.
    pub fn par_defaut() -> Self {
        let racines = dossiers_de("CODEX_HOME").unwrap_or_else(|| {
            dossier_personnel()
                .map(|h| h.join(".codex"))
                .into_iter()
                .collect()
        });
        Emplacements { racines }
    }

    /// Au moins un dossier de sessions existe.
    pub fn existe(&self) -> bool {
        self.dossiers().any(|d| d.is_dir())
    }

    fn dossiers(&self) -> impl Iterator<Item = PathBuf> {
        self.racines
            .iter()
            .flat_map(|r| [r.join("sessions"), r.join("archived_sessions")])
    }
}

/// Empreinte Codex : 128 premiers bits de
/// SHA-256("maxxer:v1:codex:" + fil d'origine + ":" + cumul total) (AD-17).
pub fn empreinte(fil_origine: &str, cumul_total: u64) -> Empreinte128 {
    let somme = Sha256::digest(format!("maxxer:v1:codex:{fil_origine}:{cumul_total}"));
    let mut out = [0u8; 16];
    out.copy_from_slice(&somme[..16]);
    Empreinte128(out)
}

/// Un relevé par jour UTC, du plus ancien au plus récent.
pub fn lire(emplacements: &Emplacements) -> io::Result<Vec<Releve>> {
    let mut liste = Liste::default();
    for dossier in emplacements.dossiers() {
        liste.ajouter(&dossier, &est_rollout);
    }
    let mut fichiers = std::mem::take(&mut liste.fichiers);
    fichiers.sort();
    // La même session peut exister en clair, compressée et archivée.
    let mut noms = BTreeSet::new();
    fichiers.retain(|f| noms.insert(nom_sans_zst(f)));

    let mut rollouts = Vec::new();
    for f in &fichiers {
        match lire_rollout(f) {
            Ok(r) => rollouts.push(r),
            Err(e) => liste.noter(&e),
        }
    }
    liste.signaler("Codex");
    Ok(agreger(rollouts))
}

fn nom_sans_zst(chemin: &Path) -> String {
    let nom = chemin.file_name().unwrap_or_default().to_string_lossy();
    nom.strip_suffix(".zst").unwrap_or(&nom).to_owned()
}

fn est_rollout(chemin: &Path) -> bool {
    nom_sans_zst(chemin).ends_with(".jsonl")
}

/// Cumul d'un fil : (entrée, cache lu, cache écrit, sortie, réflexion, total).
type Cumul = [u64; 6];

fn cumul(v: &Value) -> Cumul {
    [
        "input_tokens",
        "cached_input_tokens",
        "cache_write_input_tokens",
        "output_tokens",
        "reasoning_output_tokens",
        "total_tokens",
    ]
    .map(|c| v.get(c).and_then(Value::as_u64).unwrap_or(0))
}

struct Jeton {
    instant: Instant,
    total: Cumul,
    delta: Cumul,
    modele: Modele,
}

struct Message {
    instant: Instant,
    /// Cumul de l'événement `token_count` suivant, et rang avant lui : une
    /// copie de fork a la même clé, deux branches différentes non.
    cle: Option<(Cumul, u32)>,
}

#[derive(Default)]
struct Rollout {
    id: String,
    parent: Option<String>,
    sous_agent: bool,
    jetons: Vec<Jeton>,
    messages: Vec<Message>,
    /// Instantanés `rate_limits` et `plan_type`.
    limites: Vec<(Instant, Option<RateLimits>, Option<PlanValeur>)>,
    sante: Sante,
}

fn ouvrir(chemin: &Path) -> io::Result<Box<dyn BufRead>> {
    let fichier = File::open(chemin)?;
    let lecteur: Box<dyn Read> = if chemin.extension().is_some_and(|e| e == "zst") {
        Box::new(zstd::stream::read::Decoder::new(fichier)?)
    } else {
        Box::new(fichier)
    };
    Ok(Box::new(BufReader::new(lecteur)))
}

fn lire_rollout(chemin: &Path) -> io::Result<Rollout> {
    let mut r = Rollout {
        id: nom_sans_zst(chemin),
        ..Rollout::default()
    };
    let compresse = chemin.extension().is_some_and(|e| e == "zst");
    let mut jour: JourCle = Instant::du_fichier(chemin)
        .map(|i| i.jour)
        .unwrap_or((1970, 1, 1));
    let mut jours = BTreeSet::new();
    let mut meta_vue = false;
    let mut precedent: Option<Cumul> = None;
    let mut modele: Option<Modele> = None;
    let mut version: Option<Semver> = None;
    // Messages humains des deux formats : `user_message` (historique classique)
    // et `item_completed` (historique paginé).
    let mut classiques = Vec::new();
    let mut pagines = Vec::new();
    let mut en_attente: Vec<(bool, usize)> = Vec::new();

    let mut lecteur = ouvrir(chemin)?;
    let mut tampon = Vec::new();
    loop {
        tampon.clear();
        match lecteur.read_until(b'\n', &mut tampon) {
            Ok(0) => break,
            Ok(_) => {}
            // Archive tronquée ou abîmée : on garde ce qui a été lu.
            Err(_) if compresse => {
                let s = r.sante.entry(jour).or_default();
                s.lignes_ignorees = s.lignes_ignorees.saturating_add(1);
                jours.insert(jour);
                break;
            }
            Err(e) => return Err(e),
        }
        if tampon.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let ligne: Option<Value> = serde_json::from_slice(&tampon).ok();
        let instant = ligne
            .as_ref()
            .and_then(|v| v.get("timestamp")?.as_str())
            .and_then(Instant::de_rfc3339);
        if let Some(i) = instant {
            jour = i.jour;
        }
        jours.insert(jour);

        let mut lue = false;
        if let Some(v) = ligne.as_ref().filter(|v| v.is_object()) {
            lue = true;
            let charge = v.get("payload").unwrap_or(&Value::Null);
            let texte = |c: &str| charge.get(c).and_then(Value::as_str);
            match v.get("type").and_then(Value::as_str) {
                // Seule la première compte : un fork recopie celle de sa parente.
                Some("session_meta") if !meta_vue => {
                    meta_vue = true;
                    if let Some(id) = texte("id").or_else(|| texte("session_id")) {
                        r.id = id.to_owned();
                    }
                    let source = charge.get("source");
                    let engendre = source
                        .and_then(|s| {
                            s.get("subagent")?
                                .get("thread_spawn")?
                                .get("parent_thread_id")
                        })
                        .and_then(Value::as_str);
                    r.parent = texte("forked_from_id")
                        .or_else(|| texte("parent_thread_id"))
                        .or(engendre)
                        .map(str::to_owned);
                    r.sous_agent = source.is_some_and(|s| {
                        s.get("subagent").is_some() || s.get("internal").is_some()
                    });
                    version = texte("cli_version").and_then(|s| Semver::try_from(s).ok());
                }
                Some("turn_context") => {
                    if let Some(m) = texte("model") {
                        match Modele::try_from(m) {
                            Ok(m) => modele = Some(m),
                            Err(_) => {
                                modele = Modele::try_from("unknown").ok();
                                lue = false;
                            }
                        }
                    }
                }
                Some("event_msg") => match texte("type") {
                    Some("token_count") if instant.is_none() => lue = false,
                    Some("token_count") => {
                        let Some(i) = instant else {
                            continue;
                        };
                        if let Some(limites) = charge.get("rate_limits").filter(|l| l.is_object()) {
                            r.limites.push((i, fenetres(limites), plan(limites)));
                        }
                        let info = charge.get("info");
                        if let Some(total) = info.and_then(|x| x.get("total_token_usage")) {
                            let total = cumul(total);
                            let dernier = info.and_then(|x| x.get("last_token_usage")).map(cumul);
                            // Premier événement du fil, ou cumul reparti de
                            // zéro : seule la dernière réponse est nouvelle.
                            let delta = match precedent {
                                Some(p) if total[5] >= p[5] => {
                                    std::array::from_fn(|k| total[k].saturating_sub(p[k]))
                                }
                                _ => dernier.unwrap_or(total),
                            };
                            precedent = Some(total);
                            // Une répétition sans nouveauté ne sert pas de clé.
                            if delta.iter().any(|&n| n > 0) {
                                for (rang, (pagine, n)) in en_attente.drain(..).enumerate() {
                                    let liste: &mut Vec<Message> = if pagine {
                                        &mut pagines
                                    } else {
                                        &mut classiques
                                    };
                                    liste[n].cle = Some((total, rang as u32));
                                }
                            }
                            if delta.iter().any(|&n| n > 0)
                                && let Some(modele) = modele
                                    .clone()
                                    .or_else(|| Modele::try_from(MODELE_PAR_DEFAUT).ok())
                            {
                                r.jetons.push(Jeton {
                                    instant: i,
                                    total,
                                    delta,
                                    modele,
                                });
                            }
                        }
                    }
                    Some(genre @ ("user_message" | "item_completed")) => {
                        let pagine = genre == "item_completed";
                        let humain = !pagine
                            || charge.get("item").and_then(|x| x.get("type")?.as_str())
                                == Some("UserMessage");
                        if humain && let Some(i) = instant {
                            let liste = if pagine {
                                &mut pagines
                            } else {
                                &mut classiques
                            };
                            en_attente.push((pagine, liste.len()));
                            liste.push(Message {
                                instant: i,
                                cle: None,
                            });
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        let s = r.sante.entry(jour).or_default();
        if lue {
            s.lignes_lues = s.lignes_lues.saturating_add(1);
            s.versions.extend(version.clone());
        } else {
            s.lignes_ignorees = s.lignes_ignorees.saturating_add(1);
        }
    }
    for j in jours {
        let s = r.sante.entry(j).or_default();
        s.fichiers = s.fichiers.saturating_add(1);
    }
    if !r.sous_agent {
        r.messages = if classiques.is_empty() {
            pagines
        } else {
            classiques
        };
    }
    Ok(r)
}

fn fenetres(limites: &Value) -> Option<RateLimits> {
    let fenetre = |nom: &str| -> Option<FenetreDebit> {
        let f = limites.get(nom)?;
        let used_percent = f.get("used_percent")?.as_f64()?;
        let minutes = u32::try_from(f.get("window_minutes")?.as_u64()?).ok()?;
        if !(0.0..=10_000.0).contains(&used_percent) || !(1..=100_000).contains(&minutes) {
            return None;
        }
        let fin = f.get("resets_at")?.as_i64()?;
        let t = time::OffsetDateTime::from_unix_timestamp(fin.checked_add(30)?).ok()?;
        let resets_at = ResetsAt::try_from(format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:00Z",
            t.year(),
            t.month() as u8,
            t.day(),
            t.hour(),
            t.minute()
        ))
        .ok()?;
        Some(FenetreDebit {
            used_percent,
            window_minutes: minutes,
            resets_at,
        })
    };
    let (primary, secondary) = (fenetre("primary"), fenetre("secondary"));
    (primary.is_some() || secondary.is_some()).then_some(RateLimits { primary, secondary })
}

fn plan(limites: &Value) -> Option<PlanValeur> {
    PlanValeur::try_from(limites.get("plan_type")?.as_str()?).ok()
}

/// Remonte les parents connus jusqu'au fil d'origine.
fn origine<'a>(parents: &'a HashMap<String, String>, mut id: &'a str) -> &'a str {
    // Borne : un cycle dans des fichiers abîmés ne doit pas boucler.
    for _ in 0..64 {
        match parents.get(id) {
            Some(p) => id = p,
            None => break,
        }
    }
    id
}

fn agreger(rollouts: Vec<Rollout>) -> Vec<Releve> {
    let parents: HashMap<String, String> = rollouts
        .iter()
        .filter_map(|r| Some((r.id.clone(), r.parent.clone()?)))
        .collect();

    let mut sante = Sante::new();
    let mut jetons: HashMap<(String, Cumul), (Jeton, bool)> = HashMap::new();
    let mut messages: HashMap<(String, Cumul, u32), Instant> = HashMap::new();
    let mut seuls: Vec<(String, Instant)> = Vec::new();
    let mut limites = Vec::new();
    for r in rollouts {
        let famille = origine(&parents, &r.id).to_owned();
        for (j, s) in r.sante {
            let t = sante.entry(j).or_default();
            t.fichiers = t.fichiers.saturating_add(s.fichiers);
            t.lignes_lues = t.lignes_lues.saturating_add(s.lignes_lues);
            t.lignes_ignorees = t.lignes_ignorees.saturating_add(s.lignes_ignorees);
            t.versions.extend(s.versions);
        }
        for jeton in r.jetons {
            let cle = (famille.clone(), jeton.total);
            match jetons.get(&cle) {
                Some((vu, _)) if vu.instant.unix <= jeton.instant.unix => {}
                _ => {
                    jetons.insert(cle, (jeton, r.sous_agent));
                }
            }
        }
        for m in r.messages {
            match m.cle {
                Some((total, rang)) => {
                    let vu = messages
                        .entry((famille.clone(), total, rang))
                        .or_insert(m.instant);
                    if m.instant.unix < vu.unix {
                        *vu = m.instant;
                    }
                }
                None => seuls.push((famille.clone(), m.instant)),
            }
        }
        limites.extend(r.limites);
    }

    let reponses = jetons
        .into_iter()
        .map(|((famille, total), (j, sous_agent))| {
            let [entree, cache_lu, cache_ecrit, sortie, reflexion, _] = j.delta;
            Reponse {
                jour: j.instant.jour,
                heure: Some(j.instant.heure),
                unix: j.instant.unix,
                modele: j.modele,
                usage: Usage {
                    input: entree.saturating_sub(cache_lu),
                    output: sortie,
                    cache_read: cache_lu,
                    cache_write: cache_ecrit,
                    reasoning: reflexion,
                },
                sous_agent,
                empreinte: Some(empreinte(&famille, total[5])),
            }
        });
    let humains: Vec<Humain> = messages
        .into_iter()
        .map(|((famille, _, _), i)| (famille, i))
        .chain(seuls)
        .map(|(session, i)| Humain {
            jour: i.jour,
            instant: Some(i),
            session,
        })
        .collect();

    let mut par_jour = assembler(Outil::Codex, PARSER_VERSION, &sante, reponses, &humains);

    // Dernier instantané de chaque jour.
    limites.sort_by_key(|(i, _, _)| i.unix);
    let mut derniers: BTreeMap<JourCle, (Option<RateLimits>, Option<PlanValeur>)> = BTreeMap::new();
    for (i, fenetres, plan) in limites {
        let d = derniers.entry(i.jour).or_default();
        d.0 = fenetres.or(d.0.take());
        d.1 = plan.or(d.1.take());
    }
    for (jour, (fenetres, plan)) in derniers {
        if let Some(r) = par_jour.get_mut(&jour) {
            r.rate_limits = fenetres;
            r.plan = plan.map(|value| Plan {
                source: PlanSource::CodexRateLimits,
                value,
            });
        }
    }
    par_jour.into_values().collect()
}
