//! Tests du parser Antigravity sur une base synthétique.

use std::fs;
use std::path::PathBuf;

use releve::Outil;
use rusqlite::{Connection, params};
use sources::antigravity::{self, Emplacements, empreinte};

fn varint(mut n: u64, out: &mut Vec<u8>) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

fn entier(champ: u64, n: u64) -> Vec<u8> {
    let mut out = Vec::new();
    varint(champ << 3, &mut out);
    varint(n, &mut out);
    out
}

fn octets(champ: u64, contenu: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    varint(champ << 3 | 2, &mut out);
    varint(contenu.len() as u64, &mut out);
    out.extend_from_slice(contenu);
    out
}

/// 2026-11-20T09:00:00Z.
const NEUF_HEURES: u64 = 1_795_165_200;

fn generation(id: &str, secondes: Option<u64>) -> Vec<u8> {
    let usage = [
        entier(1, 1298),
        entier(2, 100),
        entier(3, 30),
        entier(5, 500),
        entier(9, 10),
        entier(10, 20),
        octets(11, id.as_bytes()),
    ]
    .concat();
    let mut chat = [octets(4, &usage), octets(19, b"gemini-3-flash")].concat();
    if let Some(s) = secondes {
        chat.extend(octets(9, &octets(4, &entier(1, s))));
    }
    octets(1, &chat)
}

#[test]
fn tokens_dates_dedup_et_messages_humains() {
    let racine: PathBuf =
        std::env::temp_dir().join(format!("maxxer-antigravity-{}", std::process::id()));
    let _ = fs::remove_dir_all(&racine);
    fs::create_dir_all(&racine).unwrap();
    let base = Connection::open(racine.join("conversation.db")).unwrap();
    base.execute_batch(
        "CREATE TABLE gen_metadata (idx integer, data blob);
         CREATE TABLE steps (idx integer, step_type integer, metadata blob);",
    )
    .unwrap();
    let generations = [
        generation("r1", Some(NEUF_HEURES + 10)),
        // Même réponse écrite deux fois.
        generation("r1", Some(NEUF_HEURES + 10)),
        // Sans date : elle vient de l'étape.
        generation("r2", None),
        vec![0xff, 0xff],
    ];
    for (i, d) in generations.iter().enumerate() {
        base.execute(
            "INSERT INTO gen_metadata VALUES (?1, ?2)",
            params![i as i64, d],
        )
        .unwrap();
    }
    let date = |s| octets(1, &entier(1, s));
    let etapes = [
        (14, date(NEUF_HEURES)),
        (14, date(NEUF_HEURES + 120)),
        (
            15,
            [date(NEUF_HEURES + 130), octets(9, &octets(11, b"r2"))].concat(),
        ),
    ];
    for (i, (genre, meta)) in etapes.iter().enumerate() {
        base.execute(
            "INSERT INTO steps VALUES (?1, ?2, ?3)",
            params![i as i64, genre, meta],
        )
        .unwrap();
    }
    drop(base);

    let r = antigravity::lire(&Emplacements {
        conversations: vec![racine.clone()],
    })
    .unwrap();
    fs::remove_dir_all(&racine).unwrap();

    // La génération illisible est rattachée à la date du fichier.
    let r = r.iter().find(|r| r.day.as_str() == "2026-11-20").unwrap();
    assert_eq!(r.tool, Outil::Antigravity);
    let m = &r.models[0];
    assert_eq!(m.model.as_str(), "gemini-3-flash");
    assert_eq!(
        (
            m.input_tokens,
            m.output_tokens,
            m.cache_read_tokens,
            m.reasoning_tokens
        ),
        (200, 60, 1000, 20)
    );
    assert_eq!((r.assistant_messages, r.human_messages), (2, 2));
    assert_eq!(r.human_gaps.m1_to_5m, 1);
    assert!(r.fingerprints.new.contains(&empreinte("r1")));
}
