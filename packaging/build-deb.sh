#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
version=$(awk -F'"' '/^version[[:space:]]*=/ {print $2; exit}' "$root/Cargo.toml")
deb_version=$(printf '%s' "$version" | sed 's/-/~/')
out_dir="${OUT_DIR:-$root/dist}"
mkdir -p "$out_dir"

if ! command -v dpkg-deb >/dev/null 2>&1; then
    echo "ERROR: dpkg-deb not found. Install the dpkg package (Debian/Ubuntu)." >&2
    exit 1
fi

if command -v dpkg >/dev/null 2>&1; then
    deb_arch=$(dpkg --print-architecture)
else
    case "$(uname -m)" in
        x86_64) deb_arch="amd64" ;;
        aarch64) deb_arch="arm64" ;;
        *) deb_arch="$(uname -m)" ;;
    esac
fi

if [ "${SKIP_BUILD:-0}" != "1" ]; then
    cd "$root"
    cargo build --release -p captions-app
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/cadence-deb.XXXXXX")
trap 'rm -rf "$work"' EXIT
pkg="$work/cadence_${version}_${deb_arch}"

install -Dm755 "$root/target/release/cadence" "$pkg/usr/bin/cadence"
install -Dm755 "$root/target/release/cadence-cli" "$pkg/usr/bin/cadence-cli"
install -Dm755 "$root/target/release/cadence-mcp" "$pkg/usr/bin/cadence-mcp"

if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$pkg/usr/bin/cadence" "$pkg/usr/bin/cadence-cli" "$pkg/usr/bin/cadence-mcp" 2>/dev/null || true
fi

install -Dm644 "$root/packaging/io.github.marqzdt.Cadence.desktop" "$pkg/usr/share/applications/io.github.marqzdt.Cadence.desktop"
install -Dm644 "$root/packaging/io.github.marqzdt.Cadence.metainfo.xml" "$pkg/usr/share/metainfo/io.github.marqzdt.Cadence.metainfo.xml"
install -Dm644 "$root/assets/icons/cadence-512.png" "$pkg/usr/share/icons/hicolor/512x512/apps/io.github.marqzdt.Cadence.png"
install -Dm644 "$root/assets/icons/cadence-256.png" "$pkg/usr/share/icons/hicolor/256x256/apps/io.github.marqzdt.Cadence.png"
install -Dm644 "$root/assets/icons/cadence-128.png" "$pkg/usr/share/icons/hicolor/128x128/apps/io.github.marqzdt.Cadence.png"
install -Dm644 "$root/assets/icons/cadence-64.png" "$pkg/usr/share/icons/hicolor/64x64/apps/io.github.marqzdt.Cadence.png"

install -Dm644 "$root/LICENSE" "$pkg/usr/share/doc/cadence/LICENSE"
install -d "$pkg/usr/share/doc/cadence/fonts"
install -m644 "$root/assets/fonts/"*.txt "$root/assets/fonts/README.md" "$pkg/usr/share/doc/cadence/fonts/"

installed_size=$(du -sk "$pkg/usr" | awk '{print $1}')
mkdir -p "$pkg/DEBIAN"
cat > "$pkg/DEBIAN/control" <<EOF
Package: cadence
Version: ${deb_version}
Section: video
Priority: optional
Architecture: ${deb_arch}
Installed-Size: ${installed_size}
Depends: libc6, libgcc-s1, libfontconfig1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libvulkan1
Recommends: ffmpeg, mesa-vulkan-drivers
Maintainer: Cadence Contributors <cadence@users.noreply.github.com>
Description: Local studio for kinetic captions and animated titles
 Cadence is a 100% local desktop studio for creating kinetic captions and
 animated dynamic titles, featuring 41 templates, word-level transcription,
 local AI Creative Direction, CLI (cadence-cli), MCP server (cadence-mcp),
 and direct integration with FilmCraft, EffectCraft, and DaVinci Resolve.
EOF

out_file="$out_dir/cadence_${version}_${deb_arch}.deb"
dpkg-deb --build --root-owner-group "$pkg" "$out_file"
printf '\n.deb package generated at: %s\n' "$out_file"
