[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PortableRoot,
    [Parameter(Mandatory)][string]$ReceiptDirectory,
    [string]$PreviousRoot,
    [switch]$Activate
)
$ErrorActionPreference = 'Stop'
$root = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'MzzLabs\VI Mzz Launcher'
$rendererName = 'Grand Theft Auto VI.exe'
$receiptPath = Join-Path $ReceiptDirectory 'migration.json'

function Assert-PlainPath([string]$Path) {
    $node = Get-Item -LiteralPath $Path
    while ($node) {
        if ($node.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Lien inattendu $($node.FullName)" }
        $node = if ($node -is [IO.FileInfo]) { $node.Directory } else { $node.Parent }
    }
}

function Get-Sha([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-ProfilePath([string]$Base, [string]$Exe) {
    $digest = [Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($Exe.ToLowerInvariant()))
    Join-Path "$Base\profiles\by-runtime" ([Convert]::ToHexString($digest).ToLowerInvariant())
}

function Save-Json([string]$Path, $Value) {
    $temp = "$Path.$([Guid]::NewGuid().ToString('N')).stage"
    $Value | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $temp -Encoding utf8NoBOM
    [IO.File]::Move($temp, $Path, $true)
}

function Copy-VerifiedFile([string]$From, [string]$To) {
    Assert-PlainPath $From
    $dir = Split-Path -Parent $To
    $null = New-Item -Path $dir -ItemType Directory -Force
    Assert-PlainPath $dir
    $expected = Get-Sha $From
    if (Test-Path -LiteralPath $To) {
        Assert-PlainPath $To
    } else {
        $temp = "$To.$([Guid]::NewGuid().ToString('N')).stage"
        Copy-Item -LiteralPath $From -Destination $temp
        if ((Get-Sha $temp) -ne $expected) { throw "Copie incomplète $From" }
        [IO.File]::Move($temp, $To)
    }
    if ((Get-Sha $To) -ne $expected) { throw "Conflit de contenu $To" }
    [pscustomobject]@{ source = $From; destination = $To; sha256 = $expected; bytes = (Get-Item -LiteralPath $From).Length }
}

function Copy-VerifiedTree([string]$From, [string]$To, [switch]$SkipLocks) {
    Assert-PlainPath $From
    if (Get-ChildItem -LiteralPath $From -Force -Recurse -Attributes ReparsePoint) { throw "Lien inattendu sous $From" }
    foreach ($item in Get-ChildItem -LiteralPath $From -Force -Recurse -File) {
        if ($SkipLocks -and $item.Extension -eq '.lock') { continue }
        Copy-VerifiedFile $item.FullName (Join-Path $To ([IO.Path]::GetRelativePath($From,$item.FullName)))
    }
}

function Assert-GameClosed {
    if (Get-Process 'Grand Theft Auto VI','larp','vodka','VI Mzz Engine' -ErrorAction SilentlyContinue) { throw 'Session de jeu active' }
}

function Read-Bundle([string]$Portable) {
    $sourceSettings = Get-Content -LiteralPath "$Portable\settings.json" -Raw | ConvertFrom-Json
    $sourceExe = (Get-Item -LiteralPath $sourceSettings.runtime_path).FullName
    if (!$sourceExe.StartsWith("$Portable\runtimes\",[StringComparison]::OrdinalIgnoreCase) -or
        (Split-Path -Leaf $sourceExe) -ne $rendererName) { throw 'Le runtime doit être installé dans le dossier portable source' }
    $sourcePackage = Split-Path -Parent (Split-Path -Parent $sourceExe)
    $manifest = Get-Content -LiteralPath "$sourcePackage\VI Mzz Engine.json" -Raw | ConvertFrom-Json
    if ($manifest.launch_family -ne 'larp' -or !$manifest.native_larp_session -or
        $manifest.build_id -notmatch '^[a-z0-9][a-z0-9-]+$' -or
        $manifest.sha256 -ne $sourceSettings.runtime_sha -or (Get-Sha $sourceExe) -ne $manifest.sha256) {
        throw 'Identité du runtime source invalide'
    }
    $profileDir = Get-ProfilePath $Portable $sourceExe
    $profile = Get-Content -LiteralPath "$profileDir\stable.json" -Raw | ConvertFrom-Json
    if ($profile.runtime -ne $sourceExe -or $profile.data_dir -ne "$Portable\data" -or
        $profile.cache_dir -ne "$sourcePackage\cache-v06") { throw 'Les chemins du profil source divergent' }
    [pscustomobject]@{
        manifest = $manifest
        package = $sourcePackage
        renderer = $sourceExe
        profiles = $profileDir
        cache = $profile.cache_dir
        saves = $profile.data_dir
        settings = $sourceSettings
    }
}

function Stage-Bundle($Bundle, [string]$Cache, [string]$Saves) {
    $id = $Bundle.manifest.build_id
    $package = "$root\runtimes\$id"
    $exe = "$package\bin\$rendererName"
    $profileDir = Get-ProfilePath $root $exe
    $files = @(Copy-VerifiedTree "$($Bundle.package)\bin" "$package\bin")
    foreach ($name in 'VI Mzz Engine.json','runtime-install.json','BUILD.txt','SHA256SUMS') {
        $from = Join-Path $Bundle.package $name
        if (Test-Path -LiteralPath $from) { $files += Copy-VerifiedFile $from "$package\$name" }
    }
    foreach ($dep in $Bundle.manifest.dependencies.PSObject.Properties) {
        if ((Get-Sha "$package\bin\$($dep.Name)") -ne $dep.Value) { throw "Dépendance invalide $($dep.Name)" }
    }
    $null = New-Item -Path $profileDir -ItemType Directory -Force
    Assert-PlainPath $profileDir
    foreach ($file in Get-ChildItem -LiteralPath $Bundle.profiles -File -Filter '*.json') {
        $profile = Get-Content -LiteralPath $file.FullName -Raw | ConvertFrom-Json
        if ($profile.runtime -ne $Bundle.renderer) { throw "Profil associé à un autre runtime $($file.Name)" }
        $profile.runtime = $exe
        $profile.cache_dir = $Cache
        $profile.data_dir = $Saves
        $to = Join-Path $profileDir $file.Name
        if (Test-Path -LiteralPath $to) {
            $current = Get-Content -LiteralPath $to -Raw | ConvertFrom-Json
            if ($current.runtime -ne $exe -or $current.cache_dir -ne $Cache -or $current.data_dir -ne $Saves) {
                throw "Profil de destination déjà utilisé $to"
            }
        } else {
            Save-Json $to $profile
        }
    }
    if (Test-Path -LiteralPath "$($Bundle.profiles)\vodka-presets") {
        $files += Copy-VerifiedTree "$($Bundle.profiles)\vodka-presets" "$profileDir\vodka-presets"
    }
    [pscustomobject]@{
        files = $files
        profile_dir = $profileDir
        pointer = @{schema=1;sha256=$Bundle.manifest.sha256;path=$exe;version=$Bundle.manifest.version;activated_at=[datetime]::UtcNow.ToString('o')}
    }
}

Assert-GameClosed
$PortableRoot = (Get-Item -LiteralPath $PortableRoot).FullName.TrimEnd('\')
Assert-PlainPath $PortableRoot
if ($Activate) {
    if (Get-Process 'vi-mzz-launcher' -ErrorAction SilentlyContinue) { throw 'Fermer le launcher avant de basculer le pointeur' }
    Assert-PlainPath $root
    $receipt = Get-Content -LiteralPath $receiptPath -Raw | ConvertFrom-Json
    if ($receipt.root -ne $root -or $receipt.source -ne $PortableRoot -or $receipt.active.path -notlike "$root\runtimes\*") { throw 'Reçu de migration incohérent' }
    foreach ($copy in $receipt.files) {
        Assert-PlainPath $copy.destination
        if ((Get-Sha $copy.destination) -ne $copy.sha256) { throw "Destination modifiée $($copy.destination)" }
    }
    $settings = Get-Content -LiteralPath "$ReceiptDirectory\settings.staged.json" -Raw | ConvertFrom-Json
    if ($settings.runtime_path -ne $receipt.active.path -or $settings.runtime_sha -ne $receipt.active.sha256) { throw 'Sélection préparée incohérente' }
    $backup = "$ReceiptDirectory\configuration-avant"
    foreach ($name in 'settings.json','runtimes\active.json','runtimes\active.previous.json','qualification-mode.txt','mzz007-mode.txt') {
        if (Test-Path -LiteralPath "$root\$name") { $null = Copy-VerifiedFile "$root\$name" "$backup\$name" }
    }
    $null = New-Item -Path (Join-Path $root 'artwork') -ItemType Directory -Force
    foreach ($asset in $receipt.artwork) {
        $to = Join-Path $root $asset.relative
        if ((Get-Sha $asset.source) -ne $asset.sha256) { throw "Visuel source modifié $($asset.source)" }
        if (Test-Path -LiteralPath $to) {
            $null = Copy-VerifiedFile $to (Join-Path $backup $asset.relative)
        }
        $temp = "$to.$([Guid]::NewGuid().ToString('N')).stage"
        $null = Copy-VerifiedFile $asset.source $temp
        [IO.File]::Move($temp, $to, $true)
    }
    foreach ($name in 'qualification-mode.txt','mzz007-mode.txt') {
        if (Test-Path -LiteralPath "$PortableRoot\$name") { $null = Copy-VerifiedFile "$PortableRoot\$name" "$root\$name" }
    }
    if ($receipt.previous) { Save-Json "$root\runtimes\active.previous.json" $receipt.previous }
    Save-Json "$root\runtimes\active.json" $receipt.active
    Save-Json "$root\settings.json" $settings
    "Sélection appliquée $($receipt.active.path)"
    return
}

if (Test-Path -LiteralPath $receiptPath) { throw "Staging déjà terminé $receiptPath" }
$null = New-Item -Path $ReceiptDirectory,$root -ItemType Directory -Force
Assert-PlainPath $root
$bundle = Read-Bundle $PortableRoot
$compat = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($bundle.manifest.translator))).Substring(0,20).ToLowerInvariant()
$cache = "$root\runtime-cache-namespaces\native-mzz-$compat"
$saves = "$root\data\mzz-lmb"
$volume = Get-PSDrive C
if ($root -notlike 'C:\*' -or $volume.Free -lt 23GB) { throw 'Espace insuffisant sur le NVMe pour conserver les sources' }
$backupName = "Mzz-Secours-$($bundle.manifest.build_id)-$(Get-Date -Format yyyyMMdd-HHmmss)"
$desktop = [Environment]::GetFolderPath('Desktop')
foreach ($backup in @("$desktop\$backupName","$ReceiptDirectory\$backupName", "$ReceiptDirectory\copie-travail")) {
    if (Test-Path -LiteralPath "$backup\7952987A") { throw "Sauvegarde déjà présente $backup" }
    $null = Copy-VerifiedTree "$($bundle.saves)\7952987A" "$backup\7952987A"
}
$files = @(Copy-VerifiedTree "$ReceiptDirectory\copie-travail\7952987A" "$saves\7952987A")
$files += Copy-VerifiedTree $bundle.cache $cache -SkipLocks
$active = Stage-Bundle $bundle $cache $saves
$files += $active.files
$rollback = $null
if ($PreviousRoot) {
    $PreviousRoot = (Get-Item -LiteralPath $PreviousRoot).FullName.TrimEnd('\')
    $old = Read-Bundle $PreviousRoot
    if ($old.manifest.translator -ne $bundle.manifest.translator) { throw 'Identité de traduction du rollback différente' }
    $rollbackSaves = "$root\runtime-state\$($old.manifest.build_id)\data"
    $files += Copy-VerifiedTree "$($old.saves)\7952987A" "$rollbackSaves\7952987A"
    $rollback = Stage-Bundle $old $cache $rollbackSaves
    $files += $rollback.files
}
$artwork = @(foreach ($name in 'cover.png','ultimate.png','vintage.png','game-icon.webp') {
    $from = "$PortableRoot\artwork\$name"
    if (Test-Path -LiteralPath $from) {
        $staged = "$ReceiptDirectory\artwork\$name"
        $copy = Copy-VerifiedFile $from $staged
        @{relative="artwork\$name";source=$staged;sha256=$copy.sha256}
    }
})
foreach ($name in 'game-icon.ico','launcher-icon.ico') {
    if ((Test-Path -LiteralPath "$PortableRoot\$name") -and !(Test-Path -LiteralPath "$root\$name")) {
        $files += Copy-VerifiedFile "$PortableRoot\$name" "$root\$name"
    }
}
$settings = $bundle.settings
$settings.runtime_path = $active.pointer.path
$settings.runtime_sha = $active.pointer.sha256
$settings.data_mode = 'local'
$settings.shortcut_path = ''
$settings.registered_renderers = @{$settings.runtime_path=$settings.runtime_sha}
$preserved = foreach ($dir in Get-ChildItem -LiteralPath "$root\runtimes" -Directory) {
    $file = "$($dir.FullName)\runtime-install.json"
    if (!(Test-Path -LiteralPath $file)) { continue }
    $entry = Get-Content -LiteralPath $file -Raw | ConvertFrom-Json
    $path = [IO.Path]::GetFullPath((Join-Path $dir.FullName $entry.renderer))
    if (!$path.StartsWith("$($dir.FullName)\",[StringComparison]::OrdinalIgnoreCase)) { continue }
    if ($path -eq $active.pointer.path -or ($rollback -and $path -eq $rollback.pointer.path)) { continue }
    if (Test-Path -LiteralPath $path) { $path }
}
$settings.disabled_runtimes = @(@($settings.disabled_runtimes) + @($preserved) | Where-Object { $_ } | Sort-Object -Unique)
Save-Json "$ReceiptDirectory\settings.staged.json" $settings
$previous = if ($rollback) { $rollback.pointer } else { $null }
Save-Json $receiptPath @{source=$PortableRoot;root=$root;active=$active.pointer;previous=$previous;cache=$cache;saves=$saves;files=$files;artwork=$artwork}
"Copie vérifiée $($files.Count) fichiers"
