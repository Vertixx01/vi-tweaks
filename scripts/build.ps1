<#
.SYNOPSIS
Builds VI Tweaks and puts the finished program in out\VI Tweaks.
.PARAMETER Zip
Also makes out\VI-Tweaks-<version>-win64.zip and its SHA-256.
.PARAMETER Clean
Deletes the target folder afterwards. It is only a cache, but the next build starts from nothing.
#>
[CmdletBinding()]
param([switch]$Zip, [switch]$Clean)
$ErrorActionPreference = 'Stop'
$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
function Invoke-Step([string]$What, [scriptblock]$Run) {
    Write-Host "== $What"
    & $Run
    if ($LASTEXITCODE -ne 0) { throw "$What failed (exit code $LASTEXITCODE)." }
}
Push-Location -LiteralPath $repo
try {
    Invoke-Step 'Packages' { bun install --frozen-lockfile }
    # Before the app: its build copies the library beside the program.
    Invoke-Step 'Native library, setup' { cmake -S native -B native/build -A x64 }
    Invoke-Step 'Native library' { cmake --build native/build --config Release }
    Invoke-Step 'App' { bun run tauri build --no-bundle }

    $out = Join-Path $repo 'out\VI Tweaks'
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    Copy-Item target\release\vi-tweaks.exe, native\build\Release\VITweaksHook.asi, LICENSE -Destination $out -Force
    $shadersOut = Join-Path $out 'shaders\replace'
    if (Test-Path -LiteralPath $shadersOut) { Remove-Item -LiteralPath $shadersOut -Recurse -Force }
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $shadersOut) | Out-Null
    Copy-Item -LiteralPath (Join-Path $repo 'shaders\replace') -Destination $shadersOut -Recurse -Force
    if (-not (Get-ChildItem -LiteralPath $shadersOut -Filter *.hlsl -File -ErrorAction SilentlyContinue)) {
        throw "Bundled HLSL shaders were not copied to $shadersOut."
    }
    if ($Zip) {
        $version = (Get-Content -Raw src-tauri\tauri.conf.json | ConvertFrom-Json).version
        $file = Join-Path $repo "out\VI-Tweaks-$version-win64.zip"
        Compress-Archive -LiteralPath $out -DestinationPath $file -Force
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $archive = [System.IO.Compression.ZipFile]::OpenRead($file)
        try {
            $entries = $archive.Entries.FullName | ForEach-Object { $_.Replace('\', '/') }
            foreach ($req in @('VI Tweaks/vi-tweaks.exe', 'VI Tweaks/VITweaksHook.asi', 'VI Tweaks/shaders/replace/README.md')) {
                if ($entries -notcontains $req) { throw "Release archive is missing $req" }
            }
        } finally {
            $archive.Dispose()
        }
        "$((Get-FileHash $file -Algorithm SHA256).Hash.ToLower())  $(Split-Path -Leaf $file)" | Set-Content "$file.sha256"
    }
    if ($Clean) { Remove-Item -LiteralPath (Join-Path $repo 'target') -Recurse -Force }
    Write-Host "Built $out"
} finally { Pop-Location }
