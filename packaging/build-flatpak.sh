#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
version=$(awk -F'"' '/^version[[:space:]]*=/ {print $2; exit}' "$root/Cargo.toml")
arch=$(uname -m)
out_dir="${OUT_DIR:-$root/dist}"
mkdir -p "$out_dir"

work=$(mktemp -d "${TMPDIR:-/tmp}/cadence-flatpak.XXXXXX")
trap 'rm -rf "$work"' EXIT
source_dir="$work/source"
mkdir -p "$source_dir/.cargo"
cp -a "$root/Cargo.toml" "$root/Cargo.lock" "$root/LICENSE" "$root/crates" "$root/assets" "$root/packaging" "$source_dir/"

cd "$root"
cargo vendor --locked "$source_dir/vendor" >/dev/null
printf '[source.crates-io]\nreplace-with = "vendored-sources"\n[source.vendored-sources]\ndirectory = "vendor"\n' > "$source_dir/.cargo/config.toml"

if command -v flatpak-builder >/dev/null 2>&1; then
    flatpak-builder --disable-rofiles-fuse --default-branch=stable --repo="$work/repo" --state-dir="$work/state" "$work/build" "$source_dir/packaging/io.github.marqzdt.Cadence.yml"
else
    flatpak run --filesystem="$work":create org.flatpak.Builder --disable-rofiles-fuse --default-branch=stable --repo="$work/repo" --state-dir="$work/state" "$work/build" "$source_dir/packaging/io.github.marqzdt.Cadence.yml"
fi

bundle="$out_dir/Cadence-${version}-${arch}.flatpak"
flatpak build-bundle "$work/repo" "$bundle" io.github.marqzdt.Cadence stable
printf '\nFlatpak package generated at: %s\n' "$bundle"
