<#
.SYNOPSIS
  Diagnostic toolkit for Mzz Vice 2.0 (Larp More Better 0.8.1).

.DESCRIPTION
  enable   : writes the diagnostic LARP_* overrides into lmb.toml [overrides]
             (unknown keys preserved) and creates the session folder.
  disable  : removes only the keys this script added.
  collect  : bundles logs, dumps, flight recorder, settings and hardware facts
             into a timestamped zip (the engine's zip-logs bundle included).
  status   : prints the runtime, the active overrides and the latest session.
  census   : lists the title imports the runtime does not cover yet.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File mzz-diag.ps1 status

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File mzz-diag.ps1 enable
  # launch the game, reproduce the problem, then:
  powershell -ExecutionPolicy Bypass -File mzz-diag.ps1 collect
#>
[CmdletBinding()]
param(
    [ValidateSet('enable', 'disable', 'collect', 'status', 'census')]
    [string]$Action = 'status',
    [string]$Runtime = (Join-Path $env:LOCALAPPDATA 'MzzLabs\VI Mzz Launcher\runtimes\mzz-lmb-081'),
    [string]$DiagnosticsRoot = 'D:\mzz-vice2\diagnostics',
    [string]$GameDir = 'C:\Games\GTA VI\GTA6.Xbox.v1.0.2.1-CYBERLEEK'
)

$ErrorActionPreference = 'Stop'
$bin = Join-Path $Runtime 'bin'
$exe = Join-Path $bin 'Grand Theft Auto VI.exe'
$larp = if (Test-Path $exe) { $exe } else { Join-Path $bin 'larp.exe' }
$lmb = Join-Path $Runtime 'lmb.toml'
$data = Join-Path $env:LOCALAPPDATA 'MzzLabs\VI Mzz Launcher\runtime-state\mzz-lmb-081\data'
$cache = Join-Path $env:LOCALAPPDATA 'MzzLabs\VI Mzz Launcher\runtime-cache-namespaces\native-lmb-081'

# The diagnostic overrides. Values are written as TOML strings inside
# [overrides]; the launcher preserves unknown keys there.
$overrides = [ordered]@{
    'LARP_LOG'               = 'info,larp_gpu::pipeline=debug,larp_gpu::shader_cache=info,larp_hle::modules::dstorage=info,larp_hle::modules::xstore=info,larp_hle::crashguard=debug'
    'LARP_LOG_SYNC'          = '1'
    'LARP_EMIT_DUMP'         = '1'
    'LARP_FLIGHT_RECORDER'   = (Join-Path $DiagnosticsRoot 'flight.csv')
    'LARP_DLSS_LOG'          = '1'
    'LARP_FRAME_WARP_TRACE'  = '1'
    'LARP_THIN_TRACE_MS'     = '25'
}

function Read-Lmb {
    if (-not (Test-Path $lmb)) { return $null }
    return [IO.File]::ReadAllText($lmb)
}

function Merge-Overrides([string]$Text, [hashtable]$Keys) {
    $newline = if ($Text -match "`r`n") { "`r`n" } else { "`n" }
    $lines = [Collections.Generic.List[string]]($Text -split "`r?`n")
    $header = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i].Trim() -ieq '[overrides]') { $header = $i; break }
    }
    if ($header -lt 0) {
        if ($lines.Count -gt 0 -and $lines[$lines.Count - 1].Trim() -ne '') { $lines.Add('') }
        $lines.Add('[overrides]')
        $header = $lines.Count - 1
    }
    $end = $lines.Count
    for ($i = $header + 1; $i -lt $lines.Count; $i++) {
        if ($lines[$i].TrimStart().StartsWith('[')) { $end = $i; break }
    }
    $missing = @{}
    foreach ($key in $Keys.Keys) { $missing[$key] = $Keys[$key] }
    for ($i = $header + 1; $i -lt $end; $i++) {
        $pair = $lines[$i] -split '=', 2
        if ($pair.Count -lt 2) { continue }
        $name = $pair[0].Trim()
        if ($missing.ContainsKey($name)) {
            $lines[$i] = "$name = `"$($missing[$name])`""
            $missing.Remove($name)
        }
    }
    $insert = foreach ($key in $missing.Keys) { "$key = `"$($missing[$key])`"" }
    $lines.InsertRange($end, [string[]]$insert)
    return ($lines -join $newline).TrimEnd() + $newline
}

function Remove-Overrides([string]$Text) {
    $newline = if ($Text -match "`r`n") { "`r`n" } else { "`n" }
    $lines = [Collections.Generic.List[string]]($Text -split "`r?`n")
    $header = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i].Trim() -ieq '[overrides]') { $header = $i; break }
    }
    if ($header -lt 0) { return $Text }
    $end = $lines.Count
    for ($i = $header + 1; $i -lt $lines.Count; $i++) {
        if ($lines[$i].TrimStart().StartsWith('[')) { $end = $i; break }
    }
    for ($i = $end - 1; $i -gt $header; $i--) {
        $name = ($lines[$i] -split '=', 2)[0].Trim()
        if ($overrides.Contains($name)) { $lines.RemoveAt($i) }
    }
    return ($lines -join $newline).TrimEnd() + $newline
}

function New-SessionFolder {
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $folder = Join-Path $DiagnosticsRoot $stamp
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    return $folder
}

