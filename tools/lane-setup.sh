#!/bin/sh
# Prepare this checkout (a fresh clone or a git worktree) for the PS5 build:
# initialize the psshd submodule, then psshd's package-kit setup (vendor link).
# tools/console-run.sh --elf in psshd runs this before `make build/vi-rust.elf`.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
git -C "$root" submodule update --init psshd
exec "$root/psshd/tools/package-kit/setup.sh" "$root"
