# Development build that follows the source: every saved change is compiled,
# then the running window is replaced. When a change does not compile, the
# window that works stays open and the errors are shown here.
#
#   powershell -ExecutionPolicy Bypass -File scripts\dev.ps1
#
# The build keeps its own data folder. It does not see the Spotify desktop
# session or an installed Rustify, so it asks you to sign in once.
$ErrorActionPreference = 'Stop'
# wgpu's debug mode turns off shader optimisation, and Direct3D then refuses the
# glass shader. Run the renderer the way a release does.
$env:WGPU_DEBUG = '0'
$env:WGPU_VALIDATION = '0'
$root = Split-Path -Parent $PSScriptRoot
$data = Join-Path (Split-Path -Parent $root) '.dev-data'
$run = Join-Path $root 'target\dev-run'
$built = Join-Path $root 'target\debug\Rustify.exe'
New-Item -ItemType Directory -Force $data, $run | Out-Null

function Get-Stamp {
    $files = Get-ChildItem -Recurse -File (Join-Path $root 'crates'), (Join-Path $root 'vendor'), (Join-Path $root 'assets')
    $files += Get-Item (Join-Path $root 'Cargo.toml'), (Join-Path $root 'Cargo.lock')
    $last = ($files | Measure-Object -Property LastWriteTimeUtc -Maximum).Maximum.Ticks
    "$last/$($files.Count)"
}

function Write-Step($text, $color) {
    Write-Host "[$(Get-Date -Format HH:mm:ss)] $text" -ForegroundColor $color
}

# Windows locks a running exe, so each build runs from a copy of its own.
function Start-Build($old) {
    Get-ChildItem $run -Filter 'Rustify-dev-*.exe' | ForEach-Object {
        try { Remove-Item $_.FullName -ErrorAction Stop } catch { }
    }
    $exe = Join-Path $run "Rustify-dev-$(Get-Date -Format HHmmss).exe"
    Copy-Item $built $exe
    $before = $env:LOCALAPPDATA
    $env:LOCALAPPDATA = $data
    # The new process asks the old one to close, so playback state is saved.
    try { $app = Start-Process $exe -ArgumentList '--replace-instance' -NoNewWindow -PassThru }
    finally { $env:LOCALAPPDATA = $before }
    if ($old -and -not $old.WaitForExit(9000)) { $old.Kill() }
    $app
}

$app = $null
$seen = ''
Push-Location $root
try {
    while ($true) {
        $stamp = Get-Stamp
        if ($stamp -ne $seen) {
            # Wait until a burst of saves is over.
            do { $settled = $stamp; Start-Sleep -Milliseconds 700; $stamp = Get-Stamp } while ($stamp -ne $settled)
            $seen = $stamp
            Write-Step 'Change found, building...' Cyan
            $clock = [Diagnostics.Stopwatch]::StartNew()
            & cargo build --locked -p rustify --bin Rustify
            if ($LASTEXITCODE -eq 0) {
                $app = Start-Build $app
                Write-Step "Running (built in $([math]::Round($clock.Elapsed.TotalSeconds, 1)) s). Watching for changes, Ctrl+C to stop." Green
            } else {
                Write-Step 'This change does not compile. The previous window stays open.' Red
            }
        }
        if ($app -and $app.HasExited) {
            Write-Step 'The app has closed. The next change opens it again.' Yellow
            $app = $null
        }
        Start-Sleep -Milliseconds 800
    }
} finally {
    if ($app -and -not $app.HasExited) { $app.Kill() }
    Pop-Location
}
