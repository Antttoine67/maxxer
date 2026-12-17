# maxxer

Capteur local qui mesure l'usage de Claude Code, Codex, Antigravity et Cursor et prépare des relevés journaliers.
Codex, Antigravity et Cursor ne sont testés que sur des données synthétiques.

**Cursor est désactivé par défaut.** Ses tokens ne sont pas sur le disque : `maxxer cursor on` lit ton jeton de
session Cursor, l'envoie à cursor.com seulement (jamais à maxxer) et télécharge tes chiffres par une API non
documentée, qui peut changer ou être refusée par Cursor. `maxxer cursor off` arrête et efface.

## Installer maxxer

Linux et macOS :

```sh
curl -fsSL https://github.com/Antttoine67/maxxer/releases/latest/download/install.sh | sh
```

Windows (PowerShell) :

```powershell
irm https://github.com/Antttoine67/maxxer/releases/latest/download/install.ps1 | iex
```

Le script télécharge le binaire de ta machine depuis la dernière release, vérifie sa somme dans `SHA256SUMS`
et, si `minisign` est installé, sa signature. Il installe maxxer sans droits administrateur, dans `~/.local/bin`
(Linux, macOS) ou `%LOCALAPPDATA%\maxxer` (Windows), et dit comment ajouter ce dossier au `PATH`.

