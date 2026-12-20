# Sets ReuzPlay's version everywhere it's written (Cargo.toml's workspace, app/tauri.conf.json, ui/package.json) and
# starts its section in CHANGELOG.md if there isn't one. app/tests/version.rs checks they agree.
#
#   powershell -ExecutionPolicy Bypass -File tools/release/version.ps1 1.0.1
#
# Then fill in the changelog, commit, tag and push the tag: .github/workflows/release.yml builds and publishes it.
param([Parameter(Mandatory = $true)][string]$Version)

$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$') { throw "Not a version: $Version (like 1.0.1)" }
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$utf8 = New-Object System.Text.UTF8Encoding $false

function Set-Text([string]$Path, [string]$Pattern, [string]$Replacement) {
  $file = Join-Path $root $Path
  $text = [IO.File]::ReadAllText($file)
  $rx = New-Object regex $Pattern, 'Multiline'
  if (-not $rx.IsMatch($text)) { throw "$Path`: no version line found" }
  $new = $rx.Replace($text, $Replacement, 1)
  [IO.File]::WriteAllText($file, $new, $utf8)
}

Set-Text 'Cargo.toml' '^version = "[^"]+"' "version = `"$Version`""
Set-Text 'app/tauri.conf.json' '^  "version": "[^"]+"' "  `"version`": `"$Version`""
Set-Text 'ui/package.json' '^  "version": "[^"]+"' "  `"version`": `"$Version`""

$changelog = Join-Path $root 'CHANGELOG.md'
$text = [IO.File]::ReadAllText($changelog)
if ($text -notmatch "(?m)^## $([regex]::Escape($Version))( |$)") {
  $date = Get-Date -Format 'yyyy-MM-dd'
  $text = ([regex]'(?m)^## ').Replace($text, "## $Version ($date)`n- `n`n## ", 1)
  [IO.File]::WriteAllText($changelog, $text, $utf8)
  Write-Host "CHANGELOG.md: added a section for $Version, fill it in."
}
Write-Host "ReuzPlay $Version. Next: cargo update -w; commit; git tag v$Version; git push origin v$Version"
