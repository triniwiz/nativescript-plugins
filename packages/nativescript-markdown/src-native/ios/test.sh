#!/bin/sh
# Usage: ./test.sh [bench] [simulator name]
set -e

cd "$(dirname "$0")"

../markdown-native/build-ios.sh bench

if [ "$1" = "bench" ]; then
    export TEST_RUNNER_MDN_BENCH=1
    shift
fi

xcodebuild test \
    -project MarkdownNative.xcodeproj \
    -scheme MarkdownNative \
    -configuration Release \
    -destination "platform=iOS Simulator,arch=arm64,name=${1:-iPhone 17 Pro}" \
    -parallel-testing-enabled NO \
    ENABLE_CODE_COVERAGE=NO \
    ENABLE_TESTABILITY=YES \
    MDN_RUST_TARGET_DIR="$PWD/../markdown-native/target/bench" \
    | grep -E "error:|MDBENCH|Test Case|Executed|TEST "