Binaires publiés : Linux x86_64 (glibc 2.36 ou plus récente), Windows x86_64, macOS Apple Silicon et Intel.
Ailleurs (Linux ARM, musl, Windows ARM…), [compile maxxer depuis les sources](#compiler-depuis-les-sources).

### Installation manuelle

Télécharge depuis [Releases](https://github.com/Antttoine67/maxxer/releases/latest) le binaire de ton
système (`maxxer-<cible>`, `.exe` sous Windows) et sa signature (`.minisig`), puis vérifie-la avec
[minisign](https://jedisct1.github.io/minisign/) :

```sh
minisign -Vm maxxer-x86_64-unknown-linux-gnu -P RWRr3qicV4uQ0dG84LIBsDK83XOaVZr0xPKV2XxB10ppMVhBTql5XKrP
```

La vérification doit afficher `Signature and comment signature verified` et le commentaire
`maxxer <version> <cible>`. Clés publiques du créateur (celles de
[`cli/crates/maxxer/`](cli/crates/maxxer/), compilées dans maxxer) :

| Clé | Valeur |
|---|---|
| Principale | `RWRr3qicV4uQ0dG84LIBsDK83XOaVZr0xPKV2XxB10ppMVhBTql5XKrP` |
| Secours, gardée hors ligne | `RWQOuxTNru16TUAtR6/y8tvphmRnnzN7GagwADdqqhebeMBsjTjE87V3` |

Une signature est valable si l'une des deux la vérifie.

- **Linux, macOS :** `chmod +x maxxer-<cible>`, puis renomme-le en `maxxer` dans un dossier du `PATH`.
- **Windows :** maxxer n'a pas de signature payante, donc SmartScreen peut afficher « éditeur inconnu ».
  Clique sur « Informations complémentaires », puis « Exécuter quand même ». La signature minisign est ce
  qui garantit le binaire.
- **macOS :** un binaire téléchargé par le navigateur est mis en quarantaine (pas de notarisation Apple).
  Autorise-le avec `xattr -d com.apple.quarantine maxxer`. Le script d'installation n'a pas ce problème.

### Mettre à jour

```sh
maxxer self-update
```

La commande télécharge la dernière release pour ta machine et vérifie sa signature avec les clés compilées
dans maxxer. Elle ne remplace le binaire que si tout est valide ; sinon l'ancien reste intact. maxxer ne se
met jamais à jour sans cette commande. Elle n'existe pas pour un binaire compilé pour une autre cible
que les quatre publiées.

### Compiler depuis les sources

Il faut [Rust](https://rustup.rs) ; la version est fixée par `cli/rust-toolchain.toml`.

```sh
git clone https://github.com/Antttoine67/maxxer.git
cd maxxer/cli
cargo build --release --locked -p maxxer   # binaire dans target/release/maxxer
```

## En bref

Un classement des devs qui codent avec l'IA. Un programme sur le PC du joueur compte son usage et
n'envoie que des chiffres ; le site les reçoit, calcule un score et affiche les cartes des joueurs.

![Aperçu du site, avec des joueurs fictifs](docs/apercu.png)

*Aperçu avec des joueurs fictifs. Le style est provisoire.*

## Héberger le site

Il faut un serveur dans l'Union européenne avec Node 22, PostgreSQL, HTTPS et une adresse web.
La marche à suivre est dans [`web/README.md`](web/README.md).

État : essayé en local seulement, à réserver à quelques personnes de confiance. Les joueurs se connectent avec
GitHub, valident leurs machines et peuvent supprimer leur compte ; il faut une application OAuth GitHub
(voir [`web/README.md`](web/README.md#connexion-github)).

## Organisation du dossier

| Dossier / fichier | Rôle |
|---|---|
| `cli/` | Le code Rust (workspace Cargo). |
| `cli/crates/releve/` | Types du contrat `releve.v1`, fusion et sérialisation. |
| `cli/crates/sources/` | Lecture des données locales (Claude Code, Codex, Antigravity, Cursor), fixtures de test. |
| `cli/crates/maxxer/` | Le binaire `maxxer` (commandes `inspect`, `login`, `sync`, `schedule`, `cursor`, `self-update`), clés publiques minisign. |
| `web/` | Serveur (Next.js) qui reçoit les envois. Voir `web/README.md`. |
| `db/migrations/` | Schéma PostgreSQL. |
| `contracts/` | Schéma JSON du relevé (`releve.v1.schema.json`), source de vérité partagée. |
| `.github/workflows/` | CI (`cli.yml` : fmt, clippy, tests sur Linux, Windows, macOS ; `release.yml` : binaires signés sur un tag `v*`). |
| `install.sh`, `install.ps1` | Installation en une commande, publiés avec chaque release. |
| `_bmad-output/` | Documents produit : brainstorm, recherche, PRD, architecture, epics et stories. |
| `_bmad/`, `.claude/`, `skills-lock.json` | Outillage BMad et skills Claude. Ne pas déplacer : les outils s'y attendent. |

## Commandes utiles

Depuis `cli/` :

```sh
cargo test --workspace --locked
cargo run -p maxxer -- inspect
cargo run -p maxxer -- inspect --day 2026-12-07
cargo run -p maxxer -- inspect --tool codex   # claude_code, codex, antigravity ou cursor
cargo run -p maxxer -- cursor on              # ou off
cargo run -p maxxer -- login     # demande MAXXER_API_URL
cargo run -p maxxer -- sync      # idem
cargo run -p maxxer -- schedule install   # synchro toutes les heures et en fin de session Claude Code
cargo run -p maxxer -- schedule remove
```

## Pour le créateur : publier une release

1. Passer la version de `[workspace.package]` dans `cli/Cargo.toml` (par exemple `0.1.1`), lancer
   `cargo build` pour mettre `cli/Cargo.lock` à jour, committer.
2. Pousser `main` sur GitHub, puis le tag : `git tag v0.1.1 && git push github v0.1.1`.
3. Le workflow `release` vérifie que le tag égale la version, construit les quatre binaires deux fois chacun
   et compare leurs sommes. Le job « Signer et publier » attend ton approbation dans l'environnement
   `release` (onglet Actions). Une fois approuvé, il signe, publie un brouillon, vérifie ses 11 fichiers et
   le rend public. Au moindre échec, rien n'est publié.

L'environnement `release` contient les secrets `MINISIGN_SECRET_KEY` (le contenu de
`~/.minisign/maxxer.key`) et `MINISIGN_PASSWORD`. Une règle protège les tags `v*`.

### Si la clé principale fuit

La clé de secours sert à ça : les binaires déjà installés l'acceptent.

1. Retirer tout de suite `MINISIGN_SECRET_KEY` et `MINISIGN_PASSWORD` de l'environnement `release`.
2. Créer une nouvelle clé de secours : `minisign -G -E -p nouvelle-secours.pub -s ~/.minisign/maxxer-secours-2.key`.
3. Dans le dépôt, l'ancienne clé de secours devient la principale (`maxxer-secours.pub` copié sur `maxxer.pub`),
   la nouvelle devient la clé de secours (`maxxer-secours.pub`). Mettre à jour les deux clés dans
   `install.sh`, `install.ps1` et ce README (le test `scripts_avec_les_cles_compilees` vérifie les scripts).
4. Mettre la clé de secours privée et son mot de passe dans les secrets, puis publier une nouvelle version.
   Elle ne contient plus la clé qui a fui.
5. Prévenir les joueurs de lancer `maxxer self-update` vite : tant qu'ils ne l'ont pas fait, la clé qui a fui
   peut encore signer une mise à jour qu'ils accepteraient.

### Rejouer le build Linux

Le binaire Linux est reproductible bit à bit. Depuis un clone du dépôt, au tag de la release
(`git checkout v0.1.1`), avec Docker ou Podman :

```sh
podman run --rm -v "$PWD:/maxxer:Z" -w /maxxer/cli \
  docker.io/library/rust:1.100.1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 \
  sh -c 'RUSTFLAGS="--remap-path-prefix=/maxxer=/maxxer --remap-path-prefix=/usr/local/cargo=/cargo" \
    cargo build --release --locked -p maxxer --target x86_64-unknown-linux-gnu \
    && sha256sum target/x86_64-unknown-linux-gnu/release/maxxer'
```

La somme doit égaler la ligne `maxxer-x86_64-unknown-linux-gnu` du `SHA256SUMS` de la release. Les
binaires Windows et macOS sont vérifiés comme déterministes (deux builds identiques dans la CI), sur
l'image de runner notée dans la release, mais pas reproductibles ailleurs : les compilateurs C et les
linkers de ces images changent.
