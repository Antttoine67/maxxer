# maxxer — Intention produit (issue du brainstorming)

> Mis à jour le 2026-12-06 d'après la recherche technique `_bmad-output/research-claude-code-codex-usage-anti-cheat/research-claude-code-codex-usage-anti-cheat.md`.

## Vision & objectif
- **Le jeu où tricher ne sert à rien** : un classement compétitif de l'usage des outils IA de code, porté par une couche de jeu (compagnon, divisions, factions) et un score en tokens pilotés. CLI Rust léger (capteur local) + site Next.js.
- **Ce n'est pas le premier classement.** tokscale, viberank, clawdboard et tokenmaxxing existent déjà, tous sur le même modèle : lecture des logs locaux et envoi de totaux journaliers. Tous souffrent de triche (un faux n°1 à 24 810 milliards de tokens chez tokscale). Aucun n'a de preuve fournisseur, de score pondéré par l'humain ni de couche de jeu. **C'est là que maxxer se différencie.**
- Objectif n°1 : viralité sur X par le bouche-à-oreille → construire le personal brand du créateur.
- Objectif secondaire : monétisation (pubs/partenariats vendus en direct à des acteurs IA, pas Google Ads) — plus tard.
- Fossé : neutralité. Aucun fournisseur n'affichera l'usage de ses concurrents ; maxxer est le seul profil multi-outils (Claude, Codex, puis Cursor, Antigravity). Communauté + cosmétiques multi-outils.

## Utilisateurs cibles
- **Kevin le frimeur** : veut exhiber son rang (carte Diamant, promotion) sur X.
- **Sarah la curieuse** : arrive via le lien de Kevin, veut savoir si elle le bat, sans friction.
- **Thomas le dev méfiant** : exige open source, transparence du payload, aucun contenu envoyé.
- **Le tricheur** : forge des fichiers/deltas, fait tourner une ferme à tokens ou mutualise un compte. Le produit doit le neutraliser.

## Principes non négociables
- Le classement est LE cœur du produit ; compagnon, collection, streak, drops = secondaires.
- On vend du style, jamais du rang : formes de division du compagnon et récompenses de saison uniquement gagnées, jamais achetables.
- CLI open source, envoi de chiffres agrégés seulement, jamais de contenu de conversation (RGPD).
- Ferme à tokens (agents qui tournent à vide sans humain) = triche. Le score classé est en **tokens pilotés** (rendements décroissants sans nouveau message humain) ; tokens bruts affichés sur le profil mais non classants.
- Toute la vérité est calculée côté serveur ; le client est un capteur honnête et lisible. L'anti-triche ne repose jamais sur le secret du client.
- **Plausibilité, pas preuve** : aucun tiers ne peut vérifier les données d'usage (signatures Anthropic et `encrypted_content` OpenAI sont opaques ; les API d'usage officielles sont réservées aux admins d'organisation et excluent les abonnements). maxxer rend la triche lente, plafonnée, visible et inutile ; il ne prétend jamais la rendre impossible.
- **Absence de données ≠ triche** : Claude Code purge les transcripts après 30 jours par défaut et l'enregistrement peut être désactivé.

