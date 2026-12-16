#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
version=$(awk -F'"' '/^version[[:space:]]*=/ {print $2; exit}' "$root/Cargo.toml")
arch=$(uname -m)
out_dir="${OUT_DIR:-$root/dist}"
mkdir -p "$out_dir"

if [ "${SKIP_BUILD:-0}" != "1" ]; then
    cd "$root"
    cargo build --release -p captions-app
fi

# Locate or download appimagetool
appimagetool_bin=""
appimagetool_extra=""
if command -v appimagetool >/dev/null 2>&1; then
    appimagetool_bin=$(command -v appimagetool)
elif [ "${AUTO_DOWNLOAD_APPIMAGETOOL:-1}" = "1" ]; then
    cache_dir="${XDG_CACHE_HOME:-$HOME/.cache}/cadence-packaging"
    mkdir -p "$cache_dir"
    cached="$cache_dir/appimagetool-${arch}.AppImage"
    if [ ! -x "$cached" ]; then
        url="https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${arch}.AppImage"
        echo "Downloading appimagetool (${arch}) to ${cached}..."
        curl -fsSL "$url" -o "$cached"
        chmod +x "$cached"
    fi
    appimagetool_bin="$cached"
    appimagetool_extra="--appimage-extract-and-run"
else
    echo "ERROR: appimagetool not found on PATH (set AUTO_DOWNLOAD_APPIMAGETOOL=1 to download automatically)." >&2
    exit 1
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/cadence-appimage.XXXXXX")
trap 'rm -rf "$work"' EXIT
appdir="$work/Cadence.AppDir"

install -Dm755 "$root/target/release/cadence" "$appdir/usr/bin/cadence"
install -Dm755 "$root/target/release/cadence-cli" "$appdir/usr/bin/cadence-cli"
install -Dm755 "$root/target/release/cadence-mcp" "$appdir/usr/bin/cadence-mcp"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$appdir/usr/bin/cadence" "$appdir/usr/bin/cadence-cli" "$appdir/usr/bin/cadence-mcp" 2>/dev/null || true
fi

install -Dm644 "$root/packaging/io.github.marqzdt.Cadence.desktop" "$appdir/io.github.marqzdt.Cadence.desktop"
install -Dm644 "$root/packaging/io.github.marqzdt.Cadence.desktop" "$appdir/usr/share/applications/io.github.marqzdt.Cadence.desktop"
install -Dm644 "$root/packaging/io.github.marqzdt.Cadence.metainfo.xml" "$appdir/usr/share/metainfo/io.github.marqzdt.Cadence.metainfo.xml"
install -Dm644 "$root/assets/icons/cadence-256.png" "$appdir/io.github.marqzdt.Cadence.png"
ln -sf io.github.marqzdt.Cadence.png "$appdir/.DirIcon"
install -Dm644 "$root/assets/icons/cadence-512.png" "$appdir/usr/share/icons/hicolor/512x512/apps/io.github.marqzdt.Cadence.png"
install -Dm644 "$root/assets/icons/cadence-256.png" "$appdir/usr/share/icons/hicolor/256x256/apps/io.github.marqzdt.Cadence.png"
install -Dm644 "$root/assets/icons/cadence-128.png" "$appdir/usr/share/icons/hicolor/128x128/apps/io.github.marqzdt.Cadence.png"
install -Dm644 "$root/assets/icons/cadence-64.png" "$appdir/usr/share/icons/hicolor/64x64/apps/io.github.marqzdt.Cadence.png"
install -Dm644 "$root/LICENSE" "$appdir/usr/share/licenses/cadence/LICENSE"
install -d "$appdir/usr/share/licenses/cadence/fonts"
install -m644 "$root/assets/fonts/"*.txt "$root/assets/fonts/README.md" "$appdir/usr/share/licenses/cadence/fonts/"

cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
export PATH="$HERE/usr/bin:$PATH"
case "${1:-}" in
    --cli)
        shift
        exec "$HERE/usr/bin/cadence-cli" "$@"
        ;;
    --mcp)
        shift
        exec "$HERE/usr/bin/cadence-mcp" "$@"
        ;;
    *)
        exec "$HERE/usr/bin/cadence" "$@"
        ;;
esac
EOF
chmod +x "$appdir/AppRun"

out_file="$out_dir/Cadence-${version}-${arch}.AppImage"
if [ -n "$appimagetool_extra" ]; then
    ARCH="$arch" "$appimagetool_bin" "$appimagetool_extra" "$appdir" "$out_file"
else
    ARCH="$arch" "$appimagetool_bin" "$appdir" "$out_file"
fi
chmod +x "$out_file"
printf '\nAppImage package generated at: %s\n' "$out_file"
