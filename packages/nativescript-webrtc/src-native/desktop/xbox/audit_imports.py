#!/usr/bin/env python3
"""Audit the DLL imports of Windows PE files (webrtc.node and the DLLs shipped beside it) for
the NativeScript Xbox host (UWP, Windows.Universal >= 10.0.19041, x64).

A missing DLL or a missing export makes LoadLibrary fail for the whole addon, so every *static*
import has to resolve on the console. Delay-loaded imports only fail when they are first called.

Each import is put in one of these classes:

  FAIL   deny-listed DLL or API (desktop-only, absent on Xbox), debug CRT, app-CRT without the
         VCLibs framework dependency, a DLL that is neither an OS DLL, nor provided by the host,
         nor shipped beside the audited file, or the wrong machine type.
  WARN   not in Microsoft's "Win32 APIs for UWP apps" list and not seen in a --baseline binary.
         Xbox Developer Mode does not run the Store's supported-API check, and the console's OS
         exports more than that list (napi-rs's GetModuleHandleW is not in it, yet every Xbox
         addon uses it), so this is "unproven", not "broken". --strict turns it into FAIL.
  OK     everything else.

Only the Python standard library is used: the PE import and delay-import tables, and COFF import
libraries (--allow-lib WindowsApp.lib), are parsed directly.

Examples:
  python3 audit_imports.py path/to/platforms/xbox/x64
  python3 audit_imports.py webrtc.node --baseline ../../windows-runtime/xbox/package/framework/host
  python3 audit_imports.py webrtc.node --allow-lib "C:/Program Files (x86)/Windows Kits/10/Lib/10.0.26100.0/um/x64/WindowsApp.lib"
  python3 audit_imports.py --check-lib out/xbox-x64-release/lib/webrtc.lib
  python3 audit_imports.py --update-uwp-list https://learn.microsoft.com/en-us/uwp/win32-and-com/win32-apis

Exit status: 0 clean (warnings allowed unless --strict), 1 at least one FAIL, 2 usage/parse error.
"""

import argparse
import html
import html.parser
import json
import os
import re
import struct
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_UWP_LIST = os.path.join(HERE, "uwp_win32_api_allowlist.json")
UWP_LIST_URL = "https://learn.microsoft.com/en-us/uwp/win32-and-com/win32-apis"

PE_EXTENSIONS = (".node", ".dll", ".exe")

MACHINES = {
    0x014C: "x86",
    0x8664: "x64",
    0xAA64: "arm64",
    0xA641: "arm64ec",
    0x01C4: "arm",
}

# --------------------------------------------------------------------------------------------
# Policy
# --------------------------------------------------------------------------------------------

# DLLs a UWP app on Xbox can't import (desktop-only, absent from the UWP API list).
DENY_DLLS = {
    "user32.dll": "USER32 (window/message APIs): the host only delay-loads it "
                  "(WebRTC: TaskQueueWin, desktop capture)",
    "gdi32.dll": "GDI: desktop-only, not in the UWP API list (WebRTC desktop capture, DIB sections)",
    "opengl32.dll": "desktop OpenGL: absent on Xbox",
    "glu32.dll": "desktop OpenGL utility library",
    "usp10.dll": "Uniscribe: absent on Xbox",
    "fontsub.dll": "font subsetting: absent on Xbox",
    "dbghelp.dll": "debug helper (symbolization): absent on Xbox",
    "dwmapi.dll": "Desktop Window Manager: desktop-only (WebRTC WGC/window capture)",
    "magnification.dll": "Magnification API: desktop-only (WebRTC ScreenCapturerWinMagnifier)",
    "msdmo.dll": "DirectX Media Objects: desktop-only (WebRTC Windows ADM's built-in AEC DMO)",
    "dsound.dll": "DirectSound: desktop-only",
    "comctl32.dll": "common controls: desktop-only",
    "comdlg32.dll": "common dialogs: desktop-only",
    "uxtheme.dll": "visual styles: desktop-only",
    "imm32.dll": "input method manager: desktop-only",
    "oleacc.dll": "MSAA: desktop-only",
    "winspool.drv": "printing: desktop-only",
    "d3d9.dll": "Direct3D 9: not available to UWP apps",
    "ddraw.dll": "DirectDraw: not available to UWP apps",
    "d3dx9_43.dll": "D3DX9 redistributable: not on the console",
    "wtsapi32.dll": "terminal services: desktop-only",
    "psapi.dll": "use api-ms-win-core-psapi via kernel32 instead; psapi.dll is desktop-only",
    "version.dll": "version resources: desktop-only (UWP list only has api-ms-win-core-version)",
    "shell32.dll": "shell: desktop-only",
    "shlwapi.dll": "shell light-weight API: desktop-only",
    "wininet.dll": "WinINet: desktop-only (use Windows.Web.Http)",
}

