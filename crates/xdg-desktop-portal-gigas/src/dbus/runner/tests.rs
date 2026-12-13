use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use super::*;

/// `sh -c body`: no script file to write, so no exec can meet a write handle another
/// test thread's fork briefly holds (`ETXTBSY`).
fn shell(body: &str) -> ScriptInvocation {
    ScriptInvocation {
        script: PathBuf::from("/bin/sh"),
        args: vec![OsString::from("-c"), OsString::from(body)],
        env: BTreeMap::new(),
    }
}

#[test]
fn cancels_running_script_immediately_when_token_fires() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");

    let dir = tempfile::tempdir().expect("tempdir");
    let started_marker = dir.path().join("started");
    // Touch the marker, then block until killed (no fixed short sleep).
    let inv = shell(&format!(
        ": > '{}'\nexec sleep 60",
        started_marker.display()
    ));

    let cancel = CancelToken::new();
    let cancel_trigger = cancel.clone();
    let runner = TokioScriptRunner::new(rt.handle().clone());

    let handle = std::thread::spawn(move || runner.run(&inv, &cancel));

    // Wait deterministically for the marker file to appear (script started), then cancel.
    while !started_marker.exists() {
        assert!(!handle.is_finished(), "the script ended before it started");
        std::thread::yield_now();
    }
    cancel_trigger.cancel();

    let outcome = handle.join().expect("thread join").expect("runner ok");
    assert!(outcome.cancelled, "expected cancelled outcome");
}

#[test]
fn tokio_runner_drains_verbose_stderr_without_sigpipe_and_bounds_capture() {
    // Regression: previously `stderr.take(MAX_CAPTURED_STDERR_BYTES)` dropped the pipe read-end
    // after 16 KiB, sending SIGPIPE and killing verbose scripts (e.g. under `--log-level debug`).
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");

    let inv = shell("set -eu\ndd if=/dev/zero bs=1024 count=128 2>/dev/null | tr '\\0' 'x' >&2");
    let runner = TokioScriptRunner::new(rt.handle().clone());
    let outcome = runner.run(&inv, &CancelToken::new()).expect("runner ok");
    assert!(
        outcome.is_success(),
        "noisy script must exit 0, got {outcome:?}"
    );
    assert_eq!(outcome.stderr.len(), MAX_CAPTURED_STDERR_BYTES);
}
