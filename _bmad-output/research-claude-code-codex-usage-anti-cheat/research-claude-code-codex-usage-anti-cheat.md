---
title: 'technical research: Données d'usage locales de Claude Code et Codex et faisabilité de l'anti-triche maxxer'
type: 'technical'
topic: 'Données d'usage locales de Claude Code et Codex et faisabilité de l'anti-triche maxxer'
decision: 'L'anti-triche du MVP maxxer est-il faisable avec ce que Claude Code et Codex stockent réellement, et faut-il ajuster le périmètre ?'
source: 'run'
status: complete
claims_verified: 5
claims_unverified: 4
preset: 'standard'
validation: 'normal'
created: '2026-12-06'
updated: '2026-12-06'
---

# Recherche technique : données d'usage de Claude Code / Codex et anti-triche maxxer

**Décision servie :** L'anti-triche du MVP maxxer est-il faisable avec ce que Claude Code et Codex stockent réellement, et faut-il ajuster le périmètre ?


## Résumé exécutif

**Verdict : l'anti-triche du MVP est faisable, mais seulement en version « plausibilité ». Aucune preuve cryptographique n'est possible.** Le périmètre doit être ajusté sur deux points, et le positionnement de maxxer doit changer.

1. **Aucune preuve d'authenticité n'est accessible à un tiers.** Les signatures des blocs de réflexion d'Anthropic sont une copie chiffrée du raisonnement, que seule l'API d'Anthropic sait vérifier quand on la lui renvoie [10]. Le `encrypted_content` d'OpenAI est opaque et refusé hors de l'organisation d'origine [11]. Les API d'usage officielles exigent des clés admin d'organisation, et celle de Claude Code exclut explicitement les abonnements Pro, Max, Team et Enterprise [12][13]. Les fichiers locaux sont du texte non signé et modifiable [1]. → La ligne WON'T « vérification par échantillonnage côté fournisseur » passe de *reportée* à **abandonnée**.
2. **Les données locales suffisent à construire un bon capteur.** Chaque réponse de Claude Code porte un identifiant de message `msg_…`, un identifiant de requête `req_…`, le modèle, un horodatage et le détail des tokens (y compris cache et réflexion) [1][2]. Codex écrit des événements `token_count` cumulés, et un instantané des limites d'usage calculé par le serveur, qui contient le **type de plan** et le pourcentage consommé des fenêtres de 5 h et hebdomadaire [7][8]. Le **rythme humain** (pauses, sous-agents, enchaînement des messages) se calcule sans lire le contenu [2].
3. **L'idée a déjà été faite, et la triche y est un vrai problème.** tokscale (~6 000 étoiles, 60+ outils, Wrapped) [18], viberank (ligues hebdo, duels, badge README) [22], clawdboard [24] et un projet nommé **tokenmaxxing** [25] existent. tokscale a affiché un faux n°1 à 24 810 milliards de tokens [20] et ferme régulièrement des tickets « token spoofers » [21]. Aucun n'utilise de preuve venant du fournisseur. viberank reconnaît que les logs locaux peuvent être falsifiés [22].

**Point de vigilance principal :** l'anti-triche du MVP, tel qu'il est décrit dans le document d'intention, **reproduit en grande partie l'état de l'art de viberank** [22]. Il ne différencie donc pas maxxer à lui seul. Ce qui est réellement nouveau, c'est **le score en tokens pilotés et l'empreinte de rythme humain** : aucun concurrent étudié ne les utilise. S'y ajoutent **le compagnon, les divisions et les factions**.

## 1. Ce que Claude Code stocke localement