# Individual APIs that are a problem even though their DLL is fine (or is only partly allowed).
# Keys are (dll, function); dll "*" matches any DLL.
DENY_APIS = {
    ("shcore.dll", "SetProcessDpiAwareness"): "desktop DPI awareness (WebRTC desktop capture)",
    ("shcore.dll", "GetDpiForMonitor"): "desktop DPI (WebRTC desktop capture)",
    ("shcore.dll", "GetProcessDpiAwareness"): "desktop DPI (WebRTC desktop capture)",
}
# ole32!CoCreateInstance exists on Xbox; what fails is the class requested, which a scan can't see.

# winmm isn't in the UWP list: its timer functions (used by WebRTC's clock) are WARN, the rest FAIL.
WINMM_TIME_APIS = {"timeGetTime", "timeBeginPeriod", "timeEndPeriod", "timeGetDevCaps",
                   "timeGetSystemTime"}

# Shipped by the host next to NativeScriptXbox.exe (OneCore VC++ runtime), or the host itself.
HOST_PROVIDED = {
    "vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll",
    "nativescript.dll", "nativescriptxbox.exe",
}

# VC++ runtime DLLs the host doesn't ship; an addon importing one must ship the OneCore copy beside it.
CRT_NOT_SHIPPED = {
    "msvcp140_1.dll", "msvcp140_2.dll", "msvcp140_atomic_wait.dll", "msvcp140_codecvt_ids.dll",
    "concrt140.dll", "vccorlib140.dll", "vcomp140.dll",
}

DEBUG_CRT = re.compile(r"^(vcruntime140(_1)?d|msvcp140(_\w+)?d|ucrtbased|concrt140d|vccorlib140d)\.dll$")
APP_CRT = re.compile(r"^(vcruntime140(_1)?_app|msvcp140(_\w+)?_app|concrt140_app|vccorlib140_app)\.dll$")

# DLLs on the console OS: API sets, DLLs named by the UWP API list, and the host's imports.
OS_DLLS_EXTRA = {
    "kernel32.dll", "kernelbase.dll", "ntdll.dll", "advapi32.dll", "ole32.dll", "oleaut32.dll",
    "combase.dll", "ws2_32.dll", "iphlpapi.dll", "bcrypt.dll", "bcryptprimitives.dll",
    "crypt32.dll", "ncrypt.dll", "secur32.dll", "sspicli.dll", "rpcrt4.dll", "d3d11.dll",
    "d3d12.dll", "dxgi.dll", "d2d1.dll", "dwrite.dll", "d3dcompiler_47.dll", "mfplat.dll",
    "mf.dll", "mfreadwrite.dll", "mmdevapi.dll", "propsys.dll", "xaudio2_9.dll", "xinputuap.dll",
    "windowscodecs.dll", "mswsock.dll", "dhcpcsvc.dll", "dhcpcsvc6.dll", "avrt.dll",
    "shcore.dll", "ucrtbase.dll", "userenv.dll", "winmm.dll", "dxcore.dll", "cfgmgr32.dll",
}
# Not known to exist on Xbox: WARN unless a baseline imports them.
UNPROVEN_OS_DLLS = {"winmm.dll", "avrt.dll", "secur32.dll", "sspicli.dll", "userenv.dll",
                    "shcore.dll", "cfgmgr32.dll", "dxcore.dll", "setupapi.dll", "winhttp.dll",
                    "dnsapi.dll", "netapi32.dll", "wldap32.dll", "normaliz.dll", "powrprof.dll",
                    "dxva2.dll", "wlanapi.dll", "wevtapi.dll", "msvcrt.dll", "rometadata.dll",
                    "coremessaging.dll", "mfuuid.dll", "evr.dll", "ksuser.dll"}
