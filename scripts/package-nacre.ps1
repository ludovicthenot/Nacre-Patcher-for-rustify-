# Makes the launcher of Nacre Patcher out of an optimised build. It is the
# patched app with a tail: the SHA-256 of the app, then a name. The launcher
# checks that sum before it changes anything.
#
#   powershell -ExecutionPolicy Bypass -File scripts\package-nacre.ps1
param([switch]$NoBuild)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
if (-not $NoBuild) {
    # Without this the app would carry the folders of this computer, and with
    # them the name of its user.
    $cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
    $flags = @("--remap-path-prefix=$env:USERPROFILE=home", "--remap-path-prefix=$rustup=rustup", "--remap-path-prefix=$cargo=cargo",
        "--remap-path-prefix=$root=nacre", '-Clink-arg=/PDBALTPATH:%_PDB%')
    $before = $env:CARGO_ENCODED_RUSTFLAGS
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
    Push-Location $root
    try { & cargo build --release --locked -p rustify --bin Rustify } finally { Pop-Location; $env:CARGO_ENCODED_RUSTFLAGS = $before }
    if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
}
$app = Join-Path $root 'target\release\Rustify.exe'
$version = (Select-String 'VERSION: &str = "([^"]+)"' "$root/crates/rustify/src/nacre.rs").Matches[0].Groups[1].Value
$out = New-Item -ItemType Directory -Force -Path "$root/dist/nacre"
$launcher = Join-Path $out 'Nacre Patcher.exe'
$bytes = [IO.File]::ReadAllBytes($app)
if ($env:USERNAME.Length -gt 3 -and [Text.Encoding]::GetEncoding(28591).GetString($bytes).Contains("\Users\$env:USERNAME\")) {
    throw 'The app contains a folder of this user.'
}
$sum = [Security.Cryptography.SHA256]::Create().ComputeHash($bytes)
$file = [IO.File]::Create($launcher)
try {
    $file.Write($bytes, 0, $bytes.Length)
    $file.Write($sum, 0, $sum.Length)
    $name = [Text.Encoding]::ASCII.GetBytes('Nacre.Launcher.1')
    $file.Write($name, 0, $name.Length)
} finally { $file.Close() }
# The launcher deletes itself after the tour. The archive stays, and is what to
# pass on.
$archive = Join-Path $out 'Nacre Patcher.zip'
# A virus scanner may still be reading the file that was just written.
for ($try = 1; ; $try++) {
    try { Compress-Archive -Path $launcher -DestinationPath $archive -Force -ErrorAction Stop; break }
    catch { if ($try -ge 10) { throw }; Start-Sleep -Seconds 3 }
}
Write-Host "Nacre Patcher $version"
Get-Item $launcher, $archive
