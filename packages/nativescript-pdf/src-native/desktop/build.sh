#!/bin/bash
# Usage: build.sh TARGET [ARCH|PROFILE]
#   linux [x64|arm64|all]     glibc 2.28 / GTK 4.6 builds in Docker (default: all)
#   x86_64-pc-windows-msvc    platforms/windows/x64
#   aarch64-pc-windows-msvc   platforms/windows/arm64
#   macos                     target/node (local tests and benchmarks only)
#
# linux uses NS_LINUX_ZIG_IMAGE (default mason-linux-zig:latest), building it from
# docker/linux-zig.Dockerfile when missing. PDFIUM_VERSION selects the pdfium-binaries release.
set -euo pipefail

TARGET="${1:-}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PACKAGE="$(cd "$HERE/../.." && pwd)"
PDFIUM_VERSION="${PDFIUM_VERSION:-8179}"
PROFILE="${PROFILE:-release-napi}"
cd "$HERE"

usage() {
    sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
    exit 1
}
[ -n "$TARGET" ] || usage

pdfium() {
    local platform=$1
    for dir in "$HERE/target/pdfium/$platform" "$HERE/../pdf-native/target/pdfium/$platform"; do
        if grep -qx "BUILD=$PDFIUM_VERSION" "$dir/VERSION" 2>/dev/null; then
            echo "$dir"
            return
        fi
    done
    local dest="$HERE/target/pdfium/$platform"
    rm -rf "$dest"
    mkdir -p "$dest"
    curl -fsSL "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F$PDFIUM_VERSION/pdfium-$platform.tgz" \
        | tar xz -C "$dest"
    echo "$dest"
}

