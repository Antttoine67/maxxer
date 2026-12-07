---
title: 'Story 1.3 — maxxer login et maxxer sync'
type: feature
ticket: '3'
created: '2026-12-07'
status: built
baseline_revision: '5cbe155'
route: full
route_source: auto
risk: high
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - '{project-root}/_bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** `inspect` montre l'envoi mais rien ne part : pas de connexion de la machine, pas de file, pas de chaîne. E02 n'a donc rien à recevoir.

**Approach:** Ajouter `maxxer login` (flux d'appareil, jeton dans le trousseau) et `maxxer sync [--dry-run] [--quiet]` : construire les envois avec la même fonction qu'`inspect`, les figer dans `outbox/` (seq, prev_hash), les envoyer dans l'ordre et tenir `state.json` et `sent/`. Tout est testé contre des faux serveurs locaux.

## Boundaries & Constraints

**Always:** octets envoyés = octets écrits dans `outbox/` = sortie de `releve::serialiser` (AD-15) ; écriture atomique (temporaire + renommage) et verrou de fichier pour `sync` ; `seq`/`prev_hash` figés avant tout réseau (AD-20) ; aucune requête portant des données d'usage sans jeton (AD-23) ; jeton jamais dans les fichiers de `maxxer` sauf repli Linux ; `releve` et `sources` toujours sans crate réseau ; versions de crates de l'arch-epic.

**Never:** Codex (1.2) ; `schedule`, hook (1.4) ; signature, releases, `self-update` (1.5) ; `logout`, `rank`, `whitelist` ; vrai serveur d'ingestion ou d'appareil ; changer la sortie d'`inspect` ; afficher un contenu, un chemin absolu ou le jeton.

**Decisions (créateur, 2026-12-07):**
- Linux sans trousseau : jeton dans `token` (permissions 0600) du dossier de données, avec un avertissement à chaque `login`.
- Flux d'appareil au format RFC 8628, que E03 suivra : `POST /api/v1/device/code` avec `installation_id`, `os_fingerprint`, `client` → `device_code`, `user_code`, `verification_uri`, `interval`, `expires_in` ; puis `POST /api/v1/device/token` interrogé à l'intervalle → `authorization_pending` / `slow_down` / `expired_token` / `access_denied`, ou `200 {access_token}`.
- Adresse du serveur : variable `MAXXER_API_URL` ; sans elle, `login` et `sync` disent « serveur non configuré » et n'envoient rien. Un défaut sera compilé quand le domaine existera.
- `last_sent` et `sent/` avancent dès qu'un envoi est figé dans `outbox/`, pas au `200` : pas de relevés ni d'empreintes en double dans la file hors ligne.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Sans login | aucun jeton | comme `--dry-run` : rien en file, aucune requête | message « lance maxxer login » |
| Nominal | jeton, relevés en hausse | envoi en file puis `200`, état et `sent/` à jour, fichier supprimé | — |
| Chaîne | deux synchros acceptées | `seq` +1, `prev_hash` = SHA-256 des octets précédents | — |
| Coupure | réseau coupé / `5xx` / `429` | arrêt, file gardée ; synchro suivante : pas de doublon, ordre gardé | message, code 0 |
| Conflit | `409` ou `400` | arrêt, fichier gardé, plus rien n'est envoyé ensuite | message : refaire `maxxer login` |
| Révoqué | `401` | file gardée | message : refaire `maxxer login` |
| Historique | 30 jours, beaucoup d'empreintes | envois ≤ 64 relevés et ≤ 1 Mio ; relevé trop gros scindé (mêmes cumuls) | — |
| Arrêt brutal | processus tué pendant l'écriture | synchro suivante reprend sans trou dans la chaîne | — |
| Deux `sync` | lancés en même temps | un seul envoie, l'autre sort | message, code 0 |

</frozen-after-approval>

## Code Map

- `cli/crates/maxxer/src/main.rs` -- clap : ajouter `Login` et `Sync { dry_run, quiet }`. `inspect()` montre le chemin à réutiliser pour `--dry-run`.
- `cli/crates/maxxer/src/envoi.rs` -- `construire()` (un envoi ≤ 64, tronque les empreintes à `MAX_EMPREINTES`) et `client()`. À étendre en `construire_tous()` (découpage) sans changer le premier envoi rendu, qui reste la sortie d'`inspect`.
- `cli/crates/maxxer/src/etat.rs` -- `Etat` (lecture seule, `deny_unknown_fields` absent : champs futurs tolérés), `dossier_donnees()` (`MAXXER_DATA_DIR`), `empreintes_envoyees()`. Ajouter l'écriture et `installation_id`, sans changer le format lu.
- `cli/crates/releve/src/lib.rs` -- `serialiser`, `fusion_max`, `MAX_RELEVES`, `MAX_EMPREINTES`, `Sha256Hex`. Ne pas toucher au contrat.
- `cli/crates/maxxer/tests/inspect.rs` -- helpers `Temp`, `fixture`, `inspect()` à réutiliser ; tests existants à garder verts.
- `cli/crates/maxxer/tests/sans_reseau.rs` -- liste noire : ne vise que `releve` et `sources` ; `maxxer` peut prendre `ureq`.
- Tests : Smart App Control bloque les binaires de test sous Windows. Lancer sous WSL : `export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=$HOME/maxxer-target`.

## Tasks & Acceptance

**Execution:**
- [x] `cli/Cargo.toml`, `cli/crates/maxxer/Cargo.toml`, `cli/Cargo.lock` -- ajouter `ureq` (rustls), `keyring`, `uuid` (v4), `fs4` ou équivalent pour le verrou, `machine-uid` pour l'ID système, versions épinglées -- AD-19, AD-21.
- [x] `cli/crates/maxxer/src/etat.rs` -- écriture atomique de `state.json`, `installation_id` créé à la première exécution, ajout d'empreintes à `sent/<outil>/<jour>.fp`, verrou `sync.lock` -- AD-20.
- [x] `cli/crates/maxxer/src/envoi.rs` -- découpage de l'historique en envois ≤ 64 relevés et ≤ 1 Mio, relevé scindé si ses empreintes débordent -- critère 8.
- [x] `cli/crates/maxxer/src/file.rs` -- `outbox/<seq>.json` : figer, lister dans l'ordre, envoyer, traiter 200 / 401 / 400 / 409 / 429 / réseau -- AD-20.
- [x] `cli/crates/maxxer/src/jeton.rs` -- trousseau via `keyring` ; repli Linux `token` 0600 avec avertissement.
- [x] `cli/crates/maxxer/src/login.rs` -- flux d'appareil (décision RFC 8628), `os_fingerprint` = SHA-256(`maxxer:v1:machine:` + ID système) -- AD-21.
- [x] `cli/crates/maxxer/src/main.rs` -- commandes `login`, `sync`, `sync --dry-run` (= `inspect`), `--quiet`.
- [x] `cli/crates/maxxer/tests/serveur/mod.rs` -- faux serveur HTTP en `std::net::TcpListener` sur un thread, réponses programmables, corps reçus enregistrés.
- [x] `cli/crates/maxxer/tests/sync.rs` -- critères 1, 3 à 8, matrice, arrêt brutal simulé (fichier temporaire laissé dans `outbox/`).
- [x] `cli/crates/maxxer/tests/login.rs` -- critère 2 (jeton absent des fichiers, corps du login sans ID en clair).

**Acceptance Criteria:**
- Given les 8 critères de la story, when la CI tourne, then chacun est couvert par un test nommé et passe.
- Given `inspect` puis `sync` sur les mêmes fixtures, when le faux serveur reçoit l'envoi, then le corps est identique octet pour octet à la sortie d'`inspect`.

## Implementation Notes

Codé le 2026-12-07. fmt, clippy `-D warnings` et 46 tests passent sous WSL ; `cargo check` passe sous Windows. Revue `quick` faite ensuite (voir plus bas).

Écarts et choix :
- Verrou : `std::fs::File::try_lock`, sans `fs4`. ID machine lu directement (`/etc/machine-id`, `reg`, `ioreg`), sans `machine-uid`.
- `installation_id` est créé au premier `login`, pas à la première exécution : `inspect` n'écrit rien.
- Validation du gel = écriture de `state.json`. Un envoi de la file non couvert par `next_seq` est supprimé puis reconstruit.
- `409`/`400`/`401` : blocage mémorisé dans `state.json`, plus aucune requête jusqu'au nouveau `login`.
- Un `login` après blocage repart de zéro (file, `sent/`, chaîne) : l'historique local est renvoyé par la nouvelle machine. Un `login` déjà connecté ne fait rien.
- `https` obligatoire hors boucle locale ; un `200` sans le bon `accepted_seq` garde la file.
- `sent/` purgé d'après la date de modification des fichiers.
- Non testé : le vrai trousseau (Windows, macOS, Linux) ; les tests utilisent un magasin en mémoire ou le repli fichier.

## Plan Change Log

## Review Triage Log

Revue `quick` du 2026-12-07.

| Constat | Verdict | Preuve / suite |
|---|---|---|
| `http://127.0.0.1:80@hote` passe la garde https | medium | Réel ; corrigé, test ajouté. |
| Proxy d'environnement appliqué à la boucle locale | low | Réel ; proxy désactivé en `http`. |
| `login` ne répare pas un `state.json` corrompu | medium | Réel (AD-20) ; corrigé, test. |
| Un fichier de file abîmé bloque `sync` sans issue | low | Réel ; passe en blocage, test. |
| `inspect` ignore les envois en file | medium | Réel (INV-2) ; montre le plus ancien envoi en file, test. |
| Linux : trousseau verrouillé pris pour absent | medium | Réel ; témoin `trousseau` dans le dossier de données. Non testé. |
| `MAXXER_TOKEN_STORE=file` actif en production Linux | low | Réel ; réservé aux binaires de test. |
| Fichier `token` non atomique | low | Réel ; temporaire puis renommage. |
| Jeton lu avant le verrou | low | Réel ; relu sous le verrou. |
| `429`/`5xx` abandonne le `login` | low | Réel ; la boucle continue, test. |
| Chemin `keyring` jamais testé | medium | Réel ; reporté (deferred-work). |
| `installation_id` créé au premier `login` | low | Écart déjà noté, sans effet pour l'utilisateur ; rejeté. |

## Design Notes

- Ordre dans `sync` : verrou → lire l'état → construire et figer les nouveaux envois (état avancé dès le gel) → envoyer toute la file par `seq` croissant → s'arrêter au premier échec.
- Un envoi figé n'est jamais reconstruit : ses octets sont relus du fichier et renvoyés tels quels. Un `200` sur un `seq` déjà accepté (renvoi après coupure) est idempotent côté serveur.
- `sent.log` : une ligne `seq hash date` par `200`.
- Test du trousseau : magasin de jeton derrière un petit trait ; les tests utilisent le repli fichier (`MAXXER_TOKEN_STORE=file`) et un test unitaire couvre `keyring` avec son magasin factice.

## Verification

**Commands (WSL, dans `cli/`):**
- `cargo fmt --all --check` -- expected: aucun écart
- `cargo clippy --workspace --all-targets --locked -- -D warnings` -- expected: aucun avertissement
- `cargo test --workspace --locked` -- expected: tous verts, dont `inspect`, `sync`, `login`, `sans_reseau`
