#!/bin/bash
# Usage: build.sh TARGET [PROFILE]
#   TARGET   linux (host arch) | linux-portable (Docker/Podman; NS_LINUX_ARCH=x64|arm64, default host) |
#            x86_64-pc-windows-msvc | aarch64-pc-windows-msvc | macos (local tests only)
#   PROFILE  release-napi (default) | dev
#
# Downloads Couchbase Lite C community to target/cblite unless CBLITE_DIR points at an extracted copy.
# linux-portable builds in NS_LINUX_PORTABLE_IMAGE (default rust:1-bullseye, glibc 2.31; libcblite needs 2.30).
set -euo pipefail

TARGET="${1:-}"
PROFILE="${2:-release-napi}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PACKAGE="$(cd "$HERE/../.." && pwd)"
CBLITE_VERSION=4.1.3
CBLITE_URL="https://packages.couchbase.com/releases/couchbase-lite-c/$CBLITE_VERSION"
cd "$HERE"

if [ -z "$TARGET" ]; then
    sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'
    exit 1
fi

if [ "$TARGET" = linux-portable ]; then
    ENGINE="$(command -v podman || command -v docker || true)"
    [ -n "$ENGINE" ] || { echo "linux-portable needs podman or docker" >&2; exit 1; }
    case "${NS_LINUX_ARCH:-$(uname -m)}" in
        x64|x86_64|amd64) IMAGE_ARCH=x86_64; DOCKER_PLATFORM=linux/amd64 ;;
        arm64|aarch64) IMAGE_ARCH=aarch64; DOCKER_PLATFORM=linux/arm64 ;;
        *) echo "unsupported architecture ${NS_LINUX_ARCH:-$(uname -m)}" >&2; exit 1 ;;
    esac
    WORK=src-native/desktop/target/linux-portable
    exec "$ENGINE" run --rm --platform "$DOCKER_PLATFORM" --user "$(id -u):$(id -g)" \
        -v "$PACKAGE:/src" -w /src/src-native/desktop \
        -e HOME=/tmp -e CARGO_HOME="/src/$WORK/cargo-$IMAGE_ARCH" -e CARGO_TARGET_DIR="/src/$WORK/$IMAGE_ARCH" \
        ${CBLITE_DIR:+-e CBLITE_DIR} \
        "${NS_LINUX_PORTABLE_IMAGE:-docker.io/library/rust:1-bullseye}" ./build.sh linux "$PROFILE"
fi

case "$TARGET" in
    linux)
        [ "$(uname -s)" = Linux ] || { echo "build the linux module on Linux (host arch) or use linux-portable" >&2; exit 1; }
        case "$(uname -m)" in
            x86_64) ARCH=x64; CBLITE_PLATFORM=linux-x86_64; TRIPLE=x86_64-linux-gnu ;;
            aarch64) ARCH=arm64; CBLITE_PLATFORM=linux-arm64; TRIPLE=aarch64-linux-gnu ;;
            *) echo "unsupported architecture $(uname -m)" >&2; exit 1 ;;
        esac
        PLATFORM_DIR="$PACKAGE/platforms/linux/lib/$ARCH"
        RUST_TARGET=""
        LIB=libcouchbase_napi.so
        ;;
    x86_64-pc-windows-msvc|aarch64-pc-windows-msvc)
        if [ "$TARGET" = x86_64-pc-windows-msvc ]; then
            ARCH=x64; CBLITE_PLATFORM=windows-x86_64
        else
            ARCH=arm64; CBLITE_PLATFORM=windows-arm64
        fi
        PLATFORM_DIR="$PACKAGE/platforms/windows/$ARCH"
        RUST_TARGET="$TARGET"
        LIB=couchbase_napi.dll
        ;;
    macos)
        [ "$(uname -s)" = Darwin ] || { echo "macos builds on macOS only" >&2; exit 1; }
        CBLITE_PLATFORM=macos
        PLATFORM_DIR=""
        RUST_TARGET=""
        ;;
    *)
        echo "unsupported target: $TARGET" >&2
        exit 1
        ;;
esac

