// SPDX-License-Identifier: GPL-3.0-or-later
//! watch — execute a command periodically and display its output.
//!
//! Faithful-in-spirit port of procps-ng `watch(1)`:
//!
//! - runs `sh -c CMD` (or execs directly with `-x`) every interval
//! - alternate-screen + home/clear redraw each cycle
//! - header `Every Ns: CMD host: timestamp` unless `-t`
//! - `-n` float interval, `-g` exit-on-change, `-e` exit-on-error,
//!   `-b` beep on error, `-q N` exit after N unchanged cycles,
//!   `-p` precise interval scheduling, `-d` changed-line highlight
//!
//! Rendering uses a compact ANSI sequence set (alt-screen +
//! ED/EL) rather than procps's ncurses/palette-probing stream —
//! visually equivalent, byte stream differs (documented).

#![warn(missing_docs)]

use std::ffi::CStr;
use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::ptr;
use std::time::{Duration, Instant};

/// Options for one watch session — mirrors the reference flags.
#[derive(Debug, Clone)]
pub struct Opts {
    /// Seconds between runs (`-n`, default 2.0).
    pub interval: f64,
    /// Print the `Every Ns: ...` header (`-t` disables).
    pub title: bool,
    /// Highlight changed lines (`-d`).
    pub differences: bool,
    /// Exit when the output changes (`-g`).
    pub chgexit: bool,
    /// Exit when the command exits non-zero (`-e`).
    pub errexit: bool,
    /// Beep (BEL) when the command exits non-zero (`-b`).
    pub beep: bool,
    /// Exec the command directly instead of `sh -c` (`-x`).
    pub exec: bool,
    /// Try to keep precise intervals (`-p`).
    pub precise: bool,
    /// Do not redraw early on window resize (`-r`).
    pub no_rerun: bool,
    /// Exit after this many consecutive unchanged cycles (`-q N`).
    pub equexit: Option<u32>,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            interval: 2.0,
            title: true,
            differences: false,
            chgexit: false,
            errexit: false,
            beep: false,
            exec: false,
            precise: false,
            no_rerun: false,
            equexit: None,
        }
    }
}

/// Result of a single command execution.
#[derive(Debug)]
pub struct RunResult {
    /// Raw stdout bytes of the command.
    pub stdout: Vec<u8>,
    /// Process exit code (None if killed by signal).
    pub code: Option<i32>,
}

impl RunResult {
    /// Whether the command exited successfully.
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }
}

/// Run `cmd` once: `sh -c` by default, direct exec with `exec_mode`.
pub fn run_once(cmd: &str, exec_mode: bool) -> std::io::Result<RunResult> {
    let output: Output = if exec_mode {
        let mut parts = cmd.split_whitespace();
        let prog = parts.next().unwrap_or("");
        Command::new(prog)
            .args(parts)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()?
    } else {
        Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()?
    };
    Ok(RunResult {
        stdout: output.stdout,
        code: output.status.code(),
    })
}

/// procps interval formatting: `%g`-style — shortest round-trip.
pub fn format_interval(secs: f64) -> String {
    // procps prints e.g. "2s", "0.3s", "1.5s".
    if secs.fract() == 0.0 {
        format!("{}s", secs as i64)
    } else {
        // Trim trailing zeros like %g.
        let s = format!("{secs}");
        format!("{s}s")
    }
}

/// Header line: `Every {interval}s: {cmd} {host}: {timestamp}`.
pub fn header(opts: &Opts, cmd: &str, hostname: &str, timestamp: &str) -> String {
    format!(
        "Every {}: {} {}: {}\n",
        format_interval(opts.interval),
        cmd,
        hostname,
        timestamp
    )
}

/// `ctime`-style timestamp: `Mon Dec 28 11:36:48 2026` (local time).
pub fn timestamp() -> String {
    unsafe {
        let t = libc::time(ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return String::new();
        }
        let mut buf = [0i8; 64];
        libc::strftime(
            buf.as_mut_ptr(),
            buf.len(),
            b"%a %b %e %H:%M:%S %Y\0".as_ptr() as *const libc::c_char,
            &tm,
        );
        CStr::from_ptr(buf.as_ptr() as *const libc::c_char)
            .to_string_lossy()
            .into_owned()
    }
}

/// Enter the alternate screen (procps `?1049h` plus friends,
/// reduced to the essential sequence).
pub fn enter_altscreen(w: &mut dyn Write) {
    let _ = w.write_all(b"\x1b[?1049h\x1b[H");
}

/// Leave the alternate screen.
pub fn leave_altscreen(w: &mut dyn Write) {
    let _ = w.write_all(b"\x1b[?1049l");
}

/// Home + clear display before each redraw.
pub fn clear_screen(w: &mut dyn Write) {
    let _ = w.write_all(b"\x1b[H\x1b[2J");
}

