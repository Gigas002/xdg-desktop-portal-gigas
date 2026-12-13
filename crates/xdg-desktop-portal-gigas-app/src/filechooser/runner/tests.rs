use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use xdg_desktop_portal_gigas_core::filechooser::{ChooserMode, ScriptContext};

use super::*;

/// Runs `body` through `/bin/sh -c` instead of a script file: an exec right after writing a
/// file can meet a write handle another test thread's fork briefly holds (`ETXTBSY`).
fn through_shell(mut inv: ScriptInvocation, body: &str) -> ScriptInvocation {
    inv.script = PathBuf::from("/bin/sh");
    inv.args = vec![OsString::from("-c"), OsString::from(body)];
    inv
}

#[test]
fn std_runner_executes_script_directly_and_passes_env_and_args() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out_path = dir.path().join("selected.txt");

    let ctx = ScriptContext {
        mode: ChooserMode::Open,
        multiple: false,
        directory: false,
        path: dir.path(),
        out_file: &out_path,
        title: "Test",
        app_id: "org.test.App",
        current_name: None,
        accept_label: None,
        debug: false,
    };
    let inv = ScriptInvocation::build(dir.path().join("chooser.sh"), &ctx, &BTreeMap::new())
        .expect("valid invocation");
    let inv = through_shell(
        inv,
        "printf '%s\\n' \"$XDP_GIGAS_PATH/picked.txt\" > \"$XDP_GIGAS_OUT\"",
    );
    let outcome = StdScriptRunner
        .run(&inv, &CancelToken::new())
        .expect("run ok");

    assert!(outcome.is_success());
    let written = fs::read_to_string(&out_path).expect("read out");
    assert_eq!(
        written.trim(),
        format!("{}/picked.txt", dir.path().display())
    );
}

#[test]
fn std_runner_respects_pre_cancelled_token() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ctx = ScriptContext {
        mode: ChooserMode::Open,
        multiple: false,
        directory: false,
        path: dir.path(),
        out_file: &dir.path().join("out"),
        title: "",
        app_id: "",
        current_name: None,
        accept_label: None,
        debug: false,
    };
    let inv = ScriptInvocation::build(dir.path().join("missing.sh"), &ctx, &BTreeMap::new())
        .expect("valid invocation");

    let cancel = CancelToken::new();
    cancel.cancel();

    let outcome = StdScriptRunner.run(&inv, &cancel).expect("cancelled ok");
    assert!(outcome.cancelled);
    assert!(!outcome.is_success());
}

#[test]
fn std_runner_drains_verbose_stderr_without_sigpipe_and_bounds_capture() {
    // Regression: previously `stderr.take(MAX_CAPTURED_STDERR_BYTES)` dropped the pipe read-end
    // after 16 KiB, sending SIGPIPE and killing scripts with verbose stderr.
    let inv = through_shell(
        ScriptInvocation {
            script: PathBuf::new(),
            args: Vec::new(),
            env: BTreeMap::new(),
        },
        "set -eu\ndd if=/dev/zero bs=1024 count=128 2>/dev/null | tr '\\0' 'x' >&2",
    );
    let outcome = StdScriptRunner
        .run(&inv, &CancelToken::new())
        .expect("run ok");
    assert!(
        outcome.is_success(),
        "noisy script must exit 0, got {outcome:?}"
    );
    assert_eq!(outcome.stderr.len(), MAX_CAPTURED_STDERR_BYTES);
}