OS_DLLS_EXTRA |= UNPROVEN_OS_DLLS

# DLLs whose functions are forwarded to API sets: compare their imports by function name against
# the union of all api-ms-win-* entries of the UWP list.
UMBRELLA_DLLS = {"kernel32.dll", "kernelbase.dll", "advapi32.dll", "ole32.dll", "combase.dll",
                 "shcore.dll", "onecore.dll", "user32.dll", "version.dll"}


# --------------------------------------------------------------------------------------------
# PE parsing
# --------------------------------------------------------------------------------------------


class PEError(Exception):
    pass


class PEFile:
    def __init__(self, path):
        self.path = path
        with open(path, "rb") as f:
            self.data = f.read()
        d = self.data
        if len(d) < 0x40 or d[:2] != b"MZ":
            raise PEError("not an MZ executable")
        e_lfanew = self.u32(0x3C)
        if d[e_lfanew:e_lfanew + 4] != b"PE\0\0":
            raise PEError("no PE signature")
        coff = e_lfanew + 4
        (self.machine, nsections, _, _, _, opt_size, self.characteristics) = struct.unpack_from(
            "<HHIIIHH", d, coff)
        opt = coff + 20
        magic = self.u16(opt)
        if magic == 0x20B:
            self.pe32plus = True
            self.image_base = struct.unpack_from("<Q", d, opt + 24)[0]
            n_dirs = self.u32(opt + 108)
            dd = opt + 112
        elif magic == 0x10B:
            self.pe32plus = False
            self.image_base = self.u32(opt + 28)
            n_dirs = self.u32(opt + 92)
            dd = opt + 96
        else:
            raise PEError("unknown optional header magic 0x%x" % magic)
        self.size_of_headers = self.u32(opt + 60)
        self.dirs = []
        for i in range(min(n_dirs, 16)):
            self.dirs.append(struct.unpack_from("<II", d, dd + 8 * i))
        self.sections = []
        sec = opt + opt_size
        for i in range(nsections):
            off = sec + 40 * i
            name = d[off:off + 8].rstrip(b"\0").decode("ascii", "replace")
            vsize, va, raw_size, raw_ptr = struct.unpack_from("<IIII", d, off + 8)
            self.sections.append((name, va, max(vsize, raw_size), raw_ptr, raw_size))

    def u16(self, off):
        return struct.unpack_from("<H", self.data, off)[0]

    def u32(self, off):
        return struct.unpack_from("<I", self.data, off)[0]

    @property
    def is_dll(self):
        return bool(self.characteristics & 0x2000)

    @property
    def machine_name(self):
        return MACHINES.get(self.machine, "0x%04x" % self.machine)

    def rva_to_offset(self, rva):
        if rva < self.size_of_headers:
            return rva
        for _, va, size, raw_ptr, raw_size in self.sections:
            if va <= rva < va + size:
                delta = rva - va
                if delta >= raw_size:
                    raise PEError("RVA 0x%x is in uninitialized data" % rva)
                return raw_ptr + delta
        raise PEError("RVA 0x%x is outside every section" % rva)

    def cstr(self, rva, limit=4096):
        off = self.rva_to_offset(rva)
        end = self.data.find(b"\0", off, off + limit)
        if end < 0:
            raise PEError("unterminated string at RVA 0x%x" % rva)
        return self.data[off:end].decode("ascii", "replace")

    def _thunks(self, rva):
        """Yields function names (or '#ordinal') from an import lookup/name table."""
        size = 8 if self.pe32plus else 4
        flag = 1 << 63 if self.pe32plus else 1 << 31
        fmt = "<Q" if self.pe32plus else "<I"
        off = self.rva_to_offset(rva)
        for _ in range(1 << 16):
            (value,) = struct.unpack_from(fmt, self.data, off)
            if value == 0:
                return
            if value & flag:
                yield "#%d" % (value & 0xFFFF)
            else:
                yield self.cstr((value & 0x7FFFFFFF) + 2)
            off += size

    def imports(self):
        """[(dll, [functions])] from the import directory."""
        rva, size = self.dirs[1] if len(self.dirs) > 1 else (0, 0)
        out = []
        if not rva:
            return out
        off = self.rva_to_offset(rva)
        for _ in range(4096):
            oft, _, _, name_rva, ft = struct.unpack_from("<IIIII", self.data, off)
            if not (oft or name_rva or ft):
                break
            dll = self.cstr(name_rva)
            out.append((dll, list(self._thunks(oft or ft))))
            off += 20
        return out

    def delay_imports(self):
        """[(dll, [functions])] from the delay-load import directory."""
        rva, size = self.dirs[13] if len(self.dirs) > 13 else (0, 0)
        out = []
        if not rva:
            return out
        off = self.rva_to_offset(rva)
        for _ in range(4096):
            attrs, name, _, _, int_rva, _, _, _ = struct.unpack_from("<IIIIIIII", self.data, off)
            if not name:
                break
            if not attrs & 1:  # VC6-style descriptors hold VAs, not RVAs
                name -= self.image_base
                int_rva -= self.image_base
            out.append((self.cstr(name), list(self._thunks(int_rva)) if int_rva else []))
            off += 32
        return out

    def exports(self):
        rva, size = self.dirs[0] if self.dirs else (0, 0)
        if not rva:
            return []
        off = self.rva_to_offset(rva)
        n_names = self.u32(off + 24)
        names_rva = self.u32(off + 32)
        names_off = self.rva_to_offset(names_rva) if n_names else 0
        return [self.cstr(self.u32(names_off + 4 * i)) for i in range(n_names)]


