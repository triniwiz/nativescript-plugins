#Requires -Version 5.1
<#
.SYNOPSIS
    Audits the DLL imports of webrtc.node (and the DLLs shipped beside it) for the NativeScript
    Xbox host. Windows front end for audit_imports.py.

.DESCRIPTION
    Runs audit_imports.py (stdlib-only Python; parses the PE import and delay-import tables itself)
    with the first Python it finds: $env:PYTHON, the py launcher, python3, python, or depot_tools'
    python3.bat. All arguments are passed through, so see `audit-imports.ps1 --help`.

    Without any Python it falls back to `dumpbin /dependents` (from Visual Studio) and checks DLL
    names only, against the same deny list (read out of audit_imports.py). That fallback can't see
    individual functions, the UWP API list, baselines or the CRT rules: install Python for the real
    audit.

    Exit code: 0 clean, 1 a FAIL, 2 usage/parse error (same as audit_imports.py).

.EXAMPLE
    .\audit-imports.ps1 ..\..\..\platforms\xbox\x64 --baseline C:\src\windows-runtime\xbox\package\framework\host

.EXAMPLE
    .\audit-imports.ps1 --check-lib C:\wx\xbox-x64-release\lib\webrtc.lib
#>
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script = Join-Path $PSScriptRoot 'audit_imports.py'
$passThru = @($args)

function Find-Python {
    $candidates = @()
    if ($env:PYTHON) { $candidates += , @($env:PYTHON) }
    $candidates += , @('py', '-3')
    $candidates += , @('python3')
    $candidates += , @('python')
    $candidates += , @('python3.bat')
    foreach ($c in $candidates) {
        $exe = $c[0]
        if (-not (Get-Command $exe -ErrorAction SilentlyContinue)) { continue }
        $old = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            $v = & $exe @($c | Select-Object -Skip 1) -c 'import sys; print(sys.version_info[0])' 2>$null
        } finally {
            $ErrorActionPreference = $old
        }
        if ($LASTEXITCODE -eq 0 -and "$v".Trim() -eq '3') { return , $c }
    }
    return $null
}

$py = Find-Python
if ($py) {
    # -I: isolated mode, so nothing next to the audited files can shadow a stdlib module.
    & $py[0] @($py | Select-Object -Skip 1) -I $script @passThru
    exit $LASTEXITCODE
}

Write-Warning 'No Python 3 found: falling back to a DLL-level check with dumpbin (no per-function, UWP-list, CRT or baseline checks).'
if ($passThru -contains '--check-lib') { Write-Error '--check-lib needs Python.'; exit 2 }

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$dumpbin = $null
if (Test-Path $vswhere) {
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($vs) {
        $dumpbin = Get-ChildItem (Join-Path $vs 'VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe') -ErrorAction SilentlyContinue |
            Sort-Object FullName | Select-Object -Last 1 -ExpandProperty FullName
    }
}
if (-not $dumpbin) { Write-Error 'Neither Python 3 nor dumpbin.exe (Visual Studio C++ tools) was found.'; exit 2 }

# The deny list lives in audit_imports.py (DENY_DLLS); read its keys rather than duplicate them.
$source = Get-Content -Raw -LiteralPath $script
$block = [regex]::Match($source, '(?s)DENY_DLLS = \{(.*?)\n\}').Groups[1].Value
$deny = @{}
foreach ($m in [regex]::Matches($block, '(?m)^\s+"([A-Za-z0-9_.\-]+\.(?:dll|drv))":')) { $deny[$m.Groups[1].Value.ToLowerInvariant()] = $true }
if ($deny.Count -eq 0) { Write-Error "Could not read DENY_DLLS from $script"; exit 2 }

$files = @()
foreach ($p in $passThru) {
    if ($p -like '--*') { continue }
    if (Test-Path $p -PathType Container) {
        $files += Get-ChildItem $p -Recurse -File | Where-Object { $_.Extension -in '.node', '.dll', '.exe' } | ForEach-Object FullName
    } elseif (Test-Path $p) {
        $files += (Resolve-Path $p).Path
    }
}
if (-not $files) { Write-Error 'No .node/.dll/.exe files given.'; exit 2 }

$failed = $false
foreach ($f in $files) {
    Write-Host ('=' * 78)
    Write-Host $f
    $section = $null
    foreach ($line in (& $dumpbin /nologo /dependents $f)) {
        if ($line -match 'following dependencies') { $section = 'static'; continue }
        if ($line -match 'following delay load dependencies') { $section = 'delay'; continue }
        if ($line -match 'Summary') { $section = $null; continue }
        $name = $line.Trim()
        if (-not $section -or $name -notmatch '\.(dll|drv)$') { continue }
        $lower = $name.ToLowerInvariant()
        if ($deny.ContainsKey($lower)) {
            if ($section -eq 'static') { Write-Host "  FAIL  $name (deny-listed)"; $failed = $true }
            else { Write-Host "  WARN  $name [delay-load] (deny-listed; fails when called)" }
        } else {
            Write-Host "  ok    $name$(if ($section -eq 'delay') { ' [delay-load]' })"
        }
    }
}
Write-Host ''
if ($failed) { Write-Host 'result: FAIL'; exit 1 }
Write-Host 'result: OK (DLL names only)'
exit 0
