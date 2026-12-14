//! Tests du parser Claude Code sur fixtures synthétiques (jamais de vrais transcripts).
//!
//! Fixture `nominal` (Claude Code 2.1.309 dans proj-a, 2.1.335 dans proj-b et
//! son sous-agent). Totaux attendus, comptés à la main :
//!
//! 2026-11-20 — réponses msg_001 (vue 3 fois : 2 dans s1, 1 rejouée dans s2),
//!   msg_002, msg_004 en opus ; msg_003 en sonnet ; `<synthetic>` ignoré.
//!   opus : input 100+20+1=121, output 50+30+2=82, cache_read 1000+1100+4=2104,
//!   cache_write 10+0+3=13, reasoning 1, 3 messages. sonnet : 5/7/0/0/0, 1.
//!   Humains : s1 09:00:00, 09:00:15, 09:03:15, 14:00:00 ; s2 23:59:58 → 5
//!   (tool_result et isMeta exclus). Heures : 9h → 3 humains, 3 assistants,
//!   2 minutes actives ; 14h → 1/0/1 ; 23h → 1/1/1. Écarts s1 : 15 s, 180 s,
//!   4 h 45 → s10_to_60s, m1_to_5m, gt_30m. Lignes : 12 (s1) + 3 (s2) = 15,
//!   2 fichiers, versions 2.1.309 et 2.1.335, 4 empreintes.
//! 2026-11-21 — msg_005 (2 lignes, usage max : output 25, reasoning 5) en opus ;
//!   msg_006 en haiku, sous-agent. Humains s2 00:00:03 et 00:00:12 (écart 9 s →
//!   lt_10s) ; l'écart 23:59:58 → 00:00:03 franchit le jour et n'est pas compté ;
//!   le prompt du sous-agent n'est pas humain. Lignes : 4 (s2) + 2 (agent) = 6,
//!   2 fichiers, version 2.1.335, 2 empreintes.

use std::path::PathBuf;

use releve::{Outil, PlanSource, Releve};
use sources::claude_code::{self, Emplacements, PARSER_VERSION};

fn fixture(nom: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/claude_code")
        .join(nom)
}

fn lire(nom: &str) -> Vec<Releve> {
    let d = fixture(nom);
    claude_code::lire(&Emplacements {
        projets: vec![d.join("projects")],
        config: Some(d.join(".claude.json")),
    })
    .expect("lecture des fixtures")
}

fn jour<'a>(releves: &'a [Releve], j: &str) -> &'a Releve {
    releves
        .iter()
        .find(|r| r.day.as_str() == j)
        .unwrap_or_else(|| panic!("relevé du {j} absent"))
}

fn modele(r: &Releve, nom: &str) -> (u64, u64, u64, u64, u64, u32) {
    let m = r
        .models
        .iter()
        .find(|m| m.model.as_str() == nom)
        .unwrap_or_else(|| panic!("modèle {nom} absent"));
    (
        m.input_tokens,
        m.output_tokens,
        m.cache_read_tokens,
        m.cache_write_tokens,
        m.reasoning_tokens,
        m.assistant_messages,
    )
}

fn versions(r: &Releve) -> Vec<&str> {
    r.tool_versions.iter().map(|v| v.as_str()).collect()
}

/// Critère 2 : cumuls par jour UTC et par modèle, chaque message compté une fois.
#[test]
fn critere_2_totaux_exacts_et_dedupliques() {
    let r = lire("nominal");
    assert_eq!(r.len(), 2);
    assert!(r.iter().all(|r| r.tool == Outil::ClaudeCode));

    let j1 = jour(&r, "2026-11-20");
    assert_eq!(j1.models.len(), 2);
    assert_eq!(modele(j1, "claude-opus-4-5"), (121, 82, 2104, 13, 1, 3));
    assert_eq!(modele(j1, "claude-sonnet-4-5"), (5, 7, 0, 0, 0, 1));
    assert_eq!(j1.assistant_messages, 4);
    assert_eq!(j1.subagent_messages, 0);
    assert_eq!(j1.fingerprints.new.len(), 4);

    let j2 = jour(&r, "2026-11-21");
    assert_eq!(j2.models.len(), 2);
    assert_eq!(modele(j2, "claude-opus-4-5"), (10, 25, 0, 0, 5, 1));
    assert_eq!(modele(j2, "claude-haiku-4-5"), (7, 8, 0, 0, 0, 1));
    assert_eq!(j2.assistant_messages, 2);
    assert_eq!(j2.subagent_messages, 1);
    assert_eq!(j2.fingerprints.new.len(), 2);
}

