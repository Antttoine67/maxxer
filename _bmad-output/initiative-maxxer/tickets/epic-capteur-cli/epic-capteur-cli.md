---
type: epic
title: "Capteur CLI"
parent: initiative-maxxer
covers: [R1]
sources:
  - _bmad-output/initiative-maxxer/initiative-maxxer.md
  - _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md
companions:
  - _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md
  - _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/releve.v1.schema.json
after: []
refined: true
risk: high
---

# Capteur CLI

## Description

Binaire Rust open source qui lit Claude Code et Codex, extrait la liste blanche, montre le payload exact (`inspect`) et synchronise. Pour tous les joueurs, Thomas d'abord. Contrats dans l'[architecture de l'epic](arch-epic-capteur-cli/arch-epic-capteur-cli.md) et le [schéma du relevé v1](arch-epic-capteur-cli/releve.v1.schema.json).

## Outcome

Les joueurs installent un capteur qu'ils peuvent auditer et qui n'envoie que des chiffres ; il porte OKR-1 (joueurs classés) et OKR-4 (retour en semaine 4).

## Requirements

- R1 (parent R1; AD-16, AD-18): le CLI lit tous les transcripts Claude Code locaux, tolère les changements de format et produit des cumuls par jour UTC et par modèle qui collent aux fichiers ; un cumul n'est jamais envoyé en baisse.
- R2 (parent R1; arch-epic Codebase grounding): le CLI lit les sessions Codex (`.jsonl` et `.jsonl.zst`, `archived_sessions/`) en deltas du cumul, sans double comptage des forks, avec les `rate_limits`.
- R3 (parent R1; AD-2, AD-15): chaque envoi est conforme au relevé v1 (liste blanche, aucun texte libre), et `inspect` affiche exactement les octets qui partiraient.
- R4 (AD-17): chaque relevé porte les empreintes 128 bits des messages nouveaux, comparables entre machines, sans ID en clair.
- R5 (AD-14, AD-20, AD-23): les envois sont chaînés (`seq`, `prev_hash`), mis en file locale lisible, envoyés dans l'ordre et repris après échec ; rien ne part avant `login`.
- R6 (AD-6, AD-21): `maxxer login` enregistre la machine par flux d'appareil avec `installation_id` et `os_fingerprint`, et range le jeton dans le trousseau du système ; sur un Linux sans trousseau, dans le fichier `token` (0600) avec un avertissement à chaque `login`.
- R7 (AD-10): l'utilisateur peut activer, sur consentement, une synchro horaire planifiée et un hook Claude Code de fin de session, et les retirer.
- R8 (AD-7, AD-23): `maxxer rank` calcule le rang estimé en local à partir de l'histogramme public, sans rien envoyer.
- R9 (AD-11, AD-22): les binaires Windows / macOS / Linux sont construits en CI, signés minisign, publiés sur GitHub Releases, et `self-update` refuse toute signature invalide.
- R10 (instrumentation, OKR-4 / AD-18): chaque relevé porte la santé du parser (version, fichiers lus, lignes lues et ignorées) et les versions d'outils.

## Constraints

- C1: hérite C1 à C9 de l'initiative ; AD-14 à AD-23 de l'arch-epic font foi pour les contrats.
- C2 (AD-19): les crates `releve` et `sources` ne dépendent d'aucun crate HTTP ni TLS.
- C3: fixtures de test synthétiques uniquement, jamais de vrais transcripts.

## Done when

- Sur une machine réelle, `inspect` ne montre que des chiffres et les totaux Claude Code et Codex collent aux fichiers locaux.
- En CI : le corps envoyé à un faux serveur est identique octet pour octet à `inspect` et valide contre le schéma v1.
- En CI : aucun crate réseau dans `releve` ni `sources`.
- Un binaire signé est téléchargeable depuis GitHub Releases pour les trois systèmes.

## Boundaries

- Hors de cet epic : le jugement de plausibilité et le score (E02), le serveur du flux d'appareil et l'histogramme (E03), la carte (E04).
- Le CLI ne calcule ni score ni plausibilité (INV-4).
- Touch point : API d'envoi `POST /api/v1/reports` — implémentée par epic-ingestion-et-score ; ici, testée contre un faux serveur.
- Touch point : flux d'appareil et histogramme public — implémentés par epic-classements-et-profils.

## References

- parent — _bmad-output/initiative-maxxer/initiative-maxxer.md, section Requirements (R1)
- prd — _bmad-output/initiative-maxxer/prd-maxxer/prd-maxxer.md, section Epic map (E01)
- architecture — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md (AD-14 à AD-23)
- architecture — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/releve.v1.schema.json

## Notes

- Decision: 2026-12-11 — trousseau absent sous Linux : fichier `token` en 0600 avec avertissement (tranché par le créateur le 2026-12-07, appliqué en 1.3).
- Open question: Signature système (Authenticode, notarisation macOS) en plus de minisign : coûts annuels acceptés ? — créateur, avant la bêta ; laissée ouverte le 2026-12-11 ; hors de la story 1.5, qui la rappelle.
- Decision: 2026-12-06 — R8 (rang estimé local) est livré par la story 1 d'epic-partage-et-defi, qui attend l'histogramme de E03 ; la laisser ici créait un cycle avec l'ordre E01 → E03.
- Decision: 2026-12-06 — découpage en 5 stories validé par le créateur ; stories 1 et 2 avec vérification par le créateur sur ses vrais fichiers ; story 3 bloquée par la question du trousseau Linux.
- Decision: 2026-12-06 — epic-ingestion-et-score n'attend plus l'epic entier : ses stories citeront 1.1 (contrat du relevé) et 1.3 (envoi).
- Decision: 2026-12-06 — pas de prd-epic (comportement réglé par le PRD et l'arch-spine) ; architecture de l'epic confiée à Winston avant le découpage en stories, pour fixer le contrat du relevé v1 partagé avec E02.
