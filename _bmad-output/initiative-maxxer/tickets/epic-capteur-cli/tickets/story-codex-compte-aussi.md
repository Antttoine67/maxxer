---
id: 2
type: story
title: "Codex compte aussi"
parent: epic-capteur-cli
covers: [R2]
after: [1]
refined: true
hitl: true
risk: medium
---

# Codex compte aussi

## Description

inspect ajoute un relevé Codex par jour, lu dans les sessions .jsonl et .jsonl.zst et archived_sessions, en deltas du cumul, sans double comptage des forks, avec les rate_limits.

## Requirements

1. **Sessions Codex lues partout** (R2)
   **Given** des fixtures Codex en `.jsonl`, en `.jsonl.zst` et dans `archived_sessions/`
   **When** l'utilisateur lance `maxxer inspect --tool codex`
   **Then** un relevé Codex par jour UTC apparaît, conforme au schéma v1, avec des totaux égaux aux attendus

2. **Deltas du cumul** (R2)
   **Given** une session dont les événements `token_count` portent un `total_token_usage` cumulatif
   **When** `inspect` agrège la journée
   **Then** le total du jour est la somme des deltas, pas la somme des cumuls

3. **Forks comptés une fois** (R2)
   **Given** une session forkée qui rejoue les événements de sa parente
   **When** `inspect` agrège les deux
   **Then** les tokens rejoués ne sont comptés qu'une fois

4. **Limites de débit** (R2)
   **Given** une session avec des événements `rate_limits` primaire et secondaire et un `plan_type`
   **When** `inspect` construit le relevé
   **Then** `rate_limits` et l'indice de plan sont remplis selon le schéma, ou `null` quand ils sont absents

5. **Sans Codex installé** (R2, R10)
   **Given** une machine sans dossier Codex
   **When** `inspect` tourne
   **Then** aucun relevé Codex n'apparaît et la commande réussit

6. **Vérification sur une vraie installation** (R2)
   **Given** une machine avec Codex utilisé
   **When** le créateur lance `maxxer inspect --tool codex`
   **Then** il confirme que les totaux sont plausibles

## Boundaries

- Must not change : les relevés Claude Code de la story 1 restent identiques.

## References

- parent — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/epic-capteur-cli.md
- architecture — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md (AD-17, AD-18)

## Notes

- Pour le créateur : Codex n'est pas installé sur ta machine actuelle ; l'étape 6 demande une machine où Codex sert.
- Hypothèse de l'arch-epic à vérifier ici : un fork se reconnaît à son préfixe d'événements identique à la parente.
