---
id: 5
type: story
title: "Installer un maxxer signé et le garder à jour"
parent: epic-capteur-cli
covers: [R9]
after: [3]
refined: true
hitl: true
risk: medium
---

# Installer un maxxer signé et le garder à jour

## Description

La CI construit et signe les binaires des trois systèmes et les publie sur GitHub Releases ; self-update refuse toute signature invalide. Le créateur crée la clé minisign et le dépôt public.

## Requirements

1. **Release signée** (R9)
   **Given** un tag de version poussé sur le dépôt public
   **When** la CI de release tourne
   **Then** GitHub Releases publie les binaires Windows, macOS et Linux, chacun avec sa signature minisign et sa somme SHA-256

2. **Build reproductible** (R9)
   **Given** le même tag
   **When** la CI le reconstruit avec `cargo build --locked` et la toolchain épinglée
   **Then** elle produit les mêmes sommes

3. **Mise à jour valide** (R9)
   **Given** une version plus récente publiée et signée
   **When** l'utilisateur lance `maxxer self-update`
   **Then** le binaire est remplacé et `maxxer --version` affiche la nouvelle version

4. **Signature refusée** (R9)
   **Given** un binaire dont la signature est altérée ou absente
   **When** `self-update` le télécharge
   **Then** il refuse de l'installer, garde l'ancien binaire et explique pourquoi

## Boundaries

- Hors story : la signature système Authenticode et la notarisation macOS (question ouverte de l'epic).

## References

- parent — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/epic-capteur-cli.md
- architecture — _bmad-output/initiative-maxxer/tickets/epic-capteur-cli/arch-epic-capteur-cli/arch-epic-capteur-cli.md (AD-11, AD-22)

## Notes

- Pour le créateur : créer la paire de clés minisign (la clé privée reste hors du dépôt, dans les secrets de la CI) et rendre le dépôt public.
- À rappeler au créateur au démarrage : la signature système (Authenticode, notarisation macOS) reste à trancher avant la bêta (question ouverte de l'epic). Elle ne bloque pas cette story.
- La clé publique est compilée dans le binaire (AD-22).
