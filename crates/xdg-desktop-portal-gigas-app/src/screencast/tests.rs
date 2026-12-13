use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::screencast::{
    CursorMode, ScreenCastRequest, SourceType, SourceTypes,
};

use super::*;
use crate::testing::make_executable_script;

/// What the fake "script" does.
#[derive(Debug, Clone)]
enum Behavior {
    /// Writes `selection` to the output file, then prints `line`.
    Stream { selection: String, line: String },
    /// Exits with this outcome before printing anything.
    Exit(RunOutcome),
}

/// Hand-written fake [`StreamRunner`]: plays the script and records the invocation.
#[derive(Debug, Clone)]
struct FakeStreamRunner {
    behavior: Behavior,
    seen: Arc<Mutex<Vec<ScriptInvocation>>>,
}

impl FakeStreamRunner {
    fn new(behavior: Behavior) -> Self {
        Self {
            behavior,
            seen: Arc::default(),
        }
    }
}

/// The fake's "process": records being dropped.
#[derive(Debug)]
struct FakeProcess(Arc<Mutex<bool>>);

impl Drop for FakeProcess {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = true;
    }
}

impl StreamRunner for FakeStreamRunner {
    type Process = FakeProcess;

    fn start(
        &self,
        invocation: &ScriptInvocation,
        _cancel: &CancelToken,
    ) -> Result<StreamStart<FakeProcess>, AppError> {
        self.seen.lock().unwrap().push(invocation.clone());
        match &self.behavior {
            Behavior::Stream { selection, line } => {
                let out = invocation.env.get("XDP_GIGAS_OUT").expect("out file");
                std::fs::write(out, selection).unwrap();
                Ok(StreamStart::Streaming {
                    first_line: line.clone(),
                    process: FakeProcess(Arc::default()),
                })
            }
            Behavior::Exit(outcome) => Ok(StreamStart::Exited(outcome.clone())),
        }
    }
}

fn service(behavior: Behavior) -> (tempfile::TempDir, ScreenCastService<FakeStreamRunner>) {
    let dir = tempfile::tempdir().unwrap();
    make_executable_script(dir.path(), "screencast.sh", "#!/bin/sh\n");
    let config = ScreenCastConfig {
        enabled: true,
        script: PathBuf::from("screencast.sh"),
        script_dirs: vec![dir.path().to_path_buf()],
        debug: false,
        extra_env: BTreeMap::new(),
    };
    (
        dir,
        ScreenCastService::new(config, FakeStreamRunner::new(behavior)),
    )
}

fn request(persist_mode: u32) -> ScreenCastRequest {
    ScreenCastRequest {
        app_id: "org.test.App".into(),
        types: SourceTypes::requested(3),
        cursor: CursorMode::Hidden,
        persist_mode,
        restore: None,
    }
}

fn stream(selection: &str, line: &str) -> Behavior {
    Behavior::Stream {
        selection: selection.into(),
        line: line.into(),
    }
}

#[test]
fn a_streaming_script_gives_the_node_type_and_restore_text() {
    let (_dir, svc) = service(stream("window toplevel abc\n", "57"));
    let res = svc.start(&request(2), &CancelToken::new()).unwrap();
    let ScreenCastResult::Started(started) = res else {
        panic!("started");
    };
    assert_eq!(started.node_id, 57);
    assert_eq!(started.source_type, SourceType::Window);
    assert_eq!(started.restore.as_deref(), Some("toplevel abc"));
}

#[test]
fn restore_text_is_kept_only_when_the_app_persists() {
    let (_dir, svc) = service(stream("monitor output DP-1", "3"));
    let ScreenCastResult::Started(started) = svc.start(&request(0), &CancelToken::new()).unwrap()
    else {
        panic!("started");
    };
    assert_eq!(started.restore, None);
}

#[test]
fn a_script_that_exits_cleanly_without_streaming_is_a_cancel() {
    for outcome in [
        RunOutcome {
            exit_code: Some(0),
            cancelled: false,
            stderr: String::new(),
        },
        RunOutcome {
            exit_code: None,
            cancelled: true,
            stderr: String::new(),
        },
    ] {
        let (_dir, svc) = service(Behavior::Exit(outcome));
        let res = svc.start(&request(0), &CancelToken::new()).unwrap();
        assert!(matches!(res, ScreenCastResult::Cancelled));
    }
}

#[test]
fn a_failing_script_is_an_error_with_its_stderr() {
    let (_dir, svc) = service(Behavior::Exit(RunOutcome {
        exit_code: Some(3),
        cancelled: false,
        stderr: "no outputs".into(),
    }));
    let err = svc.start(&request(0), &CancelToken::new()).unwrap_err();
    assert!(err.to_string().contains("no outputs"), "{err}");
}

#[test]
fn a_bad_node_id_or_missing_selection_stops_the_script() {
    for (selection, line, expected) in [
        ("monitor output DP-1", "not-a-node", "PipeWire node id"),
        ("", "42", "wrote no selection"),
        ("window x", "42", "screencast selection"),
    ] {
        let (_dir, svc) = service(stream(selection, line));
        let req = ScreenCastRequest {
            types: if selection.starts_with("window") {
                SourceTypes::requested(1)
            } else {
                SourceTypes::requested(3)
            },
            ..request(0)
        };
        let cancel = CancelToken::new();
        let err = svc.start(&req, &cancel).unwrap_err();
        assert!(err.to_string().contains(expected), "{line}: {err}");
        assert!(cancel.is_cancelled(), "the script is stopped");
    }
}

#[test]
fn the_script_gets_the_request() {
    let (_dir, svc) = service(stream("monitor", "9"));
    let req = ScreenCastRequest {
        restore: Some("output HDMI-A-1".into()),
        cursor: CursorMode::Embedded,
        ..request(1)
    };
    let _ = svc.start(&req, &CancelToken::new()).unwrap();
    let seen = svc.runner.seen.lock().unwrap();
    let env = &seen[0].env;
    assert_eq!(env["XDP_GIGAS_RESTORE"], "output HDMI-A-1");
    assert_eq!(env["XDP_GIGAS_CURSOR"], "embedded");
    assert_eq!(env["XDP_GIGAS_PERSIST"], "1");
}

#[test]
fn a_missing_script_is_reported_before_running() {
    let (dir, svc) = service(stream("monitor", "9"));
    std::fs::remove_file(dir.path().join("screencast.sh")).unwrap();
    assert!(svc.validate_script().is_err());
    assert!(svc.start(&request(0), &CancelToken::new()).is_err());
    assert!(svc.runner.seen.lock().unwrap().is_empty());
}
