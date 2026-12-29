# STATUS — sigmaos-SigmaOS-watch

**Status:** Beta — implemented, tested, live-verified.

## Working

- Full option surface: `-n/-t/-d/-g/-e/-b/-q/-p/-r/-x/-c/-C/-w/-h/-v`
  plus long forms and `--opt=value`
- Alternate-screen frame loop with header `Every Ns: cmd host: ctime`
- `sh -c` and direct `-x` exec modes; stdout captured per cycle
- `-g` change-exit, `-e` error-exit (propagates command code),
  `-q` equexit counter, `-b` BEL, `-p` precise boundary scheduling
- SIGWINCH-triggered early redraw (suppressed by `-r`), SIGINT/SIGTERM
  clean alt-screen restore via ≤50 ms interruptible wait
- `-d` line-diff highlighting: common affix + LCS DP (≤4M cells),
  reverse-video wrap

## Verification

- 29 tests green (15 lib + 14 CLI); clippy `-D warnings` + fmt clean
- Live runs vs procps-ng 4.0.4 `watch`: `-g` exits 0 on change,
  `-e` propagates exit 3, `-q 2` exits on stable output, `-t`
  omits header, BEL bytes emitted on error, alt-screen sequences
  bracket the session

## Known limits

- ANSI stream is compact (`?1049h`/`H`+`2J`/`?1049l`) rather than
  procps's full ncurses/palette-probe sequence — visually equivalent,
  not byte-identical
- `-d` highlights whole changed lines; procps redraws intra-line
  diffs in place
- `-c`/`-C` accepted but output always passes through raw (terminal
  interprets colors either way)
- No `--no-wrap`-aware reflow, no title-position cursor tricks

## Next

- Optional ncurses-style in-place diff renderer; `SIGWINCH`-driven
  immediate command re-run parity audit.
