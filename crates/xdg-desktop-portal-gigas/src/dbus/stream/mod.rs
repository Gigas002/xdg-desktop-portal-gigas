//! Tokio-backed [`StreamRunner`]: starts a script, hands back its first stdout line, and
//! keeps it running as a [`StreamProcess`] until it exits or its [`CancelToken`] fires.

use std::process::Stdio;
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::runtime::Handle;
use tokio::sync::Notify;
use xdg_desktop_portal_gigas_app::{
    AppError, CancelToken, MAX_CAPTURED_STDERR_BYTES, RunOutcome, StreamRunner, StreamStart,
};
use xdg_desktop_portal_gigas_core::ScriptInvocation;

/// Longest first stdout line read; a node id is a few digits.
const MAX_FIRST_LINE_BYTES: u64 = 4096;

/// Runs streaming scripts directly (never through a shell) on the given Tokio runtime.
#[derive(Debug, Clone)]
pub struct TokioStreamRunner {
    runtime: Handle,
}

impl TokioStreamRunner {
    /// Creates a runner bound to the given Tokio runtime handle.
    #[must_use]
    pub const fn new(runtime: Handle) -> Self {
        Self { runtime }
    }
}

/// A script that printed its first line and keeps running.
#[derive(Debug)]
pub struct StreamProcess {
    child: Child,
    cancelled: Arc<Notify>,
}

impl StreamProcess {
    /// Waits until the script exits on its own (`true`) or its token fires (`false`, the
    /// script is killed then). Either way the child is reaped.
    pub async fn wait(mut self) -> bool {
        tokio::select! {
            biased;
            () = self.cancelled.notified() => {
                let _ = self.child.kill().await;
                false
            }
            _ = self.child.wait() => true,
        }
    }
}

impl StreamRunner for TokioStreamRunner {
    type Process = StreamProcess;

    fn start(
        &self,
        invocation: &ScriptInvocation,
        cancel: &CancelToken,
    ) -> Result<StreamStart<StreamProcess>, AppError> {
        if cancel.is_cancelled() {
            return Ok(StreamStart::Exited(RunOutcome {
                exit_code: None,
                cancelled: true,
                stderr: String::new(),
            }));
        }
        // `notify_one` stores a permit, so a cancel before anyone waits isn't lost.
        let notify = Arc::new(Notify::new());
        let notify_cb = Arc::clone(&notify);
        cancel.on_cancel(move || notify_cb.notify_one());
        self.runtime
            .block_on(start_async(invocation, cancel, notify))
    }
}

async fn start_async(
    invocation: &ScriptInvocation,
    cancel: &CancelToken,
    notify: Arc<Notify>,
) -> Result<StreamStart<StreamProcess>, AppError> {
    let mut child = Command::new(&invocation.script)
        .args(&invocation.args)
        .envs(&invocation.env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|source| AppError::ScriptSpawn {
            command: invocation.script.clone(),
            source,
        })?;

    let stderr_task = child.stderr.take().map(|mut stderr| {
        tokio::spawn(async move {
            let mut buf = Vec::new();
            let _ = (&mut stderr)
                .take(MAX_CAPTURED_STDERR_BYTES as u64)
                .read_to_end(&mut buf)
                .await;
            let _ = tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await;
            buf
        })
    });
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout is piped"));

    let mut line = Vec::new();
    let read = {
        let mut first = (&mut stdout).take(MAX_FIRST_LINE_BYTES);
        tokio::select! {
            biased;
            () = notify.notified() => None,
            res = first.read_until(b'\n', &mut line) => Some(res),
        }
    };

    let cancelled = read.is_none();
    let failure = match read {
        // A whole line, or the last bytes before end of output: the script streams (or
        // already stopped, which ends the session at once).
        Some(Ok(n)) if n > 0 && (line.ends_with(b"\n") || (n as u64) < MAX_FIRST_LINE_BYTES) => {
            // Drain the rest, so a chatty script never dies of SIGPIPE; stderr's task
            // keeps draining on its own.
            tokio::spawn(async move {
                let _ = tokio::io::copy(&mut stdout, &mut tokio::io::sink()).await;
            });
            drop(stderr_task);
            let first_line = String::from_utf8_lossy(&line).trim_end().to_owned();
            return Ok(StreamStart::Streaming {
                first_line,
                process: StreamProcess {
                    child,
                    cancelled: notify,
                },
            });
        }
        Some(Ok(0)) => None,
        Some(Ok(_)) => Some(format!(
            "the first stdout line is longer than {MAX_FIRST_LINE_BYTES} bytes"
        )),
        Some(Err(err)) => Some(format!("reading stdout failed: {err}")),
        None => Some(String::new()),
    };

    // The script doesn't stream: it closed stdout (wait for its exit, or a cancel) or broke
    // the contract (stop it).
    let status = if failure.is_some() {
        let _ = child.kill().await;
        child.wait().await.ok()
    } else {
        tokio::select! {
            biased;
            () = notify.notified() => {
                let _ = child.kill().await;
                None
            }
            res = child.wait() => res.ok(),
        }
    };
    let cancelled = cancelled || cancel.is_cancelled();
    let mut stderr = match stderr_task {
        Some(task) => String::from_utf8_lossy(&task.await.unwrap_or_default()).into_owned(),
        None => String::new(),
    };
    let exit_code = match failure {
        Some(reason) if !cancelled => {
            stderr.push_str(&reason);
            None
        }
        _ => status.and_then(|s| s.code()),
    };
    Ok(StreamStart::Exited(RunOutcome {
        exit_code: if cancelled { None } else { exit_code },
        cancelled,
        stderr,
    }))
}

#[cfg(test)]
mod tests;
