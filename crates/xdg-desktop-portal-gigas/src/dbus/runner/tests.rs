use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;

use xdg_desktop_portal_gigas_core::filechooser::{ChooserMode, ScriptContext};

use super::*;

#[test]
fn cancels_running_script_immediately_when_token_fires() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");

    let dir = tempfile::tempdir().expect("tempdir");
    let started_marker = dir.path().join("started");
    let script = dir.path().join("wait.sh");
    // Touch marker file, then block reading from a FIFO/cat until killed (no fixed short sleep).
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n: > '{}'\nexec sleep 60\n",
            started_marker.display()
        ),
    )
    .expect("write script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");

    let ctx = ScriptContext {
        mode: ChooserMode::Open,
        multiple: false,
        directory: false,
        path: dir.path(),
        out_file: &dir.path().join("out"),
        title: "Cancel test",
        app_id: "org.test.Cancel",
        current_name: None,
        accept_label: None,
        debug: false,
    };
    let inv = ScriptInvocation::build(script, &ctx, &BTreeMap::new()).expect("inv");

    let cancel = CancelToken::new();
    let cancel_trigger = cancel.clone();
    let runner = TokioScriptRunner::new(rt.handle().clone());

    let handle = std::thread::spawn(move || runner.run(&inv, &cancel));

    // Wait deterministically for the marker file to appear (script started), then cancel.
    while !started_marker.exists() {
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

    let dir = tempfile::tempdir().expect("tempdir");
    let script = dir.path().join("noisy.sh");
    fs::write(
        &script,
        "#!/bin/sh\nset -eu\ndd if=/dev/zero bs=1024 count=128 2>/dev/null | tr '\\0' 'x' >&2\n",
    )
    .expect("write script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");

    let inv = ScriptInvocation {
        script,
        args: Vec::new(),
        env: BTreeMap::new(),
    };
    let runner = TokioScriptRunner::new(rt.handle().clone());
    let outcome = runner.run(&inv, &CancelToken::new()).expect("runner ok");
    assert!(
        outcome.is_success(),
        "noisy script must exit 0, got {outcome:?}"
    );
    assert_eq!(outcome.stderr.len(), MAX_CAPTURED_STDERR_BYTES);
}
