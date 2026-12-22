# SPDX-License-Identifier: GPL-3.0-only
# Installs MISH Effects for this person the way the installer does by itself, checks the
# Start menu, the desktop shortcut and what opens .mish files, uses the programs without
# the FFmpeg they were built with, and removes everything again.
# usage: scripts/package-smoke-windows.ps1 <setup.exe> <clip.mp4>
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Clip)
$ErrorActionPreference = 'Stop'
$app = Join-Path $env:LOCALAPPDATA 'Programs\MISH Effects'
$menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'MISH Effects.lnk'
$desk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'MISH Effects.lnk'
$type = 'HKCU:\Software\Classes\MISHEffects.Project'
$ext = 'HKCU:\Software\Classes\.mish'
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F0B7C1E-52D4-4B0F-9D0A-3E1C8A7B5D26}_is1'
$places = $app, $menu, $desk, $type, $ext, $entry
$out = 'out\package-smoke'
New-Item -ItemType Directory -Force $out | Out-Null

function Check([bool]$ok, [string]$what) { if (-not $ok) { throw $what } }
function Run([string]$exe, [string[]]$arguments, [int]$seconds = 120) {
    # Start-Process joins the arguments as they are, so paths with spaces need quotes.
    $quoted = $arguments | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }
    $name = Split-Path -Leaf $exe
    Write-Host "$(Get-Date -Format HH:mm:ss) $name $quoted"
    $p = Start-Process -PassThru -NoNewWindow -FilePath $exe -ArgumentList $quoted
    # The handle has to be taken while it runs, or there is no exit code.
    $null = $p.Handle
    if (-not $p.WaitForExit($seconds * 1000)) {
        # What it waits for, then the end of it and of everything it started: a child left
        # behind keeps the output open, and the step would not end either.
        $p.Refresh()
        Write-Host "$name hangs; processor time $($p.TotalProcessorTime), threads:"
        $p.Threads | Group-Object ThreadState, WaitReason | ForEach-Object { Write-Host "  $($_.Count) x $($_.Name)" }
        & "$env:SystemRoot\System32\taskkill.exe" /T /F /PID $p.Id | Out-Host
        throw "$name did not end in $seconds seconds"
    }
    Check ($p.ExitCode -eq 0) "$name ended with $($p.ExitCode)"
}

foreach ($p in $places) { Check (-not (Test-Path -LiteralPath $p)) "$p is there already" }
$quiet = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER'
$log = Join-Path (Resolve-Path $out) 'install.log'
Run (Resolve-Path $Setup).Path ($quiet + '/TASKS=desktopicon' + "/LOG=$log")
try {
    foreach ($p in $places) { Check (Test-Path -LiteralPath $p) "not installed: $p" }
    $shell = New-Object -ComObject WScript.Shell
    foreach ($l in $menu, $desk) {
        Check ($shell.CreateShortcut($l).TargetPath -eq "$app\mish.exe") "$l leads elsewhere"
    }
    Check ((Get-Item -LiteralPath $ext).GetValue('') -eq 'MISHEffects.Project') 'the type of .mish files'
    $open = (Get-Item -LiteralPath "$type\shell\open\command").GetValue('')
    Check ($open -eq "`"$app\mish.exe`" `"%1`"") "a project opens with $open"
    Check (Test-Path -LiteralPath "$app\licenses\LICENSE.txt") 'no license'

    # Whatever the machine has of FFmpeg is out of reach.
    $path = $env:PATH
    $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
    Remove-Item Env:MISH_MEDIA_HELPER -ErrorAction SilentlyContinue
    try {
        Run "$app\mish-cli.exe" 'probe', '--file', $Clip
        Run "$app\mish-cli.exe" 'render', '--project', 'examples\compositing.mish', '--comp', 'Main', '--frame', '0', '--out', "$out\frame.png"
        # Several times: what goes wrong while a window opens or closes does so now and then.
        for ($i = 0; $i -lt 5; $i++) {
            Run "$app\mish.exe" 'examples\compositing.mish', '--screenshot', "$out\window.png" 60
        }
    } finally { $env:PATH = $path }
    foreach ($f in 'frame.png', 'window.png') { Check ((Get-Item "$out\$f").Length -gt 0) "$f is empty" }

    # Again over itself, as an update does.
    Run (Resolve-Path $Setup).Path $quiet
    Check (Test-Path -LiteralPath "$app\mish.exe") 'gone after an update'
} finally {
    Run "$app\unins000.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
    # The remover goes on from a copy of itself.
    for ($i = 0; $i -lt 60 -and (Test-Path -LiteralPath $app); $i++) { Start-Sleep -Milliseconds 500 }
}
foreach ($p in $places) { Check (-not (Test-Path -LiteralPath $p)) "left behind: $p" }
Write-Output 'Windows package: installed, used and removed'
