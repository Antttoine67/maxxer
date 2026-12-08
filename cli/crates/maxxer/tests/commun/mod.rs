//! Aides des tests de `sync` et `login` : jamais de vrais transcripts, jamais le
//! trousseau de la machine (`MAXXER_TOKEN_STORE=file`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

/// Dossier temporaire unique, vidé à la destruction.
pub struct Temp(pub PathBuf);

impl Temp {
    pub fn nouveau(nom: &str) -> Temp {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!(
            "maxxer-test-{}-{}-{nom}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("création du dossier temporaire");
        Temp(d)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn nominal() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../sources/tests/fixtures/claude_code/nominal")
}

pub fn maxxer(claude: &Path, donnees: &Path, url: Option<&str>, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_maxxer"));
    c.args(args)
        .env("CLAUDE_CONFIG_DIR", claude)
        .env("MAXXER_CURSOR_DIR", claude.join("sans-cursor"))
        .env("CODEX_HOME", claude.join("sans-codex"))
        .env("GEMINI_CLI_HOME", claude.join("sans-gemini"))
        .env("MAXXER_DATA_DIR", donnees)
        .env("MAXXER_TOKEN_STORE", "file")
        .env_remove("MAXXER_API_URL");
    for proxy in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"] {
        c.env_remove(proxy).env_remove(proxy.to_lowercase());
    }
    if let Some(u) = url {
        c.env("MAXXER_API_URL", u);
    }
    c.output().expect("lancement de maxxer")
}

pub fn texte(octets: &[u8]) -> String {
    String::from_utf8_lossy(octets).into_owned()
}
