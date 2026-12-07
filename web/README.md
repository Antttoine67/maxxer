# maxxer — serveur

Reçoit les envois de `maxxer sync`. Pas encore de classement ni de connexion GitHub.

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

```sh
cd web
npm ci
npm run build
npm start
```

Côté joueur : `MAXXER_API_URL=https://… maxxer login`, puis `maxxer sync`.