# --------------------------------------------------------------------------------------------
# COFF import libraries (WindowsApp.lib, onecoreuap.lib, ...)
# --------------------------------------------------------------------------------------------


def read_import_lib(path):
    """{dll: set(exported names)} from the short import objects of a COFF archive (.lib)."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:8] != b"!<arch>\n":
        raise PEError("%s is not a COFF archive" % path)
    out = {}
    off = 8
    while off + 60 <= len(data):
        size = int(data[off + 48:off + 58].decode("ascii").strip() or 0)
        body = off + 60
        member = data[body:body + size]
        if len(member) >= 20 and member[:4] == b"\0\0\xff\xff":
            (_, _, _, _, _, size_of_data, _, typ) = struct.unpack_from("<HHHHIIHH", member, 0)
            strings = member[20:20 + size_of_data].split(b"\0")
            symbol = strings[0].decode("ascii", "replace")
            dll = strings[1].decode("ascii", "replace").lower() if len(strings) > 1 else ""
            name_type = (typ >> 2) & 0x7
            if name_type == 0:
                name = None  # by ordinal
            elif name_type == 1:
                name = symbol
            elif name_type == 2:
                name = symbol[1:] if symbol[:1] in "?@_" else symbol
            elif name_type == 3:
                name = (symbol[1:] if symbol[:1] in "?@_" else symbol).split("@")[0]
            else:
                name = strings[2].decode("ascii", "replace") if len(strings) > 2 else symbol
            if name and dll:
                out.setdefault(dll, set()).add(name)
        off = body + size + (size & 1)
    return out


# --------------------------------------------------------------------------------------------
# Microsoft's "Win32 APIs for UWP apps" list
# --------------------------------------------------------------------------------------------


class _UwpListParser(html.parser.HTMLParser):
    """Collects the first cell of every table row under each 'APIs from <dll>' heading."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.modules = {}
        self._module = None
        self._in_h2 = False
        self._h2 = ""
        self._cell = None
        self._col = 0

    def handle_starttag(self, tag, attrs):
        if tag == "h2":
            self._in_h2, self._h2 = True, ""
        elif tag == "tr":
            self._col = 0
        elif tag == "td":
            self._col += 1
            if self._col == 1:
                self._cell = ""

    def handle_endtag(self, tag):
        if tag == "h2":
            self._in_h2 = False
            m = re.match(r"\s*APIs from (\S+\.dll)\s*$", self._h2, re.I)
            self._module = m.group(1).lower() if m else None
        elif tag == "td" and self._cell is not None:
            name = self._cell.strip()
            if self._module and re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", name):
                self.modules.setdefault(self._module, set()).add(name)
            self._cell = None

    def handle_data(self, data):
        if self._in_h2:
            self._h2 += data
        elif self._cell is not None:
            self._cell += data


