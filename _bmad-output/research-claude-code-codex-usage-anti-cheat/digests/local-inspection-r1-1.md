# Digest — inspection locale (structure seulement), machine de l'utilisateur

Méthode : script Python lisant `~/.claude/projects/**/*.jsonl`, `~/.claude.json` et `~/.claude/settings.json`, n'émettant que des noms de champs, des types, des comptes et une liste blanche de valeurs non textuelles (type, modèle, version, stop_reason, service_tier, entrypoint). Aucun texte de conversation lu ni cité. Source = observation directe, accédée le 2026-12-06. Classe : implementation-observed. Confiance : haute pour cette machine/version, à confirmer pour les autres installations.

Contexte observé : Windows 11, Claude Code versions 2.1.309 → 2.1.335, `entrypoint = claude-desktop` (onglet Code de l'app desktop) sur 100 % des enregistrements. Aucun dossier `~/.codex` présent (Codex non installé ici).

## Claims

1. **Stockage** : 51 fichiers JSONL sous `~/.claude/projects/<chemin-encodé>/<sessionId>.jsonl`, 16 942 enregistrements. — observation locale, 2026-12-06, haute.
2. **Rétention apparente ~30 jours** : le plus vieux fichier date du 2026-11-02 alors que la date du jour est le 2026-12-06 ; horodatages internes à partir du 2026-10-29. `settings.json` est vide (pas de `cleanupPeriodDays` défini) → cohérent avec un nettoyage par défaut autour de 30 jours. — observation locale, moyenne (déduction, à confirmer par la doc).
3. **Champs d'usage par message assistant** (3 522 messages) : `message.id` (préfixe `msg_`), `requestId` (préfixe `req_`), `message.model`, `message.usage.{input_tokens, output_tokens, cache_creation_input_tokens, cache_read_input_tokens, cache_creation.ephemeral_5m_input_tokens, cache_creation.ephemeral_1h_input_tokens, output_tokens_details.thinking_tokens, service_tier, speed, inference_geo, server_tool_use.{web_search_requests, web_fetch_requests}, iterations[]}`, `message.stop_reason`. — observation locale, haute.
4. **Champs de contexte par enregistrement** : `timestamp`, `sessionId`, `uuid`, `parentUuid`, `promptId`, `version`, `entrypoint`, `isSidechain` (sous-agents : 828 enregistrements `true`), `agentId`, `cwd`, `gitBranch`, `permissionMode`, `effort`. — observation locale, haute.
5. **Signatures** : 1 242 blocs `thinking`, **100 % avec un champ `signature`**. — observation locale, haute.
6. **IDs** : 3 521 `msg_…` et 3 521 `req_…` (1 pour 1 avec les messages assistant). Quelques messages synthétiques ont un UUID au lieu de `msg_` et le modèle `<synthetic>`. — observation locale, haute.
7. **Autres types d'enregistrements** : `api-request` (1 858), `api-request-blob`, `attachment`, `queue-operation`, `custom-title`, `last-prompt`, `data-flow-records`, `relocated`… Ils ne portent pas l'usage ; seul `type=assistant` le porte. — observation locale, haute.
8. **Plan d'abonnement visible localement** : `~/.claude.json → oauthAccount` contient `billingType`, `organizationType` (valeur de la forme `claude_pro`), `organizationRateLimitTier`, `userRateLimitTier`, `seatTier`, `subscriptionCreatedAt`, `hasExtraUsageEnabled`. Ce fichier est local donc modifiable : utile comme indice, pas comme preuve. — observation locale, haute.
9. **Données sensibles présentes dans les JSONL** : contenu des prompts, résultats d'outils (y compris emails lus via MCP), chemins `cwd`, branches git, adresse email dans des attachments. → Le CLI maxxer ne doit extraire qu'une liste blanche de champs numériques/énumérés. — observation locale, haute.
10. **Mesure des pauses humaines possible** : `timestamp` + `parentUuid` + `type=user` vs `assistant` + `isSidechain` permettent de calculer les délais entre réponse de l'agent et message humain suivant sans contenu. — observation locale, haute.

## Leads
- Confirmer la valeur par défaut de `cleanupPeriodDays` dans la doc officielle.
- Vérifier si `message.usage` peut être recalculé ou contrôlé côté serveur via `requestId`.
- Les enregistrements `api-request` pourraient contenir des métadonnées de requête utiles ; non examinés au-delà du type.

## Non trouvé
- Aucun fichier de statistiques agrégées dédié (de type stats cache) dans `~/.claude` sur cette version.
- Pas de Codex installé : schéma Codex à établir par sources externes.
