//! Tokio-backed [`ScriptRunner`] supporting immediate subprocess termination on [`CancelToken`].

use std::process::Stdio;
use std::sync::Arc;

use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::runtime::Handle;
use tokio::sync::Notify;
use xdg_desktop_portal_gigas_app::{
    AppError, CancelToken, MAX_CAPTURED_STDERR_BYTES, RunOutcome, ScriptRunner,
};
use xdg_desktop_portal_gigas_core::ScriptInvocation;

/// Async-backed [`ScriptRunner`] that runs chooser scripts directly (never through a shell) and
/// terminates the child process immediately when `Request.Close` triggers [`CancelToken`].
#[derive(Debug, Clone)]
pub struct TokioScriptRunner {
    runtime: Handle,
}

impl TokioScriptRunner {
    /// Creates a runner bound to the given Tokio runtime handle.
    #[must_use]
    pub const fn new(runtime: Handle) -> Self {
        Self { runtime }
    }
}

impl ScriptRunner for TokioScriptRunner {
    fn run(
        &self,
        invocation: &ScriptInvocation,
        cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError> {
        if cancel.is_cancelled() {
            return Ok(RunOutcome {
                exit_code: None,
                cancelled: true,
                stderr: String::new(),
            });
        }

        let notify = Arc::new(Notify::new());
        let notify_cb = Arc::clone(&notify);
        cancel.on_cancel(move || {
            notify_cb.notify_one();
        });

        self.runtime
            .block_on(run_child_async(invocation, cancel, &notify))
    }
}

async fn run_child_async(
    invocation: &ScriptInvocation,
    cancel: &CancelToken,
    notify: &Notify,
) -> Result<RunOutcome, AppError> {
    let mut cmd = Command::new(&invocation.script);
    cmd.args(&invocation.args)
        .envs(&invocation.env)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().map_err(|source| AppError::ScriptSpawn {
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
            // Drain any remaining stderr so verbose scripts never die with SIGPIPE.
            let _ = tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await;
            buf
        })
    });

    enum WaitResult {
        Exited(Result<std::process::ExitStatus, std::io::Error>),
        Cancelled,
    }

    let wait_res = tokio::select! {
        biased;
        () = notify.notified() => {
            let _ = child.kill().await;
            WaitResult::Cancelled
        }
        res = child.wait() => WaitResult::Exited(res),
    };

    let stderr_bytes = match stderr_task {
        Some(handle) => handle.await.unwrap_or_default(),
        None => Vec::new(),
    };
    let stderr = String::from_utf8_lossy(&stderr_bytes).into_owned();

    match wait_res {
        WaitResult::Cancelled => Ok(RunOutcome {
            exit_code: None,
            cancelled: true,
            stderr,
        }),
        WaitResult::Exited(Ok(status)) => Ok(RunOutcome {
            exit_code: status.code(),
            cancelled: cancel.is_cancelled(),
            stderr,
        }),
        WaitResult::Exited(Err(source)) => Err(AppError::ScriptSpawn {
            command: invocation.script.clone(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests;