def update_uwp_list(source, dest):
    if re.match(r"^https?://", source):
        req = urllib.request.Request(source, headers={"User-Agent": "audit-imports"})
        with urllib.request.urlopen(req, timeout=60) as r:
            text = r.read().decode("utf-8", "replace")
    else:
        with open(source, encoding="utf-8", errors="replace") as f:
            text = f.read()
    p = _UwpListParser()
    p.feed(text)
    if not p.modules:
        raise PEError("no 'APIs from <dll>' tables found in %s" % source)
    doc = {
        "source": UWP_LIST_URL if not re.match(r"^https?://", source) else source,
        "note": "Generated by audit_imports.py --update-uwp-list. Module -> exported functions a "
                "UWP app may call (the Store's supported-API list).",
        "generated": __import__("datetime").date.today().isoformat(),
        "modules": {k: sorted(v) for k, v in sorted(p.modules.items())},
    }
    with open(dest, "w", encoding="utf-8") as f:
        json.dump(doc, f, indent=0, sort_keys=False)
        f.write("\n")
    n = sum(len(v) for v in p.modules.values())
    print("wrote %s: %d modules, %d functions" % (dest, len(p.modules), n))


class Allowlist:
    def __init__(self):
        self.modules = {}

    def add(self, modules):
        for dll, names in modules.items():
            self.modules.setdefault(dll.lower(), set()).update(names)

    @property
    def empty(self):
        return not self.modules

    def apiset_names(self):
        if not hasattr(self, "_apiset"):
            s = set()
            for dll, names in self.modules.items():
                if dll.startswith("api-ms-win-") or dll.startswith("ext-ms-win-"):
                    s |= names
            self._apiset = s
        return self._apiset

    def listed(self, dll, fn):
        if fn.startswith("#"):
            return False
        if fn in self.modules.get(dll, ()):
            return True
        if dll in UMBRELLA_DLLS:
            # kernel32 exports A/W pairs; the list sometimes only has one of them.
            return fn in self.apiset_names() or fn.rstrip("AW") + "W" in self.apiset_names()
        return False

    def known_dll(self, dll):
        return dll in self.modules


# --------------------------------------------------------------------------------------------
# Audit
# --------------------------------------------------------------------------------------------


def collect(paths):
    """Expands files/directories into PE files to audit."""
    files = []
    for p in paths:
        if os.path.isdir(p):
            for root, _, names in os.walk(p):
                for n in sorted(names):
                    if n.lower().endswith(PE_EXTENSIONS):
                        files.append(os.path.join(root, n))
        elif os.path.exists(p):
            files.append(p)
        else:
            raise PEError("%s does not exist" % p)
    return files


