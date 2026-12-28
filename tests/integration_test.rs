// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-watch CLI.

use std::process::Command;

fn watch(args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sigmaos-watch"));
    c.args(args);
    c
}

/// Run watch under `timeout` so tests never hang.
fn timed(args: &[&str], secs: u64) -> std::process::Output {
    let mut c = Command::new("timeout");
    c.arg(secs.to_string());
    c.arg(env!("CARGO_BIN_EXE_sigmaos-watch"));
    c.args(args);
    c.output().unwrap()
}

#[test]
fn no_args_is_usage_error() {
    let out = watch(&[]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Usage:"));
}

#[test]
fn help_and_version() {
    let h = watch(&["--help"]).output().unwrap();
    assert!(String::from_utf8_lossy(&h.stderr).contains("Usage:"));
    let v = watch(&["-v"]).output().unwrap();
    assert!(v.status.success());
}

#[test]
fn invalid_interval_errors() {
    let out = watch(&["-n", "abc", "echo hi"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let out2 = watch(&["-n", "-1", "echo hi"]).output().unwrap();
    assert_eq!(out2.status.code(), Some(1));
}

#[test]
fn missing_interval_arg_errors() {
    let out = watch(&["-n"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn invalid_option_errors() {
    let out = watch(&["-Z", "echo hi"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn chgexit_exits_on_change() {
    // date +%s%N changes every run -> -g exits quickly.
    let out = timed(&["-n", "0.1", "-g", "date +%s%N"], 10);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {:?}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn chgexit_stays_on_static_output() {
    // Static output never changes -> timeout kills it (rc 124).
    let out = timed(&["-n", "0.1", "-g", "echo static"], 2);
    assert_eq!(out.status.code(), Some(124));
}

#[test]
fn errexit_propagates_command_code() {
    let out = timed(&["-n", "0.1", "-e", "exit 3"], 10);
    assert_eq!(out.status.code(), Some(3));
}

#[test]
fn equexit_exits_after_n_unchanged() {
    let out = timed(&["-n", "0.1", "-q", "2", "echo same"], 10);
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn frame_contains_header_and_alt_screen() {
    let out = timed(&["-n", "0.1", "echo framed"], 1);
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("\x1b[?1049h"), "got: {s:?}");
    assert!(s.contains("\x1b[?1049l"), "got: {s:?}");
    assert!(s.contains("Every 0.1s: echo framed"), "got: {s:?}");
    assert!(s.contains("framed"), "got: {s:?}");
}

#[test]
fn no_title_omits_header() {
    let out = timed(&["-n", "0.1", "-t", "echo notitle"], 1);
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(!s.contains("Every"), "got: {s:?}");
    assert!(s.contains("notitle"), "got: {s:?}");
}

#[test]
fn exec_mode_runs_directly() {
    let out = timed(&["-n", "0.1", "-x", "echo one-shot-exec"], 1);
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("one-shot-exec"), "got: {s:?}");
}

#[test]
fn differences_mode_renders() {
    let out = timed(&["-n", "0.1", "-d", "date +%s%N"], 1);
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Every"), "got: {s:?}");
}

#[test]
fn beep_on_error_writes_bel() {
    let out = timed(&["-n", "0.1", "-b", "exit 1"], 1);
    assert!(out.stdout.contains(&0x07), "no BEL in output");
}
