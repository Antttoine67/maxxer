---
topic: Données d'usage Claude Code/Codex et anti-triche maxxer
type: technical
decision: Anti-triche MVP faisable avec les données réelles de Claude Code et Codex ?
preset: standard
created: 2026-12-06T17:30
---

- (decision) Plan approuvé: 5 axes (stockage Claude Code, stockage Codex, preuves vérifiables fournisseur, quotas des plans, existant/prior art) + inspection locale structure-only; standard (3 assistants, 8 sources, 2 tours), validation normal, breadth-first, sortie FR
- (source) Inspection locale structure-only de ~/.claude (51 JSONL, 16942 enregistrements, CC 2.1.309-2.1.335) -> digests/local-inspection-r1-1.md
- (source) Prior art r1: tokscale, viberank, clawdboard, tokenmaxxing, ccusage + issues tokscale #803 #1442 -> digests/prior-art-r1-1.md
- (source) Preuves & quotas r1: docs Anthropic extended thinking, OpenAI reasoning encrypted_content, Admin/Analytics APIs, support plans Claude/ChatGPT -> digests/proofs-quotas-r1-1.md
- (claim) ref=[1] status=verified class=versions pub=2026-12 — Claude Code purge les transcripts après cleanupPeriodDays, défaut 30 (doc + observation locale)
- (claim) ref=[10] status=unverified class=landscape pub=2026-12 — Signature thinking Anthropic opaque/chiffrée, non vérifiable par un tiers
- (claim) ref=[11] status=unverified class=landscape pub=2026-12 — encrypted_content OpenAI non vérifiable hors org
- (claim) ref=[12] status=unverified class=landscape pub=2026-12 — Claude Code Analytics API: admin only, exclut les abonnements
- (claim) ref=[7] status=verified class=versions pub=2026-12 — Codex token_count cumulatif + rate_limits.plan_type/used_percent (source + ccusage)
- (claim) ref=[2] status=verified class=versions pub=2026-12 — Chaque message assistant CC porte msg_/req_, modèle, usage détaillé; 100% thinking signés
- (claim) ref=[14] status=unverified class=ecosystem pub=2026-10 — Anthropic publie seulement des ratios de quota (Max 5x, Ultra 10x hebdo)
- (claim) ref=[18] status=verified class=ecosystem pub=2026-12 — Leaderboards concurrents existants: tokscale, viberank, clawdboard, tokenmaxxing
- (claim) ref=[20] status=verified class=ecosystem pub=2026-10 — Triche documentée sur tokscale (faux #1 24.81T tokens), aucun concurrent n'a de preuve fournisseur
- (decision) Arrêt des axes sur couverture après 1 tour (questions du plan répondues); leads restants -> questions ouvertes
- (event) Rapport assemblé, citations OK (27/27), status complete; briefing HTML non rendu (rapport MD suffisant), revue doc_standards non exécutée
- (event) Recommandations R1-R6 intégrées au document d'intention brainstorm-maxxer.md avec accord de l'utilisateur
