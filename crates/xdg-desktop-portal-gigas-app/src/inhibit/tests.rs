use std::collections::BTreeMap;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::inhibit::{InhibitFlags, InhibitRequest};

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

struct FakeInhibitRunner {
    cancelled: bool,
}

impl ScriptRunner for FakeInhibitRunner {
    fn run(
        &self,
        invocation: &ScriptInvocation,
        _cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError> {
        assert_eq!(invocation.env.get("XDP_GIGAS_MODE").unwrap(), "inhibit");
        Ok(RunOutcome {
            exit_code: if self.cancelled { None } else { Some(0) },
            cancelled: self.cancelled,
            stderr: String::new(),
        })
    }
}

#[test]
fn runs_and_cancels_inhibit_script_cleanly() {
    let dir = TempDir::new().unwrap();
    let script = make_executable_script(dir.path(), "inhibit.sh", "#!/bin/sh\n");
    let svc = InhibitService::new(
        InhibitConfig {
            enabled: true,
            script,
            script_dirs: vec![dir.path().to_path_buf()],
            debug: false,
            extra_env: BTreeMap::new(),
        },
        FakeInhibitRunner { cancelled: true },
    );

    let req = InhibitRequest {
        app_id: "mpv".into(),
        flags: InhibitFlags::from_bits_truncate(InhibitFlags::IDLE),
        reason: Some("Playing video".into()),
    };
    svc.run_inhibit(&req, &CancelToken::new()).unwrap();
}
