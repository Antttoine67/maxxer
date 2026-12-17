---
title: 'Installer un maxxer signé et le garder à jour'
type: feature
ticket: '5'
created: '2026-12-17'
status: in-progress
baseline_revision: '1b2ebcd3ad877d9eecd4f22dbd11f7fde506aaac'
route: full
route_source: auto
risk: high
review: ''
review_source: ''
lenses_ran: []
review_loop_iteration: 0
context:
  - _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** R9

**Problem:** Aucun binaire n'est publié : il faut installer Rust et compiler maxxer, et rien ne permet de le garder à jour. Le concurrent s'installe en une commande (`npx`) : c'est la première porte à ouvrir.

**Approach:**
- **Publication :** un tag `v*` sur le dépôt public `Antttoine67/maxxer` lance une CI qui construit quatre binaires (Linux, Windows, macOS ARM et Intel) et vérifie leur déterminisme. Elle les signe avec minisign dans un environnement protégé, puis publie une release complète, ou rien. La release contient aussi `install.sh` (Linux, macOS) et `install.ps1` (Windows), qui installent maxxer en une commande dans un dossier de l'utilisateur.
- **Mise à jour :** `maxxer self-update` résout la dernière release, télécharge la signature puis le binaire de sa propre cible, et les vérifie avec les clés publiques compilées dans le binaire (AD-22). Il ne remplace le binaire que si tout est valide.

## Boundaries & Constraints

**Always:**
- **AD-22 :** minisign (Ed25519), `cargo build --locked`, toolchain épinglée.
- **Clés compilées :** deux clés publiques, la principale et une clé de secours gardée hors ligne. Une signature est acceptée si l'une des deux la vérifie.
- **Commentaire signé :** chaque signature porte le commentaire de confiance exact `maxxer <x.y.z> <cible>`. Il est lu seulement après la vérification, qui doit le couvrir. `self-update` exige la cible du binaire qui tourne, une version strictement plus récente, et la même version que le tag de la release.
- **Vérification en mémoire :** le binaire est vérifié tant qu'il est en mémoire, puis écrit dans un fichier temporaire créé de façon exclusive dans le dossier du binaire, puis remplacé.
- **Échec sans dégât :** en cas d'échec, l'ancien binaire reste identique octet pour octet, la commande explique la cause et sort en erreur. « Déjà à jour » sort en succès.
- **Réseau :** `https` uniquement. Redirections suivies à la main : 3 sauts au plus, hôte exactement `github.com` ou finissant par `.githubusercontent.com`. Signature de 4 Kio au plus, binaire de 64 Mio au plus. Tout le code réseau reste dans `reseau.rs`.
- **Secrets :** la clé privée et son mot de passe ne vivent que dans l'environnement GitHub `release`, protégé par l'approbation du créateur. Seul le job de publication y accède.

- **Installation en une commande :** `install.sh` et `install.ps1` téléchargent depuis la dernière release le binaire de la machine, vérifient sa somme dans `SHA256SUMS` et, si `minisign` est présent, sa signature. Ils installent sans droits administrateur dans un dossier de l'utilisateur (`~/.local/bin`, `%LOCALAPPDATA%\maxxer`) et disent comment l'ajouter au `PATH`.

**Never:** signature payante (Authenticode, notarisation Apple) ; installation qui demande `sudo` ou les droits administrateur ; mise à jour sans commande explicite ; surcharge de l'URL ou de la clé dans un binaire de production ; `pull_request_target`, `workflow_dispatch` ou cache dans le workflow de release ; release publiée incomplète.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| R9 | Mise à jour valide | binaire 0.1.0, dernière release `v0.2.0` signée pour sa cible | binaire remplacé ; `--version` affiche 0.2.0 | — |
| R9 | Déjà à jour | dernière release de même version ou plus ancienne | « déjà à jour », binaire non téléchargé, succès | — |
| R9 | Signature altérée | signature d'un autre fichier, ou binaire modifié | refus expliqué | ancien binaire intact |
| R9 | Signature absente | signature en 404 | refus expliqué | ancien binaire intact |
| R9 | Clé inconnue | signature valide d'une autre clé | refus | ancien binaire intact |
| R9 | Autre cible ou retour en arrière | signature valide, mais commentaire d'une autre cible, d'une version plus ancienne ou différente du tag | refus | ancien binaire intact |
| R9 | Cible non publiée | binaire compilé pour une cible hors des quatre (musl, Linux ARM…) | « aucun binaire publié pour <cible> », avant tout accès réseau | — |
| R9 | Redirection étrangère | `Location` vers un autre hôte, ou en `http` | refus | ancien binaire intact |
| R9 | Trop gros ou coupé | binaire de plus de 64 Mio, réponse tronquée, réseau coupé | erreur claire | ancien binaire intact |
| R9 | Dossier protégé | binaire dans un dossier non inscriptible | message qui indique les droits nécessaires | ancien binaire intact |
| R9 | Installation en une commande | `curl -fsSL …/releases/latest/download/install.sh \| sh` sur Linux ou macOS, `irm …/install.ps1 \| iex` sur Windows | maxxer installé dans le dossier de l'utilisateur ; `maxxer --version` répond | somme fausse : rien n'est installé ; système non publié : message clair |
| R9 | Release CI | tag `v0.1.0` égal à la version de `Cargo.toml` | release publique de 11 fichiers : 4 binaires, 4 signatures, `install.sh`, `install.ps1`, `SHA256SUMS` qui couvre binaires et scripts | tag différent de la version, ou cible en échec : rien n'est publié |
| R9 | Déterminisme | deux builds du même commit dans deux dossiers différents | mêmes sommes, sinon la release échoue | — |

