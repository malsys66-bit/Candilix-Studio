# Installs the finished program on Windows, opens it, makes a sound with it and removes it again.
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { Write-Output "Screen size stays: $_" }
$msi = (Get-ChildItem dist/*.msi)[0].FullName
$r = Start-Process msiexec -Wait -PassThru -ArgumentList "/i", "`"$msi`"", "/qn", "/l*v", "$env:RUNNER_TEMP\setup.log"
if ($r.ExitCode -ne 0) { Get-Content "$env:RUNNER_TEMP\setup.log" -Tail 60; throw "Setup ended with $($r.ExitCode)" }
$exe = "$env:LOCALAPPDATA\Programs\Candilix Studio\CandilixStudio.exe"
Get-ChildItem (Split-Path $exe) | ForEach-Object { Write-Output "Installed: $($_.Name) $($_.Length)" }
Write-Output "Start menu: $(Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Candilix Studio.lnk")  Desktop: $(Test-Path "$([Environment]::GetFolderPath('Desktop'))\Candilix Studio.lnk")"
(Get-Item $exe).VersionInfo | Format-List ProductName, FileDescription, CompanyName, ProductVersion | Out-String | Write-Output

$said = "$env:RUNNER_TEMP\said.txt"
$p = Start-Process $exe -PassThru -RedirectStandardError $said
function Shot($name) {
    $area = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object Drawing.Bitmap $area.Width, $area.Height
    [Drawing.Graphics]::FromImage($b).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
    $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg)
    $t = [Convert]::ToBase64String($m.ToArray())
    for ($i = 0; $i -lt $t.Length; $i += 4000) { Write-Output ("PICTURE-${name}:" + $t.Substring($i, [Math]::Min(4000, $t.Length - $i))) }
}
Start-Sleep -Milliseconds 1100; Shot "1"
for ($i = 0; $i -lt 30 -and -not $p.HasExited; $i++) { Start-Sleep 1; $p.Refresh(); if ($p.MainWindowTitle) { break } }
Start-Sleep 12; $p.Refresh(); Write-Output "Window: $($p.MainWindowTitle)"; Shot "2"
if ($p.HasExited) { throw "It closed by itself, code $($p.ExitCode)" }
[void]$p.CloseMainWindow(); if (-not $p.WaitForExit(15000)) { Write-Output "Still open, stopping it"; Stop-Process $p -Force }
# The real list of versions, read from the internet
$update = @(Get-Content $said | Select-String "is the newest version|is available")
if ($update.Count -eq 0) { Get-Content $said; throw "The list of versions was not read" }
Write-Output "Update check: $($update[0].Line)"
if (Test-Path tools/candilix/demo) {
  Get-ChildItem tools/candilix/demo/*.candilix | ForEach-Object {
    $wav = "$env:RUNNER_TEMP\$($_.BaseName).wav"
    $r = Start-Process $exe -Wait -PassThru -ArgumentList "--render", "`"$($_.FullName)`"", "`"$wav`"", "--seconds", "20"
    $bytes = [IO.File]::ReadAllBytes($wav); $loud = 0; for ($i = 1000; $i -lt $bytes.Length; $i += 97) { if ($bytes[$i] -ne 0) { $loud++ } }
    Write-Output "Rendered $($_.Name): code $($r.ExitCode), $($bytes.Length) bytes, $loud non-silent samples"
    if ($loud -lt 100) { throw "The demo song is silent" }
  }
}
$r = Start-Process msiexec -Wait -PassThru -ArgumentList "/x", "`"$msi`"", "/qn"
Write-Output "Removed: code $($r.ExitCode), program still there: $(Test-Path $exe)"
exit 0