- **Emplacement :** `~/.claude/projects/<projet>/<session>.jsonl`, avec les sous-agents dans `…/<session>/subagents/` au même format. Sous Windows, c'est `%USERPROFILE%\.claude`. La variable `CLAUDE_CONFIG_DIR` déplace tout le dossier, `.claude.json` compris [1]. ccusage lit aussi `~/.config/claude/projects/` [5].
- **Conservation :** les transcripts sont supprimés au-delà de `cleanupPeriodDays`, qui vaut **30 jours par défaut** (minimum 1, et 0 est refusé) [1]. C'est confirmé localement : le plus vieux fichier a environ 34 jours et aucun réglage n'est défini [2]. L'enregistrement peut aussi être désactivé (`CLAUDE_CODE_SKIP_PROMPT_HISTORY`, `--no-session-persistence`, `claude purge`) [1]. **L'absence de données n'est donc pas un indice de triche.**
- **Agrégat :** `~/.claude/stats-cache.json` contient les totaux affichés par `/usage`, et **n'est pas purgé** [1]. Son format n'est pas documenté. Il n'est pas présent sur la machine inspectée [2].
- **Format des enregistrements :** il n'est pas documenté officiellement ; seule une description communautaire existe, datée de 2025-12 [3]. Observé sur la version 2.1.335 : `message.usage.{input_tokens, output_tokens, cache_creation_input_tokens, cache_read_input_tokens, cache_creation.ephemeral_5m/1h_input_tokens, output_tokens_details.thinking_tokens, service_tier, speed, inference_geo, server_tool_use.*, iterations[]}` [2]. **Ce format change d'une version à l'autre :** le CLI devra être tolérant aux champs manquants ou nouveaux.
- **Doublons :** plusieurs lignes peuvent partager le même `message.id` et `requestId`, avec l'objet `usage` répété [4]. Il faut donc dédoublonner sur ce couple, comme le fait ccusage [5]. *(Confiance moyenne : la source est un miroir de tickets.)*
- **Plan d'abonnement :** `~/.claude.json → oauthAccount` contient `organizationType`, `billingType`, `organizationRateLimitTier` et `subscriptionCreatedAt` [2]. Ce n'est pas documenté officiellement [1] et c'est modifiable : **un indice, pas une preuve.**
- **Données sensibles dans ces mêmes fichiers :** prompts, résultats d'outils (y compris des emails lus via MCP), chemins `cwd`, branches git, adresse email [1][2]. → **Le CLI doit extraire uniquement une liste blanche de champs.**

## 2. Ce que Codex stocke localement

- **Emplacement :** `$CODEX_HOME/sessions/AAAA/MM/JJ/rollout-<ts>-<id>.jsonl`, éventuellement compressé en `.jsonl.zst`, plus un dossier `archived_sessions/`. `CODEX_HOME` vaut `~/.codex` par défaut [6][5]. **Aucune logique de purge** n'a été trouvée dans le code [6][9].
- **Usage :** l'événement `token_count` contient `info.{total_token_usage, last_token_usage, model_context_window}`, et le champ `TokenUsage` détaille `input`, `cached_input`, `cache_write_input`, `output`, `reasoning_output` et `total` [7]. Comme `total_token_usage` est cumulatif, il faut calculer des différences. Une session forkée rejoue l'historique de sa session parente, ce qui crée un risque de double comptage [5].
- **Limites d'usage :** `rate_limits` contient `primary` et `secondary`, chacun avec `used_percent` (qui peut dépasser 100), `window_minutes` et `resets_at`, plus `credits` et **`plan_type`** (free, plus, pro, prolite, promax, team, business, enterprise, edu…) [7][8]. La correspondance primary = 5 h et secondary = semaine vient de la communauté *(confiance moyenne)*.
- **Pas d'identifiant de requête API** n'a été vu dans `token_count`. `SessionMeta` contient `session_id`, `cli_version`, `originator`, `creator_account_id`, et `turn_context` contient `model` [7]. **La déduplication côté Codex est donc plus faible que côté Claude.**
- **Le plan est aussi visible dans `auth.json`**, via la revendication `chatgpt_plan_type` du jeton d'identité. Seules des sources tierces le disent, et le fichier peut ne pas exister si les identifiants sont stockés dans le trousseau du système [9] *(confiance faible)*.

## 3. Preuves vérifiables côté fournisseur

- **Signature de réflexion Anthropic :** elle est opaque et contient le raisonnement chiffré. Le serveur la déchiffre pour reconstruire la réflexion. Aucune clé publique ni aucun point de vérification n'est documenté. Certains modèles n'acceptent ces blocs que depuis le compte qui les a produits [10]. Les vérifier impliquerait de **renvoyer la conversation à l'API avec la clé de l'utilisateur**, ce qui est incompatible avec le principe « jamais de contenu ».
- **OpenAI `encrypted_content` :** opaque, et rejeté hors de l'organisation d'origine (`organization_mismatch`) [11].
- **API officielles :** l'API Analytics de Claude Code est réservée aux administrateurs d'organisation et **n'inclut pas l'usage des abonnements** [12]. Celle de Codex est réservée aux espaces Enterprise [13]. Aucune autorisation OAuth individuelle n'a été trouvée chez l'un ou l'autre *(absence constatée, confiance moyenne)*.
- **Seule piste restante :** les utilisateurs facturés à l'API (et non par abonnement) pourraient partager une clé admin en lecture seule de leur propre organisation. C'est un cas de niche.

## 4. Les quotas comme limites de plausibilité

