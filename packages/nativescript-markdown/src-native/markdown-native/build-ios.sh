#!/bin/bash
set -euo pipefail

cd "$(dirname "$0")"

ARCHS_IOS=(
    aarch64-apple-ios
    aarch64-apple-ios-sim
    x86_64-apple-ios
)

ARCHS_OTHER=(
    aarch64-apple-ios-macabi
    x86_64-apple-ios-macabi
    aarch64-apple-visionos
    aarch64-apple-visionos-sim
    aarch64-apple-tvos
    aarch64-apple-tvos-sim
    x86_64-apple-tvos
)

CRATE_NAME=markdown-ios
HEADER=markdown_native.h
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-13.0}"
export TVOS_DEPLOYMENT_TARGET="${TVOS_DEPLOYMENT_TARGET:-13.0}"
export XROS_DEPLOYMENT_TARGET="${XROS_DEPLOYMENT_TARGET:-1.0}"

sdk_for() {
    case "$1" in
        *macabi) echo macosx ;;
        *visionos-sim) echo xrsimulator ;;
        *visionos) echo xros ;;
        *tvos-sim|x86_64-apple-tvos) echo appletvsimulator ;;
        *tvos) echo appletvos ;;
        *ios-sim|x86_64-apple-ios) echo iphonesimulator ;;
        *) echo iphoneos ;;
    esac
}

build_arch() {
    local arch=$1
    shift
    echo "Building for $arch..."
    local ios_min=$IPHONEOS_DEPLOYMENT_TARGET
    case "$arch" in *macabi) ios_min=14.0 ;; esac
    SDKROOT="$(xcrun --sdk "$(sdk_for "$arch")" --show-sdk-path)" \
    IPHONEOS_DEPLOYMENT_TARGET=$ios_min \
    RUSTFLAGS="-Zunstable-options -Zlocation-detail=none -C panic=immediate-abort -Zfmt-debug=none" \
    cargo +nightly build \
        -Z build-std=std \
        -Z unstable-options \
        --target "$arch" --release -p "$CRATE_NAME" "$@"
}

header() {
    cbindgen --config ios/cbindgen.toml --crate "$CRATE_NAME" --output "$HEADER" ios
    cp "$HEADER" ../ios/MarkdownNative/include/
}

case "${1:-build}" in
    build)
        for arch in "${ARCHS_IOS[@]}"; do
            build_arch "$arch"
        done
        header
        ;;
    apple)
        for arch in "${ARCHS_IOS[@]}" "${ARCHS_OTHER[@]}"; do
            build_arch "$arch"
        done
        header
        ;;
    bench)
        for arch in aarch64-apple-ios-sim aarch64-apple-ios; do
            CARGO_TARGET_DIR=target/bench build_arch "$arch" --features bench
        done
        header
        ;;
    header)
        header
        ;;
    clean)
        cargo clean
        ;;
    *)
        echo "Usage: $0 [build|apple|bench|header|clean]"
        exit 1
        ;;
esac
