---
type: epic
title: "Ingestion et score"
parent: initiative-maxxer
covers: [R2]
sources: []
companions: []
after: []
refined: true
status: done
risk: high
---

# Ingestion et score

## Description

Backend qui reçoit les relevés, contrôle la plausibilité, tient les machine-jours, calcule les tokens pilotés et range en Ranked ou Open.

## Outcome

Le classement Ranked reste propre même quand des joueurs gonflent leurs fichiers.

## Done when

- Un fichier gonflé à la main finit en Open sans toucher le top Ranked ; fait bouger OKR-1 et OKR-3.

## Boundaries

- Hors de cet epic : la lecture des fichiers locaux (E01), l'affichage des classements (E03).

## References

- parent — _bmad-output/initiative-maxxer/initiative-maxxer.md, section Requirements (R2)
- prd — _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md, section Epic map (E02)
- architecture — _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md, section Capability map

## Notes

- Decision: 2026-12-17 — epic clos par le créateur : les cinq stories vérifiées contre le code et les tests (10 tests verts sur PGlite et sur PostgreSQL 18) ; le reste à faire est dans deferred-work.md.