**Décisions (2026-12-17, créateur) :**
- Aucune signature payante. Windows affichera « éditeur inconnu » (SmartScreen), et le README explique comment autoriser le binaire sur macOS.
- Le dépôt entier devient public sur GitHub sous `Antttoine67/maxxer`. GitLab reste le dépôt de travail.
- L'installation en une commande entre dans la story (après l'analyse du concurrent claudeusage.com).

**Décision (2026-12-17, créateur, approbation du plan) :** l'exigence 2 du ticket (« même tag reconstruit → mêmes sommes ») devient : reproductible bit à bit sous Linux, construit dans un conteneur épinglé que chacun peut rejouer ; vérifiée comme déterministe sous Windows et macOS, avec l'image du runner notée dans la release. Raison : les compilateurs C et les linkers des runners Windows et macOS changent avec les images de GitHub.

</frozen-after-approval>

## Code Map

- `cli/crates/maxxer/src/main.rs` -- `enum Commande` (l. 41), dispatch (l. 111), `#[command(version)]` (l. 32). Les erreurs sortent par `Err(String)`, affichées sous la forme `maxxer : …`, avec `ExitCode::FAILURE` (l. 122-127). Ne pas ajouter la commande à `rappeler_echec` (l. 102-110).
- `cli/crates/maxxer/src/reseau.rs` -- seul module réseau. On y trouve `max_redirects(0)` et `boucle_locale` (l. 27) pour le `http` local des tests. `Cursor::configure` (l. 104-110) est le modèle d'un agent avec `proxy(None)`. Le proxy du système reste permis pour la mise à jour, puisque TLS et la signature protègent.
- `ureq` 3.6.0 -- `read_to_vec()` plafonne à 10 Mio (`body/mod.rs:30`) : il faut `body_mut().with_config().limit(n).read_to_vec()`. Pas de filtre d'hôte dans les redirections, d'où le suivi manuel.
- `cli/crates/maxxer/src/jeton.rs:42-48` -- modèle d'une surcharge réservée aux binaires de test (`cfg!(debug_assertions)`).
- `cli/crates/maxxer/tests/serveur/mod.rs` -- répond `(u16, String)` en JSON, sans en-têtes (l. 18, 69-73). Il faut l'étendre aux en-têtes et aux corps binaires sans casser ses usages actuels. Il est aussi inclus dans les tests unitaires (`main.rs:7-10`).
- `cli/crates/maxxer/tests/commun/mod.rs:9-30` -- dossiers temporaires et `CARGO_BIN_EXE_maxxer`.
- `cli/crates/maxxer/tests/sans_reseau.rs` -- garantit que `releve` et `sources` n'ont aucune crate réseau : `minisign-verify` va dans `maxxer` seulement.
- `cli/rust-toolchain.toml` -- 1.100.1, sans `targets`. `.github/workflows/cli.yml` -- CI de vérification sur trois systèmes, qui doit rester verte.
- `README.md:48-56` -- installation actuelle par compilation.

## Tasks & Acceptance

