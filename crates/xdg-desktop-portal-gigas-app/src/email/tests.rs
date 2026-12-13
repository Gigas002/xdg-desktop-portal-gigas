use std::collections::BTreeMap;
use std::fs;
use std::sync::Mutex;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

/// Hand-written fake: writes `output`, exits with `exit_code`, and keeps what the script
/// would have read from its body and attachment files.
struct FakeRunner {
    output: &'static str,
    exit_code: Option<i32>,
    seen: Mutex<Option<(String, String)>>,
}

impl FakeRunner {
    fn new(output: &'static str, exit_code: Option<i32>) -> Self {
        Self {
            output,
            exit_code,
            seen: Mutex::new(None),
        }
    }
}

impl ScriptRunner for FakeRunner {
    fn run(&self, inv: &ScriptInvocation, _cancel: &CancelToken) -> Result<RunOutcome, AppError> {
        let read = |key: &str| fs::read_to_string(&inv.env[key]).unwrap();
        *self.seen.lock().unwrap() = Some((
            read("XDP_GIGAS_BODY_FILE"),
            read("XDP_GIGAS_ATTACHMENTS_FILE"),
        ));
        fs::write(&inv.env["XDP_GIGAS_OUT"], self.output).unwrap();
        Ok(RunOutcome {
            exit_code: self.exit_code,
            cancelled: false,
            stderr: "mailer broke".into(),
        })
    }
}

fn service(runner: FakeRunner) -> (TempDir, EmailService<FakeRunner>) {
    let dir = TempDir::new().unwrap();
    make_executable_script(dir.path(), "email.sh", "#!/bin/sh\n");
    let cfg = EmailConfig {
        enabled: true,
        script: "email.sh".into(),
        script_dirs: vec![dir.path().to_path_buf()],
        debug: false,
        extra_env: BTreeMap::new(),
    };
    (dir, EmailService::new(cfg, runner))
}

fn request() -> EmailRequest {
    EmailRequest {
        to: vec!["a@x.org".into()],
        body: "Hello\nthere".into(),
        attachments: vec!["file:///tmp/report.pdf".into()],
        ..EmailRequest::default()
    }
}

#[test]
fn a_composed_mail_succeeds_and_the_script_reads_body_and_attachments() {
    let (_dir, svc) = service(FakeRunner::new("", Some(0)));
    let res = svc.compose(&request(), &CancelToken::new()).unwrap();
    assert_eq!(res, PortalResponse::Success);
    let seen = svc.runner.seen.lock().unwrap().clone().unwrap();
    assert_eq!(seen, ("Hello\nthere".into(), "/tmp/report.pdf\n".into()));
}

#[test]
fn cancel_in_the_output_cancels() {
    let (_dir, svc) = service(FakeRunner::new("cancel\n", Some(0)));
    let res = svc.compose(&request(), &CancelToken::new()).unwrap();
    assert_eq!(res, PortalResponse::Cancelled);
}

#[test]
fn a_failing_script_is_an_error_with_its_stderr() {
    let (_dir, svc) = service(FakeRunner::new("", Some(1)));
    let err = svc.compose(&request(), &CancelToken::new()).unwrap_err();
    assert!(err.to_string().contains("mailer broke"), "{err}");
}

#[test]
fn a_remote_attachment_is_refused_before_running() {
    let (_dir, svc) = service(FakeRunner::new("", Some(0)));
    let req = EmailRequest {
        attachments: vec!["https://x.org/a.pdf".into()],
        ..request()
    };
    assert!(svc.compose(&req, &CancelToken::new()).is_err());
    assert!(svc.runner.seen.lock().unwrap().is_none());
}
