# Script en ASCII : PowerShell 5.1 lit mal l'UTF-8 sans BOM servi par GitHub.
# Installe maxxer pour l'utilisateur courant, sans droits administrateur :
#   irm https://github.com/Antttoine67/maxxer/releases/latest/download/install.ps1 | iex
#
# Telecharge le binaire Windows de la derniere release, verifie sa somme dans
# SHA256SUMS et, si minisign est installe, sa signature. Installe dans
# %LOCALAPPDATA%\maxxer.
#
# Pour les tests seulement : MAXXER_INSTALL_URL (dossier de telechargement) et
# MAXXER_INSTALL_PUBKEY (cle publique minisign) remplacent ceux de la release.

# Bloc appele d'un coup : un script coupe pendant le telechargement ne fait
# rien, et une erreur n'arrete pas la session PowerShell de l'utilisateur.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'

    $base = 'https://github.com/Antttoine67/maxxer/releases/latest/download'
    if ($env:MAXXER_INSTALL_URL) { $base = $env:MAXXER_INSTALL_URL.TrimEnd('/') }
    # Cles publiques de cli/crates/maxxer/maxxer.pub et maxxer-secours.pub.
    $cles = @(
        'RWRr3qicV4uQ0dG84LIBsDK83XOaVZr0xPKV2XxB10ppMVhBTql5XKrP',
        'RWQOuxTNru16TUAtR6/y8tvphmRnnzN7GagwADdqqhebeMBsjTjE87V3'
    )
    if ($env:MAXXER_INSTALL_PUBKEY) { $cles = @($env:MAXXER_INSTALL_PUBKEY) }

    if (-not ($base.StartsWith('https://') -or $base -match '^http://(127\.0\.0\.1|localhost):\d+(/[^@]*)?$')) {
        throw "maxxer : MAXXER_INSTALL_URL doit commencer par https://"
    }

    # Windows x64 seulement ; Windows ARM et 32 bits : compiler depuis les sources.
    $processeur = $env:PROCESSOR_ARCHITEW6432
    if (-not $processeur) { $processeur = $env:PROCESSOR_ARCHITECTURE }
    if ($processeur -ne 'AMD64') {
        throw "maxxer : aucun binaire publie pour Windows $processeur. Compile maxxer depuis les sources : https://github.com/Antttoine67/maxxer#compiler-depuis-les-sources"
    }
    $cible = 'x86_64-pc-windows-msvc'
    $nom = "maxxer-$cible.exe"

    # PowerShell 5.1 n'active pas toujours TLS 1.2.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $temp = Join-Path ([IO.Path]::GetTempPath()) ("maxxer-" + [Guid]::NewGuid())
    New-Item -ItemType Directory -Path $temp | Out-Null
    try {
        Write-Host "Telechargement de $nom..."
        $binaire = Join-Path $temp $nom
        $sommes = Join-Path $temp 'SHA256SUMS'
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$nom" -OutFile $binaire
        Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile $sommes

        $attendue = $null
        foreach ($ligne in Get-Content $sommes) {
            $parties = $ligne -split '\s+', 2
            if ($parties.Count -eq 2 -and $parties[1].TrimStart('*') -eq $nom) { $attendue = $parties[0] }
        }
        if (-not $attendue) { throw "maxxer : $nom absent de SHA256SUMS : rien n'est installe." }
        $calculee = (Get-FileHash -Algorithm SHA256 -Path $binaire).Hash
        if ($calculee -ne $attendue) {
            throw "maxxer : somme SHA-256 fausse pour $nom : rien n'est installe."
        }

        $minisign = Get-Command minisign -ErrorAction SilentlyContinue
        if ($minisign) {
            $signature = "$binaire.minisig"
            Invoke-WebRequest -UseBasicParsing -Uri "$base/$nom.minisig" -OutFile $signature
            $signee = $null
            foreach ($cle in $cles) {
                # PowerShell 5.1 ferait d'une ligne d'erreur de minisign une exception.
                $ErrorActionPreference = 'Continue'
                $commentaire = & $minisign.Source -V -Q -P $cle -m $binaire -x $signature 2>$null
                $code = $LASTEXITCODE
                $ErrorActionPreference = 'Stop'
                if ($code -eq 0) { $signee = "$commentaire".Trim(); break }
            }
            if (-not ($signee -like "maxxer * $cible")) {
                throw "maxxer : signature invalide pour $nom : rien n'est installe."
            }
            Write-Host "Signature verifiee : $signee."
        } else {
            Write-Host "minisign absent : signature non verifiee (la somme SHA-256 l'est)."
        }

        # Essaye avant l'installation : un maxxer deja installe reste intact.
        # Une commande native qui echoue ne leve pas d'exception : $LASTEXITCODE.
        $ErrorActionPreference = 'Continue'
        $version = & $binaire --version 2>$null
        $code = $LASTEXITCODE
        $ErrorActionPreference = 'Stop'
        if ($code -ne 0 -or -not ("$version".Trim() -like 'maxxer *')) {
            throw "maxxer : $nom ne demarre pas sur ce systeme : rien n'est installe. Compile maxxer depuis les sources : https://github.com/Antttoine67/maxxer#compiler-depuis-les-sources"
        }

        $dossier = Join-Path $env:LOCALAPPDATA 'maxxer'
        New-Item -ItemType Directory -Force -Path $dossier | Out-Null
        $cible_exe = Join-Path $dossier 'maxxer.exe'
        try {
            Move-Item -Force -Path $binaire -Destination $cible_exe
        } catch {
            throw "maxxer : impossible d'installer dans $dossier (maxxer est-il en cours d'execution ?) : $_"
        }

        Write-Host "$("$version".Trim()) installe dans $cible_exe."
        $chemin = [Environment]::GetEnvironmentVariable('Path', 'User')
        if (-not (($chemin -split ';') -contains $dossier)) {
            Write-Host ""
            Write-Host "$dossier n'est pas dans ton PATH. Pour l'ajouter (sans droits administrateur), lance puis rouvre le terminal :"
            $cite = $dossier -replace "'", "''"
            Write-Host "  [Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path', 'User') + ';$cite', 'User')"
        }
        Write-Host "Windows peut afficher (SmartScreen) un editeur inconnu au premier lancement : maxxer n'a pas de signature payante. La signature minisign protege les mises a jour."
        Write-Host "Mise a jour : maxxer self-update."
    } finally {
        Remove-Item -Recurse -Force -Path $temp -ErrorAction SilentlyContinue
    }
}
