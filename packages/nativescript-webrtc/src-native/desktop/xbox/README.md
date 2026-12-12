# libwebrtc for NativeScript Xbox

Builds libwebrtc for the Xbox host so `webrtc-sys` links against it through `LK_CUSTOM_WEBRTC`
instead of LiveKit's desktop prebuilt.

| file | |
|---|---|
| `build_xbox.ps1` / `build_xbox.cmd` | fetch, patch, build and lay out libwebrtc (Windows) |
| `patches/0001-xbox-stdlib-task-queue.patch` | `src/`: stdlib task queue instead of the USER32 one |
| `patches/0002-xbox-null-desktop-capture.patch` | `src/`: desktop_capture with the null capturers |
| `patches/0003-msvc-optional-nested-default-init.patch` | `src/`: compiles with the MSVC 14.5x STL |
| `patches/0004-win-socket-server-wakeup-starvation.patch` | `src/`: busy sockets can't starve the socket server's wakeup |
| `patches/build/0001-win-dynamic-crt.patch` | `src/build/`: `/MD` in a non-component build |
| `audit_imports.py`, `audit-imports.ps1` | PE import audit against the UWP API set |
| `uwp_win32_api_allowlist.json` | Microsoft's "Win32 APIs for UWP apps", as JSON |

## Why not the desktop prebuilt

- It uses the static CRT (`/MT`); the Xbox host ships the `/MD` runtime for addons.
- `TaskQueueWin` runs on a USER32 message loop, which webrtc-sys always creates.
- Desktop capture and the Core Audio ADM import `user32`, `gdi32`, `dwmapi`, `shcore`, `msdmo` and
  `IMMDeviceEnumerator`, none of which a UWP container provides.

The addon itself stays a normal `x86_64-pc-windows-msvc` cdylib. Whether it loads on the console is
decided by its import table, which `audit_imports.py` checks.

## Prerequisites

- Windows 10/11 x64, ~40 GB free, a short work dir (`C:\wx`), `git config --global core.longpaths true`.
- Visual Studio 2022 or 2026 with *Desktop development with C++*, MSVC toolset ≤ 14.52 (the
  runtime version the host ships).
- Windows SDK 10.0.26100 with *Debugging Tools for Windows*.
- Git for Windows; Rust with `x86_64-pc-windows-msvc`. depot_tools is cloned by the script.

## Build

```powershell
cd packages\nativescript-webrtc\src-native\desktop
cargo fetch                       # LiveKit's patches are taken from the webrtc-sys crate
cd xbox
.\build_xbox.ps1 -WorkDir C:\wx   # output: C:\wx\xbox-x64-release
```

The script pins `livekit/libwebrtc@a6e44487fb2a1bf9d6e741fe25cb21d21d478215` (the revision behind
webrtc-sys 0.4.0's `webrtc-a6e4448` prebuilt), applies LiveKit's Windows patches (SHA-256 checked)
and the patches above, builds with the gn args below, checks the result (`/MD` only, stdlib task
queue, null capture, dummy ADM) and writes LiveKit's layout plus `xbox-build.json`.

Options: `-OutDir`, `-LiveKitDir`, `-Resync`, `-Clean`, `-Jobs N`, `-NoVerifyPatches`.

| gn arg | |
|---|---|
| `target_os="win"` `target_cpu="x64"` `is_debug=false` `is_component_build=false` `is_official_build=false` `is_clang=true` `use_custom_libcxx=false` `symbol_level=0` `enable_iterator_debugging=false` | as LiveKit's Windows build; no LTO, since `link.exe` can't read bitcode |
| `win_use_dynamic_crt=true` | build/0001 |
| `rtc_win_xbox=true` | 0001 + 0002 |
| `rtc_enable_win_wgc=true` | webrtc-sys calls `set_allow_wgc_screen_capturer`; the WGC sources are dropped by `rtc_win_xbox` |
| `rtc_include_internal_audio_device=true` `rtc_use_dummy_audio_file_devices=true` | keeps `CreateAudioDeviceModule`, backed by the dummy device |
| `rtc_use_h264=true` `ffmpeg_branding="Chrome"` `rtc_libvpx_build_vp9=true` `enable_libaom=true` | codecs as LiveKit |

## Using it

```sh
LK_CUSTOM_WEBRTC=C:/wx/xbox-x64-release ../build.sh xbox
```

`build.sh xbox` builds with `--features xbox` into its own target dir, copies the module to
`platforms/xbox/x64/webrtc.node` and runs the import audit (pass `XBOX_AUDIT_BASELINE` = the
runtime's `xbox/package/framework/host` to count the host's own imports as proven).

- If `LK_CUSTOM_WEBRTC` doesn't exist, webrtc-sys downloads the desktop prebuilt into it; the
  link then fails with LNK2038.
- webrtc-sys only watches the variable's value: after rebuilding into the same directory, run
  `cargo clean -p webrtc-sys`.
- `RUSTFLAGS` must not contain `+crt-static`.

The `xbox` feature skips the platform ADM (audio goes through cpal, which opens WASAPI with
`ActivateAudioInterfaceAsync`), uses system XAML interop for views, and has no camera backend.

App manifest (`App_Resources/Xbox/AppxManifest.xml`): `internetClientServer` and
`privateNetworkClientServer`, plus `<DeviceCapability Name="microphone"/>` to capture audio.

## Import audit

```sh
python -I audit_imports.py <dir or files> [--baseline <dir>] [--allow-dll X] [--allow-lib WindowsApp.lib] [--strict] [--json]
python -I audit_imports.py --check-lib <webrtc.lib>
```

FAIL: deny-listed DLLs/APIs (desktop-only subsystems), debug or `_app` CRTs, VC++ runtime DLLs the
host doesn't ship, unknown DLLs not shipped beside the file, non-x64 binaries.
WARN: functions outside the UWP API list (unless a `--baseline` binary imports them), desktop DLLs
not known to exist on Xbox, delay-loaded deny-listed DLLs. `--strict` makes warnings failures.
`--check-lib` fails on `/MT` objects. `audit-imports.ps1` falls back to a DLL-name check with
`dumpbin` when no Python is available.
