<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:17.574911
+ Revised: 	2026/12/24 19:29:54.039712
-->

# Releases

[README](../README.md) · [Design decisions](design-decisions.md) · **Releases** · [Third-party licenses](third-party-licenses.md)

How a release is built, signed and published. The updater offers a release only when its program, `.b3` and
`.minisig` are all there for the user's system (design decisions, section 12).

## Assets

Every release file name comes from one place, `model::update::target` (`asset_name`, `setup_name`); the release
steps get it from `metadata-sign asset-name <target> [setup]` instead of spelling it out.

| Target | Runner | Rust target | Portable | Setup |
|---|---|---|---|---|
| `windows-x86_64` | `windows-latest` | `x86_64-pc-windows-msvc` | `metadata-<v>-windows-x86_64-portable.exe` | `metadata-<v>-windows-x86_64-setup.exe` |
| `windows-aarch64` | `windows-11-arm` | `aarch64-pc-windows-msvc` | `metadata-<v>-windows-aarch64-portable.exe` | `metadata-<v>-windows-aarch64-setup.exe` |
| `linux-x86_64` | `ubuntu-latest` | `x86_64-unknown-linux-musl` (zig, static) | `metadata-<v>-linux-x86_64-portable` | `metadata-<v>-linux-x86_64-setup.sh` |
| `linux-aarch64` | `ubuntu-24.04-arm` | `aarch64-unknown-linux-musl` (zig, static) | `metadata-<v>-linux-aarch64-portable` | `metadata-<v>-linux-aarch64-setup.sh` |
| `macos-x86_64` | `macos-15-intel` | `x86_64-apple-darwin` | `metadata-<v>-macos-x86_64-portable` | `metadata-<v>-macos-x86_64-setup.sh` |
| `macos-aarch64` | `macos-latest` | `aarch64-apple-darwin` | `metadata-<v>-macos-aarch64-portable` | `metadata-<v>-macos-aarch64-setup.sh` |

Each file gets a `.b3` (one `b3sum` line) and a `.minisig` beside it: 12 files, 36 in a release. The updater
downloads the portable program for an installed copy too; the setups install that same program.

## The setups

The updater can replace what either installs, and both leave the settings when uninstalled.

- **Windows** (Inno Setup 6, `packaging/windows/`): installs for all users, with administrator rights, into
  `C:\Program Files\metadata`, and adds it to the computer's `PATH`. Its first question, or `/CURRENTUSER`, installs for
  one user instead, without them: into `%LOCALAPPDATA%\Programs\metadata` and that user's `PATH`. Run over an existing
  installation, it keeps that one's mode and folder. Either way it adds a Start menu shortcut (and, if ticked, a desktop one) that opens the settings screen, and an entry in
  the installed apps named `metadata`, by Breren, with its version. Its application id never changes, so a newer
  setup upgrades in place; after an in-app update the program corrects that entry's version itself.
- **Linux and macOS** (`packaging/unix/`): a `sh` script carrying the program, installing it for the current user,
  without sudo, as
  `~/.local/bin/metadata` (or `$XDG_BIN_HOME`, or `METADATA_INSTALL_DIR`) and adding that folder to `PATH` in
  `~/.profile` (and `~/.zprofile` on macOS) when it isn't there; `--uninstall` takes both away again, and so does the
  uninstaller it leaves at `~/.local/share/metadata/uninstall.sh` (the script without the program, uninstalling by
  default), so a deleted setup file doesn't strand an installation.

Build and test them locally:

```sh
pwsh packaging/windows/build-installer.ps1 [-Target windows-x86_64] [-Binary <exe>] [-OutDir dist]
pwsh packaging/windows/test-installer.ps1 -Installer dist/metadata-<v>-windows-x86_64-setup.exe
sh packaging/unix/build-installer.sh linux-x86_64 [--binary <file>] [--out dist]
sh packaging/unix/test-installer.sh dist/metadata-<v>-linux-x86_64-setup.sh
```

