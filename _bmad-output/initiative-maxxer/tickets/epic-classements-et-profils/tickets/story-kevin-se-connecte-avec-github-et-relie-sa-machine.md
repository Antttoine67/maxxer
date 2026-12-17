---
id: 1
type: story
title: "Kevin se connecte avec GitHub et relie sa machine"
parent: epic-classements-et-profils
covers: [R1, R2, R3, R9]
okrs: [OKR-1, OKR-2]
invariants: [C1, C2]
context:
  - _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md
  - _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md
after: []
refined: true
hitl: true
risk: high
---

# Kevin se connecte avec GitHub et relie sa machine

## Description

Kevin se connecte au site avec GitHub, valide lui-même le code affiché par `maxxer login`, voit et révoque ses machines, et peut supprimer son compte. Le créateur crée l'application OAuth sur GitHub et essaie la connexion en vrai.

## Requirements

- **R1 — Connexion :** WHEN un visiteur termine la connexion GitHub, le site shall ouvrir une session pour le joueur lié à son identifiant numérique GitHub.
- **R1 — Premier passage :** WHEN aucun joueur n'a cet identifiant GitHub, le site shall créer un joueur avec la date d'inscription du jour.
- **R1 — Nom public :** WHEN un joueur se connecte, le site shall mettre à jour son pseudo public avec son nom GitHub actuel.
- **R1 — Refus :** IF GitHub refuse ou annule la connexion, THEN le site shall afficher un message d'échec sans créer de joueur ni de session.
- **R1 — Déconnexion :** WHEN un joueur connecté se déconnecte, le site shall fermer sa session.
- **R2 — Validation par le joueur :** WHEN un joueur connecté saisit un code `maxxer login` valide, le site shall rattacher la machine à ce joueur.
- **R2 — Sans connexion :** IF un visiteur non connecté ouvre la page de validation, THEN le site shall l'envoyer vers la connexion GitHub, puis le ramener à cette page.
- **R2 — Code invalide :** IF le code est inconnu ou expiré, THEN le site shall refuser la validation sans rattacher de machine.
- **R2 — Plus de secret :** Le site shall rattacher une machine sans demander le secret administrateur.
- **R3 — Liste des machines :** WHILE un joueur est connecté, son profil privé shall lister ses machines avec leur date d'enregistrement et leur état.
- **R3 — Révocation :** WHEN un joueur révoque une de ses machines, le serveur shall refuser tout envoi ultérieur portant le jeton de cette machine.
- **R3 — Machine d'autrui :** IF un joueur tente de révoquer une machine d'un autre joueur, THEN le serveur shall refuser sans rien modifier.
- **R3 — Suppression du compte :** WHEN un joueur confirme la suppression de son compte, le serveur shall effacer le joueur, ses machines, relevés, machine-jours, scores et signaux.
- **R3 — Confirmation :** Le site shall demander une confirmation explicite avant de supprimer un compte.
- **R9 (OKR-2) — Source d'inscription :** WHEN un joueur est créé, le serveur shall enregistrer la source de l'inscription : `carte`, `defi` ou `directe` par défaut.

## Invariants & Boundaries

- Binding invariants : `C1` (hérite INV-1 à INV-8, dont INV-8 — droit à l'oubli), `C2` (INV-4 — vérité côté serveur).
- Aucun jeton GitHub n'est conservé après la connexion (contrainte C3 de l'epic) ; la connexion ne demande aucune permission GitHub au-delà du profil public.
- Ne change pas : le contrat du flux d'appareil vu par le CLI (`installation_id`, `os_fingerprint`, réponses de `device/code` et `device/token`), ni l'envoi des relevés.
- Ne change pas : le calcul des tokens pilotés, des signaux et de Ranked/Open (epic 2), sauf pour lire le joueur et sa date d'inscription à leur nouvelle place.
- La page `/admin` des signaux garde le secret administrateur.

## Verification

| Cas | Entrée / condition | Résultat attendu | Méthode |
| --- | --- | --- | --- |
| R1 | Faux GitHub renvoie l'identifiant 42 et le nom `kevin`, inconnu en base | joueur créé, session ouverte, inscrit aujourd'hui, source `directe` | test automatisé |
| R1 | Même identifiant 42, nom devenu `kevin2` | même joueur, pseudo public `kevin2`, aucun doublon | test automatisé |
| R1 | Faux GitHub renvoie une erreur | aucun joueur, aucune session | test négatif |
| R2 | Joueur connecté valide le code d'un `device/code` | `device/token` délivre un jeton ; la machine appartient au joueur | test automatisé |
| R2 | Visiteur non connecté sur la page de validation | redirection vers la connexion | test automatisé |
| R2 | Code expiré | refus, aucune machine créée | test négatif |
| R3 | Révocation puis envoi avec ce jeton | `401 token_revoked` | test automatisé |
| R3 | Révocation de la machine d'un autre joueur | refus, machine intacte | test négatif |
| R3 | Suppression d'un joueur avec relevés, scores et signaux | zéro ligne liée au joueur dans toutes les tables d'usage | test automatisé |
| R9 | Connexion arrivée avec `source=defi` | joueur créé avec la source `defi` | test automatisé |

Verify : sur le site en local avec la vraie application OAuth GitHub, le créateur se connecte, lance `maxxer login`, valide le code lui-même, voit sa machine sur son profil, la révoque, et constate que `maxxer sync` est refusé.

## References

- parent — _bmad-output/initiative-maxxer/tickets/epic-classements-et-profils/epic-classements-et-profils.md, section Requirements
- architecture — _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md (AD-6, AD-12)
- architecture — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md (AD-21)

## Notes

- Decision: 2026-12-17 — GitHub reste le seul moyen de connexion pour la bêta (AD-6 confirmé par le créateur) ; une connexion avec X pourra s'ajouter plus tard en deuxième option.
- Decision: 2026-12-17 — le joueur est identifié par son identifiant numérique GitHub, qui ne change jamais ; le pseudo affiché suit son nom GitHub actuel.
- Decision: 2026-12-17 — la date d'inscription devient celle de la création du joueur, et non plus celle de sa première machine.
- Decision: 2026-12-17 — les machines et pseudos actuels en base sont des données d'essai ; la migration peut les effacer au lieu de les rattacher à des comptes GitHub.
- Decision: 2026-12-17 — pas de maquette pour la connexion, la validation du code et le profil privé (pages utilitaires) ; le builder suit le style actuel du site.
- Étapes du créateur (hitl) : créer une application OAuth sur GitHub (Settings → Developer settings → OAuth Apps), avec l'adresse de retour en local ; donner l'identifiant et le secret au site par variables d'environnement, jamais dans le dépôt ; essayer la connexion en vrai.
- Contrôle en plus des critères (risque élevé) : relire que le secret OAuth et le cookie de session ne sont jamais écrits dans les journaux, et que le cookie est `HttpOnly`, `Secure` en production et `SameSite`.
