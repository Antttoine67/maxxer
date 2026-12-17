---
title: "maxxer — Colonne vertébrale d'architecture"
template: arch-spine
label: "Architecture Spine"
version: 1.0.0
status: final
created: "2026-12-06"
updated: "2026-12-06"
sources:
  - _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md
  - _bmad-output/research-claude-code-codex-usage-anti-cheat/research-claude-code-codex-usage-anti-cheat.md
---

# maxxer — Colonne vertébrale d'architecture

## Table of Contents
- [Context and inherited invariants](#context-and-inherited-invariants) : PRD, OKR, INV
- [Coupling radar](#coupling-radar) : ce qui traverse plusieurs epics
- [Design paradigm and boundaries](#design-paradigm-and-boundaries) : monolithe modulaire, CLI capteur
- [Invariants and decisions](#invariants-and-decisions) : AD-1 à AD-13
- [Consistency conventions](#consistency-conventions) : nommage, IDs, dates, erreurs
- [Stack](#stack) : Rust, Next.js, PostgreSQL
- [Structural seed and operations](#structural-seed-and-operations) : hébergement, charge, coûts, arborescence, ERD
- [Contract index](#contract-index) : relevé, histogramme, jeton machine
- [Capability map](#capability-map) : E01 à E04
- [Explicitly deferred decisions](#explicitly-deferred-decisions) : ce qui attend les `arch-epic`
- [Open questions](#open-questions) : décisions tranchées, hypothèses restantes

## Context and inherited invariants

Construit sur le [PRD de l'initiative](../prd-maxxer/prd-maxxer.md) (final) et la [recherche technique](../../research-claude-code-codex-usage-anti-cheat/research-claude-code-codex-usage-anti-cheat.md). Produit neuf : aucun code existant, aucune architecture parente.

**Seuils à tenir.**
- **Joueurs classés (OKR-1)** : 500 (Passable) / 2 000 (Good) ; la conception doit laisser de la place à 10 000 (Excellent).
- **Part virale (OKR-2)** : 20 % / 35 % — exige la source de chaque inscription.
- **Top propre (OKR-3)** : ≤ 5 / ≤ 2 tricheurs avérés dans le top 100 Ranked — exige des signaux revus à la main.
- **Retour des joueurs (OKR-4)** : 25 % / 40 % synchronisent en semaine 4 — exige un événement de synchro par joueur.

**Invariants hérités.** Jamais de contenu (INV-1), ce qui part est ce qu'on voit (INV-2), rang non achetable (INV-3), vérité côté serveur (INV-4), post-inscription seulement (INV-5), une valeur par machine-jour (INV-6), pas de sanction sur un seul signal (INV-7), droit à l'oubli (INV-8).

**Noms partagés repris tels quels** : Joueur, Machine, Relevé, Machine-jour, Tokens pilotés, Tokens bruts, Tableau, Division, Compagnon, Carte, Défi, Signal de suspicion.

## Coupling radar

| Signal transverse | Epics | Traité par |
|---|---|---|
| Format du relevé (producteur CLI, consommateur backend) | E01, E02 | AD-2, AD-3 |
| Dédup des IDs msg_/req_ entre machines | E01, E02 | AD-3 |
| Identité : GitHub côté site, jeton côté CLI | E01, E03 | AD-6 |
| Rang estimé local avant inscription | E01, E04 | AD-7 |
| Synchro au moins quotidienne (purge à 30 jours) | E01, E02 | AD-10 |
| Score recalculable quand la formule change | E02, E03 | AD-5 |
| Signaux → tableau Ranked/Open | E02, E03 | AD-8 |
| Source des inscriptions (défi, carte) | E03, E04 | Convention « source » |

## Design paradigm and boundaries

**Paradigme : un capteur local idiot et un monolithe modulaire.** Le CLI ne fait que lire, filtrer par liste blanche, agréger et envoyer. Tout ce qui juge (plausibilité, score, tableau, division) vit dans une seule application Next.js adossée à une seule base PostgreSQL, découpée en modules internes.

| Module | Possède | Epic |
|---|---|---|
| `cli` (Rust) | Parsers Claude Code / Codex, liste blanche, `inspect`, file d'attente locale, rang estimé | E01 |
| `ingest` | Réception et validation des relevés, machine-jours | E02 |
| `score` | Tokens pilotés, plafonds, signaux, tableaux, divisions | E02 |
| `players` | Joueurs, machines, jetons, auth GitHub, suppression | E03 |
| `boards` | Classements, profils, histogramme public | E03 |
| `share` | Cartes, images OG, défis | E04 |

Sens des dépendances : `share` → `boards` → `score` → `ingest` → `players`. Aucun module n'écrit dans les tables d'un autre ; il appelle sa fonction publique.

```mermaid
flowchart LR
  CLI[cli Rust] -- relevé v1 --> ING[ingest]
  CLI -- lit l'histogramme --> BRD
  ING --> PLY[players]
  SCO[score] --> ING
  BRD[boards] --> SCO
  SHR[share] --> BRD
  BRD --> PLY
```

**Télémétrie qui prouve les OKR.** Événement `sync_received` par joueur (OKR-4) ; colonne `source` à l'inscription (OKR-2) ; file des signaux revus avec décision (OKR-3) ; compte des joueurs avec relevé accepté (OKR-1). Pas d'outil d'analytique tiers côté site sans consentement.

## Invariants and decisions

### AD-1 — Un monolithe Next.js, une base PostgreSQL
- **Binds:** all
- **Prevents:** un backend séparé qui diverge du site ; deux sources de vérité pour le score.
- **Rule:** site, API d'ingestion et tâches de calcul vivent dans une seule application Next.js (TypeScript) avec une seule base PostgreSQL. Les tâches périodiques sont des commandes du même dépôt lancées par un planificateur.
- **Why:** une personne code ; 10 000 joueurs synchronisant toutes les heures font ~3 requêtes/s, ce qu'un seul serveur tient sans effort.

### AD-2 — Le contrat du relevé est un JSON Schema versionné, source unique
- **Binds:** E01, E02
- **Prevents:** des types Rust et TypeScript qui divergent en silence.
- **Rule:** `contracts/releve.v1.schema.json` fait foi. Le CLI (serde) et l'API (validation) sont testés contre lui en CI. Tout changement incompatible crée `v2` ; le serveur accepte au moins la version précédente pendant 90 jours.

### AD-3 — Le relevé transporte des agrégats, pas des messages
- **Binds:** E01, E02
- **Prevents:** l'envoi de données comportementales fines ; un relevé impossible à recouper.
- **Rule:** un relevé = une machine × un jour × un outil, avec : compteurs de tokens par type et par modèle, nombre de messages assistant et humains, métriques de rythme humain agrégées en tranches horaires, empreintes SHA-256 des couples `message.id` + `requestId` nouveaux depuis le relevé précédent, hash du relevé précédent. Jamais d'horodatage par message, de chemin, de branche ni de texte. Validé par le créateur le 2026-12-06.
- **Why:** les empreintes permettent la dédup entre machines (contre la mutualisation de compte) sans exposer les IDs ; les tranches horaires suffisent à l'empreinte de rythme.

### AD-4 — Relevés en ajout seul, machine-jour monotone
- **Binds:** E02
- **Prevents:** la réécriture de l'historique ; une valeur qui baisse puis remonte (INV-6).
- **Rule:** les relevés sont stockés en ajout seul. La machine-jour vaut le maximum des cumuls reçus pour ce jour ; un relevé qui ferait baisser une valeur est conservé et lève un signal, sans rien écraser.

### AD-5 — Score recalculable, formule versionnée
- **Binds:** E02, E03
- **Prevents:** un score figé qu'on ne peut plus corriger quand la formule des tokens pilotés évolue (OQ-3 du PRD).
- **Rule:** tokens pilotés = fonction pure (relevés, `formula_version`). Les classements sont des vues matérialisées rafraîchies au moins toutes les 15 minutes. Changer de formule = recalcul complet depuis les relevés.
- **Why:** le PRD exige qu'un nouveau joueur soit classé dans l'heure.

### AD-6 — GitHub pour le site, jeton machine révocable pour le CLI
- **Binds:** E01, E03
- **Prevents:** un mot de passe ou un jeton GitHub stocké par le CLI.
- **Rule:** le site authentifie par GitHub OAuth. `maxxer login` utilise un flux d'appareil (code affiché, validation dans le navigateur) qui délivre un jeton propre à la machine, révocable depuis le profil, rangé dans le trousseau du système.

### AD-7 — Le rang estimé se calcule sur la machine
- **Binds:** E01, E04
- **Prevents:** l'envoi de données d'un visiteur non inscrit (INV-1, INV-5).
- **Rule:** le site publie un histogramme anonyme de la distribution des scores. Le CLI le télécharge et calcule le rang estimé en local ; il ne transmet rien avant `maxxer login`.

### AD-8 — Les détecteurs lèvent des signaux, jamais des sanctions
- **Binds:** E02, E03
- **Prevents:** un ban automatique sur un faux positif (INV-7).
- **Rule:** chaque contrôle (débit, plafond par plan, rythme, `used_percent`, dédup) écrit un Signal de suspicion. Le tableau d'un joueur est une fonction de ses signaux non levés ; seul un humain bannit. Les seuils de détection restent côté serveur et ne sont pas publiés. Validé par le créateur le 2026-12-06 : schéma public, seuils privés.

### AD-9 — Hébergement en Union européenne
- **Binds:** all
- **Prevents:** un transfert hors UE à justifier sous RGPD.
- **Rule:** application et base dans un datacenter OVHcloud en France. Fournisseur : OVHcloud (validé par le créateur le 2026-12-06).

### AD-10 — Synchro sans démon résident
- **Binds:** E01, E02
- **Prevents:** un processus permanent qui inquiète Thomas ; une perte de données au-delà de 30 jours.
- **Rule:** `maxxer sync` à la demande, plus deux options proposées à l'installation : une tâche planifiée du système (Planificateur de tâches, launchd, timer systemd) toutes les heures, et un hook Claude Code de fin de session. Les relevés non envoyés attendent dans une file locale. Validé par le créateur le 2026-12-06.

### AD-11 — Binaires signés via GitHub Releases
- **Binds:** E01
- **Prevents:** une distribution `npx` non signée.
- **Rule:** binaires Windows / macOS / Linux construits en CI de façon reproductible, signés, publiés sur GitHub Releases avec sommes de contrôle ; le CLI vérifie la signature avant toute mise à jour.

### AD-12 — Suppression en cascade
- **Binds:** E02, E03
- **Prevents:** des données d'usage qui survivent à un compte supprimé (INV-8).
- **Rule:** supprimer un joueur supprime ses machines, relevés, machine-jours, signaux, défis et cartes ; seules les agrégations anonymes de l'histogramme restent.

### AD-13 — Cartes et images OG générées et mises en cache
- **Binds:** E03, E04
- **Prevents:** un rendu d'image à chaque affichage sur X.
- **Rule:** cartes rendues côté serveur (`next/og`), mises en cache par (joueur, division, version de la carte) et invalidées au changement de division.

## Consistency conventions

| Concern | Convention |
|---|---|
| Langue du code | Anglais pour le code et les tables ; noms de domaine traduits une fois : Relevé = `report`, Machine-jour = `machine_day`, Tokens pilotés = `piloted_tokens`, Signal = `signal` |
| IDs | UUIDv7 côté serveur ; préfixe lisible dans les API (`plr_`, `mch_`, `rpt_`) |
| Dates | UTC, ISO 8601 ; le « jour » d'une machine-jour est le jour UTC |
| Montants de tokens | Entiers 64 bits, jamais de flottants |
| Erreurs d'API | `{ "error": { "code", "message" } }`, codes stables en snake_case |
| Versions | `schema_version` dans chaque relevé, `formula_version` dans chaque score |
| Source d'inscription | `source` ∈ {`direct`, `challenge`, `card`, `readme`} posé à l'inscription |
| Journaux | Jamais de corps de relevé dans les logs ; ID de joueur seulement |
| Configuration | Variables d'environnement ; aucun secret dans le dépôt ni dans le CLI |

## Stack

| Name | Version |
|---|---|
| Rust (CLI) | Stable courant, épinglé par `rust-toolchain.toml` (1.100 annoncée le 2026-11-12, à confirmer) |
| Next.js | 16.x (LTS active ; 16.3 dernière version mineure vérifiée) |
| PostgreSQL | 18 (19 sortie le 2026-11-19 ; attendre son support par l'hébergeur managé) |
| Node.js | LTS active au moment du démarrage |

Versions vérifiées le 2026-12-06 : [Next.js 16](https://nextjs.org/blog/next-16), [support Next.js](https://nextjs.org/support-policy), [Rust 1.100](https://phoronix.com/news/Rust-1.100-Released), [PostgreSQL 19](https://www.postgresql.org/docs/19/release-19.html), [PostgreSQL 18.7](https://www.postgresql.org/docs/release/18.7.0/).

## Structural seed and operations

**Environnements.** Local (Docker Compose : app + PostgreSQL), préproduction, production. Un seul conteneur d'application, une base PostgreSQL managée avec sauvegarde quotidienne et restauration à un instant donné sur 7 jours.

**Enveloppe.** 10 000 joueurs × 24 synchros/jour ≈ 240 000 relevés/jour ≈ 3 req/s en moyenne : un serveur suffit, avec une limite de 60 relevés/heure par machine. Budget de lancement visé : < 50 €/mois. Aucune dépendance facturée à l'usage hors hébergement.

**Garde-fous avant mise en production.**
- Test automatique : sur des fichiers de fixtures, la sortie d'`inspect` est identique octet pour octet au corps envoyé (INV-2), et ne contient aucune clé hors liste blanche (INV-1).
- Test de non-régression des parsers sur des fixtures de plusieurs versions de Claude Code et Codex.

**Arborescence.**
```
maxxer/
  contracts/        # releve.v1.schema.json (AD-2)
  cli/              # workspace Rust : parsers, inspect, sync
  web/              # Next.js : app/, app/api/, modules/{ingest,score,players,boards,share}
  web/jobs/         # recalcul des scores, histogramme
  db/migrations/
  .github/workflows/
```

**Entités principales.**
```mermaid
erDiagram
  PLAYER ||--o{ MACHINE : owns
  PLAYER ||--o{ CHALLENGE : creates
  MACHINE ||--o{ REPORT : sends
  MACHINE ||--o{ MACHINE_DAY : aggregates
  REPORT }o--|| MACHINE_DAY : feeds
  MACHINE_DAY ||--o{ SIGNAL : raises
  PLAYER ||--o{ SCORE : has
```

## Contract index

| Contract | Status | Owning epic | Canonical path |
|---|---|---|---|
| Relevé v1 | à écrire | E01 (producteur), E02 (consommateur) | `contracts/releve.v1.schema.json` |
| Histogramme public des scores | écrit | E03 | `contracts/histogramme.v1.schema.json` |
| Flux d'appareil et jeton machine | à écrire | E03 | défini dans l'`arch-epic` de E03 |

## Capability map

| Epic | Emplacement | Décisions |
|---|---|---|
| E01 — Capteur CLI | `cli/`, `contracts/` | AD-2, AD-3, AD-6, AD-7, AD-10, AD-11 |
| E02 — Ingestion et score | `web/modules/ingest`, `web/modules/score`, `web/jobs` | AD-1, AD-3, AD-4, AD-5, AD-8, AD-12 |
| E03 — Classements et profils | `web/modules/players`, `web/modules/boards` | AD-5, AD-6, AD-7, AD-12, AD-13 |
| E04 — Partage et défi | `web/modules/share` | AD-7, AD-13 |

## Explicitly deferred decisions

| Décision reportée | Epic | Quand y revenir |
|---|---|---|
| Liste exacte des champs du relevé v1 | E01 | `arch-epic` de E01 |
| Tables et index du backend | E02 | `arch-epic` de E02 |
| Formule des tokens pilotés v0 | E02 | Avant la bêta |
| Valeurs des plafonds par plan | E02 | Sur données de bêta |
| Canal de notification du défi (email, X, site) | E04 | `arch-epic` de E04 |
| Design de la carte et du compagnon | E04 | Avec Sally (UX) |
| Support Cursor / Antigravity | futur | Quand leurs formats seront étudiés |

## Open questions

Tranchées par le créateur le 2026-12-06 : hébergeur OVHcloud (AD-9), relevé en agrégats (AD-3), schéma public et seuils privés (AD-8), synchro sans démon (AD-10).

Hypothèses restantes, à confirmer par le créateur avant la mise en production :
- Budget de lancement inférieur à 50 €/mois.
- Version de Node.js : LTS active au démarrage, à vérifier à ce moment-là.
- Version de Rust : stable du moment, à épingler au démarrage de E01.
