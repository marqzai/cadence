#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
version=$(awk -F'"' '/^version[[:space:]]*=/ {print $2; exit}' "$root/Cargo.toml")
rpm_version=$(printf '%s' "$version" | sed 's/-/~/')
out_dir="${OUT_DIR:-$root/dist}"
mkdir -p "$out_dir"

if ! command -v rpmbuild >/dev/null 2>&1; then
    echo "ERROR: rpmbuild not found." >&2
    echo "Install with: sudo apt install rpm   (Debian/Ubuntu) or   sudo dnf install rpm-build   (Fedora)" >&2
    exit 1
fi

if [ "${SKIP_BUILD:-0}" != "1" ]; then
    cd "$root"
    cargo build --release -p captions-app
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/cadence-rpm.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/BUILD" "$work/RPMS" "$work/SOURCES/fonts" "$work/SPECS" "$work/SRPMS"

cp "$root/target/release/cadence" "$work/SOURCES/cadence"
cp "$root/target/release/cadence-cli" "$work/SOURCES/cadence-cli"
cp "$root/target/release/cadence-mcp" "$work/SOURCES/cadence-mcp"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$work/SOURCES/cadence" "$work/SOURCES/cadence-cli" "$work/SOURCES/cadence-mcp" 2>/dev/null || true
fi

cp "$root/packaging/io.github.marqzdt.Cadence.desktop" "$work/SOURCES/"
cp "$root/packaging/io.github.marqzdt.Cadence.metainfo.xml" "$work/SOURCES/"
cp "$root/assets/icons/cadence-512.png" "$work/SOURCES/"
cp "$root/assets/icons/cadence-256.png" "$work/SOURCES/"
cp "$root/assets/icons/cadence-128.png" "$work/SOURCES/"
cp "$root/assets/icons/cadence-64.png" "$work/SOURCES/"
cp "$root/LICENSE" "$work/SOURCES/"
cp "$root/assets/fonts/"*.txt "$root/assets/fonts/README.md" "$work/SOURCES/fonts/"
cp "$root/packaging/cadence.spec" "$work/SPECS/cadence.spec"

rpmbuild -bb \
    --define "_topdir $work" \
    --define "_version $rpm_version" \
    "$work/SPECS/cadence.spec"

rpm_file=$(find "$work/RPMS" -name '*.rpm' | head -n 1)
if [ -z "$rpm_file" ] || [ ! -f "$rpm_file" ]; then
    echo "ERROR: .rpm file was not generated." >&2
    exit 1
fi

dest="$out_dir/$(basename "$rpm_file")"
cp "$rpm_file" "$dest"
printf '\n.rpm package generated at: %s\n' "$dest"
