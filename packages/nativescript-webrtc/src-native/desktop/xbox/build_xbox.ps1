#Requires -Version 5.1
<#
.SYNOPSIS
    Builds Google libwebrtc for the NativeScript Xbox host (UWP app container, x64) at the revision
    LiveKit's webrtc-sys 0.4.0 uses, laid out like LiveKit's prebuilt so webrtc-sys can link it
    through LK_CUSTOM_WEBRTC.

.DESCRIPTION
    Same pipeline as LiveKit's webrtc-sys/libwebrtc/build_windows.cmd (tag webrtc-a6e4448), plus:
      * the WebRTC checkout is pinned to the exact commit (LiveKit's .gclient tracks the moving
        m150_release branch);
      * LiveKit's four Windows patches are taken from the webrtc-sys crate in the Cargo registry
        (or downloaded at the pinned rust-sdks commit) and SHA-256 checked;
      * four patches from .\patches: stdlib TaskQueue (no USER32 message loop), null desktop
        capture, /MD (dynamic CRT) for a non-component build, and a fix for newer MSVC STLs;
      * Xbox gn args (see README.md for the reason behind each);
      * post-build checks: the ninja files carry the expected defines and webrtc.lib is /MD only.

    Output (-OutDir, default <WorkDir>\xbox-x64-release), the layout webrtc-sys expects:
        include\...            every *.h / *.inc of the checkout (incl. the generated ones)
        lib\webrtc.lib
        webrtc.ninja           webrtc-sys reads the -D defines on its first line
        desktop_capture.ninja  likewise (merged into the same define set)
        args.gn
        LICENSE.md
        xbox-build.json        pins, patch hashes and toolchain versions of this build

    Needs Windows 10/11 x64, Visual Studio 2022 or 2026 with "Desktop development with C++", the
    Windows SDK 10.0.26100 (with Debugging Tools for Windows), git, and ~40 GB of disk.

.EXAMPLE
    .\build_xbox.ps1 -WorkDir C:\wx
    $env:LK_CUSTOM_WEBRTC = 'C:\wx\xbox-x64-release'
