# Contrôle hors jeu. Ne modifie ni les droits, ni les préférences, ni les sauvegardes.
[CmdletBinding()]
param([string] $Launcher = "$env:ProgramFiles\VI Mzz Launcher\vi-mzz-launcher.exe", [switch] $AsJson)
$ErrorActionPreference = 'Stop'
$file = Get-Item -LiteralPath $Launcher
$version = [regex]::Match($file.VersionInfo.ProductVersion, '^\d+\.\d+\.\d+')
if ($file.Name -ne 'vi-mzz-launcher.exe' -or !$version.Success -or ([version]$version.Value -lt [version]'2.1.8')) { throw 'VI Mzz Launcher 2.1.8 ou plus récent requis.' }
$report = Join-Path ([IO.Path]::GetTempPath()) ('mzz-' + [guid]::NewGuid().ToString('N') + '.json')
try {
    $p = Start-Process -FilePath $file.FullName -ArgumentList @('--mzz-continued-check','stable',('"' + $report + '"')) -WindowStyle Hidden -PassThru
    if (!$p.HasExited) { Wait-Process -InputObject $p -Timeout 90 }
    $result = Get-Content -LiteralPath $report -Encoding UTF8 -Raw | ConvertFrom-Json
    if ($p.ExitCode -ne 0 -or $result.error) { throw "Échec du contrôle. $($result.error)" }
    if ((Get-FileHash -LiteralPath $result.profile.runtime -Algorithm SHA256).Hash -ne $result.sha256) { throw 'Binaire différent du profil.' }
    if ($AsJson) { $result | ConvertTo-Json -Depth 14; return }
    "$($result.version) · $($result.selected) · $($result.slots) sauvegardes · $($result.obtained)/$($result.total) succès"
    "F10  $($result.menu)"
    "Cache  $($result.profile.cache_dir)"
    $labels = @{unverified='En attente du premier test'; recognized='Reconnu'; not_recognized='Non reconnu'; checking='En attente'; no_query='Aucune requête'; insufficient_log='Journal incomplet'; incompatible='Incompatible'}
    0,1 | ForEach-Object {
        [pscustomobject]@{
            Pack = ('Ultimate','Vintage Vice City')[$_]
            'Demande au prochain lancement' = $result.requested[$_]
            'Réponse de la dernière session' = $labels[$result.packs[$_].state]
            'Horodatage' = $result.packs[$_].at
        }
    }
} finally {
    if (Test-Path -LiteralPath $report -PathType Leaf) { Remove-Item -LiteralPath $report }
}
