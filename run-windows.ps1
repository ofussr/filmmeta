$ErrorActionPreference = "Stop"
$Root = $PSScriptRoot
$Rune = Join-Path $Root ".local-rune\rune"
$Revision = "bb99a1ea253fa0add45eab271824c274a85e4ca9"
function Invoke-Checked {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with exit code $LASTEXITCODE" }
}
if (!(Test-Path (Join-Path $Rune ".git"))) {
    if (Test-Path $Rune) { throw "Rune path exists but is not a Git checkout: $Rune" }
    New-Item -ItemType Directory -Force -Path (Split-Path $Rune) | Out-Null
    $Staging = "$Rune-bootstrap-$PID"
    if (Test-Path $Staging) { throw "Bootstrap staging path already exists: $Staging" }
    try {
        Invoke-Checked git @("init", $Staging)
        Invoke-Checked git @("-C", $Staging, "remote", "add", "origin", "https://github.com/anomalyco/rune")
        Invoke-Checked git @("-C", $Staging, "fetch", "--depth", "1", "origin", $Revision)
        Invoke-Checked git @("-C", $Staging, "checkout", "--detach", "FETCH_HEAD")
        Move-Item -LiteralPath $Staging -Destination $Rune
    } finally {
        if (Test-Path $Staging) { Remove-Item -LiteralPath $Staging -Recurse -Force }
    }
}
$Head = & git -C $Rune rev-parse HEAD
if ($LASTEXITCODE -ne 0 -or $Head.Trim() -ne $Revision) { throw "Rune checkout must use $Revision; not changing existing checkout." }
Push-Location (Join-Path $Root "rust-tauri")
try {
    Invoke-Checked cargo @("+1.101.0-x86_64-pc-windows-msvc", "run", "--locked", "-p", "filmmeta-rune")
} finally { Pop-Location }
