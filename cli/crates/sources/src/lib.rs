//! Lecture seule des fichiers locaux des outils de code et agrégation pure en
//! relevés v1. Aucun réseau, aucune écriture (AD-19). Aucun contenu de
//! conversation ne sort de ce crate : seuls des compteurs, des identifiants de
//! modèle validés et des empreintes hachées en sortent (INV-1).

pub mod antigravity;
pub mod claude_code;
pub mod codex;
mod commun;
pub mod cursor;
