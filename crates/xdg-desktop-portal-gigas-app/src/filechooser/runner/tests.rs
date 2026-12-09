use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;

use xdg_desktop_portal_gigas_core::filechooser::{ChooserMode, ScriptContext};

use super::*;

#[test]
fn std_runner_executes_script_directly_and_passes_env_and_args() {
    let dir = tempfile::tempdir().expect("tempdir");
    let script_path = dir.path().join("echo_out.sh");
    let out_path = dir.path().join("selected.txt");
    fs::write(
        &script_path,
        "#!/bin/sh\nprintf '%s\\n' \"$XDP_GIGAS_PATH/picked.txt\" > \"$XDP_GIGAS_OUT\"\n",
    )
    .expect("write script");
    fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).expect("chmod");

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
    let inv =
        ScriptInvocation::build(script_path, &ctx, &BTreeMap::new()).expect("valid invocation");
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
    let dir = tempfile::tempdir().expect("tempdir");
    let script_path = dir.path().join("noisy.sh");
    fs::write(
        &script_path,
        "#!/bin/sh\nset -eu\ndd if=/dev/zero bs=1024 count=128 2>/dev/null | tr '\\0' 'x' >&2\n",
    )
    .expect("write script");
    fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).expect("chmod");

    let inv = ScriptInvocation {
        script: script_path,
        args: Vec::new(),
        env: BTreeMap::new(),
    };
    let outcome = StdScriptRunner
        .run(&inv, &CancelToken::new())
        .expect("run ok");
    assert!(
        outcome.is_success(),
        "noisy script must exit 0, got {outcome:?}"
    );
    assert_eq!(outcome.stderr.len(), MAX_CAPTURED_STDERR_BYTES);
}