/// Santé du parser et versions sur deux versions de Claude Code (critères 1 et 3).
#[test]
fn sante_et_versions_nominal() {
    let r = lire("nominal");
    let j1 = jour(&r, "2026-11-20");
    assert_eq!(j1.parser.version, PARSER_VERSION);
    assert_eq!(
        (
            j1.parser.files_read,
            j1.parser.lines_parsed,
            j1.parser.lines_skipped
        ),
        (2, 15, 0)
    );
    assert_eq!(versions(j1), ["2.1.309", "2.1.335"]);
    let j2 = jour(&r, "2026-11-21");
    assert_eq!(
        (
            j2.parser.files_read,
            j2.parser.lines_parsed,
            j2.parser.lines_skipped
        ),
        (2, 6, 0)
    );
    assert_eq!(versions(j2), ["2.1.335"]);
    let plan = j1.plan.as_ref().expect("indice de plan");
    assert_eq!(plan.source, PlanSource::ClaudeOauth);
    assert_eq!(plan.value.as_str(), "default_claude_max_20x");
    assert!(r.iter().all(|r| r.rate_limits.is_none()));
}

/// Critère 6 : rythme humain par heure et écarts, sans horodatage par message.
#[test]
fn critere_6_rythme_humain() {
    let r = lire("nominal");
    let j1 = jour(&r, "2026-11-20");
    assert_eq!((j1.human_messages, j1.assistant_messages), (5, 4));
    for (h, heure) in j1.hours.iter().enumerate() {
        let attendu = match h {
            9 => (3, 3, 2),
            14 => (1, 0, 1),
            23 => (1, 1, 1),
            _ => (0, 0, 0),
        };
        assert_eq!(
            (
                heure.human_messages,
                heure.assistant_messages,
                heure.active_minutes
            ),
            attendu,
            "heure {h}"
        );
    }
    let g = j1.human_gaps;
    assert_eq!(
        (g.lt_10s, g.s10_to_60s, g.m1_to_5m, g.m5_to_30m, g.gt_30m),
        (0, 1, 1, 0, 1)
    );

    let j2 = jour(&r, "2026-11-21");
    assert_eq!((j2.human_messages, j2.assistant_messages), (2, 2));
    assert_eq!(
        (
            j2.hours[0].human_messages,
            j2.hours[0].assistant_messages,
            j2.hours[0].active_minutes
        ),
        (2, 2, 1)
    );
    let g = j2.human_gaps;
    assert_eq!(
        (g.lt_10s, g.s10_to_60s, g.m1_to_5m, g.m5_to_30m, g.gt_30m),
        (1, 0, 0, 0, 0)
    );
}

/// Critère 3 : champs inconnus ignorés, champs absents à zéro, ligne illisible comptée.
#[test]
fn critere_3_format_inconnu_tolere() {
    let r = lire("tolerance");
    assert_eq!(r.len(), 1);
    let j = &r[0];
    assert_eq!(j.day.as_str(), "2026-11-22");
    assert_eq!(modele(j, "claude-opus-4-5"), (3, 0, 0, 0, 0, 2));
    assert_eq!(j.parser.version, PARSER_VERSION);
    assert_eq!(
        (
            j.parser.files_read,
            j.parser.lines_parsed,
            j.parser.lines_skipped
        ),
        // t1 n'a pas d'`output_tokens`, t2 pas d'`usage` : comptées, mais signalées.
        (1, 0, 3)
    );
    assert_eq!(versions(j), ["2.1.400"]);
    assert!(j.plan.is_none(), "pas de .claude.json dans cette fixture");
}