function Write-HardwareFacts([string]$Folder) {
    $out = Join-Path $Folder 'hardware.txt'
    $lines = @()
    $lines += "date: $(Get-Date -Format o)"
    $lines += "computer: $env:COMPUTERNAME"
    $lines += "os: $((Get-CimInstance Win32_OperatingSystem).Caption) $((Get-CimInstance Win32_OperatingSystem).Version)"
    $cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
    $lines += "cpu: $($cpu.Name) ($($cpu.NumberOfCores)C/$($cpu.NumberOfLogicalProcessors)T)"
    foreach ($gpu in Get-CimInstance Win32_VideoController) {
        $lines += "gpu: $($gpu.Name) driver=$($gpu.DriverVersion) vram=$([math]::Round($gpu.AdapterRAM / 1GB, 1))GB"
    }
    $lines += "ram: $([math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1))GB"
    $lines | Set-Content -LiteralPath $out -Encoding utf8
}

switch ($Action) {
    'status' {
        "runtime      : $Runtime"
        "renderer     : $larp"
        "lmb.toml     : $(if (Test-Path $lmb) { 'present' } else { 'absent (lancer le jeu une fois)' })"
        "data         : $data"
        "cache        : $cache"
        "diagnostics  : $DiagnosticsRoot"
        if (Test-Path $lmb) {
            $text = Read-Lmb
            $inSection = $false
            "--- [overrides] ---"
            foreach ($line in ($text -split "`r?`n")) {
                if ($line.Trim() -ieq '[overrides]') { $inSection = $true; continue }
                if ($inSection -and $line.TrimStart().StartsWith('[')) { break }
                if ($inSection -and $line.Trim() -ne '') { $line }
            }
        }
        $latest = Get-ChildItem -Path (Join-Path $env:LOCALAPPDATA 'MzzLabs\VI Mzz Launcher\logs') -Filter 'runtime-*.log' -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($latest) { "latest log   : $($latest.FullName) ($([math]::Round($latest.Length / 1MB, 1)) MB)" }
    }
    'enable' {
        if (-not (Test-Path $lmb)) {
            throw "lmb.toml absent : lance le jeu une première fois, ferme-le, puis relance 'enable'."
        }
        New-Item -ItemType Directory -Force -Path $DiagnosticsRoot | Out-Null
        $text = Read-Lmb
        $updated = Merge-Overrides $text $overrides
        $temp = "$lmb.mzz-stage"
        [IO.File]::WriteAllText($temp, $updated, [Text.UTF8Encoding]::new($false))
        Move-Item -LiteralPath $temp -Destination $lmb -Force
        "Diagnostic activé dans $lmb"
        "Les overrides seront lus au prochain lancement (F10 peut les modifier pendant la session)."
    }
    'disable' {
        if (-not (Test-Path $lmb)) { throw "lmb.toml absent." }
        $text = Read-Lmb
        $updated = Remove-Overrides $text
        $temp = "$lmb.mzz-stage"
        [IO.File]::WriteAllText($temp, $updated, [Text.UTF8Encoding]::new($false))
        Move-Item -LiteralPath $temp -Destination $lmb -Force
        "Diagnostic désactivé dans $lmb"
    }
    'collect' {
        New-Item -ItemType Directory -Force -Path $DiagnosticsRoot | Out-Null
        if (-not (Test-Path $larp)) { throw "Runtime introuvable : $larp" }
        $folder = New-SessionFolder
        Write-HardwareFacts $folder
        $env:LARP_DATA_DIR = $data
        $env:LARP_CACHE_DIR = $cache
        $env:LARP_GAME_DIR = $GameDir
        Push-Location $bin
        try {
            & $larp zip-logs 2>&1 | Out-File -LiteralPath (Join-Path $folder 'zip-logs.txt') -Encoding utf8
            & $larp config 2>&1 | Out-File -LiteralPath (Join-Path $folder 'config.txt') -Encoding utf8
        } finally { Pop-Location }
        $launcher = Join-Path $env:LOCALAPPDATA 'MzzLabs\VI Mzz Launcher'
        if (Test-Path (Join-Path $launcher 'logs')) {
            Copy-Item (Join-Path $launcher 'logs\*') $folder -Recurse -Force -ErrorAction SilentlyContinue
        }
        foreach ($file in @('lmb.toml', 'VI Mzz Engine.json', 'runtime-install.json')) {
            $source = Join-Path $Runtime $file
            if (Test-Path $source) { Copy-Item $source $folder -Force }
        }
        $settingsIni = Join-Path $data '7952987A\settings.ini'
        if (Test-Path $settingsIni) { Copy-Item $settingsIni $folder -Force }
        $cacheStats = Join-Path $cache 'pipelines'
        if (Test-Path $cacheStats) {
            (Get-ChildItem -Path $cacheStats -Recurse -File -ErrorAction SilentlyContinue |
                Measure-Object -Property Length -Sum) |
                Select-Object Count, Sum |
                Format-List | Out-File -LiteralPath (Join-Path $folder 'cache-stats.txt') -Encoding utf8
        }
        Get-ChildItem -Path $folder -Filter '*.dmp' -Recurse -ErrorAction SilentlyContinue |
            Measure-Object | Select-Object Count | Format-List |
            Out-File -LiteralPath (Join-Path $folder 'dumps.txt') -Encoding utf8
        $zip = "$folder.zip"
        Compress-Archive -Path (Join-Path $folder '*') -DestinationPath $zip -Force
        "Bundle écrit : $zip"
    }
    'census' {
        $folder = New-SessionFolder
        $env:LARP_GAME_DIR = $GameDir
        Push-Location $bin
        try {
            & $larp census --missing $GameDir 2>&1 |
                Out-File -LiteralPath (Join-Path $folder 'census-missing.txt') -Encoding utf8
        } finally { Pop-Location }
        "Census écrit : $(Join-Path $folder 'census-missing.txt')"
    }
}
