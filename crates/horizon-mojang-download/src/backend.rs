//! Minimal backend helpers reused by the downloader.
//!
//! The real launcher keeps a richer backend model. This stub keeps the downloader boundary
//! working for the King client: process liveness on Unix and a simple Windows fallback.

/// Whether the process with `pid` is still alive.
pub fn process_alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        use std::process::{Command, Stdio};
        Command::new("kill")
            .arg("-0")
            .arg(pid.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}
