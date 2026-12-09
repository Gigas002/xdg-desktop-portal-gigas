use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::access::AccessRequest;

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

struct FakeRunner {
    decision: String,
}

impl ScriptRunner for FakeRunner {
    fn run(
        &self,
        invocation: &ScriptInvocation,
        _cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError> {
        let out_path = PathBuf::from(invocation.env.get("XDP_GIGAS_OUT").unwrap());
        fs::write(out_path, &self.decision).unwrap();
        Ok(RunOutcome {
            exit_code: Some(0),
            cancelled: false,
            stderr: String::new(),
        })
    }
}

#[test]
fn grants_and_denies_access_dialog() {
    let dir = TempDir::new().unwrap();
    let script = make_executable_script(dir.path(), "access.sh", "#!/bin/sh\n");
    let cfg = AccessConfig {
        enabled: true,
        script,
        script_dirs: vec![dir.path().to_path_buf()],
        debug: false,
        extra_env: BTreeMap::new(),
    };
    let req = AccessRequest {
        app_id: "org.example.App".into(),
        title: "Allow?".into(),
        ..AccessRequest::default()
    };

    let granted = AccessService::new(
        cfg.clone(),
        FakeRunner {
            decision: "grant\n".into(),
        },
    )
    .access_dialog(&req, &CancelToken::new())
    .unwrap();
    assert_eq!(granted.response, PortalResponse::Success);

    let denied = AccessService::new(
        cfg,
        FakeRunner {
            decision: "deny\n".into(),
        },
    )
    .access_dialog(&req, &CancelToken::new())
    .unwrap();
    assert_eq!(denied.response, PortalResponse::Cancelled);
}
