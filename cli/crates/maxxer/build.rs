//! Cible de compilation, pour que `self-update` télécharge le bon binaire.

fn main() {
    let cible = std::env::var("TARGET").expect("TARGET fourni par cargo");
    println!("cargo:rustc-env=MAXXER_CIBLE={cible}");
    println!("cargo:rerun-if-changed=build.rs");
}
