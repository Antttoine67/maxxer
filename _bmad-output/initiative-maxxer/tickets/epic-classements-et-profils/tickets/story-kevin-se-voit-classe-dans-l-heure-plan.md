---
title: 'Kevin se voit classé dans l''heure'
type: feature
ticket: '2'
created: '2026-12-17'
status: built
baseline_revision: 'dcb4f18bc100bdf302b9d54d23637bcb6e4788b4'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md
  - _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** R4, R5, R6, R7 ; C1, C2 ; OKR-1, OKR-4

**Problem:** Le recalcul jette tout l'usage daté d'avant l'inscription : le profil ne peut pas montrer cet historique (INV-5). Un joueur qui n'a pas encore d'usage classé n'a pas de page. Le profil ne montre pas les tokens bruts. Aucun histogramme public n'existe pour le rang estimé de `maxxer rank` (AD-7).

**Approach:** Le recalcul garde aussi les jours d'avant l'inscription, marqués `after_signup = false`. Classement, activité, divisions, histogramme et signaux ne lisent que les jours d'après. La page publique `/joueur/[pseudo]` montre le rang, la division, les tokens pilotés et bruts classés, puis un résumé de l'historique d'avant, déclaré et non vérifié. `GET /api/v1/histogram` sert sans compte la distribution anonyme des scores Ranked des 30 derniers jours. Son contrat est `contracts/histogramme.v1.schema.json`, qui porte aussi la formule.

## Boundaries & Constraints

