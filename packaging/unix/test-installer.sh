#!/bin/sh
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/11/29 20:04:28.201839
#+ Revised: 	2026/11/30 12:43:44.628022
# ------------------------------------------------------------------------------

# Installs, reinstalls and uninstalls a Linux or macOS setup, checking each step; run before any upload.
#
#   packaging/unix/test-installer.sh <setup.sh>
#
# Runs with a scratch home inside target/, so a real installation is never touched: checks the program, its
# version, the PATH line a new login shell picks up, the manifest, that reinstalling works, and that uninstalling
# leaves nothing but the settings. Deletes nothing outside target/.
set -eu

fail() { printf 'FAILED: %s\n' "$*" >&2; exit 1; }
ok() { printf 'ok: %s\n' "$*"; }

[ $# -eq 1 ] || fail "name the setup to test"
setup=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
root=$(cd "$(dirname "$0")/../.." && pwd)
version=$(awk -F'"' '/^\[/ { package = ($0 == "[package]") } package && /^version *=/ { print $2; exit }' "$root/Cargo.toml")
scratch=$root/target/installer-test-$$
case "$scratch" in "$root/target/"*) ;; *) fail "refusing to use $scratch: it is outside $root/target" ;; esac
rm -rf "$scratch"
mkdir -p "$scratch/home/.config/metadata"
trap 'rm -rf "$scratch"' EXIT

home=$scratch/home
bin=$home/.local/bin/metadata
settings=$home/.config/metadata/config.toml
printf 'author = "Test <test@example.com>"\n' >"$settings"
printf '# the tester'"'"'s own profile line\n' >"$home/.profile"
before=$(cat "$home/.profile")
# a plain PATH without the install folder, as a new user's would be
run() { env -i HOME="$home" PATH=/usr/bin:/bin sh "$setup" "$@"; }

run >"$scratch/install.log" || { cat "$scratch/install.log"; fail "the setup didn't install"; }
[ -x "$bin" ] && ok "the program is at $bin" || fail "no program at $bin"
answer=$("$bin" --version)
[ "$answer" = "metadata $version" ] && ok "metadata --version says $answer" || fail "metadata --version says $answer"
found=$(env -i HOME="$home" PATH=/usr/bin:/bin sh -lc 'command -v metadata' || true)
[ "$found" = "$bin" ] && ok "a new login shell finds $found" || fail "a new login shell finds \"$found\", not $bin"
grep -q "^bin=$bin\$" "$home/.local/share/metadata/installed" && ok "the manifest names the program" ||
    fail "the manifest doesn't name $bin"
uninstaller=$home/.local/share/metadata/uninstall.sh
[ -x "$uninstaller" ] && ok "the uninstaller is at $uninstaller" || fail "no uninstaller at $uninstaller"
grep -q '^__METADATA_PROGRAM_BELOW__$' "$uninstaller" && fail "the uninstaller carries the program"
grep -q '^DEFAULT=uninstall$' "$uninstaller" && ok "the uninstaller is the script alone, uninstalling by default" ||
    fail "the uninstaller doesn't uninstall by default"
grep -q "sh $uninstaller" "$scratch/install.log" && ok "the setup names the uninstaller" ||
    fail "the setup doesn't say how to uninstall: $(cat "$scratch/install.log")"

run >"$scratch/reinstall.log" || { cat "$scratch/reinstall.log"; fail "installing again failed"; }
[ "$("$bin" --version)" = "metadata $version" ] && ok "installing again over itself works" || fail "reinstall broke it"
[ "$(grep -c 'metadata installer' "$home/.profile")" -eq 1 ] && ok "the PATH line is there once" ||
    fail "the PATH line is there $(grep -c 'metadata installer' "$home/.profile") times"

touch "$home/.local/bin/.metadata.old-123"
run --uninstall >"$scratch/uninstall.log" || { cat "$scratch/uninstall.log"; fail "the setup didn't uninstall"; }
[ ! -e "$bin" ] && ok "uninstalling removes the program" || fail "$bin is still there"
[ ! -e "$home/.local/bin/.metadata.old-123" ] && ok "and the updater's leftovers" || fail "a leftover is still there"
[ ! -e "$home/.local/share/metadata" ] && ok "and the manifest" || fail "$home/.local/share/metadata is still there"
[ "$(cat "$home/.profile")" = "$before" ] && ok "the profile is as it was" ||
    fail "the profile changed: $(cat "$home/.profile")"
[ -f "$settings" ] && ok "the settings stay" || fail "the settings went"
if run --uninstall >/dev/null 2>&1; then fail "uninstalling twice didn't say it isn't installed"; fi
ok "uninstalling again says it isn't installed"

# once the setup file is gone: install, then uninstall with the uninstaller alone
run >"$scratch/install-again.log" || { cat "$scratch/install-again.log"; fail "installing after uninstalling failed"; }
env -i HOME="$home" PATH=/usr/bin:/bin sh "$uninstaller" >"$scratch/uninstaller.log" ||
    { cat "$scratch/uninstaller.log"; fail "the uninstaller didn't uninstall"; }
[ ! -e "$bin" ] && ok "the uninstaller removes the program" || fail "$bin is still there after the uninstaller"
[ ! -e "$home/.local/share/metadata" ] && ok "and itself, with the manifest" ||
    fail "$home/.local/share/metadata is still there: $(ls -A "$home/.local/share/metadata")"
[ "$(cat "$home/.profile")" = "$before" ] && ok "the profile is as it was" ||
    fail "the profile changed: $(cat "$home/.profile")"
[ -f "$settings" ] && ok "the settings stay after the uninstaller" || fail "the settings went"
printf 'the setup %s passed\n' "$setup"
