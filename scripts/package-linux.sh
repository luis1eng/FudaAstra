#!/usr/bin/env bash
# Builds the Linux packages from target/release/FudaAstra:
#   dist/FudaAstra-<version>-linux-x86_64.tar.gz   (portable: extract and run ./fudaastra)
#   dist/fudaastra_<version>_amd64.deb              (Debian, Ubuntu and derivatives; installs mpv as a dependency)
# FudaAstra plays through the system's mpv on Linux.
set -euo pipefail
cd "$(dirname "$0")/.."
v=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
bin=${BIN:-target/release/FudaAstra}
out=dist
rm -rf "$out/linux"
mkdir -p "$out/linux"

# Common layout under a prefix: bin, desktop entry, icon and licenses
stage() {
  local root=$1
  install -Dm755 "$bin" "$root/usr/bin/fudaastra"
  install -Dm644 assets/linux/fudaastra.desktop "$root/usr/share/applications/fudaastra.desktop"
  install -Dm644 assets/icon.png "$root/usr/share/icons/hicolor/256x256/apps/fudaastra.png"
  install -Dm644 LICENSE "$root/usr/share/doc/fudaastra/copyright"
  install -Dm644 THIRD-PARTY-LICENSES.txt "$root/usr/share/doc/fudaastra/THIRD-PARTY-LICENSES.txt"
}

# Portable tarball
t="$out/linux/FudaAstra"
install -Dm755 "$bin" "$t/fudaastra"
cp assets/linux/fudaastra.desktop assets/icon.png README.md LICENSE THIRD-PARTY-LICENSES.txt "$t/"
tar -C "$out/linux" -czf "$out/FudaAstra-$v-linux-x86_64.tar.gz" --owner=0 --group=0 FudaAstra

# .deb
d="$out/linux/deb"
stage "$d"
mkdir -p "$d/DEBIAN"
size=$(du -sk "$d/usr" | cut -f1)
cat > "$d/DEBIAN/control" <<CTRL
Package: fudaastra
Version: $v
Section: sound
Priority: optional
Architecture: amd64
Depends: mpv, libc6, libdbus-1-3, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxcursor1, libxrandr2, libxi6, libgl1 | libvulkan1
Installed-Size: $size
Maintainer: luis1eng
Homepage: https://github.com/luis1eng
Description: Music player for the music on your computer
 Plays almost any audio format at full quality, with synced lyrics,
 playlists, favorites, equalizer and a mini player.
CTRL
dpkg-deb --root-owner-group --build "$d" "$out/fudaastra_${v}_amd64.deb" >/dev/null

ls -la "$out"/*.tar.gz "$out"/*.deb 2>/dev/null || true
