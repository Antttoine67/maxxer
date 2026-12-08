//! Tests du parser Codex sur des rollouts synthétiques (story 1.2).

use std::fs;
use std::path::PathBuf;

use releve::{Outil, PlanSource, Releve};
use sources::codex::{self, Emplacements, empreinte};

struct Temp(PathBuf);

impl Temp {
    fn nouveau(nom: &str) -> Self {
        let d = std::env::temp_dir().join(format!("maxxer-codex-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("sessions/2026/11/20")).unwrap();
        fs::create_dir_all(d.join("archived_sessions")).unwrap();
        Temp(d)
    }

    fn ecrire(&self, chemin: &str, lignes: &[String]) {
        let texte = lignes.join("\n") + "\n";
        let octets = if chemin.ends_with(".zst") {
            zstd::stream::encode_all(texte.as_bytes(), 0).unwrap()
        } else {
            texte.into_bytes()
        };
        fs::write(self.0.join(chemin), octets).unwrap();
    }

    fn lire(&self) -> Vec<Releve> {
        codex::lire(&Emplacements {
            racines: vec![self.0.clone()],
        })
        .unwrap()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ligne(quand: &str, genre: &str, charge: &str) -> String {
    format!(r#"{{"timestamp":"{quand}","type":"{genre}","payload":{charge}}}"#)
}

fn meta(quand: &str, id: &str, extra: &str) -> String {
    ligne(
        quand,
        "session_meta",
        &format!(r#"{{"id":"{id}","cli_version":"0.80.0"{extra}}}"#),
    )
}

fn contexte(quand: &str) -> String {
    ligne(quand, "turn_context", r#"{"model":"gpt-5-codex"}"#)
}

fn humain(quand: &str) -> String {
    ligne(
        quand,
        "event_msg",
        r#"{"type":"user_message","message":"secret"}"#,
    )
}

/// `total` et `dernier` : (entrée, cache, sortie, réflexion).
fn jetons(quand: &str, total: [u64; 4], dernier: [u64; 4]) -> String {
    let u = |[e, c, s, r]: [u64; 4]| {
        format!(
            r#"{{"input_tokens":{e},"cached_input_tokens":{c},"output_tokens":{s},"reasoning_output_tokens":{r},"total_tokens":{}}}"#,
            e + s
        )
    };
    ligne(
        quand,
        "event_msg",
        &format!(
            r#"{{"type":"token_count","info":{{"total_token_usage":{},"last_token_usage":{}}},"rate_limits":{{"primary":{{"used_percent":12.5,"window_minutes":300,"resets_at":1795170000}},"secondary":null,"plan_type":"plus"}}}}"#,
            u(total),
            u(dernier)
        ),
    )
}

fn parente(q: [&str; 6]) -> Vec<String> {
    vec![
        meta(q[0], "parente", ""),
        contexte(q[1]),
        humain(q[2]),
        jetons(q[3], [100, 40, 10, 2], [100, 40, 10, 2]),
        // Répétition sans nouveauté : ne compte pas.
        jetons(q[3], [100, 40, 10, 2], [100, 40, 10, 2]),
        humain(q[4]),
        jetons(q[5], [300, 140, 30, 5], [200, 100, 20, 3]),
    ]
}

const DATES: [&str; 6] = [
    "2026-11-20T09:00:00.000Z",
    "2026-11-20T09:00:01.000Z",
    "2026-11-20T09:00:02.000Z",
    "2026-11-20T09:00:10.000Z",
    "2026-11-20T09:05:00.000Z",
    "2026-11-20T09:05:09.000Z",
];

fn compteurs(r: &Releve) -> (u64, u64, u64, u64, u32) {
    let m = &r.models[0];
    assert_eq!(m.model.as_str(), "gpt-5-codex");
    (
        m.input_tokens,
        m.output_tokens,
        m.cache_read_tokens,
        m.reasoning_tokens,
        m.assistant_messages,
    )
}

#[test]
fn deltas_du_cumul_limites_et_plan() {
    let t = Temp::nouveau("deltas");
    t.ecrire("sessions/2026/11/20/rollout-a.jsonl", &parente(DATES));
    let r = t.lire();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].tool, Outil::Codex);
    // Entrée hors cache : 300 − 140.
    assert_eq!(compteurs(&r[0]), (160, 30, 140, 5, 2));
    assert_eq!((r[0].human_messages, r[0].subagent_messages), (2, 0));
    assert_eq!(r[0].tool_versions[0].as_str(), "0.80.0");
    assert!(r[0].fingerprints.new.contains(&empreinte("parente", 110)));
    let plan = r[0].plan.as_ref().unwrap();
    assert_eq!(plan.source, PlanSource::CodexRateLimits);
    assert_eq!(plan.value.as_str(), "plus");
    let fenetre = r[0].rate_limits.as_ref().unwrap();
    assert_eq!(fenetre.primary.as_ref().unwrap().window_minutes, 300);
    assert!(fenetre.secondary.is_none());
}

#[test]
fn fork_compresse_et_archive_comptes_une_fois() {
    let t = Temp::nouveau("fork");
    t.ecrire("sessions/2026/11/20/rollout-a.jsonl.zst", &parente(DATES));
    // La même session aussi dans les archives.
    t.ecrire("archived_sessions/rollout-a.jsonl", &parente(DATES));
    // Un fork recopie la parente à la date de la copie, puis continue.
    let mut fork = vec![meta(
        "2026-11-21T08:00:00.000Z",
        "fork",
        r#","forked_from_id":"parente""#,
    )];
    fork.extend(parente(["2026-11-21T08:00:00.000Z"; 6]));
    fork.push(humain("2026-11-21T08:01:00.000Z"));
    fork.push(jetons(
        "2026-11-21T08:01:30.000Z",
        [350, 150, 45, 5],
        [50, 10, 15, 0],
    ));
    t.ecrire("sessions/2026/11/20/rollout-b.jsonl", &fork);

    let r = t.lire();
    assert_eq!(r.len(), 2);
    assert_eq!(compteurs(&r[0]), (160, 30, 140, 5, 2));
    assert_eq!(r[0].human_messages, 2);
    assert_eq!(compteurs(&r[1]), (40, 15, 10, 0, 1));
    assert_eq!(r[1].human_messages, 1);
}

#[test]
fn sous_agent_sans_message_humain_et_lignes_abimees() {
    let t = Temp::nouveau("agent");
    t.ecrire(
        "sessions/2026/11/20/rollout-c.jsonl",
        &[
            meta(
                DATES[0],
                "agent",
                r#","source":{"subagent":{"thread_spawn":{"parent_thread_id":"x","depth":1}}}"#,
            ),
            contexte(DATES[1]),
            humain(DATES[2]),
            "pas du json".to_owned(),
            // Premier événement avec un cumul hérité : seul le dernier compte.
            jetons(DATES[3], [900, 0, 90, 0], [10, 0, 5, 0]),
        ],
    );
    let r = t.lire();
    assert_eq!(compteurs(&r[0]), (10, 5, 0, 0, 1));
    assert_eq!((r[0].human_messages, r[0].subagent_messages), (0, 1));
    assert_eq!(r[0].parser.lines_skipped, 1);
}

#[test]
fn sans_codex() {
    let e = Emplacements {
        racines: vec![PathBuf::from("/nulle/part")],
    };
    assert!(!e.existe());
    assert!(codex::lire(&e).unwrap().is_empty());
}