#>
[CmdletBinding()]
param(
    # Checkout + build directory. Keep it short (C:\wx): Chromium paths are deep.
    [string]$WorkDir = 'C:\wx',
    # Where the LK_CUSTOM_WEBRTC directory is written. Default: <WorkDir>\xbox-x64-release.
    [string]$OutDir,
    # A directory holding LiveKit's libwebrtc scripts (must contain patches\). Default: the
    # webrtc-sys-<WebrtcSysVersion> crate in the Cargo registry, else a download at the pin.
    [string]$LiveKitDir,
    # Re-sync an existing checkout (discards local changes, including applied patches).
    [switch]$Resync,
    # gclient sync with full history (LiveKit's Windows script does this) instead of --no-history.
    [switch]$FullHistory,
    # Delete the gn output directory first.
    [switch]$Clean,
    # Skip the SHA-256 check of LiveKit's patches (only if you deliberately use other ones).
    [switch]$NoVerifyPatches,
    # ninja -j (0 = ninja's default).
    [int]$Jobs = 0
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# ---------------------------------------------------------------------------------------------
# Pins. Bump all of them together with the libwebrtc / webrtc-sys crates.
# ---------------------------------------------------------------------------------------------
$WebrtcSysVersion = '0.4.0'                                        # crates.io webrtc-sys
$LiveKitTag       = 'webrtc-a6e4448'                               # webrtc-sys-build WEBRTC_TAG
$LiveKitSdkCommit = 'ae1248c55a7c42d5f0abc403f87a3b35e1ef3bb6'     # livekit/rust-sdks @ that tag
$WebrtcRepo       = 'https://github.com/livekit/libwebrtc.git'     # was webrtc-sdk/webrtc
$WebrtcCommit     = 'a6e44487fb2a1bf9d6e741fe25cb21d21d478215'     # the "a6e4448" in the tag
# LiveKit's build_windows.cmd applies exactly these, in this order.
$LiveKitPatches = [ordered]@{
    'add_licenses'                          = '3744d07bce56a3cc281f70196ad52513b6395d353a73d2de97f2de616bc27625'
    'add_deps'                              = '18e1ae287a06ef07b3b587366a34a5bc450fe07d5bc631e4974e6be126ab038c'
    'ssl_verify_callback_with_native_handle' = '55042fe99107439e88e56cddec4f5caf8c8a92e72f2e035ac8e37d52aaecb20c'
    'external_audio_source'                 = 'bda540981b17d38bf8be1b256c1ed862880a140a834162b914cdc376cb5a4abc'
}
$XboxSrcPatches   = @('0001-xbox-stdlib-task-queue.patch', '0002-xbox-null-desktop-capture.patch', '0003-msvc-optional-nested-default-init.patch', '0004-win-socket-server-wakeup-starvation.patch')
$XboxBuildPatches = @('0001-win-dynamic-crt.patch')
$HostCrtVersion   = [version]'14.52.37029.0'  # msvcp140.dll the Xbox host ships (Dec 2026)

# The gn args. Rationale for each line: README.md, "gn args".
$GnArgs = @'
target_os = "win"
target_cpu = "x64"
is_debug = false
is_component_build = false
is_official_build = false
is_clang = true
symbol_level = 0
enable_iterator_debugging = false
treat_warnings_as_errors = false
use_custom_libcxx = false
win_use_dynamic_crt = true
rtc_win_xbox = true
rtc_enable_win_wgc = true
rtc_include_internal_audio_device = true
rtc_use_dummy_audio_file_devices = true
rtc_libvpx_build_vp9 = true
enable_libaom = true
rtc_use_h264 = true
ffmpeg_branding = "Chrome"
rtc_enable_protobuf = false
rtc_include_tests = false
rtc_build_examples = false
rtc_build_tools = false
'@

$ScriptDir  = $PSScriptRoot
$PatchDir   = Join-Path $ScriptDir 'patches'
$GitFlags   = @('--ignore-space-change', '--ignore-whitespace', '--whitespace=nowarn')
if (-not $OutDir) { $OutDir = Join-Path $WorkDir 'xbox-x64-release' }
$OutName    = 'out-xbox-x64-release'

function Step([string]$m) { Write-Host ''; Write-Host "==> $m" -ForegroundColor Cyan }

# Runs a native command and throws on a non-zero exit code. Native stderr is not redirected, so
# Windows PowerShell 5.1 doesn't turn it into terminating errors.
function Invoke-Checked([string]$Exe, [string[]]$Arguments) {
    Write-Host "> $Exe $($Arguments -join ' ')"
    & $Exe @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Exe failed with exit code $LASTEXITCODE" }
}

# Runs a native command silently and returns whether it succeeded.
function Test-Native([string]$Exe, [string[]]$Arguments) {
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $Exe @Arguments *> $null
        return ($LASTEXITCODE -eq 0)
    } finally {
        $ErrorActionPreference = $old
    }
}

# git apply, skipping a patch that is already applied (so the script can be rerun on the same
# checkout) and stopping if it neither applies nor is applied, like LiveKit's apply_patch.
function Apply-Patch([string]$Patch, [string]$Dir) {
    $name = Split-Path $Patch -Leaf
    if (Test-Native 'git' (@('-C', $Dir, 'apply', '--reverse', '--check') + $GitFlags + @($Patch))) {
        Write-Host "Patch already applied: $name"
        return
    }
    Write-Host "Applying patch: $name (in $Dir)"
    if (-not (Test-Native 'git' (@('-C', $Dir, 'apply', '--check') + $GitFlags + @($Patch)))) {
        throw "$name does not apply to $Dir. Re-sync (-Resync) or regenerate the patch for the pinned revision."
    }
    Invoke-Checked 'git' (@('-C', $Dir, 'apply', '-v') + $GitFlags + @($Patch))
}

# The first line of a gn .ninja file is "defines = -D... -D...": what webrtc-sys reads.
function Get-NinjaDefines([string]$Path) {
    $line = Get-Content -LiteralPath $Path -TotalCount 1
    if ($line -notmatch '^defines = ') { throw "$Path does not start with a defines line" }
    return $line
}

