# maxxer — serveur

Reçoit les envois de `maxxer sync`. Calcule le score en tokens pilotés et range en Ranked ou Open. Pas encore de connexion GitHub.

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
| `MAXXER_ADMIN_SECRET` | Au moins 16 caractères ; sert à valider les machines sur `/device` |
| `MAXXER_SIGNALS` | Seuils anti-triche en JSON ; sans elle, aucun contrôle. Privée : jamais dans le dépôt |

Clés de `MAXXER_SIGNALS` : `maxDailyTokens`, `sharedShare`, `sharedMinimum`, `restHours`, `restDays`,
`quickShare`, `quickMinimum`. En local, la mettre dans `web/.env.local`.

Avant d'ouvrir le serveur : un secret administrateur long et aléatoire, et une limite de débit par adresse
IP sur `/api/v1/device/code` dans le proxy.

La page `/admin` liste les signaux et permet de les lever.

```sh
cd web
npm ci
npm run build
npm start
```

Côté joueur : `MAXXER_API_URL=https://… maxxer login`, puis `maxxer sync`.