case "$CBLITE_PLATFORM" in
    macos) ARCHIVE=macos.zip; SHA256=7f0a7e29110dec897fa75384a03f62279f111e2b1ee4ba3042c99ff4c5bdb245 ;;
    linux-x86_64) ARCHIVE=linux-x86_64.tar.gz; SHA256=6f2bd0590c493b96ea944aa14fc15bae98d78f9f7287c73ed65629655e19ea67 ;;
    linux-arm64) ARCHIVE=linux-arm64.tar.gz; SHA256=5e88e9b5201c778a19c4b7701d00c2598d6418e01a8d7c60c88a62e449650ba9 ;;
    windows-x86_64) ARCHIVE=windows-x86_64.zip; SHA256=3ae789611b5bb007e6932863876882fd86f9af6aaea2cfc8523cf9bf9db229d3 ;;
    windows-arm64) ARCHIVE=windows-arm64.zip; SHA256=d0110756f655d5135818a2c2425ef49fd02ed84db39a2f3b504a8290521eedba ;;
esac

sha256() {
    if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

if [ -z "${CBLITE_DIR:-}" ]; then
    CBLITE_ROOT="$HERE/target/cblite/$CBLITE_PLATFORM"
    export CBLITE_DIR="$CBLITE_ROOT/libcblite-$CBLITE_VERSION"
    if [ ! -d "$CBLITE_DIR/lib" ]; then
        mkdir -p "$CBLITE_ROOT"
        FILE="$CBLITE_ROOT/couchbase-lite-c-community-$CBLITE_VERSION-$ARCHIVE"
        [ -f "$FILE" ] || curl -fL --retry 3 -o "$FILE" "$CBLITE_URL/couchbase-lite-c-community-$CBLITE_VERSION-$ARCHIVE"
        ACTUAL=$(sha256 "$FILE")
        if [ "$ACTUAL" != "$SHA256" ]; then
            rm -f "$FILE"
            echo "checksum mismatch for $ARCHIVE: $ACTUAL" >&2
            exit 1
        fi
        case "$ARCHIVE" in
            *.zip) if command -v unzip >/dev/null; then unzip -q -o "$FILE" -d "$CBLITE_ROOT"; else tar -xf "$FILE" -C "$CBLITE_ROOT"; fi ;;
            *) tar -xzf "$FILE" -C "$CBLITE_ROOT" ;;
        esac
    fi
fi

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
    cargo build --target "$RUST_TARGET" --profile "$PROFILE"
    OUT="$TARGET_DIR/$RUST_TARGET/$OUT_PROFILE"
else
    cargo build --profile "$PROFILE"
    OUT="$TARGET_DIR/$OUT_PROFILE"
fi

if [ "$TARGET" = macos ]; then
    echo "built $OUT/libcouchbase_napi.dylib ($PROFILE)"
    exit 0
fi

mkdir -p "$PLATFORM_DIR"
install -m 755 "$OUT/$LIB" "$PLATFORM_DIR/couchbase.node"
if [ "$TARGET" = linux ]; then
    if [ "$PROFILE" != dev ]; then strip --strip-debug "$PLATFORM_DIR/couchbase.node"; fi
    # couchbase.node has RUNPATH $ORIGIN and NEEDED libcblite.so.4.
    install -m 755 "$CBLITE_DIR/lib/$TRIPLE/libcblite.so.$CBLITE_VERSION" "$PLATFORM_DIR/libcblite.so.4"
    NOTICES_DIR="$PACKAGE/platforms/linux"
else
    install -m 755 "$CBLITE_DIR/bin/cblite.dll" "$PLATFORM_DIR/cblite.dll"
    NOTICES_DIR="$PLATFORM_DIR"
fi
echo "built $PLATFORM_DIR/couchbase.node ($PROFILE)"

cp "$HERE/THIRD_PARTY_NOTICES.txt" "$NOTICES_DIR/"
cp "$CBLITE_DIR/LICENSE.txt" "$NOTICES_DIR/CBLITE_LICENSE.txt"
cp "$CBLITE_DIR/notices.txt" "$NOTICES_DIR/CBLITE_NOTICES.txt"
