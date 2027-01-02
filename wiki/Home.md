# SigmaOS-watch

Periodically execute a command and display its output: interval scheduling, alternate-screen redraw, change/error/equexit exits, diff highlighting

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `watch`, `sigmaos-watch`, `command-monitor`
- **Depends on:** none declared
- **Test evidence:** `29 tests green; live-verified vs procps-ng 4.0.4 watch for -g/-e/-q/-t/-n/-b/-d frame semantics`
- **Next milestone:** ncurses-faithful diff redraw; --color interpretation modes

## Overview

Periodically execute a command and display its output — a Rust port
of the procps-ng `watch(1)` utility.

## Usage

```sh
SigmaOS-watch [options] command
```

Runs `command` via `sh -c` every 2 seconds (configurable), redraws
an alternate-screen frame each cycle, and prints a header with the
interval, command, hostname, and timestamp.

### Options

| Flag | Long | Effect |
|------|------|--------|
| `-n SECS` | `--interval` | seconds between updates (float, default 2) |
| `-t` | `--no-title` | turn off the header |
| `-d` | `--differences[=permanent]` | highlight changed lines (reverse video) |
| `-g` | `--chgexit` | exit when output changes |
| `-e` | `--errexit` | exit if command exits non-zero (propagates code) |
| `-b` | `--beep` | BEL when command exits non-zero |
| `-q N` | `--equexit N` | exit after N consecutive unchanged cycles |
| `-p` | `--precise` | schedule on interval boundaries |
| `-r` | `--no-rerun` | ignore window-resize redraws |
| `-x` | `--exec` | exec command directly instead of `sh -c` |
| `-c`/`-C` | `--color`/`--no-color` | accepted; output passes through raw |
| `-w` | `--no-wrap` | accepted (terminal handles wrapping) |
| `-h`/`-v` | `--help`/`--version` | help / version |

## Fidelity notes

Semantics match procps-ng `watch` (verified against 4.0.4): exit
codes for `-g`/`-e`/`-q`, header format `Every Ns: cmd host: ctime`,
alternate-screen enter/leave, BEL on error, last-flag-wins clusters,
`-F`-style attached/separate option arguments.

The ANSI byte stream is intentionally simpler than procps's
ncurses/palette-probing output: we emit `?1049h`/`?1049l` plus
`H`+`2J` per frame rather than the full terminfo initialization.
`-d` highlights changed lines via LCS line alignment (common
prefix/suffix + DP up to 4M cells) wrapped in `\x1b[7m` — procps
redraws only the diff in place.

## Build & test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

## License

GPL-3.0-or-later. SigmaOS identity only.

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-watch)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
