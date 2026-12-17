# maxxer — serveur

Reçoit les envois de `maxxer sync`. Calcule le score en tokens pilotés et range en Ranked ou Open. Les joueurs se
connectent avec GitHub, valident eux-mêmes leurs machines, les révoquent et peuvent supprimer leur compte sur `/profil`.

## En local

```sh
cd web
npm install
npm test
npm run dev        # base embarquée (PGlite) dans web/.data/
```

## Hébergement

Il faut Node 22, PostgreSQL et du HTTPS (le CLI refuse `http` hors de la machine locale).
Déployer le dépôt entier : le serveur lit `db/` et `contracts/`.

| Variable | Rôle |
|---|---|
| `DATABASE_URL` | Base PostgreSQL |
| `MAXXER_PUBLIC_URL` | Adresse publique, par exemple `https://maxxer.exemple.fr` |
| `MAXXER_GITHUB_CLIENT_ID` | Identifiant de l'application OAuth GitHub |
| `MAXXER_GITHUB_CLIENT_SECRET` | Secret de cette application. Privé : jamais dans le dépôt |
| `MAXXER_ADMIN_SECRET` | Au moins 16 caractères ; réservé à la page `/admin` des signaux |
| `MAXXER_SIGNALS` | Seuils anti-triche en JSON ; sans elle, aucun contrôle. Privée : jamais dans le dépôt |

Clés de `MAXXER_SIGNALS` : `maxDailyTokens`, `sharedShare`, `sharedMinimum`, `restHours`, `restDays`,
`quickShare`, `quickMinimum`. En local, la mettre dans `web/.env.local`.

## Connexion GitHub

Créer une application OAuth sur GitHub (Settings → Developer settings → OAuth Apps), avec pour adresse de retour
`<MAXXER_PUBLIC_URL>/api/v1/auth/github/callback` (en local : `http://localhost:3000/api/v1/auth/github/callback`).
Mettre son identifiant et son secret dans `MAXXER_GITHUB_CLIENT_ID` et `MAXXER_GITHUB_CLIENT_SECRET` (en local,
dans `web/.env.local`). Le site ne demande que le profil public et ne garde pas le jeton GitHub. Le cookie de
session est `HttpOnly`, `SameSite=Lax`, et `Secure` quand `MAXXER_PUBLIC_URL` est en `https`.

Le joueur connecté valide sur `/device` le code de `maxxer login`. Sur `/profil`, il voit ses machines, les
révoque, se déconnecte ou supprime son compte avec tout son usage.

La migration `004_players.sql` efface une seule fois les machines, scores et signaux de l'époque des pseudos libres
(données d'essai) : chaque joueur se reconnecte avec GitHub et relance `maxxer login`.

Avant d'ouvrir le serveur : un secret administrateur long et aléatoire, et une limite de débit par adresse
IP sur `/api/v1/device/code` et `/api/v1/auth/github` dans le proxy.

La page `/admin` liste les signaux et permet de les lever.

```sh
cd web
npm ci
npm run build
npm start
```

Côté joueur : `MAXXER_API_URL=https://… maxxer login`, connexion GitHub et validation du code sur le site, puis
`maxxer sync`.

## Profils et histogramme public

Seul l'usage daté du jour d'inscription (UTC) ou après est classé et lève des signaux, sauf `shared_fingerprints` :
une empreinte ne porte pas de jour. L'usage d'avant est gardé
dans `scores` avec `after_signup = false` : la page `/joueur/<pseudo>` le montre en agrégats, « déclaré, non
vérifié, non classé ». Un pseudo est cherché sans casse et redirige vers sa casse exacte ; un joueur sans aucun
usage reçu est en 404.

`GET /api/v1/histogram`, sans compte, sert la distribution anonyme des tokens pilotés des joueurs Ranked sur les
30 derniers jours UTC. Son contrat, avec le calcul local et la règle du rang estimé de `maxxer rank`, est
`contracts/histogramme.v1.schema.json`. La réponse est recalculée au plus toutes les 5 minutes (cache en mémoire)
et son `Cache-Control: public, max-age` ne dépasse pas le temps qui reste à ce cache : un compte supprimé en sort en
5 minutes au plus.
