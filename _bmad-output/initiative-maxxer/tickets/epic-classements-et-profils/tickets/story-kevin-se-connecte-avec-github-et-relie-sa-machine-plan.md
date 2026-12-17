---
title: 'Kevin se connecte avec GitHub et relie sa machine'
type: feature
ticket: '1'
created: '2026-12-17'
status: built
baseline_revision: 'c96dd2b732f28cb71be6f25e9c0254db9e8147e2'
route: full
route_source: auto
risk: high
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

**Traces:** R1, R2, R3, R9 ; C1, C2 ; OKR-1, OKR-2

**Problem:** Le site n'a pas de comptes : une machine est reliée par l'administrateur avec un pseudo libre, et personne ne peut révoquer ses machines ni supprimer ses données (INV-8).

**Approach:** Une table `players` identifiée par l'identifiant numérique GitHub, une session par cookie après OAuth GitHub (profil public seul, jeton jeté), la validation de `maxxer login` par le joueur connecté, et un profil privé `/profil` qui liste et révoque ses machines et supprime le compte en cascade. Scores et signaux passent du pseudo à l'identifiant du joueur.

## Boundaries & Constraints

**Always:** C1 (INV-1 à INV-8, dont INV-8 : la suppression efface tout l'usage du joueur), C2 (INV-4 : tout se décide côté serveur). Aucun jeton GitHub stocké ni journalisé ; portée OAuth vide (profil public). Secret OAuth, `code`/`state` OAuth et cookie de session jamais dans les journaux ni les réponses. Cookie de session `HttpOnly`, `SameSite=Lax`, `Secure` quand `MAXXER_PUBLIC_URL` est en `https`. Identifiant et secret OAuth lus dans l'environnement seulement. La source n'est posée qu'à la création du joueur.

**Never:** changer le contrat `device/code` et `device/token` vu par le CLI (codes d'erreur compris), ni `reports` ; changer le calcul des tokens pilotés, des signaux ou de Ranked/Open au-delà de la lecture du joueur et de sa date d'inscription ; retirer le secret de `/admin` ; classement Ranked post-inscription, recalcul horaire, histogramme (story 3.2) ; pays et amis (story 3.3) ; autre fournisseur que GitHub ; tables défis et cartes (epic 4, qui devra les rattacher à `players` en cascade).

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| R1 | Premier passage | faux GitHub : id 42, login `kevin`, inconnu | joueur créé inscrit aujourd'hui, source `direct`, cookie de session posé avec `HttpOnly` et `SameSite=Lax` | — |
| R1 | Nouveau nom | id 42, login `kevin2` | même joueur, pseudo `kevin2`, un seul joueur, source inchangée | — |
| R1 | Login repris | id 7 se connecte avec `bob`, encore détenu par id 42 qui a changé de nom sur GitHub | id 7 prend `bob` ; id 42 devient `github-42` | — |
| R1 | Refus GitHub | `error=access_denied`, échange en erreur, `state` faux ou absent | page d'échec | aucun joueur, aucune session |
| R1 | Déconnexion | POST déconnexion avec session | session effacée en base, cookie vidé | — |
| R2 | Validation | joueur connecté, code d'un `device/code` | `device/token` délivre un jeton ; machine au joueur | — |
| R2 | Sans connexion | visiteur sur `/device` ou POST d'approbation | redirection vers la connexion, retour `/device` | rien rattaché |
| R2 | Code invalide | code inconnu, expiré ou déjà validé | refus | aucune machine |
| R2 | Essais répétés | dix codes faux d'un même joueur en une minute | refus des essais suivants pendant une minute | — |
| R3 | Révocation | joueur révoque sa machine, puis envoi avec ce jeton | `401 token_revoked` | — |
| R3 | Machine d'autrui | joueur A révoque une machine de B | refus | machine intacte |
| R3 | Suppression | joueur avec relevés, scores, signaux, sessions, confirmation cochée | zéro ligne liée au joueur dans `players`, `sessions`, `device_requests`, `machines`, `reports`, `machine_days`, `machine_day_models`, `fingerprints`, `scores`, `signals` ; cookie vidé | sans confirmation : refus, rien effacé |
| R3 | POST d'un autre site | approbation, révocation, suppression ou déconnexion avec `Origin` absent ou étranger | refus `403` | rien modifié |
| R9 | Source | connexion lancée avec `source=challenge` | joueur créé avec la source `challenge` ; valeur absente ou inconnue → `direct` ; reconnexion avec `source=card` ne change rien | — |

**Décision (2026-12-17, créateur) :** la source prend les valeurs de la convention de l'arch-spine, `direct` (par défaut), `card`, `challenge`, `readme` ; les mots de la story (`directe`, `carte`, `defi`) ne sont que des libellés.

</frozen-after-approval>

## Code Map

- `db/migrations/*.sql` -- concaténées et rejouées à chaque démarrage (`web/modules/db.ts:17`). `002_pseudo.sql` ne fait qu'ajouter `pseudo` à `device_requests` et `machines` ; 001 et 003 ne changent pas.
- `web/modules/players.ts` -- `deviceCode` inchangé ; `deviceToken` (l. 46) insère `machines` avec `pseudo` ; `approve` (l. 80) exige le secret ; `isAdmin` et son quota `failures` restent pour `admin.ts`.
- `web/modules/score.ts` -- CTE `JOINED` (l. 29, joueur = `machines.pseudo`, inscription = première machine), `shared_fingerprints` sur `m.pseudo`, `openSignals`/`clearSignals` par pseudo.
- `web/modules/ingest.ts` -- `flagFall` écrit `signals` via `machines.pseudo` ; le refus `token_revoked` sur `NOT revoked` existe déjà.
- `web/modules/boards.ts` -- `leaderboard` et `activity` regroupent `scores.player` ; le champ de sortie `pseudo` doit rester (pages et tests en dépendent).
- `web/modules/admin.ts`, `web/app/admin/page.tsx` -- secret gardé ; levée par pseudo saisi, résolu via `players`.
- `web/app/device/page.tsx`, `web/app/api/v1/device/approve/route.ts` -- formulaire actuel (code, pseudo, secret).
- `web/app/joueur/[pseudo]/page.tsx` -- cherche le joueur par `pseudo` dans `leaderboard` ; fonctionne tel quel si `pseudo` reste en sortie.
- `web/app/layout.tsx` -- en-tête ; `web/app/globals.css` -- classes `form`, `lead`, `button`, `hint`.
- `web/tests/api.test.ts` -- `TRUNCATE` l. 14 et 113 ; helper `login()` l. 21 via `approve` ; SQL brut sur `scores.player` l. 141 ; vieillissement `UPDATE machines SET created_at` l. 246 ; dernier test (l. 283) épuise le quota via `approve`.
- `cli/crates/maxxer/src/login.rs` -- affiche `verification_uri` tel quel et ne lit que les codes d'erreur : rien à changer côté CLI.
- `web/README.md`, `README.md`, `web/app/page.tsx` (étape « Connecte ») -- textes sur le secret et le pseudo.

## Tasks & Acceptance

**Execution:**
- [x] `db/migrations/002_pseudo.sql` -- remplacer les deux `ADD COLUMN` par un commentaire : sinon chaque démarrage recrée puis supprime `pseudo`, et PostgreSQL finit par refuser (1 600 colonnes cumulées, supprimées comprises).
- [x] `db/migrations/004_players.sql` -- `players` (`id bigserial`, `github_id bigint UNIQUE`, `pseudo text UNIQUE`, `source text CHECK IN (…) DEFAULT 'direct'`, `created_at`) ; `sessions` (`token_hash` PK, `player_id REFERENCES players ON DELETE CASCADE`, `expires_at`) ; conversion à garde unique (voir Design Notes) ; `device_requests.player_id` nullable avec cascade, sans purge.
- [x] `web/modules/auth.ts` (nouveau) -- départ OAuth, rappel, session lue depuis l'en-tête `Cookie`, déconnexion, contrôle d'`Origin`, chemin de retour sûr ; GitHub injecté pour les tests ; aucun `console.*` d'URL, de jeton ou de réponse GitHub.
- [x] `web/modules/players.ts` -- `approve(db, request)` par session (sans session : `303` vers la connexion avec retour `/device`), code seul, `AND NOT approved`, quota de dix échecs par joueur et par minute ; `deviceToken` reporte `player_id` ; nouvelles `machinesOf`, `revoke` (`UPDATE … SET revoked = true WHERE id AND player_id`), `deleteAccount` (exige `confirm=yes`).
- [x] `web/modules/score.ts`, `ingest.ts`, `boards.ts`, `admin.ts` -- joueur = `player_id`, inscription = `players.created_at`, pseudo joint depuis `players` pour l'affichage et la levée.
- [x] `web/app/api/v1/auth/github/route.ts` (GET), `.../github/callback/route.ts` (GET), `web/app/api/v1/auth/logout/route.ts`, `web/app/api/v1/machines/revoke/route.ts`, `web/app/api/v1/account/delete/route.ts`, `web/app/api/v1/device/approve/route.ts` -- routes minces ; les POST répondent par `303` vers la page d'origine avec un message.
- [x] `web/app/device/page.tsx`, `web/app/profil/page.tsx` (nouveau), `web/app/layout.tsx`, `web/app/page.tsx` -- pages qui lisent la session avec `await cookies()` en lecture seule et `redirect()` hors de tout try/catch ; `/device` : code seul et avertissement « ne valide qu'un code que tu viens de lancer toi-même » ; `/profil` : machines (date, active ou révoquée), révoquer, déconnexion, suppression avec case à cocher ; lien « Mon compte » ; étape « Connecte » réécrite.
- [x] `web/tests/api.test.ts` -- `TRUNCATE` étendu à `players, sessions` ; helper de connexion par faux GitHub ; vieillissement par `UPDATE players SET created_at` ; SQL brut joint sur `players` ; tests de toute la matrice ; test d'épuisement du quota sur `reviewSignals`, toujours en dernier.
- [x] `web/README.md`, `README.md` -- variables `MAXXER_GITHUB_CLIENT_ID` et `MAXXER_GITHUB_CLIENT_SECRET`, adresse de retour, secret administrateur réservé à `/admin`, connexion GitHub et suppression de compte désormais présentes.

**Acceptance Criteria:**
- R2: WHILE la story est livrée, le site shall valider une machine sans aucun champ de secret administrateur.
- R3: WHILE un joueur est connecté, `/profil` shall lister ses seules machines avec date d'enregistrement et état (active ou révoquée).
- R3: WHEN un compte est supprimé, le joueur shall être absent du classement après le recalcul suivant.
- C1: le secret OAuth, les jetons GitHub, `code`/`state` et le cookie de session shall n'apparaître dans aucun `console.*` ni aucun corps de réponse (vérifié par relecture et `grep`).
- OKR-2: WHEN un joueur est créé, sa ligne `players` shall porter une source parmi `direct`, `card`, `challenge`, `readme`.

## Implementation Notes

- 2026-12-17 : page `/connexion` ajoutée comme page d'échec (et bouton de connexion) ; le rappel y renvoie (`/connexion?echec=1`) en cas de refus, d'échange en erreur ou de `state` faux.
- `Github.exchange(code, redirectUri)` reçoit aussi l'adresse de retour, que GitHub exige identique à celle du départ.
- Messages des POST par `?etat=` (`valide`, `refuse`, `attente`, `revoquee`, `introuvable`, `confirmer`), traduits par les pages : aucun texte libre en paramètre.
- Index `machines_player` ajouté pour la cascade et `/profil`.
- Vérifié : `npm test` (20 tests, PGlite), deux passes sur PostgreSQL 18 partant d'une base 001-003 avec données (aucune colonne supprimée en plus au second démarrage), `typecheck`, `build`, essai manuel des pages avec `next start` sur PostgreSQL.

## Plan Change Log

## Review Triage Log

- 2026-12-17, relecture du plan par quatre relecteurs (couverture, base, sécurité, impact). Retenus et intégrés : `002` qui recrée `pseudo` à chaque démarrage (limite de 1 600 colonnes), purge rejouée à chaque démarrage qui effaçait les demandes d'appareil en attente, cascade explicite sur `sessions`, source posée à la création seulement, `state` précisé, fixation de session, `Secure` et adresse de retour tirés de `MAXXER_PUBLIC_URL`, retour qui refuse `\`, `Origin` exigé, `User-Agent` GitHub, quota sur les essais de code, tests à adapter (`TRUNCATE`, vieillissement, quota), pages Next (`await cookies()`, `redirect`), lignes de matrice (login repris, POST étranger, essais répétés). Écartés : identifiants UUIDv7 (le schéma existant est en `bigserial`, écart déjà en place, à traiter globalement s'il le faut) ; verrou consultatif contre deux démarrages simultanés (défaut antérieur, un seul processus en bêta) ; journaux du proxy (hors du code).
- 2026-12-17, relecture du code (lentille quick). `medium` → patch : `web/modules/auth.ts` (reprise du login) et `004_players.sql` comparent le pseudo en tenant compte de la casse, alors que GitHub l'ignore ; `Bob` (id 42) et `bob` (id 7) coexistaient (vérifié : `WHERE pseudo = $1` et `UNIQUE` simple). `low` → patch : le compteur `codeFailures` survit à `reset()` qui réutilise l'id 1 ; le test des dix codes faux ne passait que parce que le test de suppression vidait l'entrée « 1 » (vérifié en suivant l'ordre des tests).

