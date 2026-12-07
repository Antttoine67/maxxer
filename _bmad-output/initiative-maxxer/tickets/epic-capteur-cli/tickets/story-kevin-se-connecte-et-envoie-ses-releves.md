---
id: 3
type: story
title: "Kevin se connecte et envoie ses relevés"
parent: epic-capteur-cli
covers: [R5, R6]
after: [1]
refined: true
hitl: false
risk: high
---

# Kevin se connecte et envoie ses relevés

## Description

maxxer login enregistre la machine et range le jeton dans le trousseau ; maxxer sync chaîne les envois, les met en file et les envoie dans l'ordre, en reprenant après une coupure. Testé contre un faux serveur qui suit le contrat d'envoi.

## Requirements

1. **Rien avant le login** (R5)
   **Given** une machine sans jeton
   **When** l'utilisateur lance `maxxer sync`
   **Then** la commande se comporte comme `--dry-run` : aucune requête portant des données d'usage, rien en file

2. **Login par flux d'appareil** (R6)
   **Given** un faux serveur qui suit le flux d'appareil
   **When** l'utilisateur lance `maxxer login` et valide le code
   **Then** le jeton est rangé dans le trousseau du système et absent des fichiers de `maxxer`
   **And** l'enregistrement de la machine transporte `installation_id` et `os_fingerprint`, jamais un ID système en clair

3. **Ce qui part est ce qu'on voit** (R5)
   **Given** une machine connectée au faux serveur d'envoi
   **When** l'utilisateur lance `maxxer inspect` puis `maxxer sync`
   **Then** le corps reçu par le serveur est identique octet pour octet à la sortie d'`inspect` (test CI)

4. **Envois chaînés** (R5)
   **Given** deux synchros successives acceptées
   **When** le serveur reçoit le second envoi
   **Then** son `seq` vaut le précédent + 1 et son `prev_hash` est le SHA-256 des octets du premier

5. **Reprise après coupure** (R5)
   **Given** une coupure réseau pendant l'envoi de la file
   **When** l'utilisateur relance `maxxer sync` une fois le réseau revenu
   **Then** les envois en attente partent dans l'ordre, et le serveur ne reçoit aucun envoi en double

6. **Arrêt sur conflit** (R5)
   **Given** un serveur qui répond `409` ou `400`
   **When** `sync` envoie la file
   **Then** il s'arrête, garde le fichier en file, n'envoie plus rien et explique quoi faire

7. **Jeton révoqué** (R6)
   **Given** un serveur qui répond `401`
   **When** `sync` envoie
   **Then** la file est gardée et l'utilisateur est invité à refaire `maxxer login`

8. **Première synchro** (R5)
   **Given** un historique local de 30 jours
   **When** la première synchro suit le login
   **Then** l'historique part découpé en envois d'au plus 64 relevés et 1 Mio

## Boundaries

- Must not change : la sortie d'`inspect` des stories 1 et 2.
- Hors story : le vrai serveur d'ingestion (epic-ingestion-et-score) et le vrai flux d'appareil (epic-classements-et-profils) ; ici, des faux serveurs suivant les contrats de l'arch-epic.

## References

- parent — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/epic-capteur-cli.md
- architecture — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md (AD-14, AD-20, AD-21, AD-23)

## Notes

- Unknown: Sur un Linux sans trousseau, maxxer refuse-t-il de se connecter ou garde-t-il le jeton dans un fichier protégé avec un avertissement ?
- state.json lu par inspect (1.1) : state_version, next_seq, last_hash, last_sent{outil:{jour:relevé sans empreintes}} ; sent/<outil>/<jour>.fp = empreintes de 16 octets concaténées. Story 1.3 doit écrire ce format.

## Notes

- Unknown: sur un Linux sans trousseau, maxxer refuse-t-il de se connecter ou garde-t-il le jeton dans un fichier protégé avec un avertissement ? — à trancher par le créateur avant de commencer.
- Contrôle au-delà des critères (risque élevé) : tuer le processus au milieu d'une écriture de file, puis vérifier qu'une nouvelle synchro reprend sans trou dans la chaîne.
