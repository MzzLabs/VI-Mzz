param([string]$InstallDir)
$shell = New-Object -ComObject WScript.Shell
$paths = @(
  (Join-Path $env:USERPROFILE 'Desktop\VI Mzz Launcher.lnk'),
  (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\VI Mzz Launcher.lnk')
)
foreach ($path in $paths) {
  if (-not (Test-Path -LiteralPath $path)) { continue }
  try { $target = $shell.CreateShortcut($path).TargetPath } catch { continue }
  if ($target -ieq (Join-Path $InstallDir 'vi-mzz-launcher.exe') -or $target -like '*\VI Mzz Launcher\vi-mzz-launcher.exe') {
    Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
  }
}