- **Anthropic** ne publie que des **multiplicateurs** : Max = 5 × Pro, sur la fenêtre de 5 h comme sur la semaine. **Ultra** (le nouveau nom de Max 20x depuis le 2026-10-30) = 10 × Pro par semaine, sans limite de 5 h une fois le compte vérifié [14][15]. Depuis le 2026-09-14, les limites hebdomadaires de Claude Code sont 25 % plus élevées [16]. Les derniers chiffres absolus datent d'août 2025 et sont **périmés** [27].
- **OpenAI** donne des **fourchettes larges** par fenêtre de 5 h pour Plus et Business, par exemple de 17 à 180 messages. Pro n'a **pas** de limite de 5 h, et Enterprise n'a pas de limite fixe. On peut acheter des crédits au-delà [17].
- → Ces quotas ne peuvent servir que de **plafonds souples**. La meilleure base est **empirique** : la distribution des usages observés par plan dans la communauté maxxer elle-même. Viberank fait la même chose avec sa notion d'« équivalent plan » à 1 300 $ par semaine [22].

## 5. Ce qui existe déjà

| Projet | Points forts | Anti-triche | Source |
|---|---|---|---|
| tokscale | ~6 000 étoiles, 60+ outils, connexion GitHub, Wrapped, badges, graphe 3D | Contrôles de cohérence, totaux journaliers qui ne peuvent que monter, masquage des comptes suspects | [18][19] |
| viberank | Ligue hebdo, pages de duel, ligues privées, cartes de partage, badge README | Le plus avancé : plafonds de coût par modèle, une seule valeur par machine et par jour, détection d'historique modifié, tableaux Ranked/Open/Fleets, modération | [22][23] |
| clawdboard | Profils, badges, équipes, cartes de partage | Non décrit | [24] |
| tokenmaxxing | Multi-outils, synchro en arrière-plan | Non décrit | [25] |

