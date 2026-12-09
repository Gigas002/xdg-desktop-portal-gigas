use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::wallpaper::{WallpaperRequest, WallpaperTarget};

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

struct FakeRunner {
    out_body: String,
}

impl ScriptRunner for FakeRunner {
    fn run(
        &self,
        invocation: &ScriptInvocation,
        _cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError> {
        let out_path = PathBuf::from(invocation.env.get("XDP_GIGAS_OUT").unwrap());
        fs::write(out_path, &self.out_body).unwrap();
        Ok(RunOutcome {
            exit_code: Some(0),
            cancelled: false,
            stderr: String::new(),
        })
    }
}

#[test]
fn applies_wallpaper_and_supports_preview_cancellation() {
    let dir = TempDir::new().unwrap();
    let script = make_executable_script(dir.path(), "wallpaper.sh", "#!/bin/sh\n");
    let cfg = WallpaperConfig {
        enabled: true,
        script,
        script_dirs: vec![dir.path().to_path_buf()],
        debug: false,
        extra_env: BTreeMap::new(),
    };

    let req = WallpaperRequest {
        app_id: "firefox".into(),
        uri: "file:///tmp/bg.png".into(),
        show_preview: true,
        set_on: WallpaperTarget::Background,
    };

    let ok_svc = WallpaperService::new(
        cfg.clone(),
        FakeRunner {
            out_body: String::new(),
        },
    );
    assert_eq!(
        ok_svc
            .set_wallpaper_uri(&req, &CancelToken::new())
            .unwrap()
            .response,
        PortalResponse::Success
    );

    let cancel_svc = WallpaperService::new(
        cfg,
        FakeRunner {
            out_body: "cancel\n".into(),
        },
    );
    assert_eq!(
        cancel_svc
            .set_wallpaper_uri(&req, &CancelToken::new())
            .unwrap()
            .response,
        PortalResponse::Cancelled
    );
}
