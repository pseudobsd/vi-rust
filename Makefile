# Build vi as a PS5 ELF against psshd's runtime: psshd's package kit does
# all of it (psshd/tools/package-kit/README.md).
#
#   tools/lane-setup.sh                         # once per clone or worktree
#   make PS5_PAYLOAD_SDK=/path/to/ps5-payload-sdk   # -> build/vi-rust.elf
#   make PS5_PAYLOAD_SDK=... inventory          # relicense inventory
#
# A host build needs none of this: cargo build --release.

PKG_BIN := vi-rust
PKG_CMDS := vi
include psshd/tools/package-kit/package.mk
