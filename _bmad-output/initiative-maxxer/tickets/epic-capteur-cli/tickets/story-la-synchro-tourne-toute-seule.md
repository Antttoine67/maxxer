---
id: 4
type: story
title: "La synchro tourne toute seule"
parent: epic-capteur-cli
covers: [R7]
after: [3]
refined: true
hitl: false
risk: medium
---

# La synchro tourne toute seule

## Description

maxxer schedule install propose, sur consentement, une tâche horaire du système et un hook Claude Code de fin de session ; schedule remove les retire proprement.

## Requirements

1. **Installation sur consentement** (R7)
   **Given** une machine connectée
   **When** l'utilisateur lance `maxxer schedule install`
   **Then** maxxer décrit la tâche horaire et le hook Claude Code de fin de session, et n'installe que ce que l'utilisateur accepte

2. **Synchro horaire** (R7)
   **Given** la tâche horaire installée sur Windows, macOS ou Linux
   **When** une heure passe sans action de l'utilisateur
   **Then** une synchro est partie

3. **Hook de fin de session** (R7)
   **Given** le hook Claude Code installé
   **When** une session Claude Code se termine
   **Then** une synchro part, sans bloquer la fermeture de la session

4. **Pas de double envoi** (R7)
   **Given** la tâche horaire et le hook qui se déclenchent en même temps
   **When** les deux lancent `sync`
   **Then** un seul envoie, l'autre s'arrête proprement

5. **Retrait complet** (R7)
   **Given** la tâche et le hook installés
   **When** l'utilisateur lance `maxxer schedule remove`
   **Then** aucune tâche ni aucun hook maxxer ne reste, et les autres réglages de Claude Code sont intacts

## Boundaries

- Must not change : les autres hooks et réglages de Claude Code de l'utilisateur.
- Aucun programme ne tourne en permanence (AD-10).

## References

- parent — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/epic-capteur-cli.md
- architecture — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md (AD-10, AD-20)
