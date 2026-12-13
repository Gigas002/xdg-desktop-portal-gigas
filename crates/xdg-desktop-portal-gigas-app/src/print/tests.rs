use std::collections::BTreeMap;
use std::fs;
use std::sync::Mutex;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

/// Hand-written fake: answers `prepare` runs with `output` and `print` runs with
/// nothing, and keeps what a script would have read.
struct FakeRunner {
    output: &'static str,
    print_answer: &'static str,
    seen: Mutex<Vec<(String, String, String)>>,
}

impl ScriptRunner for FakeRunner {
    fn run(&self, inv: &ScriptInvocation, _cancel: &CancelToken) -> Result<RunOutcome, AppError> {
        let read = |key: &str| {
            inv.env
                .get(key)
                .map(|p| fs::read_to_string(p).unwrap())
                .unwrap_or_default()
        };
        self.seen.lock().unwrap().push((
            inv.env["XDP_GIGAS_MODE"].to_str().unwrap().to_owned(),
            read("XDP_GIGAS_SETTINGS_FILE"),
            read("XDP_GIGAS_FILE"),
        ));
        let answer = if inv.env["XDP_GIGAS_MODE"] == "prepare" {
            self.output
        } else {
            self.print_answer
        };
        fs::write(&inv.env["XDP_GIGAS_OUT"], answer).unwrap();
        Ok(RunOutcome {
            exit_code: Some(0),
            cancelled: false,
            stderr: String::new(),
        })
    }
}

fn service(output: &'static str) -> (TempDir, PrintService<FakeRunner>) {
    service_answering(output, "")
}

fn service_answering(
    output: &'static str,
    print_answer: &'static str,
) -> (TempDir, PrintService<FakeRunner>) {
    let dir = TempDir::new().unwrap();
    make_executable_script(dir.path(), "print.sh", "#!/bin/sh\n");
    let cfg = PrintConfig {
        enabled: true,
        script: "print.sh".into(),
        script_dirs: vec![dir.path().to_path_buf()],
        debug: false,
        extra_env: BTreeMap::new(),
    };
    let runner = FakeRunner {
        output,
        print_answer,
        seen: Mutex::default(),
    };
    (dir, PrintService::new(cfg, runner))
}

fn prepare_request(app_id: &str) -> PrepareRequest {
    PrepareRequest {
        app_id: app_id.into(),
        title: "Doc".into(),
        settings: [("n-copies".to_owned(), "1".to_owned())].into(),
    }
}

#[test]
fn prepare_passes_the_app_s_settings_and_returns_the_chosen_ones_with_a_token() {
    let (_dir, svc) = service("printer=Laser\nn-copies=3\n");
    let prepared = svc
        .prepare(&prepare_request("org.a"), &CancelToken::new())
        .unwrap()
        .unwrap();
    assert_eq!(prepared.settings["printer"], "Laser");
    assert_eq!(prepared.settings["n-copies"], "3");
    assert_eq!(svc.runner.seen.lock().unwrap()[0].1, "n-copies=1\n");
}

#[test]
fn print_with_a_token_gets_the_chosen_settings_and_the_document_once() {
    let (_dir, svc) = service("printer=Laser\n");
    let token = svc
        .prepare(&prepare_request("org.a"), &CancelToken::new())
        .unwrap()
        .unwrap()
        .token;
    let req = PrintRequest {
        app_id: "org.a".into(),
        title: "Doc".into(),
        token: Some(token),
    };
    let res = svc
        .print(&req, &mut &b"%PDF-1.7"[..], &CancelToken::new())
        .unwrap();
    assert_eq!(res, PortalResponse::Success);
    let seen = svc.runner.seen.lock().unwrap()[1].clone();
    assert_eq!(
        seen,
        ("print".into(), "printer=Laser\n".into(), "%PDF-1.7".into())
    );
    // Used up: a second print asks again (no settings).
    svc.print(&req, &mut &b"x"[..], &CancelToken::new())
        .unwrap();
    assert_eq!(svc.runner.seen.lock().unwrap()[2].1, "");
}

#[test]
fn another_app_s_or_an_unknown_token_gives_no_settings() {
    let (_dir, svc) = service("");
    let token = svc.issue("org.a", [("printer".to_owned(), "L".to_owned())].into());
    for (app, tok) in [("org.b", token), ("org.a", token + 1)] {
        let req = PrintRequest {
            app_id: app.into(),
            title: String::new(),
            token: Some(tok),
        };
        svc.print(&req, &mut &b""[..], &CancelToken::new()).unwrap();
    }
    let seen = svc.runner.seen.lock().unwrap();
    assert!(seen.iter().all(|(_, settings, _)| settings.is_empty()));
}

#[test]
fn tokens_are_bounded_and_the_oldest_goes_first() {
    let (_dir, svc) = service("");
    let first = svc.issue("org.a", PrintSettings::new());
    for _ in 0..MAX_PRINT_TOKENS {
        svc.issue("org.a", PrintSettings::new());
    }
    assert_eq!(svc.tokens.lock().unwrap().entries.len(), MAX_PRINT_TOKENS);
    assert!(svc.redeem("org.a", first).is_none());
    assert!(svc.redeem("org.a", first + 1).is_some());
}

#[test]
fn an_empty_prepare_or_cancel_on_print_cancels() {
    let (_dir, svc) = service("");
    assert_eq!(
        svc.prepare(&prepare_request("org.a"), &CancelToken::new())
            .unwrap(),
        None
    );
    let (_dir, svc) = service_answering("", "cancel\n");
    let res = svc
        .print(&PrintRequest::default(), &mut &b""[..], &CancelToken::new())
        .unwrap();
    assert_eq!(res, PortalResponse::Cancelled);
}
