use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::screenshot::{PickColorRequest, ScreenshotRequest};

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

struct FakeRunner {
    out_body: String,
    cancelled: bool,
}

impl ScriptRunner for FakeRunner {
    fn run(
        &self,
        invocation: &ScriptInvocation,
        _cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError> {
        if !self.cancelled {
            let out_path = PathBuf::from(invocation.env.get("XDP_GIGAS_OUT").unwrap());
            fs::write(out_path, &self.out_body).unwrap();
        }
        Ok(RunOutcome {
            exit_code: if self.cancelled { None } else { Some(0) },
            cancelled: self.cancelled,
            stderr: String::new(),
        })
    }
}

#[test]
fn screenshot_and_pick_color_succeed_and_cancel() {
    let dir = TempDir::new().unwrap();
    let shot_script = make_executable_script(dir.path(), "screenshot.sh", "#!/bin/sh\n");
    let picker_script = make_executable_script(dir.path(), "colorpicker.sh", "#!/bin/sh\n");

    let cfg = ScreenshotConfig {
        enabled: true,
        script: shot_script,
        colorpicker_script: picker_script,
        script_dirs: vec![dir.path().to_path_buf()],
        save_dir: dir.path().join("shots"),
        debug: false,
        extra_env: BTreeMap::new(),
    };

    let svc = ScreenshotService::new(
        cfg.clone(),
        FakeRunner {
            out_body: "/tmp/my shot.png\n".into(),
            cancelled: false,
        },
    );
    let res = svc
        .screenshot(
            &ScreenshotRequest {
                app_id: "test".into(),
                interactive: true,
                modal: false,
            },
            &CancelToken::new(),
        )
        .unwrap();
    assert_eq!(res.response, PortalResponse::Success);
    assert_eq!(res.uri.as_deref(), Some("file:///tmp/my%20shot.png"));

    let picker_svc = ScreenshotService::new(
        cfg.clone(),
        FakeRunner {
            out_body: "#ff0080\n".into(),
            cancelled: false,
        },
    );
    let color = picker_svc
        .pick_color(
            &PickColorRequest {
                app_id: "test".into(),
            },
            &CancelToken::new(),
        )
        .unwrap();
    assert_eq!(color.response, PortalResponse::Success);
    assert!(color.color.is_some());

    let cancel_svc = ScreenshotService::new(
        cfg,
        FakeRunner {
            out_body: String::new(),
            cancelled: true,
        },
    );
    let cancelled = cancel_svc
        .pick_color(&PickColorRequest::default(), &CancelToken::new())
        .unwrap();
    assert_eq!(cancelled.response, PortalResponse::Cancelled);
}
