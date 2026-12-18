#!/usr/bin/env bash
# sysroot.sh <deb arch> <triple>: unpacks libgtk-4-dev and everything it depends on into
# /sysroot/<deb arch>, minus glibc and the compiler runtime, which come from zig's 2.28 stubs.
set -euo pipefail
arch=$1 triple=$2
root=/sysroot/$arch
mkdir -p "$root" "/tmp/debs-$arch"
cd "/tmp/debs-$arch"
apt-cache depends --recurse --no-recommends --no-suggests --no-conflicts --no-breaks --no-replaces --no-enhances "libgtk-4-dev:$arch" \
  | grep -E '^[a-z0-9]' | sed 's/:.*//' | sort -u \
  | grep -vE '^(libc6|libc6-dev|libc-dev-bin|libgcc-s1|libgcc-.*-dev|libstdc\+\+.*|linux-libc-dev|gcc.*|g\+\+.*|cpp.*|binutils.*|libcrypt.*|python3.*|perl.*|debconf.*|dpkg.*|tar|bash|coreutils|dash|sensible-utils|install-info|lib.*-bin|.*-bin|gir1\.2-.*|gobject-introspection|libgirepository.*|.*-doc|.*-common-data)$' \
  > pkgs
xargs -a pkgs -n 40 sh -c 'apt-get download -qq $(printf "%s:'"$arch"' " "$@") 2>/dev/null || for p in "$@"; do apt-get download -qq "$p:'"$arch"'" 2>/dev/null || apt-get download -qq "$p" 2>/dev/null || true; done' _
for d in *.deb; do dpkg-deb -x "$d" "$root"; done
echo "$arch: $(ls *.deb | wc -l) packages, gtk4.pc $(test -f $root/usr/lib/$triple/pkgconfig/gtk4.pc && echo ok || echo MISSING), libgtk $(ls $root/usr/lib/$triple/libgtk-4.so.1* | head -1)"
rm -rf "/tmp/debs-$arch"
