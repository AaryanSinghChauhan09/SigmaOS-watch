# SigmaOS-watch — Development Plan

> **Last Updated:** 2027-01-02 · **Domain:** Desktop Environment, Wayland, Display & Theming · **Maturity:** `Beta`

## 1. Current State & Contract

- **Description:** Periodically execute a command and display its output: interval scheduling, alternate-screen redraw, change/error/equexit exits, diff highlighting
- **Language / Scope:** `Rust` (2 source files, 691 non-empty LOC, 1 test files)
- **Provides:** `watch`, `sigmaos-watch`, `command-monitor`
- **Depends On:** None declared
- **Test Evidence:** 29 tests green; live-verified vs procps-ng 4.0.4 watch for -g/-e/-q/-t/-n/-b/-d frame semantics

## 2. Open-Source OS Parity Benchmarks

External distributions are referenced strictly as engineering benchmarks; shipped `SigmaOS-watch` code and docs remain 100% SigmaOS-branded (`GPL-3.0-or-later`).

- **Fleet Domain Benchmarks:** Omarchy Hyprland UX, Sway/River, KDE Plasma, Linux Mint Cinnamon, GTK/Qt/Kvantum theming, greetd/SDDM.
- **Debian / Stable Baseline:** Debian Desktop Tasks (`tasksel`), XDG Base Directory compliance, and PipeWire + WirePlumber audio
- **Cross-Distro Inspiration:** Mint Cinnamon/XApp, Pop!_OS `COSMIC`/`pop-shell`/`hidpi-daemon`, elementary Pantheon HIG, and Bodhi `Moksha`/low-RAM ergonomics
- **Domain Engineering Rule:** Keep themes/keybindings declarative and swappable; bundle assets offline without external CDNs.

## 3. Phased Development Roadmap

### Phase 1 — Active Milestone
- ncurses-faithful diff redraw; --color interpretation modes

### Phase 2 — Open-Source OS Parity & Hardening
- Verify config schema validation and theme-swap dry-run tests.
- Ensure GTK/Qt/icon/font/cursor parity across SigmaOS distro personas.

### Phase 3 — Fleet Integration & Release Readiness
- Keep `COMPONENT.toml` (`provides`/`depends_on`) and `tools-sigmaos.sh` synced with `SigmaOS/COMPONENTS.toml`.
- Maintain AAA + FIRST unit and `tests/` CLI integration tests (including deterministic failure-path tests).
- Sync `STATUS.md`, `CHANGELOG.md`, and `wiki/` to `origin/main` and `<repo>.wiki.git`.

## 4. Verification Gate

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

## 5. See Also

- [Home](Home.md)
- [README](../README.md) · [STATUS](../STATUS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [Future Plan: Linux & BSD Parity](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Future-Plan-Linux-and-BSD-Parity)
- [Competitor Parity & Gap Matrix](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Competitor-Parity-And-Gap-Matrix)
