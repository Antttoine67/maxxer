# maxxer

Capteur local qui mesure l'usage de Claude Code (et bientôt Codex) et prépare des relevés journaliers.

## En bref

Un classement des devs qui codent avec Claude Code. Un programme sur le PC du joueur compte son usage et
n'envoie que des chiffres ; le site les reçoit, calcule un score et affiche les cartes des joueurs.

![Aperçu du site, avec des joueurs fictifs](docs/apercu.png)

*Aperçu avec des joueurs fictifs. Le style est provisoire.*

## Héberger le site

Il faut un serveur dans l'Union européenne avec Node 22, PostgreSQL, HTTPS et une adresse web.
La marche à suivre est dans [`web/README.md`](web/README.md).

État : essayé en local seulement, à réserver à quelques personnes de confiance. Il manque encore la
suppression de compte et la connexion GitHub.

## Organisation du dossier

| Dossier / fichier | Rôle |
|---|---|
| `cli/` | Le code Rust (workspace Cargo). |
| `cli/crates/releve/` | Types du contrat `releve.v1`, fusion et sérialisation. |
| `cli/crates/sources/` | Lecture des données locales (Claude Code), fixtures de test. |
| `cli/crates/maxxer/` | Le binaire `maxxer` (commandes `inspect`, `login`, `sync`). |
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
cargo run -p maxxer -- login     # demande MAXXER_API_URL
cargo run -p maxxer -- sync      # idem
```
