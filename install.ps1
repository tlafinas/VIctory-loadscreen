<#
.SYNOPSIS
  Adds the loading-screen mod to a VIctory source tree (any fork), or takes it out again.
.EXAMPLE
  .\install.ps1 -Victory D:\VIctory-NVIDIA
  .\install.ps1 -Victory D:\VIctory-NVIDIA -Uninstall
.NOTES
  -Victory is the folder with Cargo.toml and crates\. Rebuild VIctory afterwards.
  Every line the mod adds ends in "// loadscreen-mod", so -Uninstall (or git) takes it out cleanly.
#>
param(
    [Parameter(Mandatory = $true)][string]$Victory,
    [switch]$Uninstall
)
$ErrorActionPreference = 'Stop'
$tag = '// loadscreen-mod'
$gpu = Join-Path $Victory 'crates\victory-gpu\src'
$texture = Join-Path $gpu 'texture.rs'
$lib = Join-Path $gpu 'lib.rs'
if (-not (Test-Path $texture) -or -not (Test-Path $lib)) {
    throw "No crates\victory-gpu\src\texture.rs under '$Victory'. Point -Victory at the folder with Cargo.toml."
}

function Read-Lines($path) {
    $text = [IO.File]::ReadAllText($path)
    $nl = if ($text.Contains("`r`n")) { "`r`n" } else { "`n" }
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.AddRange([string[]]($text -split "\r?\n"))
    return @{ Lines = $lines; NL = $nl }
}
function Write-Lines($path, $doc) {
    [IO.File]::WriteAllText($path, ($doc.Lines -join $doc.NL), (New-Object Text.UTF8Encoding $false))
}
function Remove-Tagged($path) {
    $doc = Read-Lines $path
    $n = $doc.Lines.RemoveAll([Predicate[string]] { param($l) $l.TrimEnd().EndsWith($tag) })
    if ($n) { Write-Lines $path $doc }
    return $n
}

if ($Uninstall) {
    $n = (Remove-Tagged $texture) + (Remove-Tagged $lib)
    Remove-Item (Join-Path $gpu 'texmod.rs') -ErrorAction SilentlyContinue
    "Removed $n lines and texmod.rs. Rebuild VIctory."
    return
}

$tex = Read-Lines $texture
if (@($tex.Lines | Where-Object { $_.Contains('crate::texmod::') -and -not $_.TrimEnd().EndsWith($tag) }).Count) {
    throw "texture.rs already calls crate::texmod without the '$tag' tag (an older texture mod). Take that out first (git checkout the file)."
}
[void](Remove-Tagged $texture); [void](Remove-Tagged $lib)
$tex = Read-Lines $texture
$L = $tex.Lines

$start = -1
for ($i = 0; $i -lt $L.Count; $i++) { if ($L[$i] -match '^\s*fn detile\(&self, tiled: &\[u8\]\)') { $start = $i; break } }
if ($start -lt 0) { throw "No 'fn detile(&self, tiled: &[u8])' in texture.rs: this fork's texture upload is too different." }
$for = -1
for ($i = $start; $i -lt $L.Count; $i++) { if ($L[$i] -match '^(\s*)for \(i, ') { $for = $i; $indentFor = $Matches[1]; break } }
$warn = -1
for ($i = $for; $i -ge 0 -and $i -lt $L.Count; $i++) { if ($L[$i].Contains('"texture not detiled"')) { $warn = $i; break } }
$close = -1
if ($warn -ge 0) {
    for ($i = $warn + 1; $i -lt [Math]::Min($L.Count, $warn + 6); $i++) { if ($L[$i] -match '^(\s*)\}\s*$') { $close = $i; $indentHook = $Matches[1]; break } }
}
if ($for -lt 0 -or $close -lt 0) { throw "Could not find the subresource loop in detile(): this fork's texture upload is too different." }

$L.Insert($close + 1, "$indentHook" + "crate::texmod::hook(&mut loadscreen_rep, mip, slice, linear, pitch, f.Width, f.Height, f.Format.0 as u32); $tag")
$L.Insert($for, "$indentFor" + "let mut loadscreen_rep: Option<crate::texmod::Rep> = None; $tag")
Write-Lines $texture $tex

$lb = Read-Lines $lib
$at = -1
for ($i = 0; $i -lt $lb.Lines.Count; $i++) {
    if ($lb.Lines[$i] -match '^(pub(\(crate\))? )?mod \w+;' -and ($i -eq 0 -or -not $lb.Lines[$i - 1].TrimStart().StartsWith('#['))) { $at = $i; break }
}
if ($at -lt 0) { throw 'No module list in lib.rs.' }
$lb.Lines.Insert($at, "mod texmod; $tag")
Write-Lines $lib $lb

Copy-Item (Join-Path $PSScriptRoot 'texmod.rs') (Join-Path $gpu 'texmod.rs') -Force
"Installed into $Victory. Rebuild VIctory (cargo build --release -p victory), then put pictures in a 'loadscreens' folder in $Victory."