The Windows test refuses to run while metadata is installed, since it uses the real Start menu, desktop, `PATH` and
installed-apps list. It installs for one user into a scratch folder in `target/`, reinstalls, uninstalls and fails on
anything left behind or changed in `PATH`; run as an administrator, as the release workflow does, it then does the same
for all users in Program Files. The Unix test runs with a scratch home in `target/`, so it never touches a real
installation.

## Building by hand

The release workflow builds everything; to build one target yourself, name it, which turns the updater on (a build
without it is a build from source):

```sh
METADATA_RELEASE_TARGET=windows-x86_64 cargo build --release --locked --target x86_64-pc-windows-msvc
METADATA_RELEASE_TARGET=linux-x86_64 cargo zigbuild --release --locked --target x86_64-unknown-linux-musl
```

`cargo zigbuild` needs [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild) and zig on `PATH`
(`pip install ziglang cargo-zigbuild`).

## Signing

Sign from the tag's checkout: `metadata-sign` refuses a file whose name isn't of the checkout's version.

```sh
gpg --batch -q --pinentry-mode error -d ~/.release-keys/metadata-release-signing.key.gpg \
  | cargo run --release --bin metadata-sign -- sign - $(ls dist/metadata-<v>-* | grep -v '\.b3$')
cargo run --release --bin metadata-sign -- verify $(ls dist/metadata-<v>-* | grep -v '\.b3$\|\.minisig$')
```

Pipe from Bash, not Windows PowerShell 5.1, which re-encodes what it pipes. Another maintainer can pipe the key from
KeePassXC instead: `keepassxc-cli show -s -a Password <database> "metadata release signing key" | metadata-sign sign - …`.

## The keys

| Key | Where it lives |
|---|---|
| Signing key | `~/.release-keys/metadata-release-signing.key.gpg`, encrypted to the maintainer's GPG key (the `GPG` line of `CONTRIBUTORS`), and a copy in the maintainer's password manager |
| Backup key | Only in the maintainer's password manager, never on the machine that signs |

Both public keys are built in (`model/update/signature.rs`) and published in the README; a test compares the two.
If the signing key is lost or stolen, sign the next release with the backup key and ship, in that release, the backup
and a newly made key as the built-in pair (`metadata-sign keygen <file>` makes one; it never overwrites a file).
Losing both keys means a manual download for everyone. The signing key never goes to CI or a forge.

## Publishing

1. After any dependency change, refresh `docs/third-party-licenses.md`
   (`METADATA_BLESS=1 cargo test --test third_party_licenses`); the test suite fails while it is stale.
2. Run the whole test suite (`cargo test --all-features -- --include-ignored`) and `bash packaging/ci.sh`, which must
   pass before every push to `main` or of a version tag: the format, Clippy, the tests and `cargo audit`.
   Before tagging, a hand-started run of the Release workflow (Actions → Release → Run workflow) builds and tests
   everything without publishing.
3. Bump the version, move `[Unreleased]` in `CHANGELOG.md` to the new version, commit, tag `vX.Y.Z` and push the
   branch and the tag to GitHub and GitLab.
4. The tag starts `.github/workflows/release.yml`: it checks the tag against `Cargo.toml` and the changelog, runs
   the tests on Linux and macOS (Windows passed on the PC, step 2), builds and tests every program and setup on its own runner, writes and
   checks the `.b3` files, attests each file's provenance and publishes a **draft** release with the 24 files.
5. Download the draft's files into `dist/` (`gh release download vX.Y.Z -D dist`), check them
   (`cd dist && b3sum --check *.b3`, and `gh attestation verify <file> --repo Ran-n/metadata` for each), sign them as
   above from the tag's checkout, verify, and upload the `.minisig` files to the draft
   (`gh release upload vX.Y.Z dist/*.minisig`).
6. Create the release `metadata X.Y.Z` on GitLab with the same notes and all 36 files; check that it
   lists every file at its size. GitLab must carry everything: the updater asks it on every check.
7. Publish the GitHub draft. The updater sees only published releases, and offers nothing without its `.minisig`.
