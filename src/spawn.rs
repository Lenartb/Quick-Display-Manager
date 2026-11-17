//! Launching short-lived helper processes.
//!
//! `notify-send`, `xdg-open` and friends exit on their own, but on Unix a child that is
//! dropped without `wait()` stays a zombie until the parent exits. This utility is meant
//! to run for weeks, so every helper is reaped on a small detached thread, and a helper
//! that hangs is killed after a timeout.

use std::process::Command;
use std::time::{Duration, Instant};

const HELPER_TIMEOUT: Duration = Duration::from_secs(10);

/// Spawn `command` and reap it asynchronously.
pub fn detached(command: &mut Command) -> std::io::Result<()> {
    let mut child = command.spawn()?;
    let _ = std::thread::Builder::new()
        .name("helper-reaper".to_string())
        .spawn(move || {
            let deadline = Instant::now() + HELPER_TIMEOUT;
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => return,
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    _ => {
                        // The helper is stuck; do not keep a thread and process around.
                        let _ = child.kill();
                        let _ = child.wait();
                        return;
                    }
                }
            }
        });
    Ok(())
}
