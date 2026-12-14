- source_plan: `_bmad-output/initiative-maxxer/tickets/epic-capteur-cli/tickets/story-kevin-se-connecte-et-envoie-ses-releves-plan.md`
  summary: Le rangement du jeton dans le vrai trousseau du système n'est couvert par aucun test.
  evidence: Les tests utilisent un magasin en mémoire ou le repli fichier ; à vérifier à la main sur Windows, macOS et Linux avec trousseau.
- source_plan: `epic-ingestion-et-score` (revue du 2026-12-07)
  summary: Aucune commande pour révoquer un jeton, bannir un joueur ou supprimer un compte (AD-12, INV-8).
  evidence: `machines.revoked` n'est jamais écrit ; à faire avant d'ouvrir au public.
- source_plan: `epic-ingestion-et-score` (revue du 2026-12-07)
  summary: La détection de copie se contourne (empreintes inventées pour diluer) et peut viser l'auteur si le copieur envoie en premier.
  evidence: Les empreintes ne sont liées ni aux tokens ni aux messages ; l'auteur est le premier reçu par le serveur.
- source_plan: `epic-ingestion-et-score` (revue du 2026-12-07)
  summary: Pas de limite par adresse IP sur la demande de code ; 100 demandes bloquent les nouvelles connexions pendant 10 minutes.
  evidence: Plafond global dans `deviceCode` ; à limiter dans le proxy de l'hébergeur.
- source_plan: `epic-ingestion-et-score` (revue du 2026-12-07)
  summary: Stockage des envois et coût du recalcul sans borne ; pas de commande `recompute` (AD-27), `ingest` écrit dans `signals`.
  evidence: Sans effet à quelques joueurs ; à revoir avant plusieurs centaines.
- source_plan: `epic-ingestion-et-score` (revue du 2026-12-07)
  summary: Sans `MAXXER_SIGNALS`, le serveur démarre quand même sans contrôle anti-triche.
  evidence: Simple avertissement dans `instrumentation.ts`.
- source_plan: `story-codex-compte-aussi` (2026-12-08)
  summary: Parsers Codex et Antigravity jamais essayés sur une vraie installation.
  evidence: Aucun des deux n'est installé sur la machine. À vérifier : totaux Codex (critère 6), messages humains en historique paginé, type d'étape 14 d'Antigravity (supposé saisie humaine), format `.db` non publié par Google.
- source_plan: `story-codex-compte-aussi` (2026-12-08)
  summary: Cursor (option `maxxer cursor on`) jamais essayé sur un vrai compte.
  evidence: Choix du créateur le 2026-12-08 : lire le jeton de session et appeler l'API non documentée de cursor.com, en dérogation à la lecture locale seule. À vérifier : acceptation par le filtre anti-robots de cursor.com, format des réponses, repérage des messages humains dans `state.vscdb`, conditions d'utilisation de Cursor avant ouverture au public.

## Deferred from: code review des stories 1.1, 1.3 et 1.4 (2026-12-14)

- Story 1.4 : Windows : une fenêtre de console pourrait apparaître chaque heure [cli/crates/maxxer/src/planification.rs:305] — medium non vérifié ; à observer sur une vraie machine Windows
- Story 1.1 : Une copie plus ancienne d'un message pourrait le compter sur deux jours [cli/crates/sources/src/claude_code.rs:291] — medium non vérifié ; à trancher en observant si une copie de transcript garde bien l'horodatage d'origine
- Story 1.3 : Pas de commande `logout` [cli/crates/maxxer/src/jeton.rs, trait `Magasin`] — exclue de la story 1.3 par son plan, prévue par l'architecture
