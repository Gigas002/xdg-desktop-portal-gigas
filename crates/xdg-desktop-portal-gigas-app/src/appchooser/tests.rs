use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::appchooser::AppChooserRequest;

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

struct FakeRunner {
    choice: String,
}

impl ScriptRunner for FakeRunner {
    fn run(
        &self,
        invocation: &ScriptInvocation,
        _cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError> {
        let choices_path = PathBuf::from(invocation.env.get("XDP_GIGAS_CHOICES_FILE").unwrap());
        let choices = fs::read_to_string(choices_path).unwrap();
        assert!(choices.contains("firefox"));
        let out_path = PathBuf::from(invocation.env.get("XDP_GIGAS_OUT").unwrap());
        fs::write(out_path, &self.choice).unwrap();
        Ok(RunOutcome {
            exit_code: Some(0),
            cancelled: false,
            stderr: String::new(),
        })
    }
}

#[test]
fn chooses_application_and_handles_empty_cancel() {
    let dir = TempDir::new().unwrap();
    let script = make_executable_script(dir.path(), "appchooser.sh", "#!/bin/sh\n");
    let cfg = AppChooserConfig {
        enabled: true,
        script,
        script_dirs: vec![dir.path().to_path_buf()],
        debug: false,
        extra_env: BTreeMap::new(),
    };

    let req = AppChooserRequest {
        app_id: "org.example.App".into(),
        choices: vec!["firefox".into(), "zed".into()],
        ..AppChooserRequest::default()
    };

    let svc = AppChooserService::new(
        cfg.clone(),
        FakeRunner {
            choice: "firefox.desktop\n".into(),
        },
    );
    let res = svc.choose_application(&req, &CancelToken::new()).unwrap();
    assert_eq!(res.response, PortalResponse::Success);
    assert_eq!(res.choice.as_deref(), Some("firefox"));

    let cancel_svc = AppChooserService::new(
        cfg,
        FakeRunner {
            choice: String::new(),
        },
    );
    let cancelled = cancel_svc
        .choose_application(&req, &CancelToken::new())
        .unwrap();
    assert_eq!(cancelled.response, PortalResponse::Cancelled);
}