# ---------------------------------------------------------------------------------------------
Step 'Preflight'
if ($env:OS -ne 'Windows_NT') { throw 'This script runs on Windows.' }
if (-not [Environment]::Is64BitOperatingSystem) { throw 'A 64-bit Windows host is required.' }
if ($WorkDir.Length -gt 20) {
    Write-Warning "WorkDir '$WorkDir' is long; Chromium checkouts hit MAX_PATH. Prefer e.g. C:\wx."
}
foreach ($tool in 'git') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "$tool is not on PATH." }
}

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path $vswhere)) { throw 'Visual Studio Installer (vswhere.exe) not found.' }
$vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vsPath) { throw 'Visual Studio with the C++ x64 tools (VC.Tools.x86.x64) was not found.' }
$vsVersion = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationVersion
$msvc = Get-ChildItem (Join-Path $vsPath 'VC\Tools\MSVC') -Directory | Sort-Object { [version]$_.Name } | Select-Object -Last 1
Write-Host "Visual Studio: $vsPath ($vsVersion), MSVC toolset $($msvc.Name)"
$toolset = [version]$msvc.Name
if ($toolset.Major -gt $HostCrtVersion.Major -or
    ($toolset.Major -eq $HostCrtVersion.Major -and $toolset.Minor -gt $HostCrtVersion.Minor)) {
    Write-Warning ("MSVC $($msvc.Name) is newer than the msvcp140.dll the Xbox host ships ($HostCrtVersion). " +
        'STL code built with a newer toolset can import functions that runtime lacks: run the import ' +
        'audit against the host, or update the host package.')
}
$sdkRoot = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10'
if (-not (Test-Path (Join-Path $sdkRoot 'Include\10.0.26100.0\um\windows.h'))) {
    throw "Windows SDK 10.0.26100 not found under $sdkRoot (Chromium's build/vs_toolchain.py pins SDK_VERSION = 10.0.26100.0)."
}
if (-not (Test-Path (Join-Path $sdkRoot 'Debuggers\x64\dbghelp.dll'))) {
    Write-Warning 'Debugging Tools for Windows (Windows SDK feature) not found; Chromium toolchain scripts may need them.'
}

New-Item -ItemType Directory -Force $WorkDir | Out-Null
Set-Location $WorkDir

# ---------------------------------------------------------------------------------------------
Step 'depot_tools'
$depot = Join-Path $WorkDir 'depot_tools'
if (-not (Test-Path $depot)) {
    Invoke-Checked 'git' @('clone', '--depth', '1', 'https://chromium.googlesource.com/chromium/tools/depot_tools.git', $depot)
}
$env:PATH = "$depot;$env:PATH"
$env:DEPOT_TOOLS_WIN_TOOLCHAIN = '0'   # use the installed Visual Studio, not Google's internal package
$env:GYP_MSVS_VERSION = if ($vsVersion -like '18.*') { '2026' } else { '2022' }
# vs_toolchain.py only probes %ProgramFiles% for 2026/2022, which misses Build Tools under (x86).
Set-Item "env:vs$($env:GYP_MSVS_VERSION)_install" $vsPath

# ---------------------------------------------------------------------------------------------
Step "WebRTC checkout ($WebrtcRepo@$WebrtcCommit)"
$gclient = @"
solutions = [
  {
    "name": "src",
    "url": "$WebrtcRepo@$WebrtcCommit",
    "deps_file": "DEPS",
    "managed": False,
    "custom_deps": {},
  },
]
target_os = ["win"]
"@
Set-Content -LiteralPath (Join-Path $WorkDir '.gclient') -Value $gclient -Encoding ASCII
$src = Join-Path $WorkDir 'src'
$syncArgs = @('sync', '-D')
if (-not $FullHistory) { $syncArgs += '--no-history' } else { $syncArgs += @('--with_branch_heads', '--with_tags') }
if (-not (Test-Path $src)) {
    Invoke-Checked 'gclient.bat' $syncArgs
} elseif ($Resync) {
    Invoke-Checked 'gclient.bat' ($syncArgs + @('-R'))
}
$head = (& git -C $src rev-parse HEAD).Trim()
if ($head -ne $WebrtcCommit) {
    throw "src is at $head, expected $WebrtcCommit. Run with -Resync (or delete $src)."
}

