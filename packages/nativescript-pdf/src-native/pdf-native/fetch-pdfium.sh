#!/bin/bash
# Downloads the PDFium shared library used by `cargo test -p pdf-core` on desktop hosts.
set -euo pipefail

VERSION="${PDFIUM_VERSION:-8179}"
ROOT="$(cd "$(dirname "$0")" && pwd)"

case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) PLATFORM=mac-arm64 ;;
    Darwin-x86_64) PLATFORM=mac-x64 ;;
    Linux-x86_64) PLATFORM=linux-x64 ;;
    Linux-aarch64) PLATFORM=linux-arm64 ;;
    MINGW*-x86_64|MSYS*-x86_64) PLATFORM=win-x64 ;;
    *) echo "Unsupported host $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac

DEST="$ROOT/target/pdfium/$PLATFORM"
rm -rf "$DEST"
mkdir -p "$DEST"
curl -fsSL "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F$VERSION/pdfium-$PLATFORM.tgz" \
    | tar xz -C "$DEST"
echo "PDFium $VERSION extracted to $DEST"
