#!/bin/sh
set -e

cd "$(dirname "$0")"
DIST="$PWD/dist"

../markdown-native/build-ios.sh apple

rm -rf "$DIST"

build() {
    echo "Build for $1"
    xcodebuild \
        -project MarkdownNative.xcodeproj \
        -scheme MarkdownNative \
        -destination "$1" \
        -configuration Release \
        -quiet \
        clean build \
        BUILD_DIR="$DIST" \
        CODE_SIGN_IDENTITY="" \
        CODE_SIGNING_REQUIRED=NO \
        SKIP_INSTALL=NO \
        BUILD_LIBRARY_FOR_DISTRIBUTION=YES \
        ENABLE_CODE_COVERAGE=NO
}

build "generic/platform=iOS"
build "generic/platform=iOS Simulator"
build "generic/platform=macOS,variant=Mac Catalyst"
build "generic/platform=visionOS"
build "generic/platform=visionOS Simulator"
build "generic/platform=tvOS"
build "generic/platform=tvOS Simulator"

echo "Creating XCFramework"
ARGS=""
for dir in Release-iphoneos Release-iphonesimulator Release-maccatalyst Release-xros Release-xrsimulator Release-appletvos Release-appletvsimulator; do
    ARGS="$ARGS -framework $DIST/$dir/MarkdownNative.framework -debug-symbols $DIST/$dir/MarkdownNative.framework.dSYM"
done
xcodebuild -create-xcframework $ARGS -output "$DIST/MarkdownNative.xcframework"
