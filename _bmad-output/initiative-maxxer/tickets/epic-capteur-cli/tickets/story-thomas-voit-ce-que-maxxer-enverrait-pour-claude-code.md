---
id: 1
type: story
title: "Thomas voit ce que maxxer enverrait pour Claude Code"
parent: epic-capteur-cli
covers: [R1, R3, R4, R10]
after: []
refined: true
hitl: true
risk: high
---

# Thomas voit ce que maxxer enverrait pour Claude Code

## Description

Sur une machine avec Claude Code, maxxer inspect affiche le relevé v1 du jour : cumuls par modèle, rythme humain, empreintes et santé du parser, sans aucun texte. Pose le dépôt, le workspace Rust à trois crates et le schéma dans contracts/.

## Requirements

1. **Relevé conforme au schéma** (R3)
   **Given** des fixtures synthétiques de deux versions de Claude Code (dont des sous-agents et des lignes en double)
   **When** l'utilisateur lance `maxxer inspect`
   **Then** la sortie est un envoi v1 qui valide contre `contracts/releve.v1.schema.json`
   **And** elle ne contient aucune clé hors schéma ni aucune chaîne libre (texte, chemin, branche, email)

2. **Totaux exacts et dédupliqués** (R1)
   **Given** les mêmes fixtures, dont des messages répétés avec le même `message.id` + `requestId`
   **When** `inspect` construit les relevés
   **Then** les cumuls par jour UTC et par modèle égalent les totaux attendus des fixtures, chaque message compté une seule fois

3. **Format inconnu toléré** (R1, R10)
   **Given** une fixture avec des champs inconnus, des champs manquants et une ligne JSON illisible
   **When** `inspect` la lit
   **Then** la commande réussit, les champs manquants valent zéro
   **And** `parser.lines_skipped` compte la ligne illisible, et `parser.version` et `tool_versions` sont remplis

4. **Jamais en baisse** (R1)
   **Given** un état local où un cumul plus haut a déjà été accepté pour un jour, puis des fichiers purgés pour ce jour
   **When** `inspect` construit le prochain envoi
   **Then** ce (jour, outil) n'y figure pas avec un cumul plus bas

5. **Empreintes** (R4)
   **Given** deux répertoires de fixtures représentant deux machines et partageant un même message
   **When** `inspect` tourne sur chacun
   **Then** l'empreinte de ce message est identique sur les deux, fait 128 bits en hex minuscule, et aucun ID `msg_` / `req_` n'apparaît en clair

6. **Rythme humain sans horodatage** (R1, R3)
   **Given** des fixtures avec des messages humains et assistant à des heures connues
   **When** `inspect` construit le relevé
   **Then** `hours[24]`, `human_gaps` et les compteurs de messages égalent les valeurs attendues, et aucun horodatage par message n'est présent

7. **Lecture sans réseau** (R3)
   **Given** la CI du dépôt
   **When** elle analyse l'arbre de dépendances
   **Then** les crates `releve` et `sources` ne dépendent d'aucun crate HTTP ni TLS, sinon la CI échoue

8. **Vérification sur machine réelle** (R1)
   **Given** la machine du créateur avec Claude Code installé
   **When** le créateur lance `maxxer inspect`
   **Then** il ne voit que des chiffres et confirme que les totaux du jour sont plausibles par rapport à son usage

## Boundaries

- Must not change: aucun fichier de `~/.claude` n'est modifié ; lecture seule.
- Hors story : Codex (story 2), envoi réseau et login (story 3).

## References

- parent — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/epic-capteur-cli.md
- architecture — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md (AD-15, AD-16, AD-17, AD-18, AD-19)
- architecture — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/releve.v1.schema.json

## Notes

- Pour le créateur : l'étape 8 se fait sur ta machine, en lisant seulement les chiffres affichés.
- Contrôle au-delà des critères (risque élevé) : relire à la main le schéma embarqué contre le companion de l'arch-epic avant de fusionner.
- Le schéma est copié tel quel depuis le companion de l'arch-epic vers `contracts/` (AD-2).