**Always:** C1 (INV-1 à INV-8 ; INV-5 : seul l'usage daté du jour d'inscription UTC ou après compte au Ranked ; INV-8 : un compte supprimé disparaît de l'histogramme en 5 minutes au plus, le temps du cache). C2 (INV-4 : rang, division et histogramme sont calculés par le serveur). L'histogramme ne contient ni pseudo, ni identifiant, ni date propre à un joueur ; `generated_at` est l'heure du calcul. Les joueurs Open en sont exclus. L'historique d'avant n'est montré qu'en agrégats (tokens pilotés, bruts, nombre de jours), sans série par date, et porte la mention « déclaré, non vérifié ». Son affichage ne dépend d'aucun seuil privé (AD-8).

**Never:** changer la formule des tokens pilotés ou `FORMULA.version` ; faire lever un signal par un jour d'avant l'inscription (`impossible_volume`, `no_rest`, `machine_rhythm`, `falling_totals`). Seule exception assumée : `shared_fingerprints`, dont les empreintes ne portent pas de jour, et une copie reste une preuve de partage. Ne pas changer `reports`, `device/*` ni le CLI : le lecteur de l'histogramme est la story 1 d'epic-partage-et-defi. Les classements par pays et amis sont la story 3.3. Ne pas stocker l'histogramme en table.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| R4 | Usage d'avant | inscrit à J, usage J-1 (1 000 tokens) et J (100), recalcul | classement et répartition par outil : J seulement ; profil : J classé, J-1 en historique (1 jour) | — |
| R4 | Seulement de l'historique | inscrit à J, usage J-3 seul | absent du classement et de l'histogramme ; profil servi, « pas encore classé » | — |
| R4 | Inscrit sans usage | joueur sans aucune ligne `scores` | `/joueur/<pseudo>` en 404 | — |
| R4 | Signaux | J-1 au-delà de `maxDailyTokens` ; cumul en baisse sur J-1 ; série `no_rest` J-2, J-1, J, J+… à cheval sur J | aucun signal pour les jours d'avant, et la série commence à J | — |
| R5 | Classé dans l'heure | connexion GitHub, machine reliée par `login()`, relevé du jour, un recalcul | profil : rang et division | — |
| R6 | Profil | joueur Ranked | rang sur les joueurs Ranked « depuis le début », division par percentile, tokens pilotés et bruts | joueur Open : « en vérification », sans rang |
| R6 | Casse du pseudo | `/joueur/KEVIN` pour `kevin` | redirection vers `/joueur/kevin` | pseudo inconnu : 404 |
| R7 | Histogramme | trois joueurs Ranked, un Open | `200` sans session, `Cache-Control` public, corps conforme au contrat, `players` = 3 | — |
| R7 | Fenêtre | dernier usage classé à J-29, autre à J-30 | J-29 compté, J-30 non | — |
| R7 | Borne | total pile sur une borne `min` | compté dans la case de cette borne | — |
| R7 | Base vide | aucun joueur Ranked | `players` = 0, toutes les cases à 0 | — |

**Décision (2026-12-17, créateur) :** l'histogramme compte les tokens pilotés Ranked des 30 derniers jours (UTC), comme le filtre « 30 jours » du classement ; `period_days` vaut 30. Les divisions restent calculées « depuis le début ».

</frozen-after-approval>

## Code Map

- `db/migrations/*.sql` -- concaténées et rejouées à chaque démarrage (`web/modules/db.ts:17`) : tout doit être idempotent.
- `web/modules/score.ts` -- `JOINED` (l. 29) ; `DAYS` (l. 36) filtre `d.day >= j.since` dans `per_model` et `per_installation` ; `recompute` (l. 67) insère `scores` ; `raise` (l. 85) : `impossible_volume` lit `scores` (l. 89), `no_rest` lit `DAYS` (l. 115, CTE `long`), `machine_rhythm` lit `DAYS` (l. 125) ; `shared_fingerprints` inchangé.
- `web/modules/ingest.ts` -- `flagFall` (l. 136) insère `falling_totals` quel que soit le jour ; `realDay` (l. 94) accepte les jours depuis 2000 ; `Ajv2020` et import JSON du schéma (l. 2-8), modèle à réutiliser.
- `web/modules/boards.ts` -- `leaderboard` (l. 24, chaîne `where` partagée avec la requête `split`, CTE `flagged`) ; `division` (l. 63) ; `activity` (l. 70) ; `Player` sans tokens bruts.
- `web/app/joueur/[pseudo]/page.tsx` -- compare `p.pseudo === pseudo` (l. 13), `notFound()` hors classement.
- `web/app/page.tsx` -- rang et division (l. 30-39) : référence à suivre, à ne pas changer.
- `web/app/profil/page.tsx` -- page privée : un lien vers `/joueur/<pseudo>` suffit.
- `web/app/api/v1/reports/route.ts` -- modèle de route d'une ligne qui délègue au module ; les routes GET déclarent `export const dynamic = "force-dynamic"`.
- `contracts/releve.v1.schema.json` -- modèle de forme et de style du nouveau schéma.
- `web/tests/api.test.ts` -- `login()` l. 72 (faux GitHub et flux d'appareil) ; `envoi(seq, prev, tokens, day)` l. 87 ; `reset()` l. 168 ; seul `deepEqual` sur un `Player` complet l. 186 ; les deux derniers tests épuisent des quotas, et les nouveaux tests vont avant eux. Les jours passés s'envoient directement : pas besoin de vieillir `players.created_at`.
- `web/instrumentation.ts` -- recalcul chaque minute : il couvre déjà R5, ne pas y toucher.

## Tasks & Acceptance

**Execution:**
- [x] `db/migrations/005_history.sql` -- `ALTER TABLE scores ADD COLUMN IF NOT EXISTS after_signup boolean NOT NULL DEFAULT false` -- un oubli d'écriture cache l'usage au lieu de le classer à tort ; les lignes sont réécrites au recalcul de démarrage.
- [x] `web/modules/score.ts` -- `per_model` et `per_installation` gardent tous les jours (borne future inchangée) et portent `d.day >= j.since AS after_signup`, qui est regroupé jusque dans `days`. `recompute` écrit `after_signup` explicitement. `impossible_volume` filtre `after_signup`, `machine_rhythm` aussi, et `no_rest` filtre dans `long`, avant `row_number()`.
- [x] `web/modules/ingest.ts` -- `flagFall` n'insère `falling_totals` que si le jour est le jour d'inscription UTC du joueur ou après.
- [x] `web/modules/boards.ts` -- `after_signup` entre dans la chaîne `where` de `leaderboard` (donc dans `split`) et dans `activity`. Ajouter `Player.raw` (tokens bruts classés). Nouvelle `profile(db, pseudo)` : recherche sans casse, puis renvoie le pseudo exact, l'état (rang et division, « en vérification » ou « pas encore classé ») et l'historique d'avant (pilotés, bruts, jours), ou `null` sans aucune ligne `scores`. Nouvelles `histogram(db)` et `histogramResponse(db)`, qui renvoie la `Response` avec un cache mémoire de 5 minutes.
- [x] `contracts/histogramme.v1.schema.json` -- contrat (voir Design Notes), `additionalProperties: false` à tous les niveaux.
- [x] `web/app/api/v1/histogram/route.ts` -- `GET` d'une ligne vers `histogramResponse`, `force-dynamic`.
- [x] `web/app/joueur/[pseudo]/page.tsx` -- lit `profile` ; redirige vers le pseudo exact ; ajoute les tokens bruts et le bloc « Avant l'inscription — déclaré, non vérifié, non classé » ; 404 si `profile` renvoie `null`.
- [x] `web/app/profil/page.tsx` -- lien « Mon profil public ».
- [x] `web/tests/api.test.ts` -- un test par ligne de la matrice, placés avant les deux tests de quota. Le corps de l'histogramme est validé par `Ajv2020` contre le schéma. `formula` doit être égale à `FORMULA`. Les pseudos sont distinctifs (`zorglub-…`) et absents du corps. Le `deepEqual` l. 186 gagne `raw`.
- [x] `web/README.md` -- route de l'histogramme, contrat, cache de 5 minutes. `_bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md` -- dans le contract index, chemin `contracts/histogramme.v1.schema.json`, statut écrit.

**Acceptance Criteria:**
- R5: WHEN un recalcul suit le premier relevé accepté d'un joueur, son profil shall montrer un rang et une division.
- R6: le profil public shall afficher rang, division, tokens pilotés et tokens bruts, calculés sur l'usage d'après l'inscription seul.
- R7: le schéma shall décrire le calcul local et la règle du rang estimé, et un test shall vérifier que `formula` y est égale à `FORMULA`.
- C1: le corps de l'histogramme shall ne contenir aucun pseudo, `id`, `github_id` ni date d'un joueur.

## Implementation Notes

- 2026-12-17, implémenté dans le worktree `maxxer-3.2` (branche `story-3.2`), non commité.
- `score.ts` : `after_signup` est porté par `per_model`, `per_installation`, `tokens` (clé de regroupement) et `days` (clé de jointure et de regroupement) ; la borne future `day <= J+1` est inchangée. `recompute` l'écrit explicitement. `impossible_volume`, `machine_rhythm` et `long` (avant `row_number()`) filtrent sur `after_signup` ; `shared_fingerprints` inchangé.
- `ingest.ts` : `flagFall` joint `players` et n'insère `falling_totals` que si `day >= jour d'inscription UTC`.
- `boards.ts` : `FLAGGED` et `within(days)` sont partagés par `leaderboard` (et donc `split`) et `histogram`. Conséquence assumée : le filtre « 30 jours » / « 7 jours » du classement est désormais borné en haut à J, comme `activity` et l'histogramme ; un jour J+1 (tolérance d'horloge) ne compte plus que dans « depuis le début ».
- `profile(db, pseudo)` renvoie `{ pseudo, player, standing, history }`, `standing` ∈ `ranked` (rang, total, division, joueur devant) / `open` / `unranked`. Une seule requête trouve le joueur sans casse et somme l'historique ; `null` s'il n'a aucune ligne `scores`.
- `histogram(db)` : cases en `numeric` via `unnest($2::numeric[])`, `generated_at` lu par `now()` dans la même requête (sa date est bien J). `histogramResponse(db, now = Date.now())` : cache module `{ at, body }` de 5 minutes ; `max-age` = temps restant au cache, donc navigateur + serveur ≤ 5 minutes (INV-8). Le paramètre `now` sert aux tests.
- Page `/joueur/[pseudo]` : redirection (307) vers la casse exacte, quatre chiffres (points, tokens bruts, messages, jours actifs), « Pas encore classé » pour un historique seul, bloc « Avant l'inscription » (« Déclaré, non vérifié, non classé. ») affiché dès qu'il y a au moins un jour d'avant. `.figures` passe en `auto-fit` (4 cases au lieu de 3).
- `/profil` : lien « Mon profil public » et une phrase : visible dès le premier relevé.
- Tests : 9 nouveaux (un par ligne de la matrice, plus le cache INV-8 dans le test R7), avant les deux tests de quota ; le test de la fenêtre vieillit `created_at` de 40 jours, sinon J-29 serait d'avant l'inscription. Mutations vérifiées une à une (retrait de chaque filtre `after_signup`, de la garde de `flagFall`, borne `<` au lieu de `<=`, fenêtre sans borne haute, écriture `true`) : toutes font échouer au moins un test.
- Vérifié : `npm test` 29/29 (PGlite) ; deux passes 29/29 sur PostgreSQL 18 (podman) après une passe des tests de `main` (base 001-004 existante), colonne `after_signup` `NOT NULL DEFAULT false` créée une fois ; `npm run typecheck` ; `npm run build` (dans une copie avec un vrai `node_modules` : Turbopack refuse le lien symbolique du worktree), `/api/v1/histogram` en `ƒ` (dynamique). Manuel avec `next start` sur PostgreSQL : histogramme 200, `cache-control: public, max-age=296`, aucun pseudo ; `/joueur/kevin` → 307 vers `/joueur/Kevin`, rang, tokens bruts et bloc d'avant avec les bons montants ; pseudo inconnu en 404.

## Plan Change Log

## Review Triage Log

- 2026-12-17, relecture du plan par quatre relecteurs (couverture, base, sécurité, impact). Retenus et intégrés :
  - `falling_totals` levé sur l'historique dans `ingest.ts` ;
  - paramètres de formule absents du contrat ;
  - filtre de `no_rest` placé dans `long` ;
  - `after_signup` porté par les CTE et écrit explicitement ;
  - `split` filtré lui aussi ;
  - fenêtre bornée en haut à J, avec la règle de qui est compté ;
  - règle du rang estimé écrite ;
  - 47 cases et phrase sur le plafond corrigée ;
  - `DEFAULT false` et nom `after_signup`, qui ne se confond pas avec Ranked/Open ;
  - `force-dynamic` et cache mémoire, car `Cache-Control` seul ne protège pas le serveur ;
  - `histogramResponse` testable ;
  - `Ajv2020` déjà présent, et `additionalProperties: false` ;
  - pseudo sans casse avec redirection ;
  - historique en agrégats, « non vérifié », sans seuil privé ;
  - 404 pour un inscrit sans usage, contre l'énumération des comptes ;
  - R5 par `login()` ;
  - ordre des tests, pseudos distinctifs, numéros de ligne.

  Écartés :
  - borne publique sur les dates d'historique : l'ingestion borne déjà à 2000, et la mention « non vérifié » suffit ;
  - perte de place de `scores` réécrite chaque minute : défaut antérieur, `machine_days` est déjà lue en entier.

- 2026-12-17, relecture du code (lentille quick). Bilan : 0 high, 1 medium, 5 low, 0 false, 0 maybe-false, 1 rejeté.
  - `medium` → patch : les `falling_totals` déjà levés sur des jours d'avant l'inscription par l'ancien `flagFall` restaient ouverts et pouvaient mettre un joueur en Open. Purge idempotente ajoutée dans `005_history.sql` ; vérifié sur PostgreSQL 18 : le signal de J-3 est effacé, celui de J est gardé.
  - `low` → patch :
    - section du README insérée au milieu des instructions de déploiement (vérifié l. 51-70) ;
    - README muet sur l'exception `shared_fingerprints` ;
    - `histo`, `clock` et `validHistogram` déclarés après le premier test qui les utilise ;
    - indication de `/profil` inexacte (il faut attendre le recalcul, et une machine active) ;
    - plafond de 10¹⁵ absent de la description du calcul local dans le contrat.
  - `low` rejeté : pas de test automatique de la redirection de casse. Les tests du projet ne portent que sur les modules ; `profile` renvoie le pseudo exact (testé), et la redirection a été vérifiée à la main avec `next start`.

## Design Notes

- **Une colonne plutôt qu'une table.** Un jour est soit avant soit après l'inscription : la clé (joueur, jour, outil) ne change pas. Les lecteurs de `scores` sont `leaderboard`, `activity`, `raise` et la nouvelle `histogram` : tous filtrent sur `after_signup`.
- **Contrat de l'histogramme** (exemple tronqué : 47 cases en tout, `0`, puis 1-2-5 de 10⁰ à 10¹⁴, puis 10¹⁵) :
  ```json
  { "schema_version": 1, "generated_at": "2026-12-17T10:00:00Z", "period_days": 30,
    "formula": { "version": 1, "quota": 200000, "divisor": 10 },
    "players": 3, "bins": [ { "min": 0, "count": 1 }, { "min": 1, "count": 0 }, { "min": 2, "count": 2 } ] }
  ```
  La `description` du schéma doit expliquer quatre choses :
  - **Fenêtre :** les jours UTC de J-29 à J inclus, où J est la date de `generated_at`.
  - **Joueurs comptés :** sont comptés les joueurs Ranked qui ont au moins une ligne classée dans la fenêtre ; un total nul va dans la case 0.
  - **Calcul local :** pour chaque (jour, outil), on prend tokens = input + output + cache_write, sans cache_read ni reasoning, puis piloté = min(tokens, messages × quota) + ⌊max(tokens − messages × quota, 0) / divisor⌋. On somme ensuite sur la fenêtre.
  - **Rang estimé :** 1 + la somme des `count` des cases au-dessus de celle du visiteur. La borne `min` est incluse.
- **Calcul de l'histogramme :** sommes et case en SQL (`numeric`), et seuls les comptes passent par `Number()`, pour éviter tout dépassement de 2^53. Le prédicat de la fenêtre et le CTE `flagged` sont partagés avec `leaderboard`, pas recopiés. Le cache est une variable du module, `{ at, body }` : il est recalculé s'il date de plus de 5 minutes. On ne crée ni table ni vue.
- **Rang et division du profil :** on réutilise `leaderboard(db)` et `division` comme la page d'accueil (Ranked = non Open). On ne duplique pas le classement en SQL.

## Verification

**Commands:**
- `cd web && npm test` -- expected: tous les tests passent (PGlite).
- `cd web && TEST_DATABASE_URL=postgres://… npm test` (deux fois de suite) -- expected: tous passent sur PostgreSQL 18, migration 005 rejouée sans erreur.
- `cd web && npm run typecheck && npm run build` -- expected: sans erreur, et la route de l'histogramme n'est pas prérendue.

**Manual checks:**
- Avec `next start` : `/joueur/<pseudo>` montre les tokens bruts et le bloc d'avant l'inscription, et `curl /api/v1/histogram` ne renvoie aucun pseudo.
