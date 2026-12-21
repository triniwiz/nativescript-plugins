#!/bin/bash
# Usage: build.sh TARGET [ARCH|PROFILE]
#   linux [x64|arm64|all]     glibc 2.28 builds in Docker (default: all)
#   x86_64-pc-windows-msvc    platforms/windows/x64
#   aarch64-pc-windows-msvc   platforms/windows/arm64
#   macos | host              target/node (local tests and benchmarks only)
#
# linux uses NS_LINUX_ZIG_IMAGE (default mason-linux-zig:latest), building it from
# docker/linux-zig.Dockerfile when missing. FEATURES is passed to cargo (bench adds test hooks).
set -euo pipefail

TARGET="${1:-}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PACKAGE="$(cd "$HERE/../.." && pwd)"
PROFILE="${PROFILE:-release-napi}"
FEATURES="${FEATURES:-}"
cd "$HERE"

usage() {
    sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
    exit 1
}
[ -n "$TARGET" ] || usage

cargo_features() {
    [ -n "$FEATURES" ] && echo "--features $FEATURES" || true
}

# Cargo silently drops the napi-sys patch if `napi` outgrows it; the module then fails to load.
check_napi_sys() {
    local tree
    tree=$(cargo tree -i napi-sys ${1:+--target "$1"} --depth 0)
    case "$tree" in
        *vendor?napi-sys*) ;;
        *)
            echo "error: napi-sys resolves from crates.io, not vendor/napi-sys: $tree" >&2
            echo "Re-vendor napi-sys at that version and re-apply its NativeScript patch." >&2
            exit 1
            ;;
    esac
}

case "$TARGET" in
    linux)
        ARCHES="${2:-all}"
        [ "$ARCHES" = all ] && ARCHES="x64 arm64"
        ENGINE="$(command -v docker || command -v podman || true)"
        [ -n "$ENGINE" ] || { echo "linux needs docker or podman" >&2; exit 1; }
        IMAGE="${NS_LINUX_ZIG_IMAGE:-mason-linux-zig:latest}"
        if ! "$ENGINE" image inspect "$IMAGE" >/dev/null 2>&1; then
            "$ENGINE" build -t "$IMAGE" -f "$HERE/docker/linux-zig.Dockerfile" "$HERE/docker"
        fi
        for arch in $ARCHES; do
            "$ENGINE" run --rm \
                -v "$PACKAGE/src-native:/src" -w /src/desktop \
                -v nsc-markdown-cargo-registry:/root/.cargo/registry -v nsc-markdown-cargo-git:/root/.cargo/git \
                -e PROFILE="$PROFILE" -e FEATURES="$FEATURES" -e HOST_UID="$(id -u)" -e HOST_GID="$(id -g)" \
                "$IMAGE" ./build.sh linux-zig "$arch"
            dest="$PACKAGE/platforms/linux/lib/$arch"
            mkdir -p "$dest"
            install -m 755 "$HERE/target/linux-zig/markdown-$arch.node" "$dest/markdown.node"
            echo "built $dest/markdown.node"
        done
        install -m 644 "$HERE/THIRD_PARTY_NOTICES.txt" "$PACKAGE/platforms/linux/"
        ;;

    linux-zig)
        case "${2:-}" in
            x64) RUST=x86_64-unknown-linux-gnu ;;
            arm64) RUST=aarch64-unknown-linux-gnu ;;
            *) usage ;;
        esac
        export CARGO_TARGET_DIR="$HERE/target/linux-zig"
        export CARGO_PROFILE_RELEASE_NAPI_STRIP=debuginfo
        trap '[ -n "${HOST_UID:-}" ] && chown -R "$HOST_UID:${HOST_GID:-$HOST_UID}" "$HERE/target" "$HERE/Cargo.lock" 2>/dev/null || true' EXIT
        check_napi_sys "$RUST"
        cargo zigbuild --profile "$PROFILE" --target "$RUST.2.28" $(cargo_features)
        OUT="$CARGO_TARGET_DIR/$RUST/$PROFILE/libmarkdown_napi.so"
        [ "$PROFILE" = dev ] && OUT="$CARGO_TARGET_DIR/$RUST/debug/libmarkdown_napi.so"
        glibc=$(readelf --dyn-syms -W "$OUT" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)
        if [ "$(printf '%s\nGLIBC_2.28\n' "$glibc" | sort -V | tail -1)" != GLIBC_2.28 ]; then
            echo "error: $OUT needs $glibc (max GLIBC_2.28)" >&2
            exit 1
        fi
        echo "$2: max $glibc"
        cp "$OUT" "$CARGO_TARGET_DIR/markdown-$2.node"
        ;;

    x86_64-pc-windows-msvc|aarch64-pc-windows-msvc)
        [ "$TARGET" = x86_64-pc-windows-msvc ] && ARCH=x64 || ARCH=arm64
        export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static"
        check_napi_sys "$TARGET"
        if [ "$(rustc -vV | sed -n 's/^host: //p')" = "$TARGET" ]; then
            cargo build --profile "$PROFILE" $(cargo_features)
            OUT="${CARGO_TARGET_DIR:-$HERE/target}/$PROFILE"
        else
            cargo build --profile "$PROFILE" --target "$TARGET" $(cargo_features)
            OUT="${CARGO_TARGET_DIR:-$HERE/target}/$TARGET/$PROFILE"
        fi
        dest="$PACKAGE/platforms/windows/$ARCH"
        mkdir -p "$dest"
        install -m 755 "$OUT/markdown_napi.dll" "$dest/markdown.node"
        install -m 644 "$HERE/THIRD_PARTY_NOTICES.txt" "$dest/"
        echo "built $dest/markdown.node"
        ;;

    macos|host)
        check_napi_sys
        OUT_PROFILE="${2:-$PROFILE}"
        cargo build --profile "$OUT_PROFILE" $(cargo_features)
        [ "$OUT_PROFILE" = dev ] && OUT_PROFILE=debug
        LIB="${CARGO_TARGET_DIR:-$HERE/target}/$OUT_PROFILE/libmarkdown_napi"
        [ -f "$LIB.dylib" ] && LIB="$LIB.dylib" || LIB="$LIB.so"
        dest="$HERE/target/node"
        mkdir -p "$dest"
        install -m 755 "$LIB" "$dest/markdown.node"
        echo "built $dest/markdown.node"
        ;;

    *)
        usage
        ;;
esac
