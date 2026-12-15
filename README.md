# vi-rust

A small vi-style text editor in Rust. The binary is `vi-rust`; the `vi` command is an alias the package installs
(`bin/vi` holding `#!pseudobsd-multicall vi-rust`, table row in `commands.d/vi`). It is a fork of
[orinfar](https://github.com/azaleacolburn/orinfar) by Azalea Colburn (see `UPSTREAM` for the
exact commit and `LICENSE` for the MIT/X11 license text, which is kept). The full upstream
history is the history of this repository.

## What it is

A modal terminal editor (normal, insert, `:` meta and `/` search modes) on `crossterm`: the
operators d, y and c, motions, text objects, counts, `.`, undo, registers, `/` with n and N,
and `:w`, `:q`, `:wq`, `:s`. It spawns no processes and starts no threads.

Build and run:

    cargo build --release
    target/release/vi-rust [file]

## Keys

Change is `c` and find-until is `t`, as in vi (upstream orinfar swaps them: change on `t`,
find-until on `c`). Both are bound in `OPERATORS` and `MOTIONS` in `src/main.rs`; `docs/MANUAL.md`
follows.

## Log directory

The editor writes a `log` and a `data` file. The directory is, in order: `$VI_RUST_LOG_DIR` when set
and non-empty (the directory must already exist, or its parent must), else the xdg state home under
the prefix `orinfar` (`$XDG_STATE_HOME/orinfar`, else `~/.local/state/orinfar`), else `<tmp>/vi-rust`
when no state home can be found (upstream panicked there). On the PS5 build (`cfg(target_vendor =
"sie")`) the default is `/data/pseudobsd/tmp/vi-rust` instead (the console has no home or state home;
`/data/pseudobsd/tmp` must exist).

## Differences from vi

Every deviation known today (also the list of known gaps):

- No visual mode, no redo, no marks, no `?` backward search, no `:` ex addresses or ranges; `:s`
  works on the whole buffer only.
- `cw` behaves like `dw` plus insert: the `w` motion is exclusive and stops at the next word, so
  `cw` on "foo bar" leaves "Xbar" (vi gives "X bar", as if `ce`).
- `t<char>` (find-until) moves back one character even when the target is not found (upstream
  `Buffer::find_until` decrements the cursor unconditionally); `T` does not exist.
- `:q` has no unsaved-changes check and no `!` forms; `:wq` and `:w` write the buffer as is, with no
  trailing newline added.
- Opening a path that does not exist creates an empty file at once (`src/cli.rs`), before any `:w`.
- No `unicode-width`: wide (CJK, emoji) and combining characters are counted as one column, so the
  cursor and the line-wrapping drift on them.
- Tests: one smoke test (`tests/smoke.rs`: insert, `:wq`, compare bytes). No unit tests, no tests
  for the motions, operators, undo, search or resize.
- Resizing the window is only handled by redrawing on crossterm's resize event; multiple view boxes
  (splits) are unfinished upstream.
- Upstream's own README calls these out as unimplemented: LSP, robust registers, marks.
- Not configurable, no `.exrc`, no `-R`, no `+cmd`, no multiple files on the command line.
- Anything else in vi that `docs/MANUAL.md` does not list is missing or untested.

## Package

`pseudobsd-package.json` is the package's input manifest. With `pseudobsd-pkg` (pseudobsd/pkg;
the psshd kit reads its path from `PSEUDOBSD_PKG=` when it is not on `PATH`), after
`tools/lane-setup.sh`:

    make package                                    # FreeBSD host: build/pkg-freebsd/vi-rust-<version>.pkg
    make package PS5=1 PS5_PAYLOAD_SDK=...          # build/pkg-ps5/vi-rust-<version>.pkg

## License and the PS5 build

The source is MIT/X11 (`LICENSE`). A PS5 ELF of this editor is linked against psshd's runtime,
which includes GPL-3 code (ps5-rust and the PS5 payload SDK), so that ELF is a GPL-3 combined
work. No PS5 ELFs are published while psshd is GPL-3: builds are local only.
