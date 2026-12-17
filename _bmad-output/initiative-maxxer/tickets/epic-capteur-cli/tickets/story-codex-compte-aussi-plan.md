---
title: 'Codex compte aussi'
type: feature
ticket: '2'
created: '2026-12-17'
status: done
baseline_revision: '518458c7001df534d550d85bfeddeb18e095fe17'
route: oneshot
route_source: pinned
risk: medium
review: none
review_source: pinned
lenses_ran: []
review_loop_iteration: 0
context: []
---

## Intent

**Traces:** R2

Le lecteur Codex (`cli/crates/sources/src/codex.rs`) a été écrit le 2026-12-08, dans le commit `518458c`, hors du flux de construction et sans essai sur un vrai compte. Cette story ne demandait plus que de vérifier ses exigences, et de faire l'essai réel (exigence 6) sur la machine du créateur, où Codex sert depuis début décembre.

## Implementation Notes

Le code n'a pas changé.

Couverture par les tests (`cli/crates/sources/tests/codex.rs`, tous verts le 2026-12-17) :
- `deltas_du_cumul_limites_et_plan` : exigences 2 et 4.
- `fork_compresse_et_archive_comptes_une_fois` : exigences 1 et 3, avec `.jsonl.zst` et `archived_sessions/`.
- `sous_agent_sans_message_humain_et_lignes_abimees` : tolérance aux lignes abîmées (AD-18).
- `sans_codex` : exigence 5.
- `cli/crates/maxxer/tests/inspect.rs` : la commande `inspect --tool codex`.

Essai réel du 2026-12-17 sur Fedora : `maxxer inspect --tool codex`, avec un dossier de données vierge, sur 18 rollouts dans `~/.codex/sessions`, version de Codex 0.175.0.
- Sept relevés, du 9 au 16 décembre. Les totaux sont égaux, jour par jour, au dernier `total_token_usage` de chaque fichier brut, recalculé à part avec `jq` (13, 14, 15 et 16 décembre exacts).
- Une session forkée (`forked_from_id`) repart du cumul de sa parente, soit 163 613 tokens. Ils sont comptés une fois : le 9 et le 10 décembre font ensemble 11 126 082 tokens dans les fichiers bruts, moins 163 613, ce qui donne exactement les 10 962 469 de `maxxer`.
- `rate_limits` (fenêtre primaire de 300 min) et le plan `plus` sont remplis. Un rollout sans aucun `token_count` est ignoré sans erreur.
- Le créateur confirme : Codex pris il y a un peu plus d'une semaine, peu utilisé, abonnement Plus.

**Hypothèse de l'arch-epic infirmée :** un fork ne se reconnaît pas à un préfixe d'événements recopié. Il porte `forked_from_id` dans `session_meta` et repart du cumul de sa parente. Le code utilise déjà `forked_from_id`.

Hors de l'essai : aucun fichier `.jsonl.zst` ni `archived_sessions/` sur cette machine. Ces cas restent couverts seulement par les tests.
