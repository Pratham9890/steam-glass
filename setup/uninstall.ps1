# Removes what install.ps1 added. Steam, Millennium and your games stay.
$ErrorActionPreference = 'Stop'
$app = "$env:LOCALAPPDATA\Steam Glass"
$steam = (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction SilentlyContinue).SteamPath
if ($steam) { $steam = $steam.Replace('/', '\') }
$config = "$steam\millennium\config\config.json"
$active = (Test-Path $config) -and ([IO.File]::ReadAllText($config) | ConvertFrom-Json).themes.activeTheme -eq 'steam-glass'
$open = [bool](Get-Process steam -ErrorAction SilentlyContinue)
if ($active -and $open) {
    if ((Get-ItemProperty 'HKCU:\Software\Valve\Steam').RunningAppID) { Write-Host 'Close your game first, then run this again. Steam has to restart.'; exit 1 }
    Start-Process "$steam\steam.exe" -ArgumentList '-shutdown'
    for ($i = 0; $i -lt 40 -and (Get-Process steam -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 500 }
    if (Get-Process steam -ErrorAction SilentlyContinue) { Write-Host 'Steam did not close. Close it, then run this again.'; exit 1 }
}
Get-Process steam-glass -ErrorAction SilentlyContinue | Stop-Process -Force
if (-not $active -and $open -and (Test-Path "$app\steam-glass.exe")) {
    # Steam stays open, so it gets its usual window back.
    Start-Process "$app\steam-glass.exe" -ArgumentList '--off' -Wait
}
Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' 'Steam Glass' -ErrorAction SilentlyContinue
if ($active) {
    $text = [IO.File]::ReadAllText($config)
    [IO.File]::WriteAllText($config, [regex]::Replace($text, '("activeTheme"\s*:\s*)"steam-glass"', '$1"default"'))
}
if ($steam -and (Test-Path "$steam\millennium\themes\steam-glass")) { Remove-Item "$steam\millennium\themes\steam-glass" -Recurse -Force }
Start-Sleep -Milliseconds 300
if (Test-Path $app) {
    Remove-Item $app -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path $app) { Write-Host "Steam still uses a file in $app. Delete that folder after Steam was closed." }
}
if ($active -and $open) { Start-Process "$steam\steam.exe" }
Write-Host 'Steam Glass is removed.'