def classify(dll, fn, delayed, ctx):
    """-> (level, reason)"""
    if dll in DENY_DLLS and dll not in ctx.allowed_dlls:
        return ("WARN" if delayed and not ctx.strict else "FAIL",
                ("delay-loaded; fails when called: " if delayed else "") + DENY_DLLS[dll])
    for key in ((dll, fn), ("*", fn)):
        if key in DENY_APIS:
            return ("FAIL", DENY_APIS[key])
    if dll == "winmm.dll" and fn not in WINMM_TIME_APIS:
        return ("FAIL", "winmm audio/MIDI/mixer API: desktop-only (WebRTC's wave/mixer code)")
    if DEBUG_CRT.match(dll):
        return ("FAIL", "debug CRT: not redistributable and not on the console; build release")
    if APP_CRT.match(dll):
        return ("FAIL", "app-flavour VC++ runtime: needs a Microsoft.VCLibs PackageDependency the "
                        "Xbox host manifest does not declare; build with /MD against the desktop "
                        "(OneCore) CRT instead")
    if dll in CRT_NOT_SHIPPED and dll not in ctx.beside:
        return ("FAIL", "VC++ runtime DLL the host doesn't ship: copy the OneCore build of it "
                        "beside the addon")
    if dll.startswith("api-ms-win-crt-") or dll in HOST_PROVIDED or dll == "ucrtbase.dll":
        return ("OK", "CRT / host")
    if dll in ctx.beside:
        return ("OK", "shipped beside")
    if (dll, fn) in ctx.baseline_apis:
        return ("OK", "seen in baseline")
    if dll == "winmm.dll":
        return ("WARN", "winmm timer API: not in the UWP list")
    is_os = (dll.startswith("api-ms-win-") or dll.startswith("ext-ms-")
             or dll in OS_DLLS_EXTRA or ctx.allow.known_dll(dll) or dll in ctx.allowed_dlls)
    if not is_os:
        if dll in ctx.baseline_dlls:
            return ("OK", "DLL seen in baseline")
        return ("WARN" if delayed else "FAIL",
                "not an OS DLL, not host-provided and not shipped beside the audited file")
    if dll.startswith("ext-ms-"):
        return ("WARN", "extension API set: may be absent on Xbox (check that callers handle it)")
    if dll in UNPROVEN_OS_DLLS:
        return ("WARN", "exists on desktop Windows; not proven on the Xbox OS")
    if ctx.allow.empty:
        return ("OK", "OS DLL (no UWP list loaded)")
    if ctx.allow.listed(dll, fn):
        return ("OK", "UWP list")
    return ("WARN", "not in the UWP API list (unproven on console)")


class Ctx:
    pass


RANK = {"OK": 0, "WARN": 1, "FAIL": 2}


def audit(args):
    ctx = Ctx()
    ctx.strict = args.strict
    ctx.allow = Allowlist()
    uwp_list = None if args.no_uwp_list else (args.uwp_list or DEFAULT_UWP_LIST)
    if uwp_list:
        if os.path.exists(uwp_list):
            with open(uwp_list, encoding="utf-8") as f:
                ctx.allow.add({k: set(v) for k, v in json.load(f)["modules"].items()})
        elif args.uwp_list:
            raise PEError("%s does not exist" % uwp_list)
    for lib in args.allow_lib or []:
        ctx.allow.add(read_import_lib(lib))

    ctx.allowed_dlls = {d.lower() for d in args.allow_dll or []}
    # Only *static* imports of a baseline prove anything: a delay-loaded DLL may never be loaded.
    ctx.baseline_apis, ctx.baseline_dlls = set(), set()
    for f in collect(args.baseline or []):
        try:
            pe = PEFile(f)
        except PEError:
            continue
        for dll, fns in pe.imports():
            dll = dll.lower()
            ctx.baseline_dlls.add(dll)
            ctx.baseline_apis.update((dll, fn) for fn in fns)

    files = collect(args.paths)
    if not files:
        raise PEError("no .node/.dll/.exe files under %s" % ", ".join(args.paths))

    report = []
    worst = "OK"
    for path in files:
        try:
            pe = PEFile(path)
        except PEError as e:
            report.append({"file": path, "error": str(e)})
            worst = "FAIL"
            continue
        ctx.beside = {n.lower() for n in os.listdir(os.path.dirname(os.path.abspath(path)))}
        ctx.beside.discard(os.path.basename(path).lower())
        entry = {"file": path, "machine": pe.machine_name, "dll": pe.is_dll, "imports": []}
        if args.arch != "any" and pe.machine_name != args.arch:
            entry["machine_error"] = "machine is %s, Xbox needs %s" % (pe.machine_name, args.arch)
            worst = "FAIL"
        for delayed, table in ((False, pe.imports()), (True, pe.delay_imports())):
            for dll, fns in table:
                dll_l = dll.lower()
                rows = []
                for fn in fns or ["(no names)"]:
                    level, why = classify(dll_l, fn, delayed, ctx)
                    if level == "WARN" and ctx.strict:
                        level = "FAIL"
                    rows.append({"function": fn, "level": level, "reason": why})
                    worst = max(worst, level, key=RANK.get)
                entry["imports"].append({"dll": dll, "delay": delayed, "functions": rows})
        report.append(entry)

    if args.json:
        json.dump({"result": worst, "files": report}, sys.stdout, indent=2)
        sys.stdout.write("\n")
    else:
        print_report(report, args.verbose)
        print("\nresult: %s" % worst)
    return 1 if worst == "FAIL" else 0


