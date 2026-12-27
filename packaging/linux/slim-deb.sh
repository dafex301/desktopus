#!/bin/sh
# Tauri's packing tool always adds the browser engine to what a package needs, and a plugin for it. Desktopus uses neither.
# Usage: slim-deb.sh from.deb to.deb
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
p="$dir/package"
dpkg-deb -R "$1" "$p"
if readelf -d "$p/usr/bin/Desktopus" | grep -qi webkit; then echo "The app does use the browser engine: leave the package as it is" >&2; exit 1; fi
sed -i -E '/^Depends:/ { s/libwebkit2gtk-[^,]*(, *|$)//; s/, *$// }' "$p/DEBIAN/control"
rm -rf "$p/usr/lib/Desktopus/gstreamer-1.0"
rmdir "$p/usr/lib/Desktopus" 2>/dev/null || true
sed -i '\#usr/lib/Desktopus/gstreamer-1.0/#d' "$p/DEBIAN/md5sums"
if grep -rqi -e webkit -e gstreamer "$p/DEBIAN"; then echo "The package still names the browser engine" >&2; exit 1; fi
size=$(du -sk --apparent-size --exclude=DEBIAN "$p" | cut -f1)
sed -i "s/^Installed-Size:.*/Installed-Size: $size/" "$p/DEBIAN/control"
dpkg-deb --root-owner-group -b "$p" "$2"
