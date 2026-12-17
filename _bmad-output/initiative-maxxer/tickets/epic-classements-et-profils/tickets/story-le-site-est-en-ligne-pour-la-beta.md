---
id: 4
type: story
title: "Le site est en ligne pour la bêta"
parent: epic-classements-et-profils
covers: []
okrs: [OKR-1]
invariants: [C1, C2]
context:
  - _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md
  - web/README.md
after: [2]
refined: false
hitl: true
risk: high
---

# Le site est en ligne pour la bêta

## Description

Le site et sa base tournent en production dans l'Union européenne, en https, à l'adresse définitive, avec l'application OAuth GitHub de production. Un invité qui compile le CLI peut se connecter, envoyer ses relevés et se voir classé. Le créateur et son ami hébergeur (Noé Mertz) font la mise en place sur l'infrastructure du serveur ; la story livre ce qui la rend reproductible et vérifiable.

## Requirements

- **REQ-01 — Adresse publique :** WHEN un visiteur ouvre l'adresse définitive, le site shall répondre en https avec un certificat valide.
- **REQ-02 — http refusé :** IF un visiteur ouvre l'adresse en http, THEN le serveur shall le rediriger vers https.
- **REQ-03 — Connexion de production :** WHEN un joueur se connecte, le site shall utiliser l'application OAuth GitHub de production, dont l'adresse de retour est l'adresse définitive.
- **REQ-04 — Base en UE :** le serveur shall stocker la base PostgreSQL dans un datacenter de l'Union européenne.
- **REQ-05 — Migrations :** WHEN le serveur démarre ou redémarre, le site shall appliquer les migrations sans perdre de données.
- **REQ-06 — Seuils privés :** les seuils `MAXXER_SIGNALS` de production shall différer des valeurs présentes dans le dépôt public.
- **REQ-07 — Secrets hors dépôt :** les secrets de production (OAuth, administrateur, seuils, base) shall n'apparaître ni dans le dépôt ni dans les journaux.
- **REQ-08 — Limite de débit :** WHEN une même adresse IP dépasse la limite sur `/api/v1/device/code` ou `/api/v1/auth/github`, le proxy shall répondre `429`.
- **REQ-09 — Sauvegarde :** le serveur shall sauvegarder la base au moins une fois par jour, dans l'Union européenne.
- **REQ-10 — Restauration :** WHEN le créateur restaure la dernière sauvegarde sur une base vide, le site shall redémarrer avec les joueurs et leurs scores.
- **REQ-11 (OKR-1) — Classé en production :** WHEN un invité relie sa machine et synchronise, le site public shall le classer avec une division dans l'heure.
- **REQ-12 — Recalcul unique :** le serveur shall faire tourner une seule instance du recalcul des scores.

## Invariants & Boundaries

- Binding invariants : `C1` (INV-1 à INV-8 de l'initiative, dont INV-8 — droit à l'oubli, et le hors-UE à justifier), `C2` (INV-4 — vérité côté serveur).
- Must not change : le contrat du CLI (`reports`, `device/*`), le calcul des scores, le contrat de l'histogramme.
- Hors story : binaires signés (story 1.5), script d'installation, page de statut, supervision avancée.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| REQ-01, REQ-02 | `curl -I` en https puis en http | `200` avec certificat valide ; `301` ou `308` vers https | CLI |
| REQ-03, REQ-11 | invité sur une autre machine : connexion GitHub, `maxxer login`, `maxxer sync` | profil public avec rang et division en moins d'une heure | essai réel (hitl) |
| REQ-04, REQ-09 | fiche de l'hébergeur et emplacement des sauvegardes | pays de l'UE pour la base et la sauvegarde | relecture (hitl) |
| REQ-05 | redémarrage du service | données intactes, aucune erreur de migration | essai réel |
| REQ-06 | comparaison sans affichage des valeurs | aucun seuil égal aux valeurs du dépôt | script local |
| REQ-07 | `git log -p`, journaux du service | aucun secret | `grep` |
| REQ-08 | rafale de requêtes depuis une IP | `429` au-delà de la limite | CLI |
| REQ-10 | restauration sur une base vide de test | joueurs et scores présents | essai réel (hitl) |
| REQ-12 | deux démarrages ou deux réplicas | un seul recalcul actif | relecture de la configuration |

Verify: depuis une autre machine qu'on ne contrôle pas, un invité se connecte sur l'adresse publique, synchronise avec le CLI compilé, et se voit classé dans l'heure ; `GET /api/v1/histogram` répond sans pseudo.

## References

- parent — _bmad-output/initiative-maxxer/tickets/epic-classements-et-profils/epic-classements-et-profils.md, section Done when
- architecture — _bmad-output/initiative-maxxer/arch-spine-maxxer/arch-spine-maxxer.md (AD-8, AD-9)
- doc — web/README.md, sections Connexion GitHub et Profils et histogramme public

## Notes

- Decision: 2026-12-17 — l'hébergement est fait par Noé Mertz, ami du créateur, sur la même infrastructure que son service Novalis Digital ; tranché par le créateur. Selon les pages publiques de Novalis (lues le 2026-12-17) : application et base sur Microsoft Azure en Suède (Microsoft Ireland), sauvegardes chez Hetzner en Allemagne, site vitrine chez OVHcloud en France, Cloudflare devant le trafic.
- Decision: 2026-12-17 — un nom de domaine propre est acheté (environ 10 à 15 €/an) ; tranché par le créateur.
- Decision: 2026-12-17 — adresse définitive `https://usemaxxer.com` (libre au whois le 2026-12-17). Le `.com` a été préféré à `maxxer.eu` pour le public américain ; `maxxer.com`, `.io`, `.co` et `.ai` sont déjà pris, et `maxxxer` a été écarté (« xxx » filtré, nom différent du CLI). Tranché par le créateur ; acheté le 2026-12-17 chez Cloudflare Registrar sur le conseil de Noé, donc DNS obligatoirement chez Cloudflare.
- Decision: 2026-12-17 — la mise en ligne n'a lieu qu'une fois le produit fini : 1.5, refonte visuelle et epic 4 d'abord ; pas de bêta fermée intermédiaire. Tranché par le créateur (Noé trouvait lui aussi qu'il était tôt pour héberger).
- Open question: avec Noé — Azure en Suède comme Novalis, ou autre machine ? PostgreSQL géré ou sur la machine ? Qui a la main sur le serveur, les secrets et les sauvegardes ? (créateur, avant le démarrage)
- Open question: Cloudflare devant le site, comme pour Novalis ? Cloudflare (États-Unis) déchiffre le trafic, donc aussi les jetons machine et les relevés agrégés : c'est un transfert hors UE à justifier au regard d'AD-9 et du RGPD. Le DNS est forcément chez Cloudflare (domaine acheté chez Cloudflare Registrar) ; la question porte sur le proxy : enregistrement en « DNS only » (trafic non déchiffré par Cloudflare) ou proxifié et documenté ? (créateur, avec Noé, avant le démarrage)
- Assumption: AD-9 doit être amendée de « OVHcloud en France » vers « hébergeur dans l'UE » ; l'amendement est à faire par l'architecte (Winston) dans l'arch-spine, pas dans ce ticket.
- Assumption: les invités de la bêta compilent le CLI depuis les sources et règlent `MAXXER_API_URL` sur l'adresse définitive ; la story 1.5 viendra ensuite.
- Check beyond the criteria (high risk) : avant d'ouvrir la bêta, une seconde personne relit la configuration du proxy et la liste des secrets.
