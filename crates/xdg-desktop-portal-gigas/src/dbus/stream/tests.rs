use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime")
}

/// `sh -c body`: no script file to write, so no exec can meet a write handle another
/// test thread's fork briefly holds (`ETXTBSY`).
fn script(body: &str) -> ScriptInvocation {
    ScriptInvocation {
        script: PathBuf::from("/bin/sh"),
        args: vec![OsString::from("-c"), OsString::from(body)],
        env: BTreeMap::new(),
    }
}

fn start(
    rt: &tokio::runtime::Runtime,
    inv: &ScriptInvocation,
    cancel: &CancelToken,
) -> StreamStart<StreamProcess> {
    let runner = TokioStreamRunner::new(rt.handle().clone());
    let inv = inv.clone();
    let cancel = cancel.clone();
    std::thread::spawn(move || runner.start(&inv, &cancel))
        .join()
        .expect("join")
        .expect("start")
}

#[test]
fn the_first_line_comes_back_while_the_script_keeps_running_until_cancelled() {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("pid");
    let inv = script(&format!(
        "echo $$ > '{}'\necho 42\necho more output\nexec sleep 60",
        pid_file.display()
    ));
    let cancel = CancelToken::new();
    let StreamStart::Streaming {
        first_line,
        process,
    } = start(&rt, &inv, &cancel)
    else {
        panic!("streams");
    };
    assert_eq!(first_line, "42");
    let pid = fs::read_to_string(&pid_file).unwrap();
    assert!(Path::new(&format!("/proc/{}", pid.trim())).exists());
    cancel.cancel();
    assert!(!rt.block_on(process.wait()), "a cancel is not an exit");
    assert!(!Path::new(&format!("/proc/{}", pid.trim())).exists());
}

#[test]
fn a_script_that_stops_after_its_line_is_seen_as_exited() {
    let rt = runtime();
    let inv = script("printf 7");
    let StreamStart::Streaming {
        first_line,
        process,
    } = start(&rt, &inv, &CancelToken::new())
    else {
        panic!("streams");
    };
    assert_eq!(first_line, "7");
    assert!(rt.block_on(process.wait()), "it exited on its own");
}

#[test]
fn a_script_that_prints_nothing_reports_its_exit_and_stderr() {
    let rt = runtime();
    let inv = script("echo 'no outputs' >&2\nexit 3");
    let StreamStart::Exited(outcome) = start(&rt, &inv, &CancelToken::new()) else {
        panic!("exits");
    };
    assert_eq!(outcome.exit_code, Some(3));
    assert!(!outcome.cancelled);
    assert!(outcome.stderr.contains("no outputs"));
}

#[test]
fn a_cancel_before_the_first_line_kills_the_script() {
    let rt = runtime();
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("started");
    let inv = script(&format!(": > '{}'\nexec sleep 60", marker.display()));
    let cancel = CancelToken::new();
    let trigger = cancel.clone();
    let runner = TokioStreamRunner::new(rt.handle().clone());
    let worker = std::thread::spawn(move || runner.start(&inv, &cancel));
    while !marker.exists() {
        assert!(!worker.is_finished(), "the script ended before it started");
        std::thread::yield_now();
    }
    trigger.cancel();
    let StreamStart::Exited(outcome) = worker.join().unwrap().unwrap() else {
        panic!("exits");
    };
    assert!(outcome.cancelled);
}

#[test]
fn an_overlong_first_line_fails() {
    let rt = runtime();
    let inv = script("head -c 5000 /dev/zero | tr '\\0' 1\nexec sleep 60");
    let StreamStart::Exited(outcome) = start(&rt, &inv, &CancelToken::new()) else {
        panic!("exits");
    };
    assert!(!outcome.is_success());
    assert!(outcome.stderr.contains("longer than"), "{}", outcome.stderr);
}

#[test]
fn a_missing_script_is_a_spawn_error() {
    let rt = runtime();
    let runner = TokioStreamRunner::new(rt.handle().clone());
    let inv = ScriptInvocation {
        script: PathBuf::from("/nonexistent/stream.sh"),
        args: Vec::new(),
        env: BTreeMap::new(),
    };
    let res = std::thread::spawn(move || runner.start(&inv, &CancelToken::new()))
        .join()
        .unwrap();
    assert!(matches!(res, Err(AppError::ScriptSpawn { .. })));
}
