---
title: "La synchro tourne toute seule"
type: feature
ticket: '4'
created: '2026-12-08'
status: built
baseline_revision: 'd2025b5'
risk: medium
---

## Code Review

### 2026-12-14

**Revue des stories 1.1, 1.3 et 1.4 :** 7 `decision-needed`, 54 `patch`, 3 `defer`, 19 rejetés. Ci-dessous, ceux de la story 1.4.

- [x] [Review][Decision] La synchro automatique échoue sans que l'utilisateur le sache (medium) — Le hook jette les erreurs ; la tâche ne les écrit que dans son journal. Après un 401 ou un 409, rien ne prévient. L'architecture demande une alerte. Options: (a) afficher le blocage et la dernière synchro réussie à chaque commande interactive ; (b) ajouter `maxxer status` ; (c) notification système. Recommended: (a) — aucune commande nouvelle. [cli/crates/maxxer/src/planification.rs:163]
- [x] [Review][Patch] `settings.json` brièvement lisible par les autres comptes (high) — Le fichier temporaire est créé avec les droits par défaut (0644), puis les droits d'origine sont remis après le renommage. Sur cette machine, le fichier est en 0600 et l'umask est 0022. [cli/crates/maxxer/src/planification.rs:255]
- [x] [Review][Patch] `schedule remove` s'arrête à la première erreur (medium) — Reproduit avec un `settings.json` invalide : la tâche horaire reste active. Tout tenter, puis rapporter les erreurs. [cli/crates/maxxer/src/planification.rs:127]
- [x] [Review][Patch] Une installation ratée laisse une tâche que `remove` ignore (medium) — `tache` n'est noté qu'après succès. Le noter avant, comme pour les hooks. [cli/crates/maxxer/src/planification.rs:93]
- [x] [Review][Patch] `remove` affiche « retirée » même s'il n'a rien trouvé (medium) — Avec un autre dossier de données ou `planifie.json` perdu, la tâche et le hook restent. Le dire clairement. [cli/crates/maxxer/src/planification.rs:139]
- [x] [Review][Patch] Windows : `remove` échoue si la tâche a été supprimée à la main (medium) — `planifie.json` n'est alors jamais supprimé. Vérifier la présence avec `/Query`. [cli/crates/maxxer/src/planification.rs:366]
- [x] [Review][Patch] macOS : réinstaller ne recharge pas la tâche (medium) — `launchctl load` sans `unload` garde l'ancien programme ou dossier. [cli/crates/maxxer/src/planification.rs:334]
- [x] [Review][Patch] Proxy et chemins relatifs absents de la tâche planifiée (medium) — La synchro manuelle marche, l'automatique échoue. Reprendre les variables de proxy et `XDG_CONFIG_HOME`, et rendre les chemins absolus. [cli/crates/maxxer/src/planification.rs:19,84]
- [x] [Review][Patch] Une modification simultanée de `settings.json` est écrasée (medium) — Relire juste avant le renommage et recommencer si le fichier a changé. [cli/crates/maxxer/src/planification.rs:208]
- [x] [Review][Patch] Test manquant : contenu et activation de la tâche Linux (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : tâches macOS et Windows (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : le hook rend la main avant la fin de la synchro (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Patch] Test manquant : `settings.json` invalide, en lien symbolique, en 0600 ou à groupe partagé (medium) — Une régression passerait sans qu'aucun test échoue. [voir verification-gap]
- [x] [Review][Defer] Windows : une fenêtre de console pourrait apparaître chaque heure [cli/crates/maxxer/src/planification.rs:305] — deferred: medium non vérifié ; à observer sur une vraie machine Windows

Rejets communs aux trois stories : voir le plan de la story 1.3.

**Suite (2026-12-14) :** toutes les décisions suivent la recommandation, accord du créateur ; tous les correctifs sont appliqués.

Ce fichier a été créé après coup : la story a été codée dans `efad93c` sans plan écrit.
