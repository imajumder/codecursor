//! Bounded execution of a user-started command.
//!
//! This is the only place that starts a child process for the interface. It is
//! always an explicit user action: the executable and argument list are passed
//! separately (never through a shell), the working directory is the repository
//! root, stdin is closed, and both time and output are capped.

use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;

/// Result of one bounded run.
#[derive(Debug, Clone, Serialize)]
pub struct TestRunView {
    pub executable: String,
    pub arguments: Vec<String>,
    pub working_directory: String,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
    pub timed_out: bool,
    pub truncated: bool,
}

fn capped(mut text: String, cap: usize) -> (String, bool) {
    if text.chars().count() <= cap {
        return (text, false);
    }
    text = text.chars().take(cap).collect();
    text.push_str("\n[truncated]");
    (text, true)
}

/// Runs `executable arguments...` in `root`, killing it after `timeout`.
pub fn run(
    root: &Path,
    executable: &str,
    arguments: &[String],
    timeout: Duration,
    cap: usize,
) -> Result<TestRunView, String> {
    let executable = executable.trim();
    if executable.is_empty() {
        return Err("the executable must not be empty".to_string());
    }
    let started = Instant::now();
    let mut child = std::process::Command::new(executable)
        .args(arguments)
        .current_dir(root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start {executable}: {error}"))?;

    let mut timed_out = false;
    loop {
        match child.try_wait().map_err(|error| error.to_string())? {
            Some(_) => break,
            None => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    timed_out = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    let duration_ms = started.elapsed().as_millis() as u64;
    let (stdout, out_truncated) = capped(String::from_utf8_lossy(&output.stdout).to_string(), cap);
    let (stderr, err_truncated) = capped(String::from_utf8_lossy(&output.stderr).to_string(), cap);

    Ok(TestRunView {
        executable: executable.to_string(),
        arguments: arguments.to_vec(),
        working_directory: root.to_string_lossy().to_string(),
        exit_code: output.status.code(),
        stdout,
        stderr,
        duration_ms,
        timed_out,
        truncated: out_truncated || err_truncated,
    })
}