/// Matrice : un modèle hors motif rend la ligne ignorée, sans compter ses tokens.
#[test]
fn modele_hors_motif_ignore() {
    let r = lire("modele_invalide");
    let j = &r[0];
    assert_eq!(j.models.len(), 1);
    assert_eq!(modele(j, "claude-opus-4-5"), (1, 1, 0, 0, 0, 1));
    assert_eq!(j.assistant_messages, 1);
    assert_eq!((j.parser.lines_parsed, j.parser.lines_skipped), (1, 1));
}

/// Critère 5 : même empreinte sur deux machines, 128 bits en hex minuscule.
#[test]
fn critere_5_empreintes_comparables_entre_machines() {
    let a = lire("machine_a");
    let b = lire("machine_b");
    let fa = &a[0].fingerprints.new;
    let fb = &b[0].fingerprints.new;
    let partage = claude_code::empreinte("msg_shared", "req_shared");
    assert!(fa.contains(&partage) && fb.contains(&partage));
    let communes: Vec<_> = fa.iter().filter(|e| fb.contains(e)).collect();
    assert_eq!(communes, [&partage]);

    let hex = partage.to_string();
    assert_eq!(hex.len(), 32);
    assert!(
        hex.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    );
    // SHA-256("maxxer:v1:claude_code:msg_shared:req_shared"), 16 premiers octets.
    use sha2::{Digest, Sha256};
    let somme = Sha256::digest(b"maxxer:v1:claude_code:msg_shared:req_shared");
    assert_eq!(partage.0, somme[..16]);
    // Vecteur fixe, à partager avec toute autre implémentation.
    assert_eq!(hex, "d953b9527e3a4a553c87d10936befcb0");
    // Triées et uniques.
    assert!(fa.windows(2).all(|p| p[0] < p[1]));
}

/// Pas de dossier : aucun relevé, aucune erreur.
#[test]
fn dossier_absent() {
    let r = claude_code::lire(&Emplacements {
        projets: vec![fixture("inexistant").join("projects")],
        config: None,
    })
    .unwrap();
    assert!(r.is_empty());
}

/// Transcripts écrits par le test, sous un dossier temporaire.
struct Temp(PathBuf);

