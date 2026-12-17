# maxxer

Capteur local qui mesure l'usage de Claude Code, Codex, Antigravity et Cursor et prépare des relevés journaliers.
Codex, Antigravity et Cursor ne sont testés que sur des données synthétiques.

**Cursor est désactivé par défaut.** Ses tokens ne sont pas sur le disque : `maxxer cursor on` lit ton jeton de
session Cursor, l'envoie à cursor.com seulement (jamais à maxxer) et télécharge tes chiffres par une API non
documentée, qui peut changer ou être refusée par Cursor. `maxxer cursor off` arrête et efface.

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
| `cli/crates/maxxer/` | Le binaire `maxxer` (commandes `inspect`, `login`, `sync`, `schedule`, `cursor`). |
| `web/` | Serveur (Next.js) qui reçoit les envois. Voir `web/README.md`. |
| `db/migrations/` | Schéma PostgreSQL. |
| `contracts/` | Schéma JSON du relevé (`releve.v1.schema.json`), source de vérité partagée. |
| `.github/workflows/` | CI (`cli.yml` : fmt, clippy, tests sur Linux, Windows, macOS). |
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
