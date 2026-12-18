#!/bin/bash
# Usage: update-pdfium.sh [PDFIUM_VERSION]
# Rebuilds pdfium.xcframework (PdfNative/libs and platforms/ios) from pdfium-binaries'
# ios-device-arm64, ios-simulator-arm64 and ios-simulator-x64 builds.
set -euo pipefail

VERSION="${1:-${PDFIUM_VERSION:-8179}}"
HERE="$(cd "$(dirname "$0")" && pwd)"
PACKAGE="$(cd "$HERE/../.." && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

for platform in ios-device-arm64 ios-simulator-arm64 ios-simulator-x64; do
    mkdir -p "$WORK/$platform"
    curl -fsSL "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F$VERSION/pdfium-$platform.tgz" \
        | tar xz -C "$WORK/$platform"
    grep -qx "BUILD=$VERSION" "$WORK/$platform/VERSION"
done

framework() {
    local dest=$1 platform=$2
    mkdir -p "$dest/Headers"
    cp -R "$WORK/ios-device-arm64/include/." "$dest/Headers/"
    /usr/libexec/PlistBuddy -c "Clear dict" \
        -c "Add :CFBundleDevelopmentRegion string en" \
        -c "Add :CFBundleExecutable string pdfium" \
        -c "Add :CFBundleIdentifier string org.pdfium.pdfium" \
        -c "Add :CFBundleInfoDictionaryVersion string 6.0" \
        -c "Add :CFBundleName string pdfium" \
        -c "Add :CFBundlePackageType string FMWK" \
        -c "Add :CFBundleShortVersionString string 1.0" \
        -c "Add :CFBundleSupportedPlatforms array" \
        -c "Add :CFBundleSupportedPlatforms:0 string $platform" \
        -c "Add :CFBundleVersion string 1" \
        -c "Add :MinimumOSVersion string 13.0" \
        "$dest/Info.plist" >/dev/null
}

DEVICE="$WORK/out/ios-arm64/pdfium.framework"
SIMULATOR="$WORK/out/simulator/pdfium.framework"
framework "$DEVICE" iPhoneOS
framework "$SIMULATOR" iPhoneSimulator
cp "$WORK/ios-device-arm64/lib/pdfium.framework/pdfium" "$DEVICE/pdfium"
lipo -create "$WORK/ios-simulator-arm64/lib/pdfium.framework/pdfium" "$WORK/ios-simulator-x64/lib/pdfium.framework/pdfium" \
    -output "$SIMULATOR/pdfium"
for bin in "$DEVICE/pdfium" "$SIMULATOR/pdfium"; do
    install_name_tool -id @rpath/pdfium.framework/pdfium "$bin" 2>/dev/null
done

OUT="$WORK/pdfium.xcframework"
xcodebuild -create-xcframework -framework "$DEVICE" -framework "$SIMULATOR" -output "$OUT" >/dev/null
for dest in "$HERE/PdfNative/libs/pdfium.xcframework" "$PACKAGE/platforms/ios/pdfium.xcframework"; do
    rm -rf "$dest"
    cp -R "$OUT" "$dest"
done

"$HERE/patch-pdfium-deployment-target.sh" 13.0

# vtool and install_name_tool invalidate signatures; Xcode re-signs on embed.
for fw in $(find "$HERE/PdfNative/libs/pdfium.xcframework" "$PACKAGE/platforms/ios/pdfium.xcframework" -name pdfium.framework -type d); do
    codesign --force --sign - "$fw" >/dev/null
done
echo "pdfium.xcframework updated to chromium/$VERSION"
