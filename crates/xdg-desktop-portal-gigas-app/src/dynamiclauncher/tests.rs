use std::collections::BTreeMap;
use std::fs;
use std::sync::Mutex;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::dynamiclauncher::LauncherType;

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

/// Hand-written fake: answers `output` with `exit_code`, and keeps each run's mode and the
/// icon bytes it was handed.
struct FakeRunner {
    output: &'static str,
    exit_code: Option<i32>,
    seen: Mutex<Vec<(String, Option<Vec<u8>>)>>,
}

impl ScriptRunner for FakeRunner {
    fn run(&self, inv: &ScriptInvocation, _cancel: &CancelToken) -> Result<RunOutcome, AppError> {
        let icon = inv
            .env
            .get("XDP_GIGAS_ICON_FILE")
            .map(|p| fs::read(p).unwrap());
        self.seen
            .lock()
            .unwrap()
            .push((inv.env["XDP_GIGAS_MODE"].to_str().unwrap().to_owned(), icon));
        fs::write(&inv.env["XDP_GIGAS_OUT"], self.output).unwrap();
        Ok(RunOutcome {
            exit_code: self.exit_code,
            cancelled: false,
            stderr: "tofi failed".into(),
        })
    }
}

fn service(
    output: &'static str,
    exit_code: Option<i32>,
) -> (TempDir, DynamicLauncherService<FakeRunner>) {
    let dir = TempDir::new().unwrap();
    make_executable_script(dir.path(), "dynamiclauncher.sh", "#!/bin/sh\n");
    let cfg = DynamicLauncherConfig {
        enabled: true,
        script: "dynamiclauncher.sh".into(),
        script_dirs: vec![dir.path().to_path_buf()],
        debug: false,
        extra_env: BTreeMap::new(),
    };
    let runner = FakeRunner {
        output,
        exit_code,
        seen: Mutex::default(),
    };
    (dir, DynamicLauncherService::new(cfg, runner))
}

fn request() -> LauncherRequest {
    LauncherRequest {
        app_id: "org.web.Browser".into(),
        name: "Mail".into(),
        launcher_type: LauncherType::Webapp,
        target: Some("https://mail.example.org".into()),
        editable_name: true,
    }
}

#[test]
fn prepare_hands_over_the_icon_and_returns_the_name() {
    let (_dir, svc) = service("Webmail\n", Some(0));
    let name = svc
        .prepare(&request(), Some(b"\x89PNG"), &CancelToken::new())
        .unwrap();
    assert_eq!(name.as_deref(), Some("Webmail"));
    assert_eq!(
        svc.runner.seen.lock().unwrap()[0],
        ("prepare".into(), Some(b"\x89PNG".to_vec()))
    );
}

#[test]
fn an_empty_answer_cancels_and_a_failure_is_an_error() {
    let (_dir, svc) = service("", Some(0));
    assert_eq!(
        svc.prepare(&request(), None, &CancelToken::new()).unwrap(),
        None
    );
    let (_dir, svc) = service("Webmail\n", Some(1));
    let err = svc
        .prepare(&request(), None, &CancelToken::new())
        .unwrap_err();
    assert!(err.to_string().contains("tofi failed"), "{err}");
}

#[test]
fn a_token_needs_allow() {
    let (_dir, svc) = service("allow\n", Some(0));
    assert!(svc.grants_token("org.a", &CancelToken::new()).unwrap());
    assert_eq!(svc.runner.seen.lock().unwrap()[0].0, "token");
    let (_dir, svc) = service("", Some(0));
    assert!(!svc.grants_token("org.a", &CancelToken::new()).unwrap());
    let (_dir, svc) = service("allow\n", Some(2));
    assert!(svc.grants_token("org.a", &CancelToken::new()).is_err());
}