**Execution:**
- [ ] `cli/Cargo.toml`, `cli/crates/maxxer/Cargo.toml`, `cli/Cargo.lock` -- dépendances aux versions fixées : `minisign-verify` (celle de l'arch-epic, 0.3.0 si elle compile), `self-replace`, `tempfile`. En dev, `minisign` pour signer avec une clé de test générée dans le test. Le lock change en ligne. Vérifier les licences (MIT ou Apache).
- [ ] `cli/crates/maxxer/build.rs` (nouveau) -- exporter `TARGET` dans la variable `MAXXER_CIBLE`.
- [x] `cli/crates/maxxer/maxxer.pub`, `cli/crates/maxxer/maxxer-secours.pub` -- clés Ed25519 du créateur (créées le 2026-12-17 avec `minisign -G -E` ; minisign 2.0.1 fait du SLH-DSA par défaut, non pris en charge), lues par `include_str!`.
- [ ] `cli/crates/maxxer/src/reseau.rs` -- deux fonctions :
  - **résoudre le tag :** `GET releases/latest`, avec `Location` lue sans la suivre ;
  - **télécharger un fichier de `releases/download/<tag>/` :** suivi manuel des redirections, `https_only` hors binaire de test, limites de taille.
- [ ] `cli/crates/maxxer/src/maj.rs` (nouveau), `main.rs` -- commande `self-update` (doc-comment en français), dans cet ordre :
  1. refuser une cible non publiée avant tout accès réseau ;
  2. résoudre le tag, s'arrêter si le binaire est déjà à jour ;
  3. télécharger la signature, puis le binaire, en mémoire ;
  4. vérifier avec `verify(…, false)`, ce qui refuse le mode non prehashed, contre l'une des deux clés ;
  5. lire et contrôler le commentaire (cible, version, tag) ;
  6. écrire dans un `tempfile` exclusif, avec les droits 0o755 sous Unix ;
  7. appeler `self_replace`, et supprimer le fichier temporaire en cas d'échec.

  En binaire de test seulement, `MAXXER_UPDATE_URL` (`http` local accepté) et `MAXXER_UPDATE_PUBKEY` surchargent l'URL et la clé.
- [ ] `cli/crates/maxxer/tests/serveur/mod.rs`, `tests/maj.rs` -- une ligne de matrice client par test. La copie de `CARGO_BIN_EXE_maxxer` est placée dans un dossier temporaire. Le remplacement se vérifie par comparaison d'octets sur tous les systèmes ; l'exécution d'un script `maxxer 9.9.9` seulement sous `#[cfg(unix)]`. Ajouter un test qui prouve que le binaire release ignore les deux surcharges.
- [ ] `.github/workflows/release.yml` (nouveau) -- sur `push` de tags `v*` uniquement.
  - **Contrôle :** le tag doit égaler la version de `Cargo.toml`.
  - **Construction**, permissions `contents: read`, sans secret :
    - Linux dans `rust:1.100.1-bookworm` épinglé par digest (glibc 2.36 minimum) ;
    - Windows avec `-C link-arg=/Brepro -C link-arg=/PDBALTPATH:%_PDB%`, sans publier le PDB ;
    - macOS ARM, et Intel avec `rustup target add x86_64-apple-darwin` ;
    - partout, `--remap-path-prefix` sur le dépôt et sur le `CARGO_HOME` ;
    - chaque binaire est reconstruit dans un second checkout, à un autre chemin, et les sommes sont comparées.
  - **Publication** (`needs:` toute la matrice, `environment: release`, `contents: write`) :
    - minisign installé par `apt` ;
    - clé écrite dans `$RUNNER_TEMP` avec `umask 077`, puis effacée ;
    - `printf '%s\n' "$MINISIGN_PASSWORD" | minisign -S -t "maxxer $V $CIBLE"` ;
    - `SHA256SUMS`, puis `gh release create --draft` ;
    - vérification des 11 fichiers, puis `gh release edit --draft=false` ; l'image de chaque runner est notée dans les notes de release.
  - **Hygiène :** actions épinglées par SHA, `persist-credentials: false`, et aucune expression `${{ }}` de secret ou de nom de tag dans un `run:` (passer par `env:`).
- [ ] `install.sh` (POSIX `sh`, `shellcheck` si disponible) et `install.ps1` (nouveaux, à la racine) -- détection de la cible, téléchargement depuis `releases/latest/download/`, contrôle de la somme puis de la signature si `minisign` est présent, installation dans le dossier de l'utilisateur, aucune élévation de droits. Un test lance `install.sh` contre le faux serveur (URL de base surchargée par variable d'environnement) et vérifie l'installation, puis un refus sur une somme fausse.
- [ ] `README.md` -- installation en une commande en tête, puis installation manuelle par système depuis Releases :
  - vérification avec `minisign -Vm` et les clés affichées ;
  - SmartScreen, et `xattr -d com.apple.quarantine` sur macOS ;
  - `maxxer self-update`, et compilation depuis les sources (pas de `self-update` hors des quatre cibles) ;
  - pour le créateur : release, rotation de clé en cas de fuite, et comment rejouer le build Linux.

