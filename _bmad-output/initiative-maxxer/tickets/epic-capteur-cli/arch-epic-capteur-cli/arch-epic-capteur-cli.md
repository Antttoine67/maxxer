---
title: "Capteur CLI — Architecture de l'epic E01"
template: arch-epic
label: "Epic Technical Design"
version: 1.0.0
status: final
created: "2026-12-06"
updated: "2026-12-06"
sources:
  - _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/epic-capteur-cli.md
  - _bmad-output/initiative-maxxer/initiative-maxxer.md
  - _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md
  - _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md
  - _bmad-output/research-claude-code-codex-usage-anti-cheat/research-claude-code-codex-usage-anti-cheat.md
companions:
  - releve.v1.schema.json
---

# Capteur CLI — Architecture de l'epic E01

## Table of Contents
- [Context and inherited spine](#context-and-inherited-spine) : ticket, OKR-1 / OKR-4, INV, AD hérités
- [Codebase grounding](#codebase-grounding) : dépôt vide, formats locaux observés
- [Story seam contracts](#story-seam-contracts) : relevé v1, API d'envoi, login, commandes
- [Data schema and migrations](#data-schema-and-migrations) : état local, file d'envoi, empreintes envoyées
- [Component and state flows](#component-and-state-flows) : crates, synchro, échecs
- [Invariants and decisions](#invariants-and-decisions) : AD-14 à AD-23
- [Stack](#stack) : Rust et crates épinglés
- [Spine impact and deferred](#spine-impact-and-deferred) : Contract index, limite de débit, ce que `bmad-build` décide
- [Open questions](#open-questions) : signature OS, trousseau Linux, forks Codex

## Context and inherited spine

Conçoit l'[epic Capteur CLI](../epic-capteur-cli.md) (R1 de l'[initiative](../../../initiative-maxxer.md)) sur la [colonne vertébrale](../../../arch-spine-maxxer/arch-spine-maxxer.md) et le [PRD](../../../prd-maxxer/prd-maxxer.md#e01--capteur-cli). Pas de `prd-epic` : le comportement est réglé par le PRD et la spine.

**Seuils visés.** Joueurs classés (OKR-1) 500 / 2 000, place pour 10 000 ; retour des joueurs (OKR-4) 25 % / 40 % synchronisent en semaine 4 — d'où une synchro horaire sans effort et sans démon.

**Invariants tenus ici.** Jamais de contenu (INV-1), ce qui part est ce qu'on voit (INV-2), vérité côté serveur (INV-4 : le CLI ne calcule ni score ni plausibilité), post-inscription seulement (INV-5 : rien ne part avant `login`), une valeur par machine-jour (INV-6 : le CLI n'envoie jamais un cumul plus bas), pas de sanction sur absence de données (INV-7 : la purge à 30 jours n'est jamais une baisse).

**Décisions héritées, en lecture seule.**
- Contrat du relevé en JSON Schema versionné, source unique (AD-2).
- Relevé en agrégats, pas en messages (AD-3).
- Jeton machine révocable par flux d'appareil (AD-6).
- Rang estimé calculé sur la machine (AD-7).
- Synchro sans démon résident (AD-10).
- Binaires signés via GitHub Releases (AD-11).

## Codebase grounding

Aucun code n'existe encore : le dépôt suivra l'arborescence de la spine (`contracts/`, `cli/`, `web/`). Cet epic crée `cli/` et `contracts/releve.v1.schema.json`.

Formats locaux sur lesquels on s'appuie (d'après la [recherche](../../../../research-claude-code-codex-usage-anti-cheat/research-claude-code-codex-usage-anti-cheat.md), structure seule, aucun contenu lu) :

| Source | Emplacements lus | Champs utilisés |
|---|---|---|
| Claude Code | `~/.claude/projects/**/*.jsonl` (sous-agents compris), `$CLAUDE_CONFIG_DIR`, `~/.config/claude/projects/` | `message.id`, `requestId`, `message.model`, `message.usage.*`, `timestamp` (agrégé, jamais transmis), `type`, `isSidechain`, `version` |
| Claude Code (plan) | `~/.claude.json` | `oauthAccount.organizationRateLimitTier` seulement |
| Codex | `$CODEX_HOME/sessions/AAAA/MM/JJ/*.jsonl[.zst]`, `archived_sessions/` | `SessionMeta.{session_id, cli_version}`, `turn_context.model`, `token_count.info.total_token_usage`, `rate_limits.{primary, secondary, plan_type}`, horodatages (agrégés) |

Le format Claude Code n'est pas documenté et change d'une version à l'autre (2.1.309 → 2.1.335 observées) ; les tests de non-régression se font sur des fixtures synthétiques par version, jamais sur de vrais transcripts.

## Story seam contracts

**1. Relevé v1 — contrat canonique : [`releve.v1.schema.json`](releve.v1.schema.json).** À copier tel quel dans `contracts/releve.v1.schema.json` à la création du dépôt (AD-2). Résumé :

| Niveau | Champs |
|---|---|
| Envoi (corps du POST) | `schema_version` = 1, `seq`, `prev_hash`, `client {cli_version, os, arch}`, `releves[1..64]` |
| Relevé (machine × jour UTC × outil) | `day`, `tool`, `tool_versions`, `parser {version, files_read, lines_parsed, lines_skipped}` |
| Tokens | `models[] {model, input_tokens, output_tokens, cache_read_tokens, cache_write_tokens, reasoning_tokens, assistant_messages}` |
| Rythme humain | `human_messages`, `assistant_messages`, `subagent_messages`, `hours[24] {human_messages, assistant_messages, active_minutes}`, `human_gaps` (5 tranches d'écart) |
| Dédup | `fingerprints {algo: "sha256-128", new[]}` |
| Indices de plan | `plan {source, value}` ou null ; `rate_limits {primary, secondary}` (Codex) ou null |

Toutes les chaînes sont des énumérations ou suivent un motif strict ; `additionalProperties: false` partout. Aucun horodatage par message, chemin, branche, email ni texte.

**2. API d'envoi (producteur E01, consommateur E02).** Proposition minimale ; E02 peut l'enrichir sans casser ce qui suit.
- `POST /api/v1/reports`, `Authorization: Bearer <jeton machine>`, `Content-Type: application/json`, corps = un envoi v1, ≤ 1 Mio.
- `200 {"accepted_seq": n}` — aussi pour un renvoi du même `seq` avec le même hash (idempotent).
- `409 {"error": {"code": "seq_gap" | "chain_mismatch", "message"}, "expected_seq": n}`.
- `400 schema_invalid` (jamais retenté), `401 token_revoked`, `429` avec `Retry-After`.
- Le serveur hache les octets reçus pour vérifier le `prev_hash` suivant ; il ne refait aucune canonicalisation.

**3. Login (contrat tenu par E03, consommé ici).** Le flux d'appareil et le jeton sont définis dans l'`arch-epic` de E03. E01 exige seulement que l'enregistrement de la machine transporte `installation_id` (UUIDv4 aléatoire) et `os_fingerprint` (voir AD-21).

**4. Commandes du CLI (surface vue par l'utilisateur).**

| Commande | Effet | Réseau |
|---|---|---|
| `maxxer inspect [--day J] [--tool T]` | Construit le prochain envoi et l'affiche, octets exacts | Aucun |
| `maxxer sync [--dry-run] [--quiet]` | Construit, met en file, envoie la file ; `--dry-run` = `inspect` | POST si connecté |
| `maxxer login` / `logout` | Flux d'appareil, jeton dans le trousseau | E03 |
| `maxxer rank` | Rang estimé local contre l'histogramme public | GET seul (AD-7) |
| `maxxer schedule install\|remove` | Tâche planifiée horaire et/ou hook Claude Code de fin de session, sur consentement | Aucun |
| `maxxer self-update` | Télécharge, vérifie la signature, remplace le binaire | GitHub Releases |
| `maxxer whitelist` | Affiche le schéma v1 embarqué | Aucun |

## Data schema and migrations

Pas de table serveur dans cet epic (E02). L'état persistant est local, dans le dossier de données de l'utilisateur (`directories::ProjectDirs` : `%APPDATA%\maxxer`, `~/Library/Application Support/maxxer`, `~/.local/share/maxxer`), en fichiers lisibles :

| Fichier | Contenu | Rétention |
|---|---|---|
| `state.json` | `state_version`, `installation_id`, `next_seq`, `last_hash`, dernier cumul envoyé par (jour, outil) | Permanent |
| `outbox/<seq>.json` | Octets exacts d'un envoi en attente | Supprimé après `200` |
| `sent/<tool>/<jour>.fp` | Empreintes 128 bits déjà envoyées, triées, binaires | 35 jours |
| `sent.log` | Une ligne par envoi accepté : `seq`, hash, date d'envoi | 90 jours |

- Écriture atomique (fichier temporaire puis renommage) ; un verrou de fichier empêche deux `sync` simultanés (tâche planifiée + hook).
- Migration : `state_version` entier ; le binaire migre l'état au démarrage, jamais à rebours ; une migration impossible arrête la synchro avec un message clair, sans rien effacer.
- Le jeton n'est jamais dans ces fichiers : il est dans le trousseau du système (AD-6), ou dans le fichier `token` (0600) sur un Linux sans trousseau.

## Component and state flows

**Crates (AD-19).**

```mermaid
flowchart LR
  subgraph lecture [Audité par Thomas]
    SRC[sources : parsers Claude Code / Codex, agrégation] --> REL[releve : types du contrat v1]
  end
  BIN[maxxer : commandes, file, réseau, trousseau, mise à jour] --> SRC
  BIN --> REL
  REL -. testé contre .-> SCH[contracts/releve.v1.schema.json]
```

**Synchro — chemin nominal et échecs.**

```mermaid
sequenceDiagram
  participant U as Tâche / hook / utilisateur
  participant B as maxxer
  participant S as sources
  participant Q as outbox/
  participant A as API ingest (E02)
  U->>B: maxxer sync
  B->>B: verrou, lit state.json
  B->>S: relit tous les fichiers locaux (30 j)
  S-->>B: agrégats par (jour, outil) + empreintes
  B->>B: garde les (jour, outil) dont un cumul a monté, retire les empreintes déjà envoyées
  B->>Q: écrit envoi seq = next_seq, prev_hash = last_hash
  loop chaque envoi en file, dans l'ordre de seq
    B->>A: POST octets du fichier
    alt 200
      A-->>B: accepted_seq
      B->>B: met à jour cumuls et sent/, supprime le fichier
    else 429 / réseau / 5xx
      B->>B: s'arrête, garde la file pour la prochaine synchro
    else 401
      B->>B: garde la file, demande un nouveau login
    else 409 / 400
      B->>B: garde le fichier, alerte, n'envoie plus rien (voir AD-20)
    end
  end
```

- Sans jeton (avant `login`), `sync` se comporte comme `--dry-run` : rien n'est écrit en file, rien ne part (INV-5, AD-7).
- Première synchro après `login` : import de l'historique local (≤ 30 jours Claude, tout Codex), découpé en envois de ≤ 64 relevés et ≤ 1 Mio ; E02 l'affiche mais ne le classe pas (INV-5).
- Un relevé dont les empreintes dépassent la taille est scindé : même jour, mêmes cumuls, empreintes restantes dans l'envoi suivant.

## Invariants and decisions

### AD-14 — Relevé en cumul du jour, empreintes en delta, envois chaînés
- **Binds:** E01, E02
- **Prevents:** une machine-jour reconstruite en sommant des deltas perdus ou rejoués ; une chaîne cassée par un lot partiel.
- **Rule:** chaque relevé porte les cumuls du jour UTC au moment de l'extraction ; `fingerprints.new` ne porte que les empreintes nouvelles depuis l'envoi précédent. La chaîne porte sur les envois : `seq` +1 et `prev_hash` = SHA-256 des octets exacts de l'envoi précédent.
- **Why:** colle à AD-4 (machine-jour = max des cumuls) et rend chaque envoi rejouable sans double comptage.

### AD-15 — Une seule fonction produit les octets
- **Binds:** E01
- **Prevents:** un `inspect` qui montre autre chose que ce qui part (INV-2) ; un champ hors liste blanche (INV-1).
- **Rule:** `inspect`, `sync --dry-run` et `sync` appellent la même fonction qui sérialise un envoi en octets ; ce sont ces octets qui sont affichés, écrits dans `outbox/` et envoyés sans re-sérialisation. Les types du crate `releve` n'ont aucun champ `String` libre (énumérations ou nouveaux types validés par motif). Test CI : sur fixtures, sortie d'`inspect` = corps envoyé à un faux serveur, octet pour octet, et valide contre le schéma.

### AD-16 — Relecture complète, jamais en dessous du dernier envoi
- **Binds:** E01, E02
- **Prevents:** une baisse de valeur quand Claude Code purge ses transcripts à 30 jours (INV-6, INV-7) ; un état local qui dérive des fichiers.
- **Rule:** chaque `sync` relit toutes les sources et recalcule les agrégats sans curseur. Un (jour, outil) n'est envoyé que si au moins un compteur a monté par rapport au dernier envoi accepté ; un cumul plus bas que le dernier envoyé n'est jamais envoyé, le CLI garde le maximum. Amendement du 2026-12-14 (créateur) : un relevé part aussi, à cumuls égaux, s'il reste des empreintes jamais envoyées.

### AD-17 — Empreintes publiques, séparées par domaine, tronquées à 128 bits
- **Binds:** E01, E02
- **Prevents:** des IDs `msg_`/`req_` exposés en clair ; des empreintes incomparables entre machines (mutualisation de compte invisible).
- **Rule:** empreinte = 128 premiers bits de SHA-256(`maxxer:v1:<outil>:` + identifiants), sans sel par machine, en hex minuscule (formules dans le schéma). Codex n'ayant pas d'ID de requête, son empreinte combine `session_id` et le cumul de l'événement ; elle est plus faible et E02 le sait.

### AD-18 — Parsing tolérant, santé mesurée
- **Binds:** E01, E02
- **Prevents:** un capteur qui plante ou envoie zéro quand l'outil change de format.
- **Rule:** champs inconnus ignorés, champs manquants à zéro, une ligne illisible est comptée dans `parser.lines_skipped` sans arrêter la lecture. Chaque parser a un numéro de version (`parser.version`) et des fixtures synthétiques par version de Claude Code et Codex. E02 alerte quand `lines_skipped` monte.

### AD-19 — Trois crates, lecture sans réseau
- **Binds:** E01
- **Prevents:** du code réseau ou d'écriture glissé dans la partie qui lit les fichiers privés.
- **Rule:** workspace `cli/` = `releve` (types du contrat, sans E/S), `sources` (lecture seule des fichiers, agrégation pure), `maxxer` (binaire). Test CI : l'arbre de dépendances de `releve` et `sources` ne contient aucun crate HTTP ni TLS.

### AD-20 — File locale en fichiers lisibles, envoi strictement ordonné
- **Binds:** E01, E02
- **Prevents:** une chaîne de hash trouée ; une file opaque pour l'auditeur.
- **Rule:** `seq` et `prev_hash` sont figés quand l'envoi est écrit dans `outbox/`, avant tout réseau. La file part dans l'ordre de `seq` et s'arrête au premier échec. Sur `409` ou `400`, le CLI n'envoie plus rien et explique ; l'état perdu ou corrompu se répare par un nouveau `login`, qui crée une nouvelle machine. Amendement du 2026-12-14 (créateur) : au nouveau `login`, les relevés de la file jamais acceptés sont repris dans la nouvelle chaîne, sauf l'envoi refusé en `400`. Seul un `400`, `401` ou `409` portant un code d'erreur du contrat bloque la chaîne.

### AD-21 — Machine = jeton, plus deux identifiants au login
- **Binds:** E01, E03, E02
- **Prevents:** un identifiant matériel en clair ; deux jetons sur un même PC invisibles côté Codex.
- **Rule:** la machine est identifiée par son jeton dans chaque requête, jamais dans le corps. À l'enregistrement seulement, le CLI envoie `installation_id` (UUIDv4 aléatoire, créé à la première exécution) et `os_fingerprint` = SHA-256(`maxxer:v1:machine:` + ID machine du système : `MachineGuid` Windows, `IOPlatformUUID` macOS, `/etc/machine-id` Linux). Données pseudonymes, couvertes par OQ-7 (RGPD).

### AD-22 — Mise à jour vérifiée par minisign
- **Binds:** E01
- **Prevents:** un binaire remplacé sans signature valide (AD-11).
- **Rule:** les binaires de GitHub Releases sont signés avec minisign (Ed25519) ; la clé publique est compilée dans le binaire ; `self-update` refuse tout fichier dont la signature ne vérifie pas. Builds CI `cargo build --locked` avec `rust-toolchain.toml` épinglé ; sommes SHA-256 publiées.

### AD-23 — Rien ne part avant le login
- **Binds:** E01, E04
- **Prevents:** l'envoi de données d'un visiteur (INV-5, AD-7).
- **Rule:** sans jeton, aucune requête ne porte de donnée d'usage ; `rank` ne fait qu'un GET sans corps de l'histogramme public et calcule le rang en local.

**Contrôle des seuils.** 10 000 machines × 24 envois/jour ≈ 3 req/s, comme la spine ; corps ≤ 1 Mio. Chaque décision respecte INV-1, INV-2, INV-5, INV-6 et INV-7 ; aucune ne contredit un AD parent.

## Stack

Versions vérifiées sur crates.io le 2026-12-06.

| Name | Version |
|---|---|
| Rust | stable, épinglé par `rust-toolchain.toml` au démarrage de E01 (spine) |
| clap | 4.6.10 |
| serde | 1.0.229 |
| serde_json | 1.0.156 |
| sha2 | 0.11.3 |
| zstd | 0.14.5 |
| ureq (+ rustls) | 3.6.0 (rustls 0.23.48) |
| keyring | 4.2.0 |
| directories | 6.0.0 |
| uuid | 1.29.3 |
| time | 0.3.55 |
| minisign-verify | 0.3.0 |
| jsonschema (tests seulement) | 0.64.1 |

Client HTTP bloquant, pas de runtime asynchrone : une synchro fait quelques requêtes en série.

## Spine impact and deferred

**À reporter dans la [spine](../../../arch-spine-maxxer/arch-spine-maxxer.md) (non modifiée par ce run) :**
- Contract index, ligne « Relevé v1 » : statut « écrit », chemin du companion ici, à déplacer dans `contracts/` à la création du dépôt.
- Enveloppe : la limite « 60 relevés/heure par machine » devient « 60 envois/heure par machine », un envoi portant jusqu'à 64 relevés (AD-14) ; à confirmer par E02.
- Contrat de login de E03 : doit transporter `installation_id` et `os_fingerprint` (AD-21).
- Histogramme public de E03 : doit permettre au CLI de calculer le rang à partir des seuls agrégats du relevé v1 (AD-7, AD-23).

**Laissé à `bmad-build` au découpage en stories :** règles exactes de « message humain » par version de Claude Code, détection des forks Codex, formats des fichiers de tâche planifiée et du hook, textes et sorties des commandes, organisation des fixtures.

## Open questions

- Signature système (Authenticode Windows, notarisation macOS) en plus de minisign : coûts annuels à accepter ? — créateur, avant la bêta.
- Trousseau absent sous Linux : tranché le 2026-12-07 par le créateur — fichier `token` en `0600`, avertissement à chaque `login`.
- `[ASSUMPTION: une session Codex forkée rejoue les événements token_count de sa parente et peut être reconnue à son préfixe identique ; à vérifier sur fixtures avant la story de parsing Codex]` — `bmad-build`, story Codex.
- `[ASSUMPTION: organizationRateLimitTier suffit comme indice de plan Claude ; aucun autre champ de ~/.claude.json n'est lu]` — E02, à la calibration des plafonds.