DIRECTIVE_RES = {
    "runtime": re.compile(rb'(?i)[/-]FAILIFMISMATCH:"?RuntimeLibrary=([A-Za-z_]+)'),
    "iterator": re.compile(rb'(?i)[/-]FAILIFMISMATCH:"?_ITERATOR_DEBUG_LEVEL=(\d)'),
    "defaultlib": re.compile(rb'(?i)[/-]DEFAULTLIB:"?([A-Za-z0-9_.\-]+)'),
}
STATIC_CRT_LIBS = {"libcmt.lib", "libcmtd.lib", "libcpmt.lib", "libcpmtd.lib", "libucrt.lib",
                   "libucrtd.lib", "libvcruntime.lib", "libvcruntimed.lib"}


def check_lib(path, expect_crt, as_json):
    """Scans a COFF archive (or object) for linker directives. Every object compiled against the
    MSVC STL carries /FAILIFMISMATCH:RuntimeLibrary=..., which link.exe enforces (LNK2038), so a
    single MT_StaticRelease here means the library can't be linked into a /MD Rust cdylib."""
    found = {k: {} for k in DIRECTIVE_RES}
    chunk, overlap = 1 << 24, 512
    with open(path, "rb") as f:
        head = f.read(8)
        if head != b"!<arch>\n" and not head[:2] in (b"\x64\x86", b"\x4c\x01", b"\x64\xaa"):
            raise PEError("%s is neither a COFF archive nor a COFF object" % path)
        f.seek(0)
        tail = b""
        while True:
            data = f.read(chunk)
            buf = tail + data
            # Count a match only once: those starting in the last `overlap` bytes are left for
            # the next round, where they are whole.
            limit = len(buf) - overlap if data else len(buf)
            for key, rx in DIRECTIVE_RES.items():
                for m in rx.finditer(buf):
                    if m.start() >= limit:
                        continue
                    v = m.group(1).decode("ascii", "replace")
                    v = v.lower() if key == "defaultlib" else v
                    found[key][v] = found[key].get(v, 0) + 1
            if not data:
                break
            tail = buf[limit:]
    problems = []
    for crt in found["runtime"]:
        if crt != expect_crt:
            problems.append("RuntimeLibrary=%s in %d object(s); expected %s"
                            % (crt, found["runtime"][crt], expect_crt))
    for lib in found["defaultlib"]:
        if lib in STATIC_CRT_LIBS and expect_crt.startswith("MD"):
            problems.append("/DEFAULTLIB:%s (static CRT)" % lib)
    for lvl in found["iterator"]:
        if lvl != "0":
            problems.append("_ITERATOR_DEBUG_LEVEL=%s (release Rust/cc-rs builds use 0)" % lvl)
    denied = sorted(l for l in found["defaultlib"] if l.replace(".lib", ".dll") in DENY_DLLS)
    result = "FAIL" if problems else "OK"
    if as_json:
        json.dump({"result": result, "problems": problems, "directives": found,
                   "denied_defaultlibs": denied}, sys.stdout, indent=2)
        sys.stdout.write("\n")
    else:
        print(path)
        print("  RuntimeLibrary:        %s" % (found["runtime"] or "(none found)"))
        print("  _ITERATOR_DEBUG_LEVEL: %s" % (found["iterator"] or "(none found)"))
        print("  /DEFAULTLIB:           %s" % (", ".join("%s(%d)" % kv for kv in
                                                     sorted(found["defaultlib"].items())) or "-"))
        if denied:
            print("  note: default libs for deny-listed DLLs (harmless unless a linked object "
                  "references them; audit the final .node): %s" % ", ".join(denied))
        for p in problems:
            print("  FAIL  %s" % p)
        print("\nresult: %s" % result)
    return 1 if problems else 0


