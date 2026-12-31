# commit-hooks

Personal git commit checks as a single Rust binary. It is driven by my global git hook (`core.hooksPath` from my dotfiles): a set of checks over staged files plus three commit-message rules, each selected by hook id.

## Usage

```bash
commit-hooks <hook-id> [hook-args...] [filenames...]
```

The global hook invokes the pinned binary with the hook id first and the matched filenames after it. Fixers rewrite files in place and exit non-zero, so the hook surfaces them for review instead of auto-staging.

List the available hooks with:

```bash
commit-hooks --list
```

## Hooks

Checks over staged files:

- `check-added-large-files` — prevent giant files from being committed
- `check-case-conflict` — check for files that would conflict on case-insensitive filesystems
- `check-docstring-first` — check that a module docstring appears first
- `check-english-message` — reject non-English scripts in a commit message
- `check-executables-have-shebangs` — ensure executables have a shebang (only regular files with an executable mode bit are inspected)
- `check-json` — validate JSON syntax (rejects duplicate keys); `--jsonc` also accepts comments and trailing commas while keeping every other JSON5-ism rejected; `--json5` accepts the full JSON5 dialect (still rejecting duplicate keys and missing commas)
- `check-merge-conflict` — check for files that contain merge conflict strings
- `check-symlinks` — check for symlinks which do not point to anything
- `check-vcs-permalinks` — ensure links to VCS websites are permalinks
- `check-xml` — validate XML syntax
- `debug-statements` — check for debugger imports and `breakpoint()` calls
- `end-of-file-fixer` — ensure files end with exactly one newline
- `mixed-line-ending` — replace or check mixed line endings
- `requirements-txt-fixer` — sort entries in requirements.txt / constraints.txt
- `trailing-whitespace` — trim trailing whitespace

Commit-message checks:

- `require-signed-commit` — require `commit.gpgsign` to be enabled so every commit is signed (backend-agnostic, GPG or SSH)
- `check-commit-trailer` — require a fixed trailer as the last line of the commit message (`--trailer`, default the Claude Code `Co-Authored-By` line); `--add` appends it when missing instead of failing
- `docs-skip-ci` — require `docs` commit subjects to end with `[skip ci]` (`--type` and `--suffix` override both). The rule only applies when the repository has CI to skip: it passes unless `.github/workflows` contains a `.yml`/`.yaml` file (`--workflow-dir` overrides the directory).
- `check-english-message` — reject non-English scripts in a commit message. ASCII, non-ASCII Latin letters (`café`, `naïve`), general punctuation, symbols and emoji are allowed; other alphabetic scripts (CJK, Cyrillic, Greek, Arabic, …), CJK/fullwidth punctuation and fullwidth Latin forms are rejected. Only the message body git stores is checked: `#` comment lines and the `git commit -v` scissors section are ignored.

The four `commit-msg` hooks take the message file path as their only filename and exempt `Revert` commits, whose messages git generates.

Text-oriented hooks skip files that look binary (a NUL or other control byte in the first kilobyte) instead of rewriting them, and `check-executables-have-shebangs` only inspects regular files whose mode has an executable bit set, so the hooks are safe to run over every staged file.

## Building

CI builds a release binary for every supported target and attaches it to a GitHub Release. Every push publishes to the rolling `nightly` release; pushing a `v*` tag releases to that tag. Grab the archive for your target:

| Target | Platform |
| ---------------------------- | -------- |
| `x86_64-unknown-linux-gnu` | Linux, x86_64, glibc |
| `x86_64-unknown-linux-musl` | Linux, x86_64, statically linked |
| `aarch64-unknown-linux-gnu` | Linux, arm64, glibc |
| `aarch64-unknown-linux-musl` | Linux, arm64, statically linked |
| `x86_64-apple-darwin` | macOS, Intel |
| `aarch64-apple-darwin` | macOS, Apple silicon |

Each archive is named `commit-hooks-<target>.tar.xz` and contains the `commit-hooks` binary. Linux targets are cross-compiled with [cross-rs](https://github.com/cross-rs/cross) from a fixed toolchain image; the macOS targets build natively on matching runners.

To build from source instead:

```bash
# native
cargo build --release

# a specific target (Linux targets cross-compile via cross-rs)
cross build --release --target x86_64-unknown-linux-musl
```

## Development

- `cargo test` runs the unit tests.
- Each hook lives in `src/hooks/<name>.rs` and exposes `run(args) -> i32`.

## License

MIT
