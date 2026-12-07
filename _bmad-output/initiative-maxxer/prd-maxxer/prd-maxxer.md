---
title: "maxxer — PRD de l'initiative"
template: prd
label: "Initiative PRD"
version: 1.4.0
status: final
created: "2026-12-06"
updated: "2026-12-06"
sources:
  - _bmad-output/brainstorm-maxxer/brainstorm-maxxer.md
  - _bmad-output/research-claude-code-codex-usage-anti-cheat/research-claude-code-codex-usage-anti-cheat.md
---

# maxxer — PRD de l'initiative

## Table of Contents
- [Problem and users](#problem-and-users) : problème, maxxer, Kevin / Sarah / Thomas
- [OKRs](#okrs) : viralité, crédibilité du classement, rétention
- [Scope and non-goals](#scope-and-non-goals) : MVP, plus tard, jamais
- [Invariants](#invariants) : vie privée, rang non achetable, vérité serveur
- [Shared nouns and seams](#shared-nouns-and-seams) : joueur, machine, relevé, tokens pilotés, systèmes externes
- [Journeys](#journeys) : frime, défi, audit, triche
- [Epic map](#epic-map) : E01 à E04, premier epic
- [Deferred decisions and risks](#deferred-decisions-and-risks) : OQ-1 à OQ-9, risques
- [Assumptions](#assumptions) : hypothèses à revoir

## Problem and users

Lecteurs : le créateur, puis l'architecte (Winston) et la product owner (Sofia). Construit sur le [document d'intention](../../brainstorm-maxxer/brainstorm-maxxer.md) et la [recherche technique](../../research-claude-code-codex-usage-anti-cheat/research-claude-code-codex-usage-anti-cheat.md).

**Le problème.** Les devs qui codent avec Claude Code, Codex et consorts veulent montrer à quel point ils « maxxent » l'IA, mais les classements existants (tokscale, viberank, clawdboard, tokenmaxxing) ne sont que des tableaux de chiffres, et la triche les ronge : un faux n°1 à 24 810 milliards de tokens chez tokscale, des tickets « token spoofers » à répétition. Aucun ne peut prouver l'authenticité des données, et aucun ne récompense l'humain qui pilote l'IA plutôt qu'un agent qui tourne à vide.

**Ce qu'est maxxer.** Le jeu où tricher ne sert à rien : un CLI Rust open source qui lit l'usage local (chiffres seuls, jamais de contenu), un score en tokens pilotés, des divisions et un compagnon qui évolue, et une boucle de partage pensée pour X.

**Pour qui.** Les vibe codeurs et devs IA actifs sur X et Discord : celui qui veut frimer (Kevin), celle qui découvre via un défi et veut savoir si elle le bat (Sarah), le dev méfiant qui exige transparence et vie privée (Thomas). Non-utilisateurs : les équipes qui veulent un tableau de bord d'adoption IA (plus tard, offre Teams).

**Pourquoi.** Objectif n°1 : la viralité par le bouche-à-oreille pour construire le personal brand du créateur ; la monétisation est secondaire et ultérieure.

## OKRs

_Bandes proposées par John, non encore commentées par le créateur (voir [Assumptions](#assumptions)). Fenêtre de lecture : 30 jours après le post de lancement sur X._

**Objectif 1 — maxxer se répand tout seul sur X.**

| ID | Mesure | Aujourd'hui | Passable | Good | Excellent | Mesuré par / quand | Epics |
|---|---|---|---|---|---|---|---|
| **OKR-1 — Joueurs classés** | Comptes avec au moins un relevé accepté | 0 | 500 | 2 000 | 10 000 | Base backend, J+30 | E01, E02, E03 |
| **OKR-2 — Part virale** | Part des inscriptions venues d'une carte ou d'un lien de défi | — | 20 % | 35 % | 50 % | Paramètre de source sur les liens, J+30 | E04 |

**Objectif 2 — Le classement est crédible.**

| ID | Mesure | Aujourd'hui | Passable | Good | Excellent | Mesuré par / quand | Epics |
|---|---|---|---|---|---|---|---|
| **OKR-3 — Top propre** | Tricheurs avérés dans le top 100 Ranked | — | ≤ 5 | ≤ 2 | 0 | Revue manuelle des signalements, chaque semaine | E02 |
| **OKR-4 — Retour des joueurs** | Part des inscrits qui synchronisent encore en semaine 4 | — | 25 % | 40 % | 60 % | Relevés par joueur, J+28 | E01, E03 |

**Contre-mesures.**
- Faux positifs : part des joueurs honnêtes déplacés en Open qui contestent avec succès (≤ 5 %) — garde OKR-3 honnête.
- Signalements de spam sur les liens de défi — garde OKR-2 honnête.

## Scope and non-goals

**Dans le MVP (validé au brainstorming).**
- CLI Rust open source, Claude Code + Codex, liste blanche de champs, `inspect` / `--dry-run`, binaires signés.
- Connexion GitHub.
- Anti-triche socle : post-inscription seulement, dédup des IDs, une valeur par machine-jour, plafonds empiriques, recoupement `used_percent` Codex.
- Tableaux Ranked et Open ; classements mondial / pays / amis en tokens pilotés v0.
- Divisions par percentile (Bronze → Diamant), compagnon statique par division.
- Carte de partage + aperçu X ; lien de défi avec rang estimé avant inscription.

**Plus tard, et ce qui les fera entrer.**
- Saisons, ligues, promotion/relégation : quand le classement aura assez de joueurs actifs pour remplir des ligues de ~50.
- Classements Levier / Sobriété, archétypes : quand la formule des tokens pilotés sera stable.
- Badge README, bot Discord, statusline, TUI : quand OKR-2 montrera que le partage marche.
- Cursor, Antigravity : quand leurs formats locaux seront étudiés.
- Empreinte de rythme humain complète : après calibration sur les données de bêta.

**Jamais.**
- Envoyer du contenu de conversation, même chiffré, même « pour vérifier ».
- Vendre du rang, des divisions ou du prestige.
- Pubs Google Ads.
- Prétendre que la triche est impossible.

**Avis de John sur l'ambition.** Quatre epics pour une personne, c'est faisable mais serré. Si ça coince, ce qui peut attendre sans casser la boucle : les classements pays et amis (le mondial suffit au lancement), le compagnon (une carte sans illustration marche encore) et le recoupement Codex. Ce qui ne peut pas attendre : `inspect` et le lien de défi, qui portent la confiance et la viralité. Le créateur garde le périmètre MVP complet ; ces coupes restent une réserve en cas de retard.

## Invariants

- **INV-1 — Jamais de contenu :** aucun texte de prompt, réponse, résultat d'outil, chemin, nom de branche ou email ne quitte la machine ; seuls des champs numériques ou énumérés d'une liste blanche publique sont envoyés.
- **INV-2 — Ce qui part est ce qu'on voit :** le payload envoyé est octet pour octet celui que montre `inspect`.
- **INV-3 — Rang non achetable :** aucun paiement ne donne du rang, une division, du prestige ou un avantage de classement.
- **INV-4 — Vérité côté serveur :** score, division, tableau et plausibilité sont calculés par le serveur ; rien de ce que le client affirme n'est cru sans contrôle, et l'anti-triche ne dépend d'aucun secret du client.
- **INV-5 — Post-inscription seulement :** seul l'usage postérieur à l'inscription compte au tableau Ranked ; l'historique importé est affiché mais non classé.
- **INV-6 — Une valeur par machine-jour :** chaque machine a au plus une valeur par jour, qui ne peut que monter.
- **INV-7 — Pas de sanction sur un seul signal :** aucun joueur n'est banni automatiquement sur un seul signal ; un manque de données n'est jamais traité comme de la triche.
- **INV-8 — Droit à l'oubli :** supprimer son compte efface toutes ses données d'usage côté serveur.

## Shared nouns and seams

| Nom | Ce que c'est | États principaux | Tenu par |
|---|---|---|---|
| **Joueur** | Personne inscrite via GitHub | invité (rang estimé) → inscrit → banni | Backend |
| **Machine** | Installation du CLI, identifiée par une empreinte | active → inactive | Backend |
| **Relevé** | Delta horodaté et chaîné envoyé par le CLI | reçu → accepté / rejeté / suspect | Backend |
| **Machine-jour** | Valeur agrégée d'une machine pour un jour | ouverte → close | Backend |
| **Tokens pilotés** | Score classant, tokens avec rendements décroissants sans message humain | — (formule versionnée) | Backend |
| **Tokens bruts** | Total non pondéré, affiché sur le profil, non classant | — | Backend |
| **Tableau** | Ranked ou Open | — | Backend |
| **Division** | Palier par percentile, Bronze → Diamant | recalculée périodiquement | Backend |
| **Compagnon** | Visuel du joueur, une forme par division | — | Site |
| **Carte** | Image partageable du rang et du compagnon | générée → partagée | Site |
| **Défi** | Lien d'un joueur qui invite à se comparer | créé → ouvert → réclamé | Site + backend |
| **Signal de suspicion** | Indice d'invraisemblance sur un relevé ou une machine | levé → revu → confirmé / levé | Backend |

```mermaid
erDiagram
  JOUEUR ||--o{ MACHINE : possede
  MACHINE ||--o{ RELEVE : envoie
  MACHINE ||--o{ MACHINE_JOUR : agrege
  RELEVE }o--|| MACHINE_JOUR : alimente
  JOUEUR ||--o{ DEFI : lance
  JOUEUR ||--|| DIVISION : occupe
  MACHINE_JOUR ||--o{ SIGNAL : declenche
```

**Coutures avec l'extérieur.**

| Système | Ce qui traverse | Qui tient l'autre côté |
|---|---|---|
| Fichiers locaux Claude Code (`~/.claude`) | Lecture seule de champs d'usage | Anthropic (format non documenté, change sans préavis) |
| Fichiers locaux Codex (`$CODEX_HOME`) | Lecture seule de `token_count`, `rate_limits` | OpenAI |
| GitHub OAuth | Identité du joueur | GitHub |
| X | Liens, aperçus (OG image) | X |
| Distribution des binaires | Binaires signés | GitHub Releases |
| Hébergement | Backend + site | OVH ou Azure (OQ-1) |

```mermaid
flowchart LR
  CC[Fichiers Claude Code] --> CLI
  CX[Fichiers Codex] --> CLI
  CLI[CLI maxxer] -- relevés chiffrés --> API[Backend]
  GH[GitHub OAuth] --> SITE[Site Next.js]
  API --> SITE
  SITE -- cartes / OG --> X[X]
  X -- liens de défi --> SITE
```

## Journeys

**UJ-1 — Kevin frime.** Kevin voit un post maxxer sur X → installe le CLI (E01) → se connecte avec GitHub (E03) → son usage post-inscription remonte (E01, E02) → il obtient son rang et sa division (E02, E03) → il partage sa carte Diamant sur X (E04).

**UJ-2 — Sarah relève le défi.** Sarah clique sur le lien de Kevin (E04) → lance une commande → voit son rang estimé, calculé en local, face à Kevin (E01, E04) → crée son compte pour réclamer sa place (E03) → Kevin est notifié, Sarah reçoit sa propre carte (E04).

**UJ-3 — Thomas vérifie avant d'installer.** Thomas lit le code source et la liste blanche (E01) → lance `inspect` et voit le JSON exact → n'y trouve que des chiffres → installe.

**UJ-4 — Le tricheur échoue.** Il gonfle un fichier local ou fait tourner des agents à vide → le serveur voit un débit invraisemblable, un dépassement de plafond ou peu de messages humains (E02) → ses tokens pilotés plafonnent et il passe en Open → son rang Ranked ne bouge pas.

```mermaid
flowchart LR
  A[Post / carte sur X] --> B{Lien de défi ?}
  B -- non --> C[Installe le CLI]
  B -- oui --> D[Rang estimé en local]
  D --> E[Connexion GitHub]
  C --> E
  E --> F[Relevés post-inscription]
  F --> G{Plausible ?}
  G -- oui --> H[Ranked + division]
  G -- non --> I[Open]
  H --> J[Carte partagée sur X]
  J --> A
```

## Epic map

### E01 — Capteur CLI
Binaire Rust open source qui lit Claude Code et Codex, extrait la liste blanche, montre le payload (`inspect`) et synchronise. Pour tous les joueurs, Thomas d'abord. Vérifiable : sur une machine réelle, `inspect` ne montre que des chiffres et les totaux collent aux fichiers locaux. Fait bouger OKR-1 et OKR-4. N'a besoin de rien : il peut tourner contre un faux backend.
Saved for this epic:
- Dédup `message.id` + `requestId` ; deltas Codex sur le cumul, `.zst`, `archived_sessions/`, pas de double comptage des forks.
- Parsing tolérant aux versions.
- Synchro au moins quotidienne (rétention de 30 jours de Claude Code).
- Calcul local du rang estimé pour le lien de défi.

### E02 — Ingestion et score
Backend qui reçoit les relevés, contrôle la plausibilité, tient les machine-jours, calcule les tokens pilotés et range en Ranked ou Open. Vérifiable : un fichier gonflé à la main finit en Open sans toucher le top Ranked. Fait bouger OKR-1 et OKR-3. A besoin du format de relevé de E01.
Saved for this epic:
- Plafonds empiriques par plan (Max = 5× Pro, Ultra = 10× Pro), plafonds souples.
- Recoupement tokens ↔ `used_percent` Codex.
- Relevés chaînés par hash, IDs msg_/req_ dédupliqués.

### E03 — Classements et profils
Site Next.js : connexion GitHub, classements mondial / pays / amis, divisions, profil avec tokens pilotés et bruts. Vérifiable : un nouveau joueur se voit classé dans l'heure qui suit son premier relevé. Fait bouger OKR-1 et OKR-4. A besoin des scores de E02.

### E04 — Partage et défi
Carte avec le compagnon de sa division, aperçu soigné sur X, lien de défi qui montre le rang estimé avant inscription. Vérifiable : un lien collé sur X affiche la carte, et un visiteur voit « tu bats Kevin de 12 % » avant de créer un compte. Fait bouger OKR-2. A besoin de E03 (profils) et de E01 (rang local).
Saved for this epic:
- Format trading card, CTA « bats-moi », Kevin notifié quand Sarah réclame.
- Pas de blocage dur à l'invitation (éviter le spam forcé).

**Premier epic : E01 — Capteur CLI** (validé par le créateur le 2026-12-06). C'est le plus gros risque technique (format non documenté qui change à chaque version), il ne dépend de rien, et c'est lui qui produit les vraies données nécessaires pour calibrer les plafonds de E02.

## Deferred decisions and risks

| ID | Question | Qui tranche | Pour quand |
|---|---|---|---|
| **OQ-1 — Hébergement** | OVH ou Azure | Créateur avec Winston | Avant E02 |
| **OQ-2 — Nom** | « maxxer » disponible et assez loin de « tokenmaxxing » ? | Créateur | Avant tout teasing sur X |
| **OQ-3 — Formule v0** | Courbe exacte des tokens pilotés | E02 | Avant la bêta |
| **OQ-4 — Plafonds** | Valeurs des plafonds empiriques par plan | E02, sur données de bêta | Avant l'ouverture du Ranked |
| **OQ-5 — Payload public** | Publier le schéma donne la recette au tricheur : jusqu'où ? | E01 avec E02 | Avant la sortie du CLI |
| **OQ-6 — Synchro** | Démon, tâche planifiée ou commande manuelle | E01 | Avant la bêta |
| **OQ-7 — RGPD** | Base légale, données pays et empreinte machine | Créateur (conseil juridique) | Avant le lancement public |
| **OQ-8 — Équipe et date** | Qui code, et quelle date de lancement | Créateur | Maintenant |
| **OQ-9 — Concurrence** | Traction réelle de tokscale et viberank | Créateur (recherche dédiée) | Avant le lancement |

**Risques.**
- **Format local qui change** (Claude Code ne documente pas son schéma) → parsing tolérant, revérification prévue le 2027-01-01, alerte quand des champs disparaissent.
- **Faux positifs anti-triche** (les agents parallèles légitimes ressemblent à une ferme) → Open plutôt que bannissement (INV-7), contestation possible.
- **Lancement noyé par les concurrents** → miser sur la couche de jeu et le défi, pas sur « encore un classement ».
- **Purge des transcripts à 30 jours** → synchro fréquente, absence de données jamais punie.

## Assumptions
Hypothèses posées par John en mode rapide, à revoir par le créateur avant le lancement public :
- **OKRs (OKR-1 à OKR-4)** : toutes les bandes sont des propositions ; à corriger une fois OQ-8 tranchée.
- **Équipe et calendrier** : une seule personne code, pas de date fixée (OQ-8).
- **INV-8 — Droit à l'oubli** : déduit du principe RGPD, à confirmer avec OQ-7.
- **Distribution** : binaires publiés via GitHub Releases.
