---
title: 'Story 1.1 — maxxer inspect pour Claude Code'
type: feature
ticket: '1'
created: '2026-12-06'
status: built
baseline_revision: '4b825dc642cb6eb9a060e54bf8d69288fbee4904' # arbre vide git : dépôt créé par cette story, aucun commit préalable
route: full
route_source: auto
risk: high
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - '{project-root}/_bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md'
  - '{project-root}/_bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/releve.v1.schema.json'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Aucun code n'existe : Thomas ne peut pas voir ce que maxxer enverrait de son usage Claude Code, et E02 n'a pas de producteur du relevé v1.

**Approach:** Créer le dépôt (`contracts/`, `cli/`), un workspace Rust à trois crates (`releve` types sans E/S, `sources` lecture seule Claude Code, `maxxer` binaire) et `maxxer inspect`, qui relit tous les transcripts, agrège par jour UTC, applique l'état local (jamais en baisse, empreintes déjà envoyées) et affiche les octets exacts de l'envoi v1, via la seule fonction de sérialisation (AD-15).

## Boundaries & Constraints

**Always:** schéma copié octet pour octet depuis le companion ; `additionalProperties: false` respecté par des types sans `String` libre (newtypes validés par motif) ; lecture seule de `~/.claude` et du dossier de données ; fixtures synthétiques uniquement ; ligne illisible comptée, jamais fatale ; `releve` et `sources` sans crate HTTP/TLS ; versions de crates de l'arch-epic, `Cargo.lock` versionné, `rust-toolchain.toml` épinglé.

**Never:** Codex (story 1.2) ; `sync`, `outbox/`, écriture de `state.json`, `login`, réseau (story 1.3) ; `schedule` (1.4) ; signature, releases, `self-update` (1.5) ; `whitelist`, `rank` ; afficher ou journaliser un contenu de transcript, un chemin, un `cwd`, une branche ou un email ; lire un vrai transcript dans un test.

**Decisions (créateur, 2026-12-06):**
- Rust installé via winget (rustup, stable MSVC), version épinglée dans `cli/rust-toolchain.toml`.
- `git init` à la racine au début (baseline), un commit en fin de story après validation du critère 8 ; ni remote ni push.
- `inspect` sans option affiche le vrai prochain envoi : tous les jours dont un cumul a monté, ≤ 64, du plus ancien au plus récent ; `--day AAAA-MM-JJ` filtre sur un jour.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Nominal | fixtures v2.1.309 + v2.1.335, sous-agents, doublons | envoi v1 valide, cumuls attendus, `seq` 1, `prev_hash` null | — |
| Doublon | 3 lignes même `message.id`+`requestId` | compté une fois, usage = max par champ | — |
| Format inconnu | champs inconnus, champs absents, ligne non JSON | succès, absents = 0, `lines_skipped` = 1 | ligne ignorée |
| Modèle `<synthetic>` | ligne assistant synthétique | ignorée sans compter | — |
| Modèle hors motif | `model` non conforme | ligne comptée dans `lines_skipped` | — |
| Purge | `state.json` avec cumul plus haut pour (J, claude_code) | (J, claude_code) absent de l'envoi | — |
| Hausse partielle | un compteur monte, un autre baisse | relevé envoyé avec le max champ par champ | — |
| Empreintes déjà envoyées | `sent/claude_code/J.fp` | retirées de `fingerprints.new` | — |
| Rien de neuf | aucun (jour, outil) en hausse | rien sur stdout, message sur stderr, code 0 | — |
| Pas de Claude Code | dossiers absents | message sur stderr, code 0 | — |
| État illisible | `state.json` corrompu | code ≠ 0, message clair, rien effacé | erreur |

</frozen-after-approval>

## Code Map

