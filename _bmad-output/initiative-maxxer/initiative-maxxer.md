---
type: initiative
title: "maxxer : le classement d'usage IA où tricher ne sert à rien"
parent: none
sources:
  - _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md
companions:
  - _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md
  - _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md
after: []
risk: high
---

# maxxer : le classement d'usage IA où tricher ne sert à rien

## Description

Un CLI Rust capteur et un site Next.js qui classent les devs selon leur usage piloté de Claude Code et Codex, avec une anti-triche par plausibilité et une boucle de partage pensée pour X. Contrat produit dans le [PRD](prd-maxxer/prd-maxxer.md), architecture dans la [colonne vertébrale](arch-spine-maxxer/arch-spine-maxxer.md).

## Outcome

Les devs IA actifs sur X frimeront avec un rang crédible et défieront leurs amis ; succès mesuré à 30 jours par les joueurs classés, la part d'inscriptions virales, la propreté du top 100 et la rétention en semaine 4.

## Requirements

- R1 (E01): Capteur CLI — un binaire Rust open source lit l'usage Claude Code et Codex, n'extrait que la liste blanche, montre le payload exact via `inspect` et synchronise ; vérifié quand `inspect` ne montre que des chiffres et que les totaux collent aux fichiers locaux.
- R2 (E02): Ingestion et score — le serveur reçoit les relevés, contrôle la plausibilité, tient les machine-jours, calcule les tokens pilotés et range chaque joueur en Ranked ou Open ; vérifié quand un fichier gonflé à la main finit en Open sans toucher le top Ranked.
- R3 (E03): Classements et profils — connexion GitHub, classements mondial / pays / amis, divisions, profil avec tokens pilotés et bruts ; vérifié quand un nouveau joueur est classé dans l'heure qui suit son premier relevé.
- R4 (E04): Partage et défi — carte avec le compagnon de sa division, aperçu X, lien de défi montrant le rang estimé avant inscription ; vérifié quand un lien collé sur X affiche la carte et qu'un visiteur voit son écart avec le partageur avant de créer un compte.

## Constraints

- C1 (INV-1): Jamais de contenu — seuls des champs numériques ou énumérés d'une liste blanche publique quittent la machine.
- C2 (INV-2): Ce qui part est ce qu'on voit — payload envoyé identique octet pour octet à `inspect`.
- C3 (INV-3): Rang non achetable.
- C4 (INV-4): Vérité côté serveur — aucun secret client, aucune affirmation client crue sans contrôle.
- C5 (INV-5): Post-inscription seulement au tableau Ranked.
- C6 (INV-6): Une valeur par machine-jour, qui ne peut que monter.
- C7 (INV-7): Pas de sanction sur un seul signal ; absence de données n'est pas de la triche.
- C8 (INV-8): Droit à l'oubli — supprimer son compte efface toutes ses données d'usage.
- C9 (AD-1..AD-13): monolithe Next.js + PostgreSQL sur OVHcloud France, CLI Rust capteur, contrat du relevé en JSON Schema versionné.

## Done when

- Joueurs classés (OKR-1) ≥ 500 à J+30 du post de lancement (Good : 2 000), lu dans la base.
- Part virale (OKR-2) ≥ 20 % des inscriptions venues d'une carte ou d'un défi (Good : 35 %), lu via la `source` d'inscription.
- Top propre (OKR-3) : ≤ 5 tricheurs avérés dans le top 100 Ranked (Good : ≤ 2), revue hebdomadaire des signaux.
- Retour des joueurs (OKR-4) ≥ 25 % synchronisent en semaine 4 (Good : 40 %), lu via `sync_received`.
- Le test d'égalité `inspect` / corps envoyé et le test de liste blanche passent en CI avant chaque version.

## Boundaries

- Hors périmètre : saisons et ligues, classements Levier/Sobriété, badge README, bot Discord, TUI, Cursor/Antigravity, cosmétiques payants, marketplace, offre Teams (voir le PRD, Scope and non-goals).
- Jamais : envoyer du contenu de conversation, vendre du rang, Google Ads, prétendre la triche impossible.
- Tracer path : Kevin installe le CLI (E01) → ses relevés sont jugés et scorés (E02) → il se voit classé (E03) → il partage sa carte et Sarah relève le défi (E04).

## References

- prd — _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md, sections OKRs, Invariants, Journeys, Epic map
- architecture — _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md, sections Invariants and decisions, Capability map

## Notes

- Assumption: Bandes OKR proposées par John, non commentées par le créateur ; équipe d'une personne sans date fixée.
- Assumption: Budget de lancement inférieur à 50 €/mois (arch-spine).
- Decision: 2026-12-06 — découpage en 4 epics repris tel quel de la carte du PRD ; E01 Capteur CLI en premier (choix du créateur).
