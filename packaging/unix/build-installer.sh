#!/bin/sh
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/11/29 20:04:28.152338
#+ Revised: 	2026/11/29 20:09:33.384116
# ------------------------------------------------------------------------------

# Builds the Linux or macOS setup, dist/metadata-<version>-<target>-setup.sh: setup.sh.in with the release build of
# the program carried at its end. The version comes from Cargo.toml and the file name from
# `metadata-sign asset-name <target> setup`, the one place release names are made.
#
#   packaging/unix/build-installer.sh <target> [--binary <file>] [--out <folder>]
#
# <target> is linux-x86_64, linux-aarch64, macos-x86_64 or macos-aarch64. The program defaults to
# target/<rust target>/release/metadata, the folder to dist/. Prints the setup's path.
set -eu

fail() { printf 'build-installer: %s\n' "$*" >&2; exit 1; }

root=$(cd "$(dirname "$0")/../.." && pwd)
[ $# -ge 1 ] || fail "name the target: linux-x86_64, linux-aarch64, macos-x86_64 or macos-aarch64"
target=$1
shift
case "$target" in
    linux-x86_64) rust_target=x86_64-unknown-linux-musl ;;
    linux-aarch64) rust_target=aarch64-unknown-linux-musl ;;
    macos-x86_64) rust_target=x86_64-apple-darwin ;;
    macos-aarch64) rust_target=aarch64-apple-darwin ;;
    *) fail "$target isn't a Linux or macOS release target" ;;
esac
binary=$root/target/$rust_target/release/metadata
out=$root/dist
while [ $# -gt 0 ]; do
    case "$1" in
        --binary) binary=$2; shift 2 ;;
        --out) out=$2; shift 2 ;;
        *) fail "unknown option $1" ;;
    esac
done
[ -f "$binary" ] || fail "no program at $binary: build it with METADATA_RELEASE_TARGET=$target first"

version=$(awk -F'"' '/^\[/ { package = ($0 == "[package]") } package && /^version *=/ { print $2; exit }' "$root/Cargo.toml")
[ -n "$version" ] || fail "Cargo.toml has no package version"
name=$(cd "$root" && cargo run --quiet --locked --release --bin metadata-sign -- asset-name "$target" setup)
case "$name" in
    "metadata-$version-"*) ;;
    *) fail "metadata-sign names $name, not version $version" ;;
esac

mkdir -p "$out"
setup=$out/$name
sed -e "s/@VERSION@/$version/g" -e "s/@TARGET@/$target/g" -e "s/@SETUP_NAME@/$name/g" \
    "$root/packaging/unix/setup.sh.in" >"$setup.part"
cat "$binary" >>"$setup.part"
chmod 755 "$setup.part"
mv -f "$setup.part" "$setup"
[ -s "$setup" ] || fail "$setup wasn't written"
printf '%s\n' "$setup"
