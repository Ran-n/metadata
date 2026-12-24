#!/usr/bin/env bash
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/12/24 03:22:10.782442
#+ Revised: 	2026/12/24 03:22:10.782442
# ------------------------------------------------------------------------------


# The checks to run on the maintainer's PC before every push to main or of a version tag: the format, Clippy with
# warnings as errors, every test but the real-terminal ones, and cargo audit (known vulnerabilities in Cargo.lock).
# The release workflow doesn't repeat them: it runs the tests on Linux and macOS only.
# Needs cargo-audit on PATH: cargo install cargo-audit --version 0.22.2 --locked
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

if ! command -v cargo-audit >/dev/null 2>&1; then
    echo "ci.sh: cargo-audit is not on PATH: cargo install cargo-audit --version 0.22.2 --locked" >&2
    exit 1
fi

cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --no-fail-fast
cargo audit
echo "ci.sh: all checks passed"