## Design Notes

- **Migration à garde unique.** Toute la conversion destructive tourne une seule fois, dans un bloc conditionné par l'ancienne colonne ; ensuite rien n'est rejoué :
  ```sql
  DO $$ BEGIN
    IF EXISTS (SELECT 1 FROM information_schema.columns
               WHERE table_name = 'scores' AND column_name = 'player') THEN
      DELETE FROM machines; DELETE FROM device_requests; DELETE FROM scores; DELETE FROM signals;
      ALTER TABLE scores DROP COLUMN player, ADD COLUMN player_id bigint NOT NULL REFERENCES players ON DELETE CASCADE;
      -- idem signals, machines (player_id NOT NULL), device_requests (player_id nullable)
    END IF;
  END $$;
  ```
  Hors garde : `CREATE TABLE IF NOT EXISTS players/sessions` avant le bloc, `DROP COLUMN IF EXISTS pseudo` sur `machines` et `device_requests`, puis `CREATE UNIQUE INDEX IF NOT EXISTS scores_player_day_tool` et `signals_player_type_day` (noms explicites) pour les `ON CONFLICT`. Sur base neuve, 003 crée `player`, la garde convertit une fois. Les données effacées sont des données d'essai (décision du 2026-12-17).
- **Identifiants** : `bigserial` comme `machines`, pas UUIDv7 ; écart à la convention déjà présent dans le schéma.
- **GitHub injectable** : `callback(db, request, github = realGithub)` avec `github = { exchange(code) → token, user(token) → { id, login } }`, `User-Agent: maxxer`. Le jeton reste une variable locale.
- **Départ OAuth** : `state` de 32 octets aléatoires, avec `source` et chemin de retour, dans un cookie `maxxer_oauth` `HttpOnly`, `SameSite=Lax`, 10 minutes ; au rappel, comparaison à temps constant puis effacement du cookie, qu'il y ait succès ou échec. `redirect_uri` et `Secure` dérivés de `MAXXER_PUBLIC_URL`, à défaut de l'origine de la requête (local).
- **Rappel** : `INSERT … ON CONFLICT (github_id) DO UPDATE SET pseudo = excluded.pseudo` (jamais `source`). Si un autre joueur détient encore le login, il passe à `github-<son github_id>` dans la même transaction. La session présentée, s'il y en a une, est effacée avant d'en créer une nouvelle ; les sessions expirées sont purgées au passage.
- **Session** : jeton de 32 octets en cookie `maxxer_session`, SHA-256 seul en base, 30 jours.
- **POST** : refus `403` si l'en-tête `Origin` est absent ou différent de l'origine du site (`MAXXER_PUBLIC_URL`, à défaut celle de la requête). Les tests passent un `Origin`.
- **Retour après connexion** : `new URL(chemin, origine)` doit garder l'origine du site, et le chemin ne contient ni `\` ni caractère de contrôle ; sinon `/`.
- **Suppression** : `DELETE FROM players WHERE id = $1` ; la cascade fait le reste, puis le cookie est vidé.

## Verification

**Commands:**
- `cd web && npm test` -- expected: tous les tests passent (PGlite).
- `cd web && TEST_DATABASE_URL=postgres://… npm test` (deux fois de suite) -- expected: tous passent sur PostgreSQL 18, sur une base déjà migrée par 001-003 avec des données, puis au second démarrage sans rejouer la conversion.
- `cd web && npm run typecheck && npm run build` -- expected: sans erreur.
- `grep -rn "console\." web/modules web/app` -- expected: aucun affichage de jeton, `code`, `state`, cookie ou réponse GitHub.

**Manual checks:**
- Créateur (hitl) : application OAuth GitHub avec retour `http://localhost:3000/api/v1/auth/github/callback`, `MAXXER_GITHUB_CLIENT_ID` et `MAXXER_GITHUB_CLIENT_SECRET` dans `web/.env.local` ; connexion, `maxxer login`, validation du code, machine visible sur `/profil`, révocation, `maxxer sync` refusé.
- Attributs du cookie de session vus dans les outils du navigateur.
