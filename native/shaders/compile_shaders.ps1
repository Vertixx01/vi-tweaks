param(
    [Parameter(Mandatory = $true)][string]$HlslPath,
    [Parameter(Mandatory = $true)][string]$OutHeader
)
$ErrorActionPreference = 'Stop'

$dxc = $env:DXC
if (-not $dxc -or -not (Test-Path $dxc)) {
    $kits = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\dxc.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1
    if ($kits) { $dxc = $kits.FullName }
}
if (-not $dxc -or -not (Test-Path $dxc)) {
    $cmd = Get-Command dxc.exe -ErrorAction SilentlyContinue
    if ($cmd) { $dxc = $cmd.Source }
}
if (-not $dxc) { throw "dxc.exe not found in Windows Kits or PATH." }

$tmpDir = Split-Path -Parent $OutHeader
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null
$vsBin = Join-Path $tmpDir "vitweaks_vs.cso"
$psBin = Join-Path $tmpDir "vitweaks_ps.cso"

& $dxc -T vs_6_6 -E VSMain -Qstrip_reflect -Qstrip_debug -Fo $vsBin $HlslPath
if ($LASTEXITCODE -ne 0) { throw "dxc VSMain compilation failed" }

& $dxc -T ps_6_6 -E PSMain -Qstrip_reflect -Qstrip_debug -Fo $psBin $HlslPath
if ($LASTEXITCODE -ne 0) { throw "dxc PSMain compilation failed" }

function Format-ByteArray([string]$SymName, [byte[]]$Bytes) {
    $sb = [System.Text.StringBuilder]::new()
    [void]$sb.AppendLine("static constexpr uint8_t ${SymName}[] = {")
    for ($i = 0; $i -lt $Bytes.Length; $i += 16) {
        $end = [Math]::Min($i + 15, $Bytes.Length - 1)
        $line = ($Bytes[$i..$end] | ForEach-Object { "0x{0:X2}" -f $_ }) -join ", "
        [void]$sb.AppendLine("    $line,")
    }
    [void]$sb.AppendLine("};")
    return $sb.ToString()
}

$vsBytes = [System.IO.File]::ReadAllBytes($vsBin)
$psBytes = [System.IO.File]::ReadAllBytes($psBin)

$out = [System.Text.StringBuilder]::new()
[void]$out.AppendLine("#pragma once")
[void]$out.AppendLine("#include <cstdint>")
[void]$out.AppendLine("#include <cstddef>")
[void]$out.AppendLine("")
[void]$out.AppendLine("namespace vitweaks::shaders {")
[void]$out.Append((Format-ByteArray "kPostVsDxil" $vsBytes))
[void]$out.AppendLine("")
[void]$out.Append((Format-ByteArray "kPostPsDxil" $psBytes))
[void]$out.AppendLine("} // namespace vitweaks::shaders")

[System.IO.File]::WriteAllText($OutHeader, $out.ToString(), [System.Text.Encoding]::UTF8)
Write-Host "Generated $OutHeader (VS=$($vsBytes.Length) B, PS=$($psBytes.Length) B)"