/// One full frame: optional header + command output.
/// With `differences`, lines that changed vs `previous` are wrapped
/// in reverse video (`\x1b[7m`/`\x1b[0m`) — a simplified rendering of
/// procps's in-place diff redraw.
pub fn render_frame(
    w: &mut dyn Write,
    opts: &Opts,
    cmd: &str,
    run: &RunResult,
    hostname: &str,
    previous: Option<&[u8]>,
) {
    clear_screen(w);
    if opts.title {
        let _ = w.write_all(header(opts, cmd, hostname, &timestamp()).as_bytes());
    }
    let mut data = &run.stdout[..];
    if data.is_empty() {
        data = b"\n";
    }
    if opts.differences {
        if let Some(prev) = previous {
            write_diff(w, data, prev);
        } else {
            let _ = w.write_all(data);
        }
    } else {
        let _ = w.write_all(data);
    }
    if !data.ends_with(b"\n") {
        let _ = w.write_all(b"\n");
    }
    let _ = w.flush();
}

/// Split bytes into lines (without terminators); a trailing newline
/// does not produce a phantom empty line.
fn lines_of(data: &[u8]) -> Vec<&[u8]> {
    if data.is_empty() {
        return Vec::new();
    }
    let mut v: Vec<&[u8]> = data.split(|&b| b == b'\n').collect();
    if data.ends_with(b"\n") {
        v.pop();
    }
    v
}

/// Highlight lines present in `new` but whose position/content
/// changed vs `old`, using a simple LCS-based line alignment when
/// the product is small, else common-affix trimming.
fn write_diff(w: &mut dyn Write, new: &[u8], old: &[u8]) {
    let nl = lines_of(new);
    let ol = lines_of(old);
    let unchanged = unchanged_mask(&nl, &ol);
    for (i, line) in nl.iter().enumerate() {
        if unchanged.get(i).copied().unwrap_or(false) {
            let _ = w.write_all(line);
        } else {
            let _ = w.write_all(b"\x1b[7m");
            let _ = w.write_all(line);
            let _ = w.write_all(b"\x1b[0m");
        }
        let _ = w.write_all(b"\n");
    }
}

