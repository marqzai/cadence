#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out_dir="${OUT_DIR:-$root/dist}"
mkdir -p "$out_dir"

do_deb=0
do_rpm=0
do_appimage=0
do_flatpak=0

if [ "$#" -eq 0 ]; then
    do_deb=1
    do_rpm=1
    do_appimage=1
    do_flatpak=1
else
    for arg in "$@"; do
        case "$arg" in
            --deb) do_deb=1 ;;
            --rpm) do_rpm=1 ;;
            --appimage) do_appimage=1 ;;
            --flatpak) do_flatpak=1 ;;
            --all)
                do_deb=1
                do_rpm=1
                do_appimage=1
                do_flatpak=1
                ;;
            -h|--help)
                echo "Usage: sh packaging/build-all.sh [--all | --deb --rpm --appimage --flatpak]"
                exit 0
                ;;
            *)
                echo "Unknown option: $arg" >&2
                exit 1
                ;;
        esac
    done
fi

if [ "$do_deb" = "1" ] || [ "$do_rpm" = "1" ] || [ "$do_appimage" = "1" ]; then
    cd "$root"
    cargo build --release -p captions-app
fi

if [ "$do_deb" = "1" ]; then
    OUT_DIR="$out_dir" SKIP_BUILD=1 sh "$root/packaging/build-deb.sh"
fi

if [ "$do_rpm" = "1" ]; then
    OUT_DIR="$out_dir" SKIP_BUILD=1 sh "$root/packaging/build-rpm.sh"
fi

if [ "$do_appimage" = "1" ]; then
    OUT_DIR="$out_dir" SKIP_BUILD=1 sh "$root/packaging/build-appimage.sh"
fi

if [ "$do_flatpak" = "1" ]; then
    OUT_DIR="$out_dir" sh "$root/packaging/build-flatpak.sh"
fi

printf '\n=== Artifacts in %s ===\n' "$out_dir"
ls -lh "$out_dir"