## Périmètre MVP (MUST — validé)
- CLI Rust open source, Claude Code + Codex, chiffres seuls, commande `inspect` / `--dry-run` montrant le JSON exact envoyé.
  - Extraction par **liste blanche de champs** (les JSONL contiennent prompts, résultats d'outils, emails, chemins).
  - Parsing tolérant aux versions (schéma Claude Code non documenté officiellement, change à chaque version).
  - Claude Code : dédup par `message.id` + `requestId` (les lignes en double sont normales).
  - Codex : deltas sur `total_token_usage` cumulatif, support `.jsonl.zst` et `archived_sessions/`, pas de double comptage des forks.
  - Distribution en binaires Rust signés et reproductibles plutôt qu'un `npx` non signé.
- Login GitHub.
- Anti-triche socle : comptage uniquement post-inscription, dédup des IDs (msg_/req_), une valeur par machine et par jour qui ne peut que monter, plafonds **empiriques** par plan (distribution observée, car les quotas officiels ne sont publiés qu'en ratios ou fourchettes), recoupement tokens ↔ `rate_limits.used_percent` côté Codex.
- **Deux tableaux : Ranked** (GitHub vérifié, données plausibles, seul tableau qui donne les divisions et le prestige) **et Open** (tout le reste, hors suspicion grave).
- Classements mondial / pays / amis, en tokens pilotés v0.
- Divisions par percentile (Bronze → Diamant), sans ligues ni saisons.
- Carte de partage + compagnon statique par division + OG image.
- Lien de défi : rang estimé calculé en local avant inscription ("tu bats Kevin de 12 %"), puis création de compte pour réclamer sa place.

## SHOULD
- Saisons (~2 mois) + ligues ~50 joueurs + promotion/relégation.
- Animation d'évolution du compagnon à la promotion.
- Classements Levier (max de travail IA par message) vs Sobriété (résultat avec le moins de tokens) + archétypes (Sniper, Bulldozer, Chirurgien).
- Badge/carte dynamique pour README et profil GitHub.
- Empreinte de rythme humain complète (à calibrer en bêta : les agents en parallèle légitimes créent des faux positifs chez viberank).
- Détection d'historique modifié (taille et nombre de transcripts par mois, `stats-cache.json` comme seconde source).

## COULD
- Bot Discord (classement serveur, duels, rôles par division, annonces), Discord Rich Presence.
- Intégration statusline Claude Code, TUI Rust.
- Factions (déclarées : Vim/Emacs… ; détectées : OS, outil, fuseau).
- AI Wrapped mensuel, daily drop / streak.
- Œuf duo (éclot quand un ami rejoint), achievements.
- Support Cursor / Antigravity.

## WON'T (pour l'instant)
- Marketplace, cosmétiques payants, saisons sponsorisées, maxxer for Teams/Schools.

## Abandonné
- ~~Vérification par échantillonnage côté fournisseur~~ : impossible pour un tiers (recherche du 2026-12-06).
- ~~Signatures des thinking blocks comme preuve~~ : les vérifier exigerait de renvoyer la conversation à l'API, contraire au principe « jamais de contenu ».

## Modèle anti-triche (couches)
1. **Temps réel** : seul l'usage post-inscription compte ; synchro fréquente par petits deltas horodatés ; historique rétroactif = "score d'import" non classé.
2. **Chaîne** : chaque delta inclut le hash du précédent + IDs msg_/req_ dédupliqués serveur → pas de réécriture ni de rejeu.
3. **Physique** : plafonds de plausibilité (débit tokens/s par modèle, sessions parallèles, cohérence tokens/messages/durée) ; plafonds par plan **empiriques** (Anthropic : Max = 5× Pro, Ultra = 10× Pro/semaine ; OpenAI : fourchettes larges, Pro sans limite 5 h ; crédits payants au-delà) → plafonds souples, jamais un rejet automatique seul.
4. **Compte** : plan lu localement comme indice (`~/.claude.json → oauthAccount.organizationType`, Codex `rate_limits.plan_type`), empreinte machine, une valeur par machine-jour (contre la mutualisation et le double comptage).
5. **Humain** : tokens pilotés + empreinte de rythme calculée en local sur métadonnées seules (horodatages, `parentUuid`, `isSidechain`, lancements de tests, rejets d'edits, cycles jour/nuit).
6. **Cohérence** : recoupement tokens ↔ `used_percent` (Codex), détection d'historique modifié, tableaux Ranked/Open, modération et signalement.
- Fil rouge : les tokens pilotés résolvent à la fois l'anti-triche, la compétitivité du plan Pro et les classements Levier/Sobriété.

## Boucle virale
- Frime → curiosité → rang révélé sans compte → réclamer sa place → nouvelle carte.
- Carte format trading card + OG image sur X, comparant le rang du partageur à celui du visiteur, CTA "bats-moi".
- Page de défi : "Kevin est Diamant #312 — lance 1 commande pour voir si tu le bats" ; inscription = réclamer, pas essayer ; Kevin est notifié.
- Plus tard : badge README (pub permanente), Discord, statusline.

## Monétisation (plus tard)
- Cosmétiques premium (style uniquement).
- Saisons sponsorisées par un outil IA (pub native en jeu) ; pubs vendues en direct.
- Ligues privées payantes Teams/Schools + dashboard d'adoption IA.

## Questions ouvertes & risques
- ~~Recherche technique sur les formats locaux et les preuves fournisseur~~ : faite le 2026-12-06 (voir le rapport de recherche). Formats à revérifier le 2027-01-01.
- **Nom** : vérifier la disponibilité de « maxxer » et la distance avec le projet existant « tokenmaxxing » avant tout teasing sur X.
- **Concurrence** : mesurer la traction réelle de tokscale et viberank (téléchargements, lancements X/HN) — recherche concurrentielle dédiée.
- Format de `stats-cache.json` et intérêt de l'export OpenTelemetry de Claude Code comme seconde source.
- Rétention/cleanup locaux : synchro au moins quotidienne, sinon perte de données au-delà de 30 jours.
- Tension open source : le schéma du payload public donne la recette au tricheur.
- Version desktop : simple script ou app ?
- Hébergement : OVH vs Azure.
- RGPD : valider l'usage sans jamais envoyer de conversation ; données pays/machine.
- Mécanique d'invitation : éviter tout blocage dur qui ressemble à du spam forcé.