/// Boolean mask: true where new[i] aligns to an identical old line.
fn unchanged_mask(new: &[&[u8]], old: &[&[u8]]) -> Vec<bool> {
    let n = new.len();
    let m = old.len();
    let mut mask = vec![false; n];
    if n == 0 || m == 0 {
        return mask;
    }
    // Common prefix/suffix first.
    let mut pre = 0;
    while pre < n && pre < m && new[pre] == old[pre] {
        mask[pre] = true;
        pre += 1;
    }
    let mut suf = 0;
    while suf < n - pre && suf < m - pre && new[n - 1 - suf] == old[m - 1 - suf] {
        mask[n - 1 - suf] = true;
        suf += 1;
    }
    let nn = n - pre - suf;
    let mm = m - pre - suf;
    if nn == 0 || mm == 0 {
        return mask;
    }
    // LCS DP when affordable, else mark the middle as changed.
    if nn.saturating_mul(mm) <= 4_000_000 {
        let a = &new[pre..n - suf];
        let b = &old[pre..m - suf];
        // dp[i][j] = LCS length of a[i..], b[j..]
        let mut dp = vec![vec![0u32; mm + 1]; nn + 1];
        for i in (0..nn).rev() {
            for j in (0..mm).rev() {
                dp[i][j] = if a[i] == b[j] {
                    dp[i + 1][j + 1] + 1
                } else {
                    dp[i + 1][j].max(dp[i][j + 1])
                };
            }
        }
        let (mut i, mut j) = (0usize, 0usize);
        while i < nn && j < mm {
            if a[i] == b[j] {
                mask[pre + i] = true;
                i += 1;
                j += 1;
            } else if dp[i + 1][j] >= dp[i][j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    mask
}

/// `gethostname(2)` for the header line.
pub fn gethostname_str() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: `buf` is writable for its full length.
    let rc = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
    if rc != 0 {
        return String::new();
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// Install a `signal(2)` handler (kept in lib so the CLI crate can
/// stay `#![forbid(unsafe_code)]`).
pub fn install_signal_handler(sig: i32, handler: extern "C" fn()) {
    // SAFETY: `handler` is a valid function pointer; signal(2)
    // replaces the previous disposition.
    unsafe {
        libc::signal(sig, handler as usize);
    }
}

/// Sleep helper honouring `precise` scheduling: with precise, sleep
/// until the next interval boundary from `start`.
pub fn wait_interval(opts: &Opts, start: Instant, cycle: u64) {
    let target = if opts.precise {
        start + Duration::from_secs_f64(opts.interval * cycle as f64)
    } else {
        Instant::now() + Duration::from_secs_f64(opts.interval)
    };
    if let Some(d) = target.checked_duration_since(Instant::now()) {
        std::thread::sleep(d);
    }
}

/// Remaining time until the next scheduled run (precise mode uses
/// interval boundaries from `start`).
pub fn time_until_next(opts: &Opts, start: Instant, cycle: u64) -> Duration {
    let target = if opts.precise {
        start + Duration::from_secs_f64(opts.interval * cycle as f64)
    } else {
        Instant::now() + Duration::from_secs_f64(opts.interval)
    };
    target.saturating_duration_since(Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_interval_variants() {
        assert_eq!(format_interval(2.0), "2s");
        assert_eq!(format_interval(0.3), "0.3s");
        assert_eq!(format_interval(1.5), "1.5s");
        assert_eq!(format_interval(10.0), "10s");
    }

    #[test]
    fn header_format() {
        let o = Opts::default();
        let h = header(&o, "ls -l", "myhost", "Mon Jan  1 00:00:00 2024");
        assert_eq!(h, "Every 2s: ls -l myhost: Mon Jan  1 00:00:00 2024\n");
        let o2 = Opts {
            interval: 0.5,
            ..Opts::default()
        };
        assert!(header(&o2, "x", "h", "t").starts_with("Every 0.5s: x h: t"));
    }

    #[test]
    fn timestamp_is_ctime_like() {
        let t = timestamp();
        // "Mon Dec 28 11:38:16 2026" shape: 24 chars.
        assert_eq!(t.len(), 24, "got: {t}");
        assert!(t.contains(' '));
    }

    #[test]
    fn run_once_sh_captures_stdout() {
        let r = run_once("printf 'a\\nb\\n'", false).unwrap();
        assert_eq!(r.stdout, b"a\nb\n");
        assert_eq!(r.code, Some(0));
    }

    #[test]
    fn run_once_reports_exit_code() {
        let r = run_once("exit 7", false).unwrap();
        assert_eq!(r.code, Some(7));
        assert!(!r.success());
    }

    #[test]
    fn run_once_exec_mode() {
        let r = run_once("echo exec-ok", true).unwrap();
        assert_eq!(r.stdout, b"exec-ok\n");
    }

    #[test]
    fn run_once_missing_command_errors() {
        // sh -c of a nonexistent command still exits 127, not Err.
        let r = run_once("definitely-not-a-real-cmd-xyz", false).unwrap();
        assert_eq!(r.code, Some(127));
    }

    #[test]
    fn unchanged_mask_prefix_suffix() {
        let old = [b"a".as_slice(), b"b".as_slice(), b"c".as_slice()];
        let new = [b"a".as_slice(), b"X".as_slice(), b"c".as_slice()];
        let m = unchanged_mask(&new, &old);
        assert_eq!(m, vec![true, false, true]);
    }

    #[test]
    fn unchanged_mask_insert_delete() {
        let old = [b"1".as_slice(), b"2".as_slice(), b"3".as_slice()];
        let new = [
            b"1".as_slice(),
            b"9".as_slice(),
            b"2".as_slice(),
            b"3".as_slice(),
        ];
        let m = unchanged_mask(&new, &old);
        // LCS aligns 1,2,3 — only the inserted "9" is changed.
        assert_eq!(m, vec![true, false, true, true]);
    }

    #[test]
    fn unchanged_mask_all_changed() {
        let old = [b"x".as_slice()];
        let new = [b"y".as_slice(), b"z".as_slice()];
        let m = unchanged_mask(&new, &old);
        assert_eq!(m, vec![false, false]);
    }

    #[test]
    fn write_diff_wraps_changed_lines() {
        let mut buf = Vec::new();
        write_diff(&mut buf, b"same\nDIFF\n", b"same\nold\n");
        let s = String::from_utf8_lossy(&buf);
        assert!(s.contains("same\n"), "got: {s:?}");
        assert!(s.contains("\x1b[7mDIFF\x1b[0m\n"), "got: {s:?}");
    }

    #[test]
    fn lines_of_handles_trailing_newline() {
        assert_eq!(lines_of(b"a\nb\n"), vec![&b"a"[..], &b"b"[..]]);
        assert_eq!(lines_of(b"a\nb"), vec![&b"a"[..], &b"b"[..]]);
        assert!(lines_of(b"").is_empty());
    }

    #[test]
    fn render_frame_has_header_and_output() {
        let o = Opts {
            interval: 0.5,
            ..Opts::default()
        };
        let r = RunResult {
            stdout: b"out\n".to_vec(),
            code: Some(0),
        };
        let mut buf = Vec::new();
        render_frame(&mut buf, &o, "cmd", &r, "host", None);
        let s = String::from_utf8_lossy(&buf);
        assert!(s.contains("\x1b[H\x1b[2J"), "got: {s:?}");
        assert!(s.contains("Every 0.5s: cmd host:"), "got: {s:?}");
        assert!(s.ends_with("out\n"), "got: {s:?}");
    }

    #[test]
    fn render_frame_no_title() {
        let o = Opts {
            title: false,
            ..Opts::default()
        };
        let r = RunResult {
            stdout: b"x\n".to_vec(),
            code: Some(0),
        };
        let mut buf = Vec::new();
        render_frame(&mut buf, &o, "cmd", &r, "host", None);
        let s = String::from_utf8_lossy(&buf);
        assert!(!s.contains("Every"), "got: {s:?}");
    }

    #[test]
    fn time_until_next_positive() {
        let o = Opts {
            interval: 5.0,
            ..Opts::default()
        };
        let d = time_until_next(&o, Instant::now(), 1);
        assert!(d.as_secs_f64() > 4.0 && d.as_secs_f64() <= 5.0);
    }
}