# ---------------------------------------------------------------------------------------------
Step "LiveKit patches (webrtc-sys $WebrtcSysVersion, $LiveKitTag)"
if (-not $LiveKitDir) {
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $crate = Get-ChildItem (Join-Path $cargoHome 'registry\src') -Directory -ErrorAction SilentlyContinue |
        ForEach-Object { Join-Path $_.FullName "webrtc-sys-$WebrtcSysVersion\libwebrtc" } |
        Where-Object { Test-Path (Join-Path $_ 'patches') } | Select-Object -First 1
    if ($crate) {
        $LiveKitDir = $crate
    } else {
        $LiveKitDir = Join-Path $WorkDir "livekit-$LiveKitTag"
        New-Item -ItemType Directory -Force (Join-Path $LiveKitDir 'patches') | Out-Null
        foreach ($p in $LiveKitPatches.Keys) {
            $dest = Join-Path $LiveKitDir "patches\$p.patch"
            if (-not (Test-Path $dest)) {
                $url = "https://raw.githubusercontent.com/livekit/rust-sdks/$LiveKitSdkCommit/webrtc-sys/libwebrtc/patches/$p.patch"
                Write-Host "Downloading $url"
                Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $dest
            }
        }
    }
}
Write-Host "Using LiveKit patches from $LiveKitDir"
foreach ($p in $LiveKitPatches.Keys) {
    $file = Join-Path $LiveKitDir "patches\$p.patch"
    if (-not (Test-Path $file)) { throw "Missing $file" }
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash.ToLowerInvariant()
    if ($hash -ne $LiveKitPatches[$p]) {
        $msg = "$p.patch has SHA-256 $hash, expected $($LiveKitPatches[$p]) (LiveKit $LiveKitTag)."
        if ($NoVerifyPatches) { Write-Warning $msg } else { throw "$msg Use -NoVerifyPatches to override." }
    }
    Apply-Patch $file $src
}

Step 'Xbox patches'
foreach ($p in $XboxSrcPatches) { Apply-Patch (Join-Path $PatchDir $p) $src }
foreach ($p in $XboxBuildPatches) { Apply-Patch (Join-Path $PatchDir "build\$p") (Join-Path $src 'build') }

# The sync hook only takes commits with a Gerrit Change-Id, which LiveKit's lack: it writes commit
# time 0, and the link /TIMESTAMP derived from that is negative, which lld-link rejects.
Invoke-Checked 'python3.bat' @((Join-Path $src 'build\util\lastchange.py'), '-s', $src, '--filter=.', '-o', (Join-Path $src 'build\util\LASTCHANGE'))

# ---------------------------------------------------------------------------------------------
Step "gn gen $OutName"
$out = Join-Path $src $OutName
if ($Clean -and (Test-Path $out)) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null
# Written as a file rather than --args="...": Windows PowerShell 5.1 mangles embedded quotes when
# it passes arguments to native programs.
Set-Content -LiteralPath (Join-Path $out 'args.gn') -Value $GnArgs -Encoding ASCII
Push-Location $src
try {
    Invoke-Checked 'gn.bat' @('gen', $OutName)

    Step 'ninja :default'
    $ninja = Join-Path $src 'third_party\ninja\ninja.exe'
    if (-not (Test-Path $ninja)) { $ninja = 'ninja' }
    $ninjaArgs = @('-C', $OutName, ':default')
    if ($Jobs -gt 0) { $ninjaArgs = @('-j', "$Jobs") + $ninjaArgs }
    Invoke-Checked $ninja $ninjaArgs

    Step 'Licenses'
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    & python3.bat (Join-Path $src 'tools_webrtc\libs\generate_licenses.py') --target ':default' $OutName $OutName
    $licenseOk = ($LASTEXITCODE -eq 0)
    $ErrorActionPreference = $old
    if (-not $licenseOk) { Write-Warning 'generate_licenses.py failed; LICENSE.md will be missing.' }
} finally {
    Pop-Location
}

# ---------------------------------------------------------------------------------------------
Step 'Checks'
$lib = Join-Path $out 'obj\webrtc.lib'
$webrtcNinja = Join-Path $out 'obj\webrtc.ninja'
$dcNinja = Join-Path $out 'obj\modules\desktop_capture\desktop_capture.ninja'
foreach ($f in $lib, $webrtcNinja, $dcNinja) { if (-not (Test-Path $f)) { throw "Missing build output $f" } }

