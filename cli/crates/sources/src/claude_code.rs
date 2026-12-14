//! Parser des transcripts Claude Code (`projects/**/*.jsonl`).
//!
//! Tolérant (AD-18) : champs inconnus ignorés, champs absents à zéro, ligne
//! illisible comptée dans `parser.lines_skipped`. Les règles de comptage sont
//! celles du plan de la story 1.1 (Design Notes).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

use releve::{Empreinte128, Modele, Outil, Plan, PlanSource, PlanValeur, Releve, Semver};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::commun::{
    Humain, Instant, JourCle, Liste, Reponse, Sante, Usage, assembler, dossier_personnel,
    dossiers_de,
};

/// Version du parser Claude Code (`parser.version`).
pub const PARSER_VERSION: u32 = 2;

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
        if let Some(dossiers) = dossiers_de("CLAUDE_CONFIG_DIR") {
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
    let mut liste = Liste::default();
    for racine in &emplacements.projets {
        liste.ajouter(racine, &|c| c.extension().is_some_and(|e| e == "jsonl"));
    }
    let mut fichiers = std::mem::take(&mut liste.fichiers);
    fichiers.sort();

    let mut agg = Agregat::default();
    for f in &fichiers {
        // Le dossier des projets peut lui-même être sous un `subagents`.
        let relatif = emplacements
            .projets
            .iter()
            .find_map(|p| f.strip_prefix(p).ok())
            .unwrap_or(f);
        let sous_agent = relatif.components().any(|c| c.as_os_str() == "subagents");
        if let Err(e) = agg.lire_fichier(f, sous_agent) {
            liste.noter(&e);
        }
    }
    liste.signaler("Claude Code");
    let plan = emplacements.config.as_deref().and_then(lire_plan);
    Ok(agg.releves(plan))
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

fn instant(v: &Value) -> Option<Instant> {
    Instant::de_rfc3339(v.get("timestamp")?.as_str()?)
}

fn usage_de(usage: Option<&Value>) -> Usage {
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

#[derive(Default)]
struct Agregat {
    /// Réponses dédupliquées par (message.id, requestId ou vide).
    reponses: HashMap<(String, String), Reponse>,
    /// Réponses sans clé de dédup, comptées chacune une fois.
    reponses_sans_cle: Vec<Reponse>,
    humains: Vec<Humain>,
    humains_vus: HashSet<String>,
    sante: Sante,
}

enum Ligne {
    Vide,
    Illisible,
    Lue(Value),
}

impl Agregat {
    fn lire_fichier(&mut self, chemin: &Path, sous_agent_fichier: bool) -> io::Result<()> {
        let mut lecteur = BufReader::new(File::open(chemin)?);
        let mut lignes = Vec::new();
        let mut tampon = Vec::new();
        loop {
            tampon.clear();
            if lecteur.read_until(b'\n', &mut tampon)? == 0 {
                break;
            }
            // Dernière ligne sans fin de ligne : Claude Code l'écrit peut-être encore.
            let inachevee = tampon.last() != Some(&b'\n');
            let texte = match std::str::from_utf8(&tampon) {
                Ok(t) => t.trim(),
                Err(_) if inachevee => break,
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
                Err(_) if inachevee => break,
                _ => lignes.push(Ligne::Illisible),
            }
        }

        // Rattachement de chaque ligne à un jour : le sien, sinon celui de la
        // ligne datée précédente, sinon de la suivante. Un fichier sans aucune
        // date n'est rattaché à rien : sa date de modification changerait de jour.
        let propres: Vec<Option<Instant>> = lignes
            .iter()
            .map(|l| match l {
                Ligne::Lue(v) => instant(v),
                _ => None,
            })
            .collect();
        let Some(mut courant) = propres.iter().flatten().next().map(|i| i.jour) else {
            return Ok(());
        };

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
                    } else {
                        s.lignes_ignorees = s.lignes_ignorees.saturating_add(1);
                    }
                    if let Some(ver) = v
                        .get("version")
                        .and_then(Value::as_str)
                        .and_then(|s| Semver::try_from(s).ok())
                    {
                        s.versions.insert(ver);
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

    /// Traite une ligne JSON. Rend `false` si son format n'est pas reconnu : type
    /// absent, modèle refusé, ou réponse sans ses compteurs de tokens (comptée
    /// quand même, les compteurs absents valant zéro).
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
                let Some(modele) = modele_de(modele) else {
                    return false;
                };
                let brut = message.and_then(|m| m.get("usage"));
                let reconnu = ["input_tokens", "output_tokens"]
                    .iter()
                    .all(|c| brut.and_then(|u| u.get(c)).is_some_and(Value::is_u64));
                let usage = usage_de(brut);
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
                match id {
                    Some(id) => {
                        // Sans `requestId`, l'identifiant du message suffit à
                        // reconnaître les lignes d'une même réponse.
                        let cle = (id.to_owned(), req.unwrap_or_default().to_owned());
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
                                let e = req.map(|req| empreinte(id, req));
                                self.reponses.insert(
                                    cle,
                                    Reponse {
                                        empreinte: e,
                                        ..reponse
                                    },
                                );
                            }
                        }
                    }
                    None => self.reponses_sans_cle.push(reponse),
                }
                reconnu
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
            Some(_) => true,
            None => false,
        }
    }

    fn releves(self, plan: Option<Plan>) -> Vec<Releve> {
        let reponses = self.reponses.into_values().chain(self.reponses_sans_cle);
        let par_jour = assembler(
            Outil::ClaudeCode,
            PARSER_VERSION,
            &self.sante,
            reponses,
            &self.humains,
        );
        par_jour
            .into_values()
            .map(|mut r| {
                r.plan = plan.clone();
                r
            })
            .collect()
    }
}