- `_bmad-output/.../arch-epic-capteur-cli/releve.v1.schema.json` -- source à copier telle quelle dans `contracts/` ; jamais modifiée.
- Dépôt vide : aucun code à réutiliser. Arborescence de la spine : `contracts/`, `cli/` à la racine, à côté de `_bmad/`.
- Formats Claude Code (recherche, structure seule) : `projects/<projet>/<session>.jsonl`, sous-agents dans `<session>/subagents/*.jsonl` ; champs `type`, `timestamp`, `sessionId`, `version`, `isSidechain`, `isMeta`, `requestId`, `message.{id, model, role, content, usage.{input_tokens, output_tokens, cache_creation_input_tokens, cache_read_input_tokens, output_tokens_details.thinking_tokens}}`.
- Racines lues : `$CLAUDE_CONFIG_DIR/projects` si défini, sinon `~/.claude/projects` et `~/.config/claude/projects` ; plan dans `$CLAUDE_CONFIG_DIR/.claude.json` ou `~/.claude.json` (`oauthAccount.organizationRateLimitTier` seulement).
- Toolchain : VS Build Tools 2022 (MSVC) ; Rust 1.100.1 installé dans `~/.cargo/bin`, absent du PATH du shell : préfixer `export PATH="$HOME/.cargo/bin:$PATH"` (Bash). Épingler `1.100.1` dans `rust-toolchain.toml`. `git` initialisé, aucun commit : ne pas committer.
- Vie privée : ne jamais ouvrir, lister le contenu ni citer un fichier sous `~/.claude` ou `~/.claude.json` ; ne pas lancer `inspect` sur la vraie machine (le créateur le fera au critère 8).

## Tasks & Acceptance

