# Installs Steam Glass: the theme for Millennium, and the engine that starts with Windows.
$ErrorActionPreference = 'Stop'
$here = Split-Path $PSScriptRoot
$app = "$env:LOCALAPPDATA\Steam Glass"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

$steam = (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction SilentlyContinue).SteamPath
if (-not $steam) { Write-Host 'Steam is not installed for this user.'; exit 1 }
$steam = $steam.Replace('/', '\')
$config = "$steam\millennium\config\config.json"
if (-not (Test-Path $config)) {
    Write-Host 'Steam Glass needs Millennium. Install it from https://steambrew.app, start Steam once, then run this again.'
    exit 1
}
# In the download the engine lies next to this folder, in the source in dist.
$from = @($here, "$here\dist") | Where-Object { Test-Path "$_\steam-glass.exe" } | Select-Object -First 1
if (-not $from) { Write-Host 'steam-glass.exe is missing. Extract the whole download first.'; exit 1 }

Get-Process steam-glass -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500
New-Item -ItemType Directory -Force $app, "$steam\millennium\themes\steam-glass" | Out-Null
# Steam keeps the small library loaded, so an old one is moved aside.
Get-ChildItem $app -Filter '*.old' | Remove-Item -Force -ErrorAction SilentlyContinue
foreach ($f in 'steam-glass.exe', 'steam_glass_hook.dll') {
    if (Test-Path "$app\$f") {
        if ((Get-FileHash "$app\$f").Hash -eq (Get-FileHash "$from\$f").Hash) { continue }
        Move-Item "$app\$f" "$app\$f.$(Get-Random).old"
    }
    Copy-Item "$from\$f" $app
}
Copy-Item "$here\theme\*" "$steam\millennium\themes\steam-glass" -Recurse -Force

$text = [IO.File]::ReadAllText($config)
if (($text | ConvertFrom-Json).themes.activeTheme -ne 'steam-glass') {
    if ((Get-ItemProperty 'HKCU:\Software\Valve\Steam').RunningAppID) { Write-Host 'Close your game first, then run this again. Steam has to restart.'; exit 1 }
    $open = [bool](Get-Process steam -ErrorAction SilentlyContinue)
    if ($open) {
        Start-Process "$steam\steam.exe" -ArgumentList '-shutdown'
        for ($i = 0; $i -lt 40 -and (Get-Process steam -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 500 }
        if (Get-Process steam -ErrorAction SilentlyContinue) { Write-Host 'Steam did not close. Close it, then run this again.'; exit 1 }
        $text = [IO.File]::ReadAllText($config)
    }
    $new = [regex]::Replace($text, '("activeTheme"\s*:\s*)"[^"]*"', '$1"steam-glass"')
    if ($new -eq $text) { Write-Host 'Choose Steam Glass in Steam, under Millennium, Themes.' }
    else { [IO.File]::WriteAllText($config, $new) }
    if ($open) { Start-Process "$steam\steam.exe" }
}
# Turned off in Steam, it stays off.
$saved = if (Test-Path "$app\settings.txt") { -split (Get-Content "$app\settings.txt" -Raw) }
if (-not $saved -or $saved[4] -ne '0') { Set-ItemProperty $run 'Steam Glass' "`"$app\steam-glass.exe`" --stay" }
Start-Process "$app\steam-glass.exe" -ArgumentList '--stay' -WorkingDirectory $app
Write-Host 'Steam Glass is installed and running.'