impl Temp {
    fn nouveau(nom: &str) -> Temp {
        let d = std::env::temp_dir().join(format!("maxxer-claude-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Temp(d)
    }
    fn ecrire(&self, chemin: &str, texte: &str) {
        let c = self.0.join(chemin);
        std::fs::create_dir_all(c.parent().unwrap()).unwrap();
        std::fs::write(c, texte).unwrap();
    }
    fn lire(&self, racine: &str) -> Vec<Releve> {
        claude_code::lire(&Emplacements {
            projets: vec![self.0.join(racine)],
            config: None,
        })
        .unwrap()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Réponse `id` ; `req` vide : pas de `requestId`.
fn reponse(quand: &str, id: &str, req: &str, modele: &str, sortie: u64, extra: &str) -> String {
    let req = if req.is_empty() {
        String::new()
    } else {
        format!(r#""requestId":"{req}","#)
    };
    format!(
        r#"{{"type":"assistant","timestamp":"{quand}",{req}{extra}"message":{{"id":"{id}","model":"{modele}","usage":{{"input_tokens":1,"output_tokens":{sortie}}}}}}}"#
    ) + "\n"
}

fn humain(quand: &str, uuid: &str, contenu: &str, extra: &str) -> String {
    format!(
        r#"{{"type":"user","timestamp":"{quand}","uuid":"{uuid}","sessionId":"s",{extra}"message":{{"content":{contenu}}}}}"#
    ) + "\n"
}

const OPUS: &str = "claude-opus-4-5";

#[test]
fn copies_a_cheval_sur_minuit() {
    let t = Temp::nouveau("minuit");
    t.ecrire(
        "p/a.jsonl",
        &reponse("2026-11-21T00:00:01Z", "m", "r", OPUS, 9, ""),
    );
    t.ecrire(
        "p/b.jsonl",
        &reponse("2026-11-20T23:59:59Z", "m", "r", OPUS, 2, ""),
    );
    let r = t.lire("p");
    let j = jour(&r, "2026-11-20");
    assert_eq!(modele(j, OPUS), (1, 9, 0, 0, 0, 1));
    assert_eq!(j.hours[23].assistant_messages, 1);
    assert_eq!(jour(&r, "2026-11-21").assistant_messages, 0);
}

#[test]
fn ligne_sans_date_en_debut_de_fichier() {
    let t = Temp::nouveau("debut");
    let texte = "{\"type\":\"summary\"}\n".to_owned()
        + &reponse("2026-11-20T10:00:00Z", "m", "r", OPUS, 1, "");
    t.ecrire("p/a.jsonl", &texte);
    let r = t.lire("p");
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].day.as_str(), "2026-11-20");
    assert_eq!(r[0].parser.lines_parsed, 2);
}

#[test]
fn fichier_sans_aucune_date_ni_date_impossible() {
    let t = Temp::nouveau("sans-date");
    t.ecrire("p/a.jsonl", "{\"type\":\"summary\"}\n");
    // Hors du calendrier une fois en UTC, et avant ce que le serveur accepte.
    for (nom, date) in [
        ("b", "9999-12-31T23:59:59-01:00"),
        ("c", "1970-01-01T00:00:00Z"),
    ] {
        t.ecrire(
            &format!("p/{nom}.jsonl"),
            &reponse(date, nom, "r", OPUS, 1, ""),
        );
    }
    assert!(t.lire("p").is_empty());
}

#[test]
fn resumes_de_compaction_et_sidechain_hors_sous_dossier() {
    let t = Temp::nouveau("sidechain");
    let lateral = r#""isSidechain":true,"#;
    let texte = humain("2026-11-20T10:00:00Z", "1", "\"x\"", "")
        + &humain(
            "2026-11-20T10:00:01Z",
            "2",
            "\"x\"",
            r#""isCompactSummary":true,"#,
        )
        + &humain("2026-11-20T10:00:02Z", "3", "\"x\"", lateral)
        + &reponse("2026-11-20T10:00:03Z", "m", "r", OPUS, 1, lateral);
    t.ecrire("p/a.jsonl", &texte);
    let r = t.lire("p");
    assert_eq!((r[0].human_messages, r[0].subagent_messages), (1, 1));
}

#[test]
fn message_humain_rejoue_dans_une_autre_session() {
    let t = Temp::nouveau("rejoue");
    let ligne = humain("2026-11-20T10:00:00Z", "u", "\"x\"", "");
    t.ecrire("p/a.jsonl", &ligne);
    t.ecrire("p/b.jsonl", &ligne);
    let r = t.lire("p");
    assert_eq!((r[0].human_messages, r[0].human_gaps.lt_10s), (1, 0));
}

#[test]
fn messages_automatiques_non_comptes() {
    let t = Temp::nouveau("automatiques");
    let mut texte = String::new();
    for (i, (contenu, extra, compte)) in [
        (r#""bonjour""#, "", true),
        (r#""<command-name>/x</command-name>""#, "", true),
        (r#"[{"type":"image"}]"#, "", true),
        (
            r#""<task-notification>""#,
            r#""origin":{"kind":"human"},"#,
            true,
        ),
        (
            r#""bonjour""#,
            r#""origin":{"kind":"task-notification"},"#,
            false,
        ),
        (r#""<task-notification>x""#, "", false),
        (r#""<local-command-stdout>x""#, "", false),
        (
            r#"[{"type":"text","text":"[Request interrupted by user]"}]"#,
            "",
            false,
        ),
        (
            r#"[{"type":"tool_result"},{"type":"text","text":"x"}]"#,
            "",
            false,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let heure = if compte { 10 } else { 11 };
        let quand = format!("2026-11-20T{heure}:{i:02}:00Z");
        texte += &humain(&quand, &i.to_string(), contenu, extra);
    }
    t.ecrire("p/a.jsonl", &texte);
    let r = t.lire("p");
    assert_eq!(r[0].hours[10].human_messages, 4);
    assert_eq!(r[0].hours[11].human_messages, 0);
}

#[test]
fn reponses_sans_request_id() {
    let t = Temp::nouveau("sans-req");
    let sans_id = r#"{"type":"assistant","timestamp":"2026-11-20T10:00:00Z","message":{"model":"claude-opus-4-5","usage":{"input_tokens":1,"output_tokens":3}}}"#;
    let texte = reponse("2026-11-20T10:00:00Z", "m1", "", OPUS, 5, "")
        + &reponse("2026-11-20T10:00:01Z", "m1", "", OPUS, 8, "")
        + &reponse("2026-11-20T10:00:02Z", "m2", "", OPUS, 1, "")
        + &format!("{sans_id}\n{sans_id}\n");
    t.ecrire("p/a.jsonl", &texte);
    let r = t.lire("p");
    assert_eq!(modele(&r[0], OPUS), (4, 15, 0, 0, 0, 4));
    assert!(r[0].fingerprints.new.is_empty());
}

#[test]
fn modeles_bedrock_et_vertex() {
    let t = Temp::nouveau("bedrock");
    let mut texte = String::new();
    for (i, m) in [
        "arn:aws:bedrock:eu-west-1:123456789012:inference-profile/eu.anthropic.claude-sonnet-4-5-20250929-v1:0",
        "claude-sonnet-4-5@20250929",
        "arn:aws:bedrock:eu-west-1:123456789012:application-inference-profile/a1b2c3",
        "eu.anthropic.claude-haiku-4-5-v1:0",
    ]
    .iter()
    .enumerate()
    {
        texte += &reponse("2026-11-20T10:00:00Z", &i.to_string(), "r", m, 1, "");
    }
    t.ecrire("p/a.jsonl", &texte);
    let r = t.lire("p");
    let noms: Vec<(&str, u32)> = r[0]
        .models
        .iter()
        .map(|m| (m.model.as_str(), m.assistant_messages))
        .collect();
    assert_eq!(
        noms,
        [
            ("claude-sonnet-4-5-20250929", 2),
            ("eu.anthropic.claude-haiku-4-5-v1:0", 1),
            ("unknown", 1)
        ]
    );
    assert_eq!(r[0].parser.lines_skipped, 0);
}

#[test]
fn derniere_ligne_en_cours_d_ecriture() {
    let t = Temp::nouveau("inachevee");
    let complete = reponse("2026-11-20T10:00:00Z", "m", "r", OPUS, 1, "");
    t.ecrire("p/a.jsonl", &format!("{complete}{{\"type\":\"assis"));
    assert_eq!(t.lire("p")[0].parser.lines_skipped, 0);
    t.ecrire("p/a.jsonl", &format!("{complete}{{\"type\":\"assis\n"));
    assert_eq!(t.lire("p")[0].parser.lines_skipped, 1);
    t.ecrire("p/a.jsonl", &format!("{complete}{{\"sans\":\"type\"}}\n"));
    assert_eq!(t.lire("p")[0].parser.lines_skipped, 1);
}

#[test]
fn dossier_parent_nomme_subagents() {
    let t = Temp::nouveau("parent");
    let ligne = humain("2026-11-20T10:00:00Z", "u", "\"x\"", "");
    t.ecrire("subagents/projects/p/a.jsonl", &ligne);
    assert_eq!(t.lire("subagents/projects")[0].human_messages, 1);
}

#[cfg(unix)]
#[test]
fn liens_symboliques_suivis_sans_boucle_ni_doublon() {
    use std::os::unix::fs::symlink;
    let t = Temp::nouveau("liens");
    let ligne = |id| reponse("2026-11-20T10:00:00Z", id, "r", OPUS, 1, "");
    t.ecrire("ailleurs/a.jsonl", &ligne("a"));
    t.ecrire("p/q/b.jsonl", &ligne("b"));
    symlink(t.0.join("ailleurs"), t.0.join("p/lien")).unwrap();
    symlink(t.0.join("p"), t.0.join("p/q/boucle")).unwrap();
    symlink(t.0.join("p/q/b.jsonl"), t.0.join("p/c.jsonl")).unwrap();
    symlink(t.0.join("absent"), t.0.join("p/mort.jsonl")).unwrap();
    let r = t.lire("p");
    assert_eq!((r[0].assistant_messages, r[0].parser.files_read), (2, 2));
}