**Acceptance Criteria:**
- R9: WHEN un tag de version est poussé et approuvé, la CI shall publier une release de 11 fichiers, ou ne rien publier.
- R9: WHEN un utilisateur lance la commande d'installation d'une ligne, le script shall installer maxxer sans demander de droits administrateur.
- R9: WHEN `self-update` échoue ou refuse, le binaire en place shall rester identique octet pour octet.
- R9: le binaire de production shall ignorer `MAXXER_UPDATE_URL` et `MAXXER_UPDATE_PUBKEY`.

## Étapes du créateur (hitl)

1. **Fait le 2026-12-17.** `sudo dnf install minisign`, puis deux paires de clés Ed25519 (option `-E`), chacune avec son mot de passe :
   - `minisign -G -p cli/crates/maxxer/maxxer.pub -s ~/.minisign/maxxer.key`
   - `minisign -G -p cli/crates/maxxer/maxxer-secours.pub -s ~/.minisign/maxxer-secours.key`

   Garder la clé de secours hors ligne (clé USB) et ne coller aucune clé privée nulle part.
2. **Après la relecture du code :**
   - créer `Antttoine67/maxxer`, public ;
   - `git remote add github git@github.com:Antttoine67/maxxer.git`, puis pousser `main` ;
   - créer l'environnement `release` (approbation du créateur, tags `v*` seulement), avec les secrets `MINISIGN_SECRET_KEY` et `MINISIGN_PASSWORD` ;
   - créer une règle qui protège les tags `v*`.
3. **Pousser `v0.1.0`**, approuver le job, installer le binaire publié, puis passer la version à 0.1.1, pousser `v0.1.1` et lancer un vrai `maxxer self-update`.

## Implementation Notes

## Plan Change Log

## Review Triage Log

- 2026-12-17, relecture du plan par quatre relecteurs (couverture, sécurité, CI, faisabilité). Retenus et intégrés :
  - limite de 10 Mio de `ureq` ;
  - pas de filtre d'hôte dans les redirections, d'où le suivi manuel ;
  - cible connue par `build.rs`, avec la ligne « cible non publiée » ;
  - release en brouillon publiée seulement si elle est complète ;
  - tag résolu une fois, contre la course entre signature et binaire ;
  - vérification en mémoire et `tempfile` exclusif, avec la ligne « dossier protégé » ;
  - environnement protégé et règle sur les tags `v*` ;
  - actions épinglées, `persist-credentials`, mot de passe passé par l'entrée standard ;
  - clé de secours ;
  - fin de vie d'ubuntu-22.04, remplacé par un conteneur bookworm ;
  - cible x86_64 sur macOS ARM ;
  - remap de `CARGO_HOME`, `/PDBALTPATH` ;
  - second checkout ;
  - test Windows sans script ;
  - faux serveur étendu ;
  - nom unique des signatures ;
  - étapes du créateur complétées (remote, passage à 0.1.1) ;
  - versions fixées ;
  - numéros de ligne.

  Mesuré par un relecteur sur Fedora : avec les deux remaps, deux clones donnent le même SHA-256.

  Reformulation de l'exigence de reproductibilité approuvée par le créateur (voir le bloc d'intention).

## Design Notes

- **Résolution :** `GET https://github.com/Antttoine67/maxxer/releases/latest` répond par une redirection vers `…/releases/tag/vX.Y.Z`. On lit le tag dans `Location`, puis on télécharge depuis `…/releases/download/vX.Y.Z/`. Sans API GitHub, il n'y a pas de limite de débit. Une pré-release ou un brouillon ne sont jamais « latest ».
- **Fichiers :** `maxxer-<cible>` avec `.exe` sous Windows, et la signature au nom du binaire suivi de `.minisig` (par exemple `maxxer-x86_64-pc-windows-msvc.exe.minisig`).
- **Versions :** `x.y.z`, comparées comme trois entiers.
- **Risques acceptés :**
  - un attaquant placé sur le réseau peut au mieux bloquer une mise à jour, puisque TLS vers GitHub et la signature protègent ;
  - si la clé principale fuit, une version signée par la clé de secours ne contient plus que cette clé et une nouvelle clé de secours (procédure du README).

## Verification

**Commands:**
- `cd cli && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked` -- expected: vert.
- Deux clones du dépôt dans le dossier temporaire, `cargo build --release --locked -p maxxer` avec les mêmes `RUSTFLAGS` que la CI -- expected: même SHA-256.
- `actionlint` s'il est disponible, sinon relecture ligne à ligne du workflow -- expected: sans erreur.

**Manual checks:**
- Créateur : release `v0.1.0` de 11 fichiers, installation en une commande sur Fedora, puis `self-update` réel de 0.1.0 vers 0.1.1.