/// Modèle au motif du contrat. Les identifiants Bedrock (ARN) et Vertex
/// (`claude-…@date`) sont ramenés au nom du modèle ; un ARN sans nom, qui porte
/// un numéro de compte, devient `unknown`.
fn modele_de(brut: &str) -> Option<Modele> {
    let arn = brut.starts_with("arn:");
    if !arn && let Ok(m) = Modele::try_from(brut) {
        return Some(m);
    }
    // `claude-` en début de nom : après un séparateur, pas au milieu d'un mot.
    let dernier = brut.rsplit('/').next().unwrap_or(brut);
    let debut = dernier
        .match_indices("claude-")
        .map(|(i, _)| i)
        .find(|i| *i == 0 || dernier.as_bytes()[i - 1] == b'.');
    match debut {
        Some(i) if arn || brut.contains(['/', '@']) => {
            let mut nom = dernier[i..].replace('@', "-");
            // Révision Bedrock : `-v1:0`.
            if let Some((base, suffixe)) = nom.rsplit_once("-v")
                && !suffixe.is_empty()
                && suffixe.bytes().all(|c| c.is_ascii_digit() || c == b':')
            {
                nom = base.to_owned();
            }
            Modele::try_from(nom).ok()
        }
        _ if arn => Modele::try_from("unknown").ok(),
        _ => None,
    }
}

/// Débuts des textes que Claude Code écrit lui-même dans des lignes `user`.
const AUTOMATIQUES: [&str; 8] = [
    "<task-notification>",
    "<local-command-stdout>",
    "<local-command-stderr>",
    "<local-command-caveat>",
    "<bash-stdout>",
    "<bash-stderr>",
    "<system-reminder>",
    "[Request interrupted by user",
];

/// Message tapé par l'humain : `user` hors sous-agent, hors méta, hors résumé
/// de compaction, dont le contenu est une chaîne ou contient un bloc `text`,
/// `image` ou `document` et aucun `tool_result`. `origin.kind` tranche quand il
/// existe ; sinon, seul le début du texte est comparé à [`AUTOMATIQUES`]. Le
/// texte n'est jamais copié.
fn est_humain(v: &Value, sous_agent_fichier: bool) -> bool {
    let vrai = |cle: &str| v.get(cle).and_then(Value::as_bool).unwrap_or(false);
    if sous_agent_fichier || vrai("isSidechain") || vrai("isMeta") || vrai("isCompactSummary") {
        return false;
    }
    let texte = match v.get("message").and_then(|m| m.get("content")) {
        Some(Value::String(s)) => s.as_str(),
        Some(Value::Array(blocs)) => {
            let type_ = |b: &Value| b.get("type").and_then(Value::as_str).map(str::to_owned);
            let types: Vec<String> = blocs.iter().filter_map(type_).collect();
            if types.iter().any(|t| t == "tool_result")
                || !types
                    .iter()
                    .any(|t| ["text", "image", "document"].contains(&t.as_str()))
            {
                return false;
            }
            blocs
                .iter()
                .find_map(|b| b.get("text").and_then(Value::as_str))
                .unwrap_or("")
        }
        _ => return false,
    };
    match v
        .get("origin")
        .and_then(|o| o.get("kind"))
        .and_then(Value::as_str)
    {
        Some(origine) => origine == "human",
        None => {
            let texte = texte.trim_start();
            !AUTOMATIQUES.iter().any(|a| texte.starts_with(a))
        }
    }
}
