---
title: "Ingestion et score — Architecture de l'epic E02"
template: arch-epic
label: "Epic Technical Design"
version: 1.0.0
status: final
created: "2026-12-07"
updated: "2026-12-07"
sources:
  - _bmad-output/initiative-maxxer/tickets/epic-ingestion-et-score/epic-ingestion-et-score.md
  - _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md
  - _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md
  - _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md
---

# Ingestion et score — Architecture de l'epic E02

## Point de départ

Un premier serveur existe dans `web/` et `db/`, codé hors tickets le 2026-12-07 :

- **Fait :** flux d'appareil provisoire (validation par secret administrateur), `POST /api/v1/reports` (jeton, schéma v1, chaîne `seq` / `prev_hash`, 60 envois par heure), envois en ajout seul, machine-jours au maximum, empreintes par machine, classement provisoire et divisions.
- **Manque :** score en tokens pilotés, signaux, tableaux Ranked et Open, essai sur un vrai PostgreSQL, suppression de compte, revue de sécurité.

Invariants tenus ici : INV-4 (vérité serveur), INV-5 (post-inscription), INV-6 (une valeur par machine-jour), INV-7 (pas de sanction sur un signal). Décisions héritées : AD-1, AD-3, AD-4, AD-5, AD-8, AD-12.

## Décisions

### AD-24 — Tokens pilotés : plafond par message humain
Choix du créateur, 2026-12-07.

Pour un joueur, un jour UTC et un outil :

- `T` = tokens d'entrée + de sortie + d'écriture de cache (la lecture de cache ne compte pas) ;
- `H` = messages humains ;
- `pilotés = min(T, H × Q) + r × max(0, T − H × Q)`.

`[ASSUMPTION: Q = 200 000 et r = 0,1 ; à calibrer sur les données de bêta (OQ-3)]`

- Le calcul se fait au jour : le relevé v1 ne ventile pas les tokens par heure.
- Entre connexions d'une même installation : maximum, jamais somme. Entre installations différentes d'un joueur : somme de `T` et de `H`, puis plafond.
- `Q` et `r` sont publics et portés par `formula_version` ; en changer recalcule tout (AD-5).
- Calcul entier, arrondi vers le bas.

### AD-25 — Signaux forts et faibles
| Signal | Force | Déclencheur |
|---|---|---|
| `impossible_volume` | fort | `T` d'un jour au-dessus d'un maximum physique |
| `shared_fingerprints` | fort | empreintes déjà envoyées par un autre joueur, au-delà d'une part donnée |
| `no_rest` | faible | activité sur presque toutes les heures, plusieurs jours de suite |
| `machine_rhythm` | faible | messages humains trop rapprochés et trop réguliers |
| `falling_totals` | faible | cumul reçu plus bas que le précédent (AD-4) |

- Les seuils viennent de variables d'environnement et ne sont pas dans le dépôt (AD-8).
- Un signal est levé automatiquement, retiré seulement par un humain.
- Plafonds par plan : reportés, faute de données (OQ-4).

### AD-26 — Ranked et Open
- Open : au moins un signal fort, ou deux signaux faibles de types différents, non levés. Sinon Ranked.
- Open n'est pas une sanction : le joueur reste visible. Seul un humain bannit (INV-7).
- Les divisions se calculent sur Ranked seulement.
- Un envoi conforme n'est jamais refusé à cause d'un signal.

### AD-27 — Scores matérialisés
- Table `scores (player, day, tool, raw_tokens, human_messages, piloted_tokens, formula_version)`.
- Une commande `recompute` la reconstruit depuis les machine-jours, au moins toutes les 15 minutes (AD-5). Le site ne lit que cette table.
- Jusqu'à E03, `player` est le pseudo choisi à la validation. Un pseudo validé deux fois désigne le même joueur : la validation reste réservée à l'administrateur.

### AD-28 — Post-inscription
Comptent les jours UTC à partir du jour d'inscription inclus. L'usage de ce jour antérieur à l'inscription compte aussi : écart accepté, les tokens n'étant pas horodatés.

## Stories (ordre de construction)

| # | Story | Vérifiable quand |
|---|---|---|
| 2.1 | Le serveur tourne sur un vrai PostgreSQL | La suite de tests passe contre un PostgreSQL réel. |
| 2.2 | Le classement compte les tokens pilotés | Un agent laissé seul rapporte nettement moins que le même volume piloté. |
| 2.3 | Le serveur lève des signaux | Chaque signal a un cas qui le lève et un cas honnête qui ne le lève pas. |
| 2.4 | Ranked et Open | Un fichier gonflé à la main finit en Open sans toucher le top Ranked. |
| 2.5 | L'administrateur revoit et lève les signaux | Un faux positif levé ramène le joueur en Ranked. |

## Limites connues

- Un tricheur qui envoie de faux messages courts augmente son quota ; seuls les signaux de rythme le freinent.
- Les chiffres viennent de la machine du joueur : la triche reste possible, et le produit ne prétend pas le contraire.

## Questions ouvertes

- Valeurs de `Q`, de `r` et des seuils : à fixer avec les données de bêta.
- Contestation par le joueur placé en Open : par quel canal ? (E03)