def print_report(report, verbose):
    for entry in report:
        print("=" * 78)
        print(entry["file"])
        if "error" in entry:
            print("  FAIL  cannot parse: %s" % entry["error"])
            continue
        print("  machine %s, %s" % (entry["machine"], "DLL" if entry["dll"] else "EXE"))
        if "machine_error" in entry:
            print("  FAIL  %s" % entry["machine_error"])
        for imp in entry["imports"]:
            levels = [r["level"] for r in imp["functions"]]
            head = "FAIL" if "FAIL" in levels else "WARN" if "WARN" in levels else "OK"
            print("  %-4s  %s%s (%d)" % (head, imp["dll"], " [delay-load]" if imp["delay"] else "",
                                         len(levels)))
            for r in imp["functions"]:
                if r["level"] != "OK" or verbose:
                    print("          %-4s %-40s %s" % (r["level"], r["function"], r["reason"]))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                 formatter_class=argparse.RawDescriptionHelpFormatter,
                                 epilog=__doc__.split("\n\n", 1)[1])
    ap.add_argument("paths", nargs="*", help=".node/.dll/.exe files or directories to audit")
    ap.add_argument("--baseline", action="append",
                    help="PE file/dir known to load on the console (e.g. the host's "
                         "framework/host); their imports count as OK")
    ap.add_argument("--allow-lib", action="append",
                    help="COFF import library (WindowsApp.lib) whose exports extend the UWP list")
    ap.add_argument("--allow-dll", action="append",
                    help="take a DLL off the deny list (e.g. once it is proven on a console)")
    ap.add_argument("--check-lib", metavar="LIB",
                    help="instead of auditing PE files, scan a static library (webrtc.lib) for its "
                         "CRT flavour (/FAILIFMISMATCH RuntimeLibrary) and /DEFAULTLIB directives")
    ap.add_argument("--expect-crt", default="MD_DynamicRelease",
                    help="RuntimeLibrary value --check-lib requires (default MD_DynamicRelease, "
                         "what Rust's *-windows-msvc and cc-rs use without +crt-static)")
    ap.add_argument("--uwp-list", help="UWP API list JSON (default: %s)" % DEFAULT_UWP_LIST)
    ap.add_argument("--no-uwp-list", action="store_true", help="skip the UWP API list check")
    ap.add_argument("--arch", default="x64", help="required machine (x64, arm64, any)")
    ap.add_argument("--strict", action="store_true", help="treat WARN as FAIL")
    ap.add_argument("--json", action="store_true", help="machine-readable output")
    ap.add_argument("-v", "--verbose", action="store_true", help="list OK imports too")
    ap.add_argument("--update-uwp-list", metavar="URL_OR_HTML",
                    help="regenerate the UWP API list JSON from Microsoft's page (or a saved copy)")
    args = ap.parse_args(argv)
    try:
        if args.update_uwp_list:
            update_uwp_list(args.update_uwp_list, args.uwp_list or DEFAULT_UWP_LIST)
            return 0
        if args.check_lib:
            return check_lib(args.check_lib, args.expect_crt, args.json)
        if not args.paths:
            ap.error("no files to audit")
        return audit(args)
    except PEError as e:
        print("error: %s" % e, file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