**Execution:**
- [x] `contracts/releve.v1.schema.json` -- copie exacte du companion -- AD-2.
- [x] `.gitignore`, `.gitattributes` -- `target/` ignoré, fixtures `*.jsonl` en LF -- builds reproductibles.
- [x] `cli/Cargo.toml`, `cli/rust-toolchain.toml`, `cli/Cargo.lock` -- workspace 3 crates, dépendances en `[workspace.dependencies]` aux versions de l'arch-epic -- AD-19, AD-22.
- [x] `cli/crates/releve/src/lib.rs` -- types `Envoi`, `Releve`, `UsageModele`, `Heure`, `EcartsHumains`, `Empreintes`, newtypes `Jour`, `Modele`, `Semver`, `Empreinte128`, `PlanValeur` validés ; `fusion_max(ancien, nouveau) -> Option<Releve>` (None si rien n'a monté) ; `serialiser(&Envoi) -> Vec<u8>` (JSON indenté, unique fonction) -- AD-15, AD-16. Dépendances : serde, serde_json, sha2.
- [x] `cli/crates/sources/src/{lib.rs, claude_code.rs}` -- découverte des fichiers, parsing tolérant ligne à ligne, dédup, agrégats par jour, empreintes, santé, plan ; `PARSER_VERSION = 1` -- AD-17, AD-18. Dépendances : releve, serde_json, sha2, time.
- [x] `cli/crates/sources/tests/fixtures/claude_code/{v2.1.309,v2.1.335,tolerance,machine_a,machine_b}/` -- fixtures synthétiques avec totaux attendus documentés en tête de test.
- [x] `cli/crates/sources/tests/claude_code.rs` -- critères 2, 3, 5, 6 et les lignes de la matrice côté parsing.
- [x] `cli/crates/maxxer/src/{main.rs, etat.rs, envoi.rs}` -- clap (`inspect [--day AAAA-MM-JJ]`), lecture seule de `state.json` et `sent/<outil>/<jour>.fp` dans `MAXXER_DATA_DIR` ou `ProjectDirs`, construction de l'envoi (≤ 64 relevés, ordre chronologique), écriture des octets de `serialiser` sur stdout.
- [x] `cli/crates/maxxer/tests/inspect.rs` -- binaire lancé sur fixtures : validation `jsonschema` contre `contracts/`, aucune clé hors schéma, critère 4, matrice côté état.
- [x] `cli/crates/maxxer/tests/sans_reseau.rs` -- `cargo tree -p releve -p sources -e normal,build` ne contient aucun crate de la liste noire (hyper, reqwest, ureq, http, h2, rustls, native-tls, openssl, curl, tokio…) -- critère 7.
- [x] `.github/workflows/cli.yml` -- fmt, clippy `-D warnings`, `cargo test --locked` sur Linux, Windows, macOS.

**Acceptance Criteria:**
- Given les 8 critères de la story, when la CI locale tourne, then les critères 1 à 7 sont couverts par un test nommé et passent.
- Given la machine du créateur, when il lance `maxxer inspect`, then il ne voit que des chiffres, énumérations et empreintes, et juge les totaux du jour plausibles (critère 8).

## Design Notes

- **Message humain** : `type == "user"`, ni `isSidechain`, ni `isMeta`, ni `isCompactSummary`, et `message.content` est une chaîne ou contient un bloc `text` sans `tool_result`. Le contenu n'est jamais copié : seul le type des blocs est testé.
- **Assistant** : `type == "assistant"`, clé de dédup (`message.id`, `requestId`) ; sans l'un des deux, compté seul et sans empreinte. Jour et heure = premier horodatage vu. `subagent_messages` = `isSidechain` ou fichier sous `subagents/`.
- **Rattachement des lignes** : une ligne sans horodatage valide (dont illisible) compte pour le jour de la ligne valide précédente du fichier, sinon la suivante, sinon le jour UTC de modification du fichier. `files_read` = fichiers ayant au moins une ligne ce jour-là.
- **`human_gaps`** : écarts entre messages humains consécutifs d'une même `sessionId`, tous deux le même jour. **`active_minutes`** : minutes distinctes avec un message humain.
- **Fusion (AD-16)** : chaque compteur = max(dernier envoyé, actuel) ; modèles appariés par nom ; `tool_versions` en union ; relevé émis seulement si la fusion diffère du dernier envoyé.
- **État** : lu, jamais écrit ici. Format minimal `{"state_version":1,"next_seq":n,"last_hash":h|null,"last_sent":{"claude_code":{"J":<relevé sans empreintes>}}}` ; absent = seq 1, rien envoyé. Story 1.3 l'écrira (note à laisser sur son ticket).

## Verification

**Commands:**
- `cargo fmt --all --check` (dans `cli/`) -- expected: aucun écart
- `cargo clippy --workspace --all-targets --locked -- -D warnings` -- expected: aucun avertissement
- `cargo test --workspace --locked` -- expected: tous verts, dont `inspect`, `claude_code`, `sans_reseau`
- `cmp contracts/releve.v1.schema.json _bmad-output/.../releve.v1.schema.json` -- expected: identiques

**Manual checks:**
- Critère 8 : le créateur lance `cargo run -p maxxer -- inspect --day <aujourd'hui>` et confirme la plausibilité ; seule cette sortie est montrée.


## Implementation Notes

Écarts au plan, décidés pendant l'implémentation (2026-12-07) :

- `sha2` est une dépendance de `sources` (calcul des empreintes), pas de `releve`.
- Dossier de données : `BaseDirs::data_dir()/maxxer` au lieu de `ProjectDirs`, pour coller aux chemins de l'arch-epic (`%APPDATA%\maxxer`, `~/Library/Application Support/maxxer`, `~/.local/share/maxxer`).
- Les messages humains sont aussi dédoublonnés par `uuid` (une même ligne peut être rejouée dans une autre session).
- `fingerprints.new` est tronqué à 50 000 empreintes par relevé ; le découpage en plusieurs envois viendra avec `sync` (story 1.3).
- Fixtures regroupées dans `nominal` (2.1.309 et 2.1.335 ensemble), plus `tolerance`, `modele_invalide`, `machine_a`, `machine_b`, au lieu d'un dossier par version.

Couverture de la matrice :

| Scénario | Test |
|---|---|
| Nominal | `inspect::critere_1_envoi_valide_et_sans_contenu`, `claude_code::critere_2_totaux_exacts_et_dedupliques` |
| Doublon, `<synthetic>` | `claude_code::critere_2_totaux_exacts_et_dedupliques` |
| Format inconnu | `claude_code::critere_3_format_inconnu_tolere` |
| Modèle hors motif | `claude_code::modele_hors_motif_ignore` |
| Purge | `inspect::critere_4_purge_jour_deja_plus_haut` |
| Hausse partielle | `inspect::hausse_partielle_max_champ_par_champ` |
| Empreintes déjà envoyées | `inspect::empreintes_deja_envoyees_retirees` |
| Rien de neuf | `inspect::rien_de_neuf` |
| Pas de Claude Code | `inspect::pas_de_claude_code`, `claude_code::dossier_absent` |
| État illisible | `inspect::etat_corrompu_erreur_sans_rien_effacer` |
| Critère 5 | `claude_code::critere_5_empreintes_comparables_entre_machines` |
| Critère 6 | `claude_code::critere_6_rythme_humain` |
| Critère 7 | `sans_reseau::critere_7_releve_et_sources_sans_reseau` |

Vérification locale (Windows, Rust 1.100.1) : `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` et `cargo test --workspace --locked` passent (22 tests) ; `cmp` du schéma : identiques. CI Linux et macOS non encore exécutée (pas de remote).

Après la revue (2026-12-07) : Smart App Control (activé) bloque l'exécution des binaires de test Windows non signés (os error 4551). Vérification refaite sous WSL 2 Ubuntu, Rust 1.100.1 : fmt, clippy `-D warnings` et `cargo test --workspace --locked` passent (23 tests). Windows : les binaires ne s'exécuteront qu'une fois signés (story 1.5).

## Review Triage Log

Lentille `quick`, itération 0 (2026-12-07). Aucun intent_gap ni bad_plan : pas de boucle.

| # | Constat | Verdict | Route | Preuve |
|---|---|---|---|---|
| 1 | `last_sent` sans `fingerprints` (format du plan et de la note 1.3) refusé par `Releve` (`deny_unknown_fields`, champ requis) | medium | patch | `fingerprints` sans `#[serde(default)]` ; `ecrire_etat` des tests écrivait des relevés complets. Corrigé : `#[serde(default)]`, et `ecrire_etat` retire les empreintes. |
| 2 | `fusion_max` réémet un jour quand seuls `parser.version`, `plan`, `rate_limits` ou `tool_versions` changent | medium | patch | Comparaison sur tout le relevé, alors qu'AD-16 exige qu'un compteur monte. Corrigé : ces champs sont repris de l'ancien avant comparaison ; test `fusion_sans_hausse_de_compteur_meme_si_le_parser_change`. |
| 3 | `EmpreintesIllisibles` affiche le chemin absolu sur stderr | low | patch | `p.display()` sur le chemin complet, interdit par « Never ». Corrigé : message avec `sent/<outil>/<jour>.fp` seulement. |
| 4 | `CLAUDE_CONFIG_DIR` découpé sur les virgules | low | patch | Écart au plan et à l'arch-epic (un seul dossier). Corrigé : chemin pris tel quel. |
| 5 | Un dossier `subagents` au-dessus de la racine marque tous les fichiers comme sous-agents | low | rejeté | Réel mais improbable au quotidien, et le correctif ajoute un paramètre (racine) à `lire_fichier`. |
| 6 | Un fichier purgé entre le listage et la lecture fait échouer tout `inspect` | medium | patch | `File::open` / `file_type` en `?`. Corrigé : `NotFound` ignoré ; les autres erreurs restent fatales et explicites. |
| 7 | Valeurs de `state.json` hors limites du schéma (`next_seq` 0, `active_minutes` > 60…) recopiées dans l'envoi | low | rejeté | Seul un état écrit à la main ou par un écrivain fautif y mène ; le correctif ajoute des gardes. À couvrir par la story 1.3, qui écrit l'état. |
| 8 | README : CI « à venir » alors que `cli.yml` existe ; ligne `handoff.md` | low | patch | Corrigé dans `README.md`. |
| 9 | Critère 4 sans vraie purge de fichiers ; critères 3 et 5 testés au niveau `sources` | false | rejeté | Une purge se traduit par un recalcul plus bas que l'état ; le test passe par ce même chemin (`fusion_max`). Les critères 3 et 5 sont placés dans `sources/tests` par le plan, et leur logique ne dépend pas du binaire. |

## Code Review

### 2026-12-14

**Revue des stories 1.1, 1.3 et 1.4 :** 7 `decision-needed`, 54 `patch`, 3 `defer`, 19 rejetés. Ci-dessous, ceux de la story 1.1.

- [x] [Review][Decision] Des lignes automatiques comptent comme messages humains (high) — Mesuré sur cette machine : 28 messages sur 321 (environ 9 %) sont des notifications de tâche, des sorties de commande ou des interruptions. Fausse `human_messages`, `active_minutes` et `human_gaps`. Options: (a) n'accepter que `origin.kind == "human"` quand `origin` existe, sans lire le texte ; (b) reconnaître aussi les débuts de texte connus (`<task-notification>`, `<local-command-stdout>`, `[Request interrupted`). Recommended: (a) puis (b) pour les lignes sans `origin` — mais (b) lit le début du texte, ce que le plan exclut aujourd'hui. [cli/crates/sources/src/claude_code.rs:360]
- [x] [Review][Decision] Les modèles Bedrock et Vertex sont rejetés, leur usage est perdu (high) — Reproduit : un modèle contenant `/` ou `@` ne passe pas le motif ; 999 tokens ignorés, seul `lines_skipped` monte. Options: (a) ramener l'identifiant au nom du modèle (`claude-…`) avant validation ; (b) compter sous un modèle fixe « inconnu ». Recommended: (a) — le contrat ne change pas et les totaux par modèle restent justes. [cli/crates/sources/src/claude_code.rs:269]
- [x] [Review][Decision] Un champ renommé par Claude Code donne 0 token sans alerte (high) — Usage absent, de mauvais type, ou `type` manquant : la ligne compte comme lue. C'est le cas que l'AD-18 veut détecter, mais le critère 3 demande que les champs manquants valent zéro. Options: (a) garder zéro, et compter aussi la ligne dans `lines_skipped` quand une réponse n'a pas d'`input_tokens`/`output_tokens` entiers ou quand `type` manque ; (b) laisser tel quel. Recommended: (a) — respecte le critère 3 et rend l'anomalie visible. [cli/crates/sources/src/claude_code.rs:128,334]
- [x] [Review][Decision] Des empreintes nouvelles ne partent pas après une purge partielle (medium) — `fusion_max` rend `None` si aucun compteur ne monte, même avec des empreintes jamais envoyées. La dédup entre machines les manque. Options: (a) envoyer aussi quand `fingerprints.new` n'est pas vide, et amender l'AD-16 ; (b) garder la règle actuelle. Recommended: (a) — les cumuls envoyés restent identiques, donc sans risque de baisse. [cli/crates/releve/src/lib.rs:549]
- [x] [Review][Decision] Le plan actuel est appliqué à tous les jours passés (low) — Après un changement d'abonnement, l'historique envoyé pour la première fois porte le nouveau plan. Options: (a) préciser dans le schéma que c'est le plan au moment de l'extraction ; (b) ne le mettre que sur le jour courant. Recommended: (a) — aucun effet sur le serveur. [cli/crates/sources/src/claude_code.rs:350]
- [x] [Review][Patch] Une date extrême fait planter toutes les commandes (high) — Reproduit avec la même version de `time` : `to_offset` panique sur `9999-12-31T23:59:59-01:00`. Utiliser `checked_to_offset`. [cli/crates/sources/src/commun.rs:29]
- [x] [Review][Patch] Une réponse sans `requestId` est comptée à chaque ligne (high) — Une réponse écrite sur plusieurs lignes gonfle tokens et messages. Dédupliquer sur `message.id` seul. Aucun cas sur cette machine (2 791 lignes assistant). [cli/crates/sources/src/claude_code.rs:309]
- [x] [Review][Patch] Un fichier sans aucune date est daté par sa modification (high) — Jours fantômes qui se déplacent à chaque modification ; avant l'an 2000, le serveur répond 400 et toute la chaîne se bloque. [cli/crates/sources/src/claude_code.rs:206]
- [x] [Review][Patch] Un seul fichier illisible bloque toute la synchro (medium) — Reproduit. Une erreur de droits arrête tous les outils, et les envois déjà en file ne partent pas. Isoler par fichier et par outil, et toujours vider la file. [cli/crates/sources/src/claude_code.rs:84, cli/crates/maxxer/src/main.rs:127,291]
- [x] [Review][Patch] Plus de 32 modèles en un jour : coupe alphabétique silencieuse (medium) — Un modèle déjà envoyé peut disparaître, ce qui fait baisser un cumul (AD-16). Garder les anciens, puis les plus gros. [cli/crates/sources/src/commun.rs:258, cli/crates/releve/src/lib.rs:527]
- [x] [Review][Patch] `rate_limits` connu remplacé par `null` (medium) — Contrairement au plan, l'ancien instantané n'est pas repris. [cli/crates/releve/src/lib.rs:543]
- [x] [Review][Patch] Une dernière ligne en cours d'écriture compte comme illisible (medium) — `fusion_max` rend l'erreur permanente. Ignorer une dernière ligne sans retour à la ligne qui ne se lit pas. [cli/crates/sources/src/claude_code.rs:176]
- [x] [Review][Patch] Les liens symboliques sont ignorés en silence (medium) — Un projet lié sous `projects/` n'est pas compté. Suivre les liens avec une protection contre les boucles. [cli/crates/sources/src/commun.rs:138]
- [x] [Review][Patch] Un dossier parent nommé `subagents` efface les messages humains (medium) — Ne regarder que le chemin sous la racine configurée. [cli/crates/sources/src/claude_code.rs:170]
- [x] [Review][Patch] Un message avec seulement une image n'est pas compté (medium) — Compter aussi les blocs `image` et `document`. Aucun cas sur cette machine. [cli/crates/sources/src/claude_code.rs:370]
- [x] [Review][Patch] Test manquant : `inspect --tool` (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : fusion des modèles, heures et écarts (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : copies d'un message à cheval sur minuit (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : ligne sans date en début de fichier (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : résumés de compaction et `isSidechain` (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : messages humains rejoués (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : réponses sans `requestId` (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : relevé Codex validé contre le schéma (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : limites des tranches `human_gaps` (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] `inspect` filtré montre un envoi qui ne partira pas (low) — Avec `--day` ou `--tool`, ou Cursor activé, les octets diffèrent de ceux de `sync`. Le signaler sur la sortie d'erreur. [cli/crates/maxxer/src/main.rs:166]
- [x] [Review][Patch] Petites corrections du contrat (low) — Une version finale est triée avant sa bêta ; « 64 bits » alors que le maximum est 2^53−1 ; liste de crates réseau incomplète ; pas de vecteur fixe d'empreinte. [cli/crates/releve/src/lib.rs:185, contracts/releve.v1.schema.json:224, cli/crates/maxxer/tests/sans_reseau.rs]
- [x] [Review][Defer] Une copie plus ancienne d'un message pourrait le compter sur deux jours [cli/crates/sources/src/claude_code.rs:291] — deferred: medium non vérifié ; à trancher en observant si une copie de transcript garde bien l'horodatage d'origine

Rejets communs aux trois stories : voir le plan de la story 1.3.

**Suite (2026-12-14) :** toutes les décisions suivent la recommandation, accord du créateur ; tous les correctifs sont appliqués. `PARSER_VERSION` passe à 2. La règle « message humain » des Design Notes est remplacée : `origin.kind` tranche, sinon le début du texte est comparé à une liste fixe, sans être copié.
