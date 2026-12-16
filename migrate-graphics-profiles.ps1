param([Parameter(Mandatory = $true)][string]$Root)

$ErrorActionPreference = 'Stop'
$Root = [IO.Path]::GetFullPath($Root)
$profiles = Join-Path $Root 'profiles'
$settingsPath = Join-Path $Root 'settings.json'
$archives = Join-Path $Root 'profiles-archive'
$marker = Join-Path $archives '0.4.0-migration.json'
if (Test-Path -LiteralPath $marker) { return }

$settings = Get-Content -LiteralPath $settingsPath -Raw -Encoding UTF8 | ConvertFrom-Json
$baseline = [ordered]@{
    profile = 'stable'
    console = 'series-s'
    s_res = '720'
    dlss = 'quality'
    framegen = '0'
    ray_tracing = '0'
    fps_cap = '30'
}
foreach ($key in $baseline.Keys) {
    $settings | Add-Member -NotePropertyName $key -NotePropertyValue $baseline[$key] -Force
}
$graphic = [ordered]@{}
foreach ($key in @('profile','console','s_res','dlss','dlss_model','framegen','ray_tracing','fps_cap',
    'fullscreen','relay','card_steps','thin','texture_no_wait','join_parts','submit_frames',
    'ambient','ambient_specular','ambient_air','water_light','held_levels')) {
    if ($settings.PSObject.Properties[$key]) { $graphic[$key] = $settings.$key }
}

$suffix = [Guid]::NewGuid().ToString('N')
$archive = Join-Path $archives "before-0.4.0-$suffix"
$newProfiles = Join-Path $Root "profiles-$suffix.tmp"
$newSettings = Join-Path $Root "settings-$suffix.tmp"
$retiredProfiles = Join-Path $archive 'profiles'
$oldSettings = Join-Path $archive 'settings.json'
$utf8 = New-Object Text.UTF8Encoding($false)
$profilesMoved = $false
$profilesInstalled = $false
$settingsInstalled = $false
try {
    New-Item -ItemType Directory -Path $archive,$newProfiles | Out-Null
    [IO.File]::WriteAllText((Join-Path $newProfiles 'stable.json'), ($graphic | ConvertTo-Json -Depth 8), $utf8)
    [IO.File]::WriteAllText($newSettings, ($settings | ConvertTo-Json -Depth 8), $utf8)
    if (Test-Path -LiteralPath $profiles) {
        Move-Item -LiteralPath $profiles -Destination $retiredProfiles
        $profilesMoved = $true
    }
    Move-Item -LiteralPath $newProfiles -Destination $profiles
    $profilesInstalled = $true
    [IO.File]::Replace($newSettings, $settingsPath, $oldSettings)
    $settingsInstalled = $true
    [IO.File]::WriteAllText($marker, (@{ archive = $archive } | ConvertTo-Json), $utf8)
} catch {
    if ($settingsInstalled) {
        [IO.File]::Replace($oldSettings, $settingsPath, [NullString]::Value)
    }
    if ($profilesInstalled) {
        Move-Item -LiteralPath $profiles -Destination $newProfiles
    }
    if ($profilesMoved) {
        Move-Item -LiteralPath $retiredProfiles -Destination $profiles
    }
    throw
}
"Profils precedents archives : $archive"