notices() {
    local pdfium_dir=$1 dest=$2
    mkdir -p "$dest"
    cp "$HERE/THIRD_PARTY_NOTICES.txt" "$dest/"
    {
        echo "pdfium-binaries (chromium/$PDFIUM_VERSION)"
        echo
        cat "$pdfium_dir/LICENSE"
        for f in "$pdfium_dir"/licenses/*; do
            printf '\n--------------------------------------------------------------------------------\n%s\n\n' "$(basename "$f")"
            cat "$f"
        done
    } > "$dest/PDFIUM_LICENSES.txt"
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
            pdfium_dir=$(pdfium "linux-$arch")
            "$ENGINE" run --rm \
                -v "$PACKAGE/src-native:/src" -w /src/desktop \
                -v nsc-pdf-cargo-registry:/root/.cargo/registry -v nsc-pdf-cargo-git:/root/.cargo/git \
                -e PROFILE="$PROFILE" -e HOST_UID="$(id -u)" -e HOST_GID="$(id -g)" \
                "$IMAGE" ./build.sh linux-zig "$arch"
            dest="$PACKAGE/platforms/linux/lib/$arch"
            mkdir -p "$dest"
            install -m 755 "$HERE/target/linux-zig/pdf-$arch.node" "$dest/pdf.node"
            install -m 644 "$pdfium_dir/lib/libpdfium.so" "$dest/libpdfium.so"
            glibc=$(readelf --dyn-syms -W "$dest/libpdfium.so" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)
            if [ "$(printf '%s\nGLIBC_2.28\n' "$glibc" | sort -V | tail -1)" != GLIBC_2.28 ]; then
                echo "error: libpdfium.so $PDFIUM_VERSION needs $glibc (max GLIBC_2.28)" >&2
                exit 1
            fi
            echo "built $dest/pdf.node (libpdfium.so $PDFIUM_VERSION: max $glibc)"
        done
        notices "$pdfium_dir" "$PACKAGE/platforms/linux"
        ;;

    linux-zig)
        case "${2:-}" in
            x64) DEB=amd64; TRIPLE=x86_64-linux-gnu; RUST=x86_64-unknown-linux-gnu ;;
            arm64) DEB=arm64; TRIPLE=aarch64-linux-gnu; RUST=aarch64-unknown-linux-gnu ;;
            *) usage ;;
        esac
        SYSROOT=/sysroot/$DEB
        export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR=$SYSROOT
        export PKG_CONFIG_LIBDIR=$SYSROOT/usr/lib/$TRIPLE/pkgconfig:$SYSROOT/usr/share/pkgconfig
        export RUSTFLAGS="-L $SYSROOT/usr/lib/$TRIPLE -L $SYSROOT/lib/$TRIPLE"
        export CARGO_TARGET_DIR="$HERE/target/linux-zig"
        export CARGO_PROFILE_RELEASE_NAPI_STRIP=debuginfo
        trap '[ -n "${HOST_UID:-}" ] && chown -R "$HOST_UID:${HOST_GID:-$HOST_UID}" "$HERE/target" "$HERE/Cargo.lock" 2>/dev/null || true' EXIT
        check_napi_sys "$RUST"
        cargo zigbuild --profile "$PROFILE" --target "$RUST.2.28"
        OUT="$CARGO_TARGET_DIR/$RUST/$PROFILE/libpdf_napi.so"
        [ "$PROFILE" = dev ] && OUT="$CARGO_TARGET_DIR/$RUST/debug/libpdf_napi.so"

        glibc=$(readelf --dyn-syms -W "$OUT" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)
        if [ "$(printf '%s\nGLIBC_2.28\n' "$glibc" | sort -V | tail -1)" != GLIBC_2.28 ]; then
            echo "error: $OUT needs $glibc (max GLIBC_2.28)" >&2
            exit 1
        fi
        LIBS="$SYSROOT/usr/lib/$TRIPLE"
        dynsyms() { readelf --dyn-syms -W "$1" | awk -v want="$2" 'NF >= 8 && (want == "UND") == ($7 == "UND") { sub(/@.*/, "", $8); print $8 }'; }
        provided=$(for l in libgtk-4.so.1 libgobject-2.0.so.0 libglib-2.0.so.0; do dynsyms "$LIBS/$l" DEF; done | sort -u)
        wanted=$(dynsyms "$OUT" UND | grep -E '^(gtk_|gdk_|g_|graphene_)' | sort -u)
        missing=$(comm -23 <(echo "$wanted") <(echo "$provided"))
        if [ -n "$missing" ]; then
            echo "error: symbols missing from GTK 4.6: $missing" >&2
            exit 1
        fi
        echo "$2: max $glibc, $(echo "$wanted" | wc -l) GTK/GLib symbols, all in $(basename "$(readlink -f "$LIBS/libgtk-4.so.1")")"
        cp "$OUT" "$CARGO_TARGET_DIR/pdf-$2.node"
        ;;

    x86_64-pc-windows-msvc|aarch64-pc-windows-msvc)
        [ "$TARGET" = x86_64-pc-windows-msvc ] && ARCH=x64 || ARCH=arm64
        export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static"
        check_napi_sys "$TARGET"
        if [ "$(rustc -vV | sed -n 's/^host: //p')" = "$TARGET" ]; then
            cargo build --profile "$PROFILE"
            OUT="${CARGO_TARGET_DIR:-$HERE/target}/$PROFILE"
        else
            cargo build --profile "$PROFILE" --target "$TARGET"
            OUT="${CARGO_TARGET_DIR:-$HERE/target}/$TARGET/$PROFILE"
        fi
        pdfium_dir=$(pdfium "win-$ARCH")
        dest="$PACKAGE/platforms/windows/$ARCH"
        mkdir -p "$dest"
        install -m 755 "$OUT/pdf_napi.dll" "$dest/pdf.node"
        install -m 755 "$pdfium_dir/bin/pdfium.dll" "$dest/pdfium.dll"
        notices "$pdfium_dir" "$dest"
        echo "built $dest/pdf.node"
        ;;

    macos)
        case "$(uname -m)" in
            arm64) PLATFORM=mac-arm64 ;;
            *) PLATFORM=mac-x64 ;;
        esac
        check_napi_sys
        cargo build --profile "${2:-$PROFILE}"
        OUT_PROFILE="${2:-$PROFILE}"
        [ "$OUT_PROFILE" = dev ] && OUT_PROFILE=debug
        pdfium_dir=$(pdfium "$PLATFORM")
        dest="$HERE/target/node"
        mkdir -p "$dest"
        install -m 755 "${CARGO_TARGET_DIR:-$HERE/target}/$OUT_PROFILE/libpdf_napi.dylib" "$dest/pdf.node"
        install -m 644 "$pdfium_dir/lib/libpdfium.dylib" "$dest/libpdfium.dylib"
        echo "built $dest/pdf.node"
        ;;

    *)
        usage
        ;;
esac
