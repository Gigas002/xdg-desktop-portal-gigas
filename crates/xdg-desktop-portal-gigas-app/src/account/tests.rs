use std::collections::BTreeMap;
use std::fs;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::account::AccountRequest;

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

/// Hand-written fake: writes `output` and exits with `exit_code`.
struct FakeRunner {
    output: &'static str,
    exit_code: Option<i32>,
    cancelled: bool,
}

impl ScriptRunner for FakeRunner {
    fn run(&self, inv: &ScriptInvocation, _cancel: &CancelToken) -> Result<RunOutcome, AppError> {
        fs::write(&inv.env["XDP_GIGAS_OUT"], self.output).unwrap();
        Ok(RunOutcome {
            exit_code: self.exit_code,
            cancelled: self.cancelled,
            stderr: "no passwd".into(),
        })
    }
}

fn service(
    output: &'static str,
    exit_code: Option<i32>,
    cancelled: bool,
) -> (TempDir, AccountService<FakeRunner>) {
    let dir = TempDir::new().unwrap();
    make_executable_script(dir.path(), "account.sh", "#!/bin/sh\n");
    let cfg = AccountConfig {
        enabled: true,
        script: "account.sh".into(),
        script_dirs: vec![dir.path().to_path_buf()],
        debug: false,
        extra_env: BTreeMap::new(),
    };
    let runner = FakeRunner {
        output,
        exit_code,
        cancelled,
    };
    (dir, AccountService::new(cfg, runner))
}

#[test]
fn the_script_s_lines_are_the_user_s_information() {
    let (_dir, svc) = service("id=u\nname=U Ser\n", Some(0), false);
    let info = svc
        .user_information(&AccountRequest::default(), &CancelToken::new())
        .unwrap()
        .unwrap();
    assert_eq!((info.id.as_str(), info.name.as_str()), ("u", "U Ser"));
}

#[test]
fn an_empty_output_or_a_closed_request_is_a_decline() {
    let (_dir, svc) = service("", Some(0), false);
    let req = AccountRequest::default();
    assert_eq!(
        svc.user_information(&req, &CancelToken::new()).unwrap(),
        None
    );
    let (_dir, svc) = service("id=u", None, true);
    assert_eq!(
        svc.user_information(&req, &CancelToken::new()).unwrap(),
        None
    );
}

#[test]
fn a_failing_script_or_a_bad_line_is_an_error() {
    let req = AccountRequest::default();
    let (_dir, svc) = service("", Some(2), false);
    let err = svc.user_information(&req, &CancelToken::new()).unwrap_err();
    assert!(err.to_string().contains("no passwd"), "{err}");
    let (_dir, svc) = service("uid=1000", Some(0), false);
    assert!(svc.user_information(&req, &CancelToken::new()).is_err());
}
