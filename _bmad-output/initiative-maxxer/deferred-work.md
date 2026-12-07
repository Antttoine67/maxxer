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
