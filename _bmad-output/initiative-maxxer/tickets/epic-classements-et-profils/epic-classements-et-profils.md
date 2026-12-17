---
type: epic
title: "Classements et profils"
parent: initiative-maxxer
covers: [R3]
sources:
  - _bmad-output/initiative-maxxer/initiative-maxxer.md
  - _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md
companions:
  - _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md
after: [epic-ingestion-et-score]
refined: true
risk: medium
---

# Classements et profils

## Description

Site Next.js : connexion GitHub, classements mondial / pays / amis, divisions, profil avec tokens pilotés et bruts. Une partie existe déjà dans `web/` (classement mondial filtrable, Ranked/Open, divisions provisoires, page joueur) ; la validation des machines passe encore par le secret administrateur.

## Outcome

Les joueurs se connectent avec GitHub, voient leur rang et leur division, et gardent la main sur leurs machines et leur compte ; il porte OKR-1 (joueurs classés) et OKR-4 (retour en semaine 4).

## Requirements

- R1 (parent R3; AD-6): le site authentifie le joueur par GitHub OAuth ; à la première connexion, un joueur est créé avec son identifiant GitHub et son pseudo GitHub comme nom public.
- R2 (AD-6, AD-21): la page de validation du flux d'appareil rattache la machine au joueur connecté ; le secret administrateur n'est plus nécessaire pour relier une machine.
- R3 (AD-6, AD-12, INV-8): un joueur connecté voit ses machines, peut révoquer le jeton de chacune et peut supprimer son compte, ce qui efface en cascade ses machines, relevés, machine-jours, scores et signaux.
- R4 (INV-5): seul l'usage daté après l'inscription du joueur compte au tableau Ranked ; l'historique antérieur est affiché sur le profil mais non classé.
- R5 (AD-5; OKR-1): les scores, rangs et divisions sont recalculés au moins une fois par heure, si bien qu'un nouveau joueur est classé dans l'heure qui suit son premier relevé accepté.
- R6 (parent R3): la division se calcule par percentile sur le seul tableau Ranked ; le profil public montre rang, division, tokens pilotés et tokens bruts.
- R7 (AD-7): le site publie un histogramme anonyme de la distribution des scores Ranked, sans pseudo ni identifiant, lisible sans compte.
- R8 (parent R3): un joueur peut choisir son pays sur son profil (facultatif) et voir un classement par pays ; le classement amis montre les joueurs qu'il suit sur GitHub.
- R9 (instrumentation, OKR-2 / convention « source » de l'arch-spine): chaque inscription enregistre sa source (directe, carte, défi), lue par E04.

## Constraints

- C1: hérite C1 à C9 de l'initiative.
- C2 (INV-4): rang, division et tableau sont calculés par le serveur.
- C3: aucun jeton GitHub n'est conservé au-delà de ce que demandent la connexion et la liste des abonnements (R8).

## Done when

- Un nouveau joueur qui se connecte avec GitHub, relie sa machine et synchronise se voit classé, avec sa division, dans l'heure.
- Un compte supprimé ne laisse aucune donnée d'usage en base (test automatisé).
- L'histogramme public est servi et ne contient aucun identifiant.

## Boundaries

- Hors de cet epic : le calcul des tokens pilotés et des signaux (E02), la carte, l'aperçu X et le défi (E04).
- Touch point : `maxxer login` et l'envoi des relevés — implémentés par epic-capteur-cli, inchangés ici.
- Touch point : `maxxer rank` lit l'histogramme public — implémenté par epic-partage-et-defi.

## References

- parent — _bmad-output/initiative-maxxer/initiative-maxxer.md, section Requirements (R3)
- prd — _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md, sections Epic map (E03), Invariants, Scope and non-goals
- architecture — _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md (AD-5, AD-6, AD-7, AD-12, AD-13)

## Notes

- Decision: 2026-12-17 — pays choisi par le joueur sur son profil, facultatif (pas de géolocalisation IP ni de champ « location » GitHub) ; tranché par le créateur.
- Decision: 2026-12-17 — amis = les comptes que le joueur suit sur GitHub ; tranché par le créateur.
- Decision: 2026-12-17 — classements pays et amis (story 3) après la bêta ; la bêta n'a que le classement mondial, conformément à la réserve du PRD ; tranché par le créateur.
- Decision: 2026-12-17 — pas de prd-epic : le comportement est réglé par le PRD, l'arch-spine et les trois décisions ci-dessus.
- Assumption: le contrat de l'histogramme public (prévu dans un arch-epic de E03 par l'arch-spine) est fixé dans la story 2, en accord avec la story 1 d'epic-partage-et-defi qui le lit.
