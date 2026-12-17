#!/bin/sh
# Installe maxxer pour l'utilisateur courant, sans droits administrateur :
#   curl -fsSL https://github.com/Antttoine67/maxxer/releases/latest/download/install.sh | sh
#
# Télécharge le binaire de cette machine depuis la dernière release, vérifie sa
# somme dans SHA256SUMS et, si minisign est installé, sa signature. Installe
# dans ~/.local/bin (ou MAXXER_INSTALL_DIR).
#
# Pour les tests seulement : MAXXER_INSTALL_URL (dossier de téléchargement) et
# MAXXER_INSTALL_PUBKEY (clé publique minisign) remplacent ceux de la release.

set -eu

BASE=${MAXXER_INSTALL_URL:-https://github.com/Antttoine67/maxxer/releases/latest/download}
DOSSIER=${MAXXER_INSTALL_DIR:-$HOME/.local/bin}
# Clés publiques de cli/crates/maxxer/maxxer.pub et maxxer-secours.pub.
CLES="RWRr3qicV4uQ0dG84LIBsDK83XOaVZr0xPKV2XxB10ppMVhBTql5XKrP RWQOuxTNru16TUAtR6/y8tvphmRnnzN7GagwADdqqhebeMBsjTjE87V3"
if [ -n "${MAXXER_INSTALL_PUBKEY:-}" ]; then
    CLES=$MAXXER_INSTALL_PUBKEY
fi

echec() {
    echo "maxxer : $*" >&2
    exit 1
}

sources() {
    echec "$1 Compile maxxer depuis les sources : https://github.com/Antttoine67/maxxer#compiler-depuis-les-sources"
}

# Tout est dans une fonction appelée à la fin : un script coupé pendant
# `curl | sh` ne fait rien.
installer() {
    # Cible publiée de cette machine.
    systeme=$(uname -s)
    processeur=$(uname -m)
    case "$systeme/$processeur" in
        Linux/x86_64 | Linux/amd64)
            if ldd --version 2>&1 | grep -qi musl; then
                sources "aucun binaire publié pour Linux musl."
            fi
            cible=x86_64-unknown-linux-gnu
            ;;
        Darwin/arm64 | Darwin/aarch64) cible=aarch64-apple-darwin ;;
        Darwin/x86_64) cible=x86_64-apple-darwin ;;
        *) sources "aucun binaire publié pour $systeme $processeur." ;;
    esac
    nom="maxxer-$cible"

    # https seulement, sauf vers cette machine (tests).
    case "$BASE" in
        https://*) protocole='=https' ;;
        http://127.0.0.1:* | http://localhost:*)
            # Exactement `http://hôte:<port>` puis rien ou `/` : pas de `@`
            # qui cacherait un autre hôte.
            port=${BASE#http://*:}
            port=${port%%/*}
            case "$BASE" in
                *@*) echec "MAXXER_INSTALL_URL doit commencer par https://" ;;
            esac
            case "$port" in
                '' | *[!0-9]*) echec "MAXXER_INSTALL_URL doit commencer par https://" ;;
            esac
            protocole='=http'
            ;;
        *) echec "MAXXER_INSTALL_URL doit commencer par https://" ;;
    esac

    # curl seulement : il refuse une redirection vers http (--proto-redir).
    command -v curl >/dev/null 2>&1 ||
        echec "il faut curl pour installer maxxer (par exemple : sudo apt install curl), puis relance cette commande."
    telecharger() {
        curl -fsSL --proto "$protocole" --proto-redir "$protocole" -o "$2" "$BASE/$1"
    }

    if command -v sha256sum >/dev/null 2>&1; then
        somme() { sha256sum "$1" | cut -d ' ' -f 1; }
    elif command -v shasum >/dev/null 2>&1; then
        somme() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
    else
        echec "il faut sha256sum ou shasum pour vérifier maxxer."
    fi

    temp=$(mktemp -d)
    trap 'rm -rf "$temp"' EXIT
    trap 'exit 1' HUP INT TERM

    echo "Téléchargement de $nom…"
    telecharger "$nom" "$temp/$nom" || echec "téléchargement de $nom impossible."
    telecharger SHA256SUMS "$temp/SHA256SUMS" || echec "téléchargement de SHA256SUMS impossible."

    attendue=$(awk -v n="$nom" '$2 == n || $2 == "*" n { print $1 }' "$temp/SHA256SUMS")
    [ -n "$attendue" ] || echec "$nom absent de SHA256SUMS : rien n'est installé."
    [ "$(somme "$temp/$nom")" = "$attendue" ] ||
        echec "somme SHA-256 fausse pour $nom : rien n'est installé."

    if command -v minisign >/dev/null 2>&1; then
        telecharger "$nom.minisig" "$temp/$nom.minisig" ||
            echec "signature $nom.minisig introuvable : rien n'est installé."
        signee=
        for cle in $CLES; do
            if commentaire=$(minisign -V -Q -P "$cle" -m "$temp/$nom" -x "$temp/$nom.minisig" 2>/dev/null); then
                signee=$commentaire
                break
            fi
        done
        case "$signee" in
            "maxxer "*" $cible") echo "Signature vérifiée : $signee." ;;
            *) echec "signature invalide pour $nom : rien n'est installé." ;;
        esac
    else
        echo "minisign absent : signature non vérifiée (la somme SHA-256 l'est)."
    fi

    chmod 755 "$temp/$nom"
    # Essayé avant l'installation : un maxxer déjà installé reste intact.
    version=$("$temp/$nom" --version 2>/dev/null) || version=
    case "$version" in
        "maxxer "*) ;;
        *) echec "$nom ne démarre pas sur ce système (trop ancien ?) : rien n'est installé. Compile maxxer depuis les sources : https://github.com/Antttoine67/maxxer#compiler-depuis-les-sources" ;;
    esac

    mkdir -p "$DOSSIER" || echec "impossible de créer $DOSSIER."
    # Copie dans un fichier neuf à côté puis renommage : jamais de binaire à
    # moitié écrit, jamais un fichier ou lien préparé par un autre.
    neuf=$(mktemp "$DOSSIER/.maxxer.XXXXXX") || echec "impossible d'écrire dans $DOSSIER."
    if ! { cp "$temp/$nom" "$neuf" && chmod 755 "$neuf" && mv -f "$neuf" "$DOSSIER/maxxer"; }; then
        rm -f "$neuf"
        echec "impossible d'installer dans $DOSSIER."
    fi

    echo "$version installé dans $DOSSIER/maxxer."
    case ":$PATH:" in
        *":$DOSSIER:"*) ;;
        *)
            echo
            echo "$DOSSIER n'est pas dans ton PATH. Ajoute cette ligne à ~/.profile (ou ~/.zshrc sur macOS), puis ouvre un nouveau terminal :"
            echo "  export PATH=\"$DOSSIER:\$PATH\""
            ;;
    esac
    echo "Mise à jour : maxxer self-update."
}

installer
