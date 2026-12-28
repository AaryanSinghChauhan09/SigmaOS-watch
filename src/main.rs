// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-watch — periodically execute a command and show its output.
//!
//! procps-ng `watch(1)` port: `watch [options] command`.

#![forbid(unsafe_code)]

use sigmaos_watch_lib as w;
use std::io::Write;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static WINCH: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_winchch() {
    WINCH.store(true, Ordering::SeqCst);
}
extern "C" fn on_term() {
    STOP.store(true, Ordering::SeqCst);
}

fn usage(prog: &str) -> ! {
    eprintln!(
        "Usage:\n {prog} [options] command\n\nOptions:\n  -b, --beep             beep if command has a non-zero exit\n  -c, --color            interpret ANSI color and style sequences\n  -C, --no-color         do not interpret ANSI color and style sequences\n  -d, --differences[=<permanent>]\n                         highlight changes between updates\n  -e, --errexit          exit if command has a non-zero exit\n  -g, --chgexit          exit when output from command changes\n  -q, --equexit <cycles>\n                         exit when output from command does not change\n  -n, --interval <secs>  seconds to wait between updates\n  -p, --precise          attempt run command in precise intervals\n  -r, --no-rerun         do not rerun program on window resize\n  -t, --no-title         turn off header\n  -w, --no-wrap          turn off line wrapping\n  -x, --exec             pass command to exec instead of \"sh -c\"\n\n -h, --help     display this help and exit\n -v, --version  output version information and exit"
    );
    std::process::exit(1);
}

