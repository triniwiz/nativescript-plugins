#!/bin/bash
# Usage: build.sh TARGET [PROFILE]
#   TARGET   linux (host arch) | linux-portable (host arch, glibc 2.28) | x86_64-pc-windows-msvc | aarch64-pc-windows-msvc | xbox
#   PROFILE  release-napi (default) | dev
#
# Linux needs glib/gobject/gio and libva headers (pkg-config or NS_SYSROOT).
# linux-portable runs `linux` in the runtime's manylinux_2_28 image (NS_LINUX_PORTABLE_IMAGE, built from
# linux-runtime/scripts/release.Dockerfile) via podman or docker; ship these builds.
# Xbox needs LK_CUSTOM_WEBRTC from xbox/build_xbox.ps1; XBOX_AUDIT_BASELINE is optional.
set -euo pipefail

TARGET="${1:-}"
PROFILE="${2:-release-napi}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PACKAGE="$(cd "$HERE/../.." && pwd)"
cd "$HERE"

if [ -z "$TARGET" ]; then
    sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'
    exit 1
fi

if [ "$TARGET" = linux-portable ]; then
    ENGINE="$(command -v podman || command -v docker || true)"
    [ -n "$ENGINE" ] || { echo "linux-portable needs podman or docker" >&2; exit 1; }
    case "$(uname -m)" in
        x86_64|amd64) IMAGE_ARCH=x86_64 ;;
        aarch64|arm64) IMAGE_ARCH=aarch64 ;;
        *) echo "unsupported architecture $(uname -m)" >&2; exit 1 ;;
    esac
    WORK=src-native/desktop/target/linux-portable
    exec "$ENGINE" run --rm --user "$(id -u):$(id -g)" \
        -v "$PACKAGE:/src" -w /src/src-native/desktop \
        -e HOME=/tmp -e CARGO_HOME="/src/$WORK/cargo" -e CARGO_TARGET_DIR="/src/$WORK/$IMAGE_ARCH" \
        -e CC=clang -e CXX=clang++ \
        "${NS_LINUX_PORTABLE_IMAGE:-ns-linux-portable:$IMAGE_ARCH}" ./build.sh linux "$PROFILE"
fi

FEATURES=()
case "$TARGET" in
    linux)
        [ "$(uname -s)" = Linux ] || { echo "build the linux module on Linux (host arch)" >&2; exit 1; }
        case "$(uname -m)" in
            x86_64) ARCH=x64; TRIPLE=x86_64-linux-gnu ;;
            aarch64) ARCH=arm64; TRIPLE=aarch64-linux-gnu ;;
            *) echo "unsupported architecture $(uname -m)" >&2; exit 1 ;;
        esac
        PLATFORM_DIR="$PACKAGE/platforms/linux/lib/$ARCH"
        RUST_TARGET=""
        LIB=libwebrtc_napi.so
        if ! pkg-config --exists glib-2.0 gobject-2.0 gio-2.0 2>/dev/null; then
            SYSROOT="${NS_SYSROOT:-/tmp/ns-sysroot}"
            for pc in glib-2.0 gobject-2.0 gio-2.0; do
                [ -f "$SYSROOT/usr/lib/$TRIPLE/pkgconfig/$pc.pc" ] || {
                    echo "$pc development files not found: install libglib2.0-dev or set NS_SYSROOT" >&2
                    exit 1
                }
            done
            host_pc=$(pkg-config --variable pc_path pkg-config)
            export PKG_CONFIG_SYSROOT_DIR="$SYSROOT"
            export PKG_CONFIG_LIBDIR="$(echo "$host_pc" | tr ':' '\n' | sed "s|^|$SYSROOT|" | paste -sd:):$host_pc"
        fi
        ;;
    x86_64-pc-windows-msvc|aarch64-pc-windows-msvc)
        [ "$TARGET" = x86_64-pc-windows-msvc ] && ARCH=x64 || ARCH=arm64
        PLATFORM_DIR="$PACKAGE/platforms/windows/$ARCH"
        RUST_TARGET="$TARGET"
        LIB=webrtc_napi.dll
        # LiveKit's prebuilt is /MT.
        if [ -z "${LK_CUSTOM_WEBRTC:-}" ]; then
            export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static"
        fi
        ;;
    xbox)
        [ -n "${LK_CUSTOM_WEBRTC:-}" ] && [ -d "$LK_CUSTOM_WEBRTC/lib" ] || {
            echo "xbox needs LK_CUSTOM_WEBRTC set to an existing xbox/build_xbox.ps1 output (see xbox/README.md)" >&2
            exit 1
        }
        case "${RUSTFLAGS:-}" in
            *crt-static*) echo "unset RUSTFLAGS: the Xbox libwebrtc uses the dynamic CRT" >&2; exit 1 ;;
        esac
        ARCH=x64
        PLATFORM_DIR="$PACKAGE/platforms/xbox/x64"
        RUST_TARGET=x86_64-pc-windows-msvc
        LIB=webrtc_napi.dll
        FEATURES=(--features xbox)
        export CARGO_TARGET_DIR="${CARGO_TARGET_DIR_XBOX:-$HERE/target/xbox}"
        ;;
    *)
        echo "unsupported target: $TARGET" >&2
        exit 1
        ;;
