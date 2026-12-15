//! Smoke test: run the `vi` binary in a pty, insert text, `:wq`, compare the file's bytes.
//!
//! The crate has no lib target, so the binary is driven through a real pseudo-terminal
//! (crossterm needs a tty). Unix only.
#![cfg(unix)]

use std::{
    fs::File,
    io::{Read, Write},
    os::{
        fd::{FromRawFd, OwnedFd},
        unix::process::CommandExt,
    },
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vi-rust-smoke-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

#[allow(
    clippy::cast_lossless,
    reason = "ioctl request type differs per platform"
)]
/// Runs `vi <file>` in a pty, sends each key chunk with a pause after it, waits for exit.
fn run_vi(file: &PathBuf, log_dir: &PathBuf, keys: &[&str]) {
    let mut master_fd: libc::c_int = -1;
    let mut slave_fd: libc::c_int = -1;
    let mut winsize = libc::winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: both out-pointers are valid; name and termios may be null; winsize is valid.
    let rc = unsafe {
        libc::openpty(
            &raw mut master_fd,
            &raw mut slave_fd,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut winsize,
        )
    };
    assert_eq!(rc, 0, "openpty failed");
    // SAFETY: openpty returned two fresh descriptors that nothing else owns.
    let (master, slave) = unsafe {
        (
            OwnedFd::from_raw_fd(master_fd),
            OwnedFd::from_raw_fd(slave_fd),
        )
    };

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_vi-rust"));
    cmd.arg(file)
        .env("TERM", "xterm-256color")
        .env("VI_RUST_LOG_DIR", log_dir)
        .stdin(Stdio::from(slave.try_clone().expect("dup slave")))
        .stdout(Stdio::from(slave.try_clone().expect("dup slave")))
        .stderr(Stdio::from(slave));
    // SAFETY: only async-signal-safe libc calls between fork and exec. Makes the pty the
    // child's controlling terminal.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            libc::ioctl(0, libc::TIOCSCTTY as _, 0);
            Ok(())
        });
    }
    let mut child = cmd.spawn().expect("spawn vi");

    // Drain vi's screen output so it never blocks on a full pty buffer.
    let mut reader = File::from(master.try_clone().expect("dup master"));
    let mut writer = File::from(master);
    let seen_output = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&seen_output);
    let drain = thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            seen.store(true, Ordering::SeqCst);
        }
    });

    // Wait for the first screen paint (raw mode is on by then), then send the keys.
    let start = Instant::now();
    while !seen_output.load(Ordering::SeqCst) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "vi never drew a screen"
        );
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(Duration::from_millis(300));
    for chunk in keys {
        writer.write_all(chunk.as_bytes()).expect("write keys");
        writer.flush().expect("flush keys");
        thread::sleep(Duration::from_millis(250));
    }

    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            assert!(status.success(), "vi exited with {status}");
            break;
        }
        if start.elapsed() > Duration::from_secs(10) {
            child.kill().expect("kill vi");
            child.wait().expect("reap vi");
            panic!("vi did not exit after the keys");
        }
        thread::sleep(Duration::from_millis(20));
    }
    drop(writer);
    // The reader sees EOF or EIO once vi (the slave's last holder) is gone.
    drain.join().expect("drain thread");
}

#[test]
fn insert_and_write_matches_bytes() {
    let dir = scratch_dir("insert");
    let file = dir.join("out.txt");
    let log_dir = dir.join("log");
    std::fs::create_dir_all(&log_dir).expect("create log dir");

    run_vi(&file, &log_dir, &["ihello vi", "\x1b", ":wq\r"]);

    let bytes = std::fs::read(&file).expect("read written file");
    assert_eq!(bytes, b"hello vi");
    std::fs::remove_dir_all(&dir).expect("clean scratch dir");
}