$defs = Get-NinjaDefines $webrtcNinja
foreach ($d in '-DWEBRTC_WIN', '-DRTC_ENABLE_WIN_WGC', '-DWEBRTC_INCLUDE_INTERNAL_AUDIO_DEVICE') {
    if ($defs -notmatch [regex]::Escape($d)) { throw "webrtc.ninja lacks $d" }
}
if ((Get-NinjaDefines $dcNinja) -notmatch 'WEBRTC_DESKTOP_CAPTURE_NULL') {
    throw 'desktop_capture.ninja lacks WEBRTC_DESKTOP_CAPTURE_NULL: 0002-xbox-null-desktop-capture.patch or rtc_win_xbox did not take effect.'
}
$tq = Get-Content -Raw (Join-Path $out 'obj\api\task_queue\default_task_queue_factory.ninja')
if ($tq -notmatch 'default_task_queue_factory_stdlib' -or $tq -match 'default_task_queue_factory_win') {
    throw 'default_task_queue_factory is not the stdlib one: 0001-xbox-stdlib-task-queue.patch did not take effect.'
}
$adm = Get-Content -Raw (Join-Path $out 'obj\modules\audio_device\audio_device_impl.ninja')
if ($adm -match 'audio_device_core_win') {
    throw 'audio_device_impl still compiles the Windows Core Audio ADM (rtc_use_dummy_audio_file_devices not applied).'
}
# webrtc.lib must be /MD only, or linking it into the Rust cdylib fails with LNK2038.
Invoke-Checked 'python3.bat' @((Join-Path $ScriptDir 'audit_imports.py'), '--check-lib', $lib)

# ---------------------------------------------------------------------------------------------
Step "Artifacts -> $OutDir"
if (Test-Path $OutDir) { Remove-Item -Recurse -Force $OutDir }
New-Item -ItemType Directory -Force (Join-Path $OutDir 'lib') | Out-Null
Copy-Item $lib (Join-Path $OutDir 'lib\webrtc.lib')
Copy-Item $webrtcNinja $OutDir
Copy-Item $dcNinja $OutDir
Copy-Item (Join-Path $out 'args.gn') $OutDir
if (Test-Path (Join-Path $out 'LICENSE.md')) { Copy-Item (Join-Path $out 'LICENSE.md') $OutDir }

# Headers: every *.h / *.inc under src, keeping paths (LiveKit: xcopy src\*.h include /S).
& robocopy $src (Join-Path $OutDir 'include') '*.h' '*.inc' /S /XD .git /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) { throw "robocopy failed ($LASTEXITCODE)" }
$global:LASTEXITCODE = 0

$info = [ordered]@{
    livekit_tag         = $LiveKitTag
    rust_sdks_commit    = $LiveKitSdkCommit
    webrtc_sys_version  = $WebrtcSysVersion
    webrtc_repo         = $WebrtcRepo
    webrtc_commit       = $WebrtcCommit
    build_commit        = (& git -C (Join-Path $src 'build') rev-parse HEAD).Trim()
    livekit_patches     = $LiveKitPatches
    xbox_patches        = @($XboxSrcPatches + ($XboxBuildPatches | ForEach-Object { "build/$_" })) |
                          ForEach-Object { [ordered]@{ name = $_; sha256 = (Get-FileHash -Algorithm SHA256 (Join-Path $PatchDir $_)).Hash.ToLowerInvariant() } }
    visual_studio       = "$vsVersion"
    msvc_toolset        = $msvc.Name
    windows_sdk         = '10.0.26100.0'
    gn_args             = ($GnArgs -split "`r?`n" | Where-Object { $_ })
    built_at_utc        = (Get-Date).ToUniversalTime().ToString('o')
}
$info | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $OutDir 'xbox-build.json') -Encoding UTF8

Write-Host ''
Write-Host "Done. Point webrtc-sys at it:" -ForegroundColor Green
Write-Host "  `$env:LK_CUSTOM_WEBRTC = '$OutDir'"
Write-Host "  cargo build --features xbox --target x86_64-pc-windows-msvc --profile release-napi"
Write-Host "Then audit the result:  python3 $(Join-Path $ScriptDir 'audit_imports.py') <dir with webrtc.node>"