esac

# Cargo silently drops the napi-sys patch if `napi` outgrows it; the module then fails to load on Windows.
TREE_TARGET=(${RUST_TARGET:+--target "$RUST_TARGET"})
NAPI_SYS=$(cargo tree -i napi-sys "${TREE_TARGET[@]}" --depth 0)
case "$NAPI_SYS" in
    *vendor?napi-sys*) ;;
    *)
        echo "error: napi-sys resolves from crates.io, not vendor/napi-sys: $NAPI_SYS" >&2
        echo "Re-vendor napi-sys at that version and re-apply its NativeScript patch." >&2
        exit 1
        ;;
esac

OUT_PROFILE=$PROFILE
[ "$PROFILE" = dev ] && OUT_PROFILE=debug
TARGET_DIR="${CARGO_TARGET_DIR:-$HERE/target}"
if [ -n "$RUST_TARGET" ] && [ "$(rustc -vV | sed -n 's/^host: //p')" != "$RUST_TARGET" ]; then
    cargo build --target "$RUST_TARGET" --profile "$PROFILE" "${FEATURES[@]}"
    OUT="$TARGET_DIR/$RUST_TARGET/$OUT_PROFILE"
else
    cargo build --profile "$PROFILE" "${FEATURES[@]}"
    OUT="$TARGET_DIR/$OUT_PROFILE"
fi

mkdir -p "$PLATFORM_DIR"
install -m 755 "$OUT/$LIB" "$PLATFORM_DIR/webrtc.node"
if [ "$TARGET" = linux ] && [ "$PROFILE" != dev ]; then
    strip --strip-debug "$PLATFORM_DIR/webrtc.node"
fi
echo "built $PLATFORM_DIR/webrtc.node ($PROFILE)"

NOTICES_DIR="$PLATFORM_DIR"
[ "$TARGET" = linux ] && NOTICES_DIR="$PACKAGE/platforms/linux"
cp "$HERE/THIRD_PARTY_NOTICES.txt" "$NOTICES_DIR/"
WEBRTC_LICENSES="${LK_CUSTOM_WEBRTC:+$LK_CUSTOM_WEBRTC/LICENSE.md}"
if [ -z "$WEBRTC_LICENSES" ] || [ ! -f "$WEBRTC_LICENSES" ]; then
    WEBRTC_LICENSES=$(find "$TARGET_DIR" -path '*livekit_webrtc*' -name LICENSE.md 2>/dev/null | head -1)
fi
if [ -n "$WEBRTC_LICENSES" ] && [ -f "$WEBRTC_LICENSES" ]; then
    cp "$WEBRTC_LICENSES" "$NOTICES_DIR/LIBWEBRTC_LICENSES.md"
else
    echo "warning: libwebrtc LICENSE.md not found; add LIBWEBRTC_LICENSES.md to $NOTICES_DIR before shipping" >&2
fi

if [ "$TARGET" = xbox ]; then
    PY=
    # the Microsoft Store alias resolves but exits 49 without running anything
    for c in python3 python; do
        if command -v "$c" >/dev/null && "$c" --version >/dev/null 2>&1; then PY=$(command -v "$c"); break; fi
    done
    if [ -n "$PY" ]; then
        "$PY" -I "$HERE/xbox/audit_imports.py" "$PLATFORM_DIR" ${XBOX_AUDIT_BASELINE:+--baseline "$XBOX_AUDIT_BASELINE"}
    else
        echo "warning: no Python; run xbox/audit-imports.ps1 on $PLATFORM_DIR before shipping" >&2
    fi
fi