- **Incidents de triche :** chez tokscale, faux résultats en juillet 2026 [19], un n°1 fabriqué en octobre 2026 [20], puis des demandes répétées de bannir les « spoofers » [21]. Chez viberank, des **faux positifs** touchent des utilisateurs honnêtes (beaucoup d'agents en parallèle, modèles gratuits) et des doubles comptages entre machines [23].
- **Côté fournisseurs :** aucun classement personnel public. Cursor a publié un « Year in Code 2025 » [26] *(mention sur un forum, confiance moyenne)*.

## Ce que montre la combinaison des axes

1. **L'impossibilité d'une preuve fournisseur s'ajoute à l'existence de concurrents.** Sur le terrain de l'intégrité, le plafond est atteint par tout le monde : tous en sont réduits à la plausibilité. Maxxer ne gagnera pas en étant « le seul honnête ». Il peut gagner en étant **celui où tricher ne sert à rien** : un score en tokens pilotés plutôt qu'en tokens bruts, et le **prestige du compagnon et des divisions** plutôt qu'un total de tokens.
2. **Codex offre un contrôle croisé que Claude n'a pas.** L'instantané `rate_limits.used_percent` est calculé par le serveur, puis recopié localement. En comparant la hausse des tokens à la hausse du pourcentage, on détecte des incohérences. C'est falsifiable, mais ça **augmente le coût de la triche** [7]. Attention : la signification de ce pourcentage a déjà changé une fois côté serveur, par un facteur de 10 à 20 selon un ticket (confiance faible).
3. **Les faux positifs de viberank sur les agents en parallèle** [23] confirment le choix du brainstorming : pénaliser le **manque d'humain dans la boucle** plutôt que le volume.
4. **Le nom « maxxer » est proche de « tokenmaxxing »**, un projet existant [25]. Il y a un risque de confusion à vérifier avant tout lancement.

## Recommandations

| # | Recommandation | Ce qu'elle modifie | Confiance |
|---|---|---|---|
| R1 | Repositionner maxxer comme **le jeu** (compagnon, divisions, factions) adossé à un score en tokens pilotés, et non comme « le premier classement ». Arrêter d'affirmer que personne ne l'a fait. | Brief / document d'intention (vision) | Élevée [18][22] |
| R2 | **Abandonner** la vérification par échantillonnage côté fournisseur. La remplacer par des tableaux **Ranked** (vérifié GitHub, plausible) et **Open**, sur le modèle de viberank. | MoSCoW : WON'T → supprimé, ajout d'un MUST « Ranked/Open » | Élevée [10][11][12] |
| R3 | Anti-triche du MVP : garder le comptage à partir de l'inscription, le dédoublonnage `message.id`+`requestId` et les plafonds. **Ajouter** une valeur par machine et par jour qui ne peut que monter, la détection de modification de l'historique (taille des transcripts, `stats-cache.json`), et la comparaison avec `used_percent` côté Codex. | Architecture / PRD | Moyenne : les mécanismes de viberank sont décrits, pas mesurés [22] |
| R4 | Plafonds **empiriques** par plan, calculés sur la distribution observée, et non sur des quotas officiels, qui ne sont pas publiés en valeur absolue. | PRD | Élevée [14][17] |
| R5 | CLI : liste blanche de champs, format tolérant aux versions, différences calculées sur les cumuls Codex, support du `.zst` et des sessions archivées, gestion des forks, aucune purge interprétée comme triche. | Architecture | Élevée [1][5][6][7] |
| R6 | Vérifier la disponibilité du nom et la distance avec « tokenmaxxing » avant le teasing sur X. | Lancement | Moyenne [25] |
| R7 | Distribution : éviter un `npx` non signé. Préférer des binaires Rust signés et reproductibles, compte tenu du risque d'attaque par la chaîne de dépendances dans cette catégorie. | Architecture | Faible [source non retenue] |

## Questions ouvertes

- **Format de `stats-cache.json`** : peut-il servir de seconde source cohérente avec les transcripts ? Il faut l'inspecter sur une installation en ligne de commande, et lire les tickets #112 et #138 de viberank.
- **Export OpenTelemetry de Claude Code** (« disponible sur tous les plans ») : apporte-t-il une identité de session ou d'organisation utile ? Il est envoyé par le client, donc falsifiable.
- **Nombre d'utilisateurs réels** de tokscale et viberank (téléchargements npm, historique des étoiles, lancements sur X ou HN) : nécessaire pour dimensionner la concurrence. C'est une recherche concurrentielle dédiée.
- **Limites hebdomadaires chiffrées de Codex**, et la rumeur d'une enveloppe de tokens partagée entre ChatGPT et Codex en décembre 2026 [non confirmée].
- **Taux de faux positifs** d'un score pondéré par le rythme humain : à mesurer sur des données réelles pendant une bêta.

## Annexe des sources

| [n] | Soutient | Éditeur | Publication | Accès | Confiance |
|---|---|---|---|---|---|
| [1] | Chemins, conservation 30 j, désactivation, stats-cache, fichiers en clair | [Anthropic — Claude directory](https://code.claude.com/docs/en/claude-directory) | page vivante, non datée | 2026-12-06 | Élevée |
| [2] | Champs observés, signatures présentes, conservation constatée, plan dans `.claude.json` | Inspection locale par maxxer (structure seule, CC 2.1.309 → 2.1.335) | 2026-12-06 | 2026-12-06 | Élevée (une seule machine) |
| [3] | Format communautaire des enregistrements | [lin-guanguo — schéma des sessions Claude](https://lin-guanguo.github.io/llm-memory-research/agent-cli/claude-session-file-schema/) | 2025-12-08 | 2026-12-06 | Moyenne |
| [4] | Lignes en double et `usage` répété | [claudeissues.com — miroir des tickets](https://claudeissues.com/issue/87303-bug-session-transcript-repeats-the-full-usage-object-for-every-content-block-of) | inconnue | 2026-12-06 | Moyenne |
| [5] | Chemins lus par ccusage, cumuls Codex, forks | [ccusage — guide Codex](https://ccusage.com/guide/codex/) | page vivante | 2026-12-06 | Élevée |
| [6] | Chemin des rollouts, `.zst`, absence de purge | [OpenAI — codex recorder.rs](https://raw.githubusercontent.com/openai/codex/main/codex-rs/rollout/src/recorder.rs) | main au 2026-12-06 | 2026-12-06 | Élevée |
| [7] | TokenCountEvent, TokenUsage, RateLimitSnapshot, SessionMeta | [OpenAI — codex protocol.rs](https://raw.githubusercontent.com/openai/codex/main/codex-rs/protocol/src/protocol.rs) | main au 2026-12-06 | 2026-12-06 | Élevée |
| [8] | Énumération PlanType | [OpenAI — codex account.rs](https://raw.githubusercontent.com/openai/codex/main/codex-rs/protocol/src/account.rs) | main au 2026-12-06 | 2026-12-06 | Élevée |
| [9] | Historique, stockage des identifiants, absence de réglage de conservation | [OpenAI — référence de configuration Codex](https://learn.chatgpt.com/docs/config-file/config-reference) | page vivante | 2026-12-06 | Élevée |
| [10] | Signature opaque et chiffrée, vérifiable seulement par l'API, réflexion liée au compte | [Anthropic — Extended thinking](https://platform.claude.com/docs/en/build-with-claude/thinking) | page vivante | 2026-12-06 | Élevée |
| [11] | `encrypted_content` opaque, `organization_mismatch` | [OpenAI — guide Reasoning](https://developers.openai.com/api/docs/guides/reasoning) | page vivante | 2026-12-06 | Élevée |
| [12] | API Analytics : admin seulement, abonnements exclus | [Anthropic — Claude Code Analytics API](https://platform.claude.com/docs/en/manage-claude/claude-code-analytics-api) | page vivante | 2026-12-06 | Élevée |
| [13] | API Analytics de Codex : Enterprise, clé admin | [OpenAI — Analytics API](https://learn.chatgpt.com/docs/enterprise/analytics-api) | page vivante | 2026-12-06 | Moyenne (extrait) |
| [14] | Max = 5 × Pro, Ultra = 10 × Pro par semaine | [Anthropic — changelog du plan Ultra](https://claude.com/changelog/ultra-plan) | 2026-10-30 | 2026-12-06 | Élevée |
| [15] | Limites 5 h et hebdomadaires, Ultra vérifié sans limite de 5 h | [Anthropic — Claude Code avec Pro/Max/Ultra](https://support.claude.com/en/articles/11145838-use-claude-code-with-your-pro-max-or-ultra-plan) | 2026-10-30 | 2026-12-06 | Élevée |
| [16] | Limites hebdomadaires +25 % depuis le 2026-09-14 | [Anthropic — promotion sur les limites hebdomadaires](https://support.claude.com/en/articles/15910845-claude-code-may-july-2026-weekly-limits-promotion) | 2026-10-30 | 2026-12-06 | Élevée |
| [17] | Fourchettes de Codex sur 5 h, Pro sans limite de 5 h, crédits | [OpenAI — tarifs Codex](https://learn.chatgpt.com/docs/pricing) | page vivante | 2026-12-06 | Élevée |
| [18] | Fonctionnalités et traction de tokscale | [junhoyeo/tokscale](https://github.com/junhoyeo/tokscale) | dépôt actif | 2026-12-06 | Élevée |
| [19] | Ticket #803 sur les faux résultats | [tokscale #803](https://github.com/junhoyeo/tokscale/issues/803) | 2026-07-01 | 2026-12-06 | Élevée |
| [20] | Ticket #1442 sur un n°1 fabriqué | [tokscale #1442](https://github.com/junhoyeo/tokscale/issues/1442) | 2026-10-14 | 2026-12-06 | Élevée |
| [21] | Tickets « spoofers » à répétition | [tokscale — recherche dans les tickets](https://github.com/junhoyeo/tokscale/issues?q=is%3Aissue+fake+OR+cheat+OR+spoof+OR+manipulated) | 2026-09 → 2026-11 | 2026-12-06 | Élevée (titres) |
| [22] | Anti-triche, vie privée et mécaniques de viberank | [sculptdotfun/viberank](https://github.com/sculptdotfun/viberank) | dépôt actif | 2026-12-06 | Élevée |
| [23] | Faux positifs et doubles comptages chez viberank | [viberank — tickets](https://github.com/sculptdotfun/viberank/issues?q=is%3Aissue) | 2026-08 → 2026-12 | 2026-12-06 | Élevée (titres) |
| [24] | clawdboard | [Product Hunt — clawdboard](https://www.producthunt.com/products/clawdboard) | ~2026-03 | 2026-12-06 | Moyenne |
| [25] | tokenmaxxing | [tokenmaxxing (fork)](https://github.com/solizardking/tokenmaxxing) | inconnue | 2026-12-06 | Moyenne |
| [26] | Cursor Year in Code 2025 | [Forum Cursor](https://forum.cursor.com/t/view-your-year-2025-in-cursor/146960) | ~2025-12 | 2026-12-06 | Moyenne |
| [27] | Heures de quota d'août 2025 (périmées) | [TechCrunch](https://techcrunch.com/2025/07/28/anthropic-unveils-new-rate-limits-to-curb-claude-code-power-users/) | 2025-07-28 | 2026-12-06 | Faible |

## À revérifier

| Affirmation | Classe | Revérifier le |
|---|---|---|
| Format JSONL Claude Code, `cleanupPeriodDays`, format `token_count` de Codex | versions (1 mois) | **2027-01-01** |
| Signatures non vérifiables, API Analytics sans les abonnements | paysage IA (3 mois) | 2027-03-01 |
| Ratios de quotas Anthropic, triche documentée chez tokscale | écosystème (6 mois) | 2027-04-01 |
| Concurrents existants | écosystème (6 mois) | 2027-06-01 |

La première revérification est le **2027-01-01**, pour les formats de fichiers, qui changent à chaque version.