fn fail(prog: &str, msg: &str) -> ExitCode {
    eprintln!("{prog}: {msg}");
    ExitCode::from(1)
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().collect();
    let prog = argv
        .first()
        .and_then(|a| std::path::Path::new(a).file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("watch")
        .to_string();

    let mut opts = w::Opts::default();
    let mut cmd_parts: Vec<String> = Vec::new();
    let mut end_opts = false;
    let mut i = 1;

    while i < argv.len() {
        let arg = &argv[i];
        i += 1;
        if end_opts {
            cmd_parts.push(arg.clone());
            continue;
        }
        match arg.as_str() {
            "--" => end_opts = true,
            "-h" | "--help" => usage(&prog),
            "-v" | "--version" => {
                println!("{prog} {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "-b" | "--beep" => opts.beep = true,
            "-c" | "--color" => {} // colors pass through raw anyway
            "-C" | "--no-color" => {}
            "-d" | "--differences" => opts.differences = true,
            "-e" | "--errexit" => opts.errexit = true,
            "-g" | "--chgexit" => opts.chgexit = true,
            "-p" | "--precise" => opts.precise = true,
            "-r" | "--no-rerun" => opts.no_rerun = true,
            "-t" | "--no-title" => opts.title = false,
            "-w" | "--no-wrap" => {}
            "-x" | "--exec" => opts.exec = true,
            "-n" | "--interval" => {
                if i >= argv.len() {
                    return fail(&prog, "option requires an argument -- 'n'");
                }
                match argv[i].parse::<f64>() {
                    Ok(v) if v >= 0.0 => opts.interval = v,
                    _ => return fail(&prog, "invalid interval"),
                }
                i += 1;
            }
            "-q" | "--equexit" => {
                if i >= argv.len() {
                    return fail(&prog, "option requires an argument -- 'q'");
                }
                match argv[i].parse::<u32>() {
                    Ok(v) => opts.equexit = Some(v),
                    _ => return fail(&prog, "invalid number of cycles"),
                }
                i += 1;
            }
            _ if arg.starts_with("--differences=") => {
                opts.differences = true; // permanent mode is a superset
            }
            _ if arg.starts_with("--interval=") => match arg[12..].parse::<f64>() {
                Ok(v) if v >= 0.0 => opts.interval = v,
                _ => return fail(&prog, "invalid interval"),
            },
            _ if arg.starts_with("--equexit=") => match arg[11..].parse::<u32>() {
                Ok(v) => opts.equexit = Some(v),
                _ => return fail(&prog, "invalid number of cycles"),
            },
            _ if arg.starts_with('-') && arg.len() > 1 => {
                // Short cluster; n/q take the rest or next argv.
                let chars: Vec<char> = arg[1..].chars().collect();
                let mut j = 0;
                while j < chars.len() {
                    match chars[j] {
                        'b' => opts.beep = true,
                        'c' => {}
                        'C' => {}
                        'd' => opts.differences = true,
                        'e' => opts.errexit = true,
                        'g' => opts.chgexit = true,
                        'p' => opts.precise = true,
                        'r' => opts.no_rerun = true,
                        't' => opts.title = false,
                        'w' => {}
                        'x' => opts.exec = true,
                        'n' | 'q' => {
                            let rest: String = chars[j + 1..].iter().collect();
                            let val = if !rest.is_empty() {
                                rest
                            } else if i < argv.len() {
                                let v = argv[i].clone();
                                i += 1;
                                v
                            } else {
                                return fail(
                                    &prog,
                                    &format!("option requires an argument -- '{}'", chars[j]),
                                );
                            };
                            if chars[j] == 'n' {
                                match val.parse::<f64>() {
                                    Ok(v) if v >= 0.0 => opts.interval = v,
                                    _ => return fail(&prog, "invalid interval"),
                                }
                            } else {
                                match val.parse::<u32>() {
                                    Ok(v) => opts.equexit = Some(v),
                                    _ => return fail(&prog, "invalid number of cycles"),
                                }
                            }
                            break;
                        }
                        other => {
                            eprintln!("{prog}: invalid option -- '{other}'");
                            usage(&prog);
                        }
                    }
                    j += 1;
                }
            }
            _ => cmd_parts.push(arg.clone()),
        }
    }

    if cmd_parts.is_empty() {
        usage(&prog);
    }
    let cmd = cmd_parts.join(" ");

    // Signal handlers: WINCH for redraw, TERM/INT for clean exit.
    w::install_signal_handler(libc::SIGWINCH, on_winchch);
    w::install_signal_handler(libc::SIGTERM, on_term);
    w::install_signal_handler(libc::SIGINT, on_term);

    let hostname = w::gethostname_str();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    w::enter_altscreen(&mut out);
    let start = Instant::now();
    let mut prev_output: Option<Vec<u8>> = None;
    let mut unchanged = 0u32;
    let mut cycle: u64 = 0;

    loop {
        if STOP.load(Ordering::SeqCst) {
            break;
        }
        let run = match w::run_once(&cmd, opts.exec) {
            Ok(r) => r,
            Err(e) => {
                w::leave_altscreen(&mut out);
                return fail(&prog, &format!("failed to run command: {e}"));
            }
        };

        // -g: remember whether output changed this cycle.
        let changed = cycle > 0 && prev_output.as_deref() != Some(&run.stdout[..]);

        // -e: exit on non-zero command status.
        if opts.errexit && !run.success() {
            w::leave_altscreen(&mut out);
            return ExitCode::from(run.code.unwrap_or(1) as u8);
        }
        // -b: beep on non-zero exit.
        if opts.beep && !run.success() {
            let _ = out.write_all(b"\x07");
        }
        // -q: count consecutive unchanged outputs.
        if let Some(limit) = opts.equexit {
            if cycle > 0 && !changed {
                unchanged += 1;
                if unchanged >= limit {
                    w::leave_altscreen(&mut out);
                    return ExitCode::SUCCESS;
                }
            } else {
                unchanged = 0;
            }
        }

        w::render_frame(
            &mut out,
            &opts,
            &cmd,
            &run,
            &hostname,
            prev_output.as_deref(),
        );
        prev_output = Some(run.stdout);
        cycle += 1;

        // -g: exit after drawing the changed frame.
        if opts.chgexit && changed {
            w::leave_altscreen(&mut out);
            return ExitCode::SUCCESS;
        }

        // Interruptible wait: polls STOP/WINCH in ≤50 ms slices so
        // Ctrl-C is responsive and resizes redraw promptly (unless -r).
        let deadline = Instant::now() + w::time_until_next(&opts, start, cycle);
        loop {
            if STOP.load(Ordering::SeqCst) {
                w::leave_altscreen(&mut out);
                return ExitCode::SUCCESS;
            }
            if WINCH.swap(false, Ordering::SeqCst) && !opts.no_rerun {
                break; // redraw immediately
            }
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let slice = deadline
                .saturating_duration_since(now)
                .min(std::time::Duration::from_millis(50));
            std::thread::sleep(slice);
        }
        if STOP.load(Ordering::SeqCst) {
            break;
        }
    }

    w::leave_altscreen(&mut out);
    ExitCode::SUCCESS
}
