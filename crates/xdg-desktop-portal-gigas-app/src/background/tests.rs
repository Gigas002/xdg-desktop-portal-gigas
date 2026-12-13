use std::collections::BTreeMap;
use std::fs;
use std::sync::Mutex;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

/// Hand-written fake: answers `output` with `exit_code`, and keeps each run's mode and
/// command-line file.
struct FakeRunner {
    output: &'static str,
    exit_code: Option<i32>,
    seen: Mutex<Vec<(String, String)>>,
}

impl ScriptRunner for FakeRunner {
    fn run(&self, inv: &ScriptInvocation, _cancel: &CancelToken) -> Result<RunOutcome, AppError> {
        let commandline = inv
            .env
            .get("XDP_GIGAS_COMMANDLINE_FILE")
            .map(|p| fs::read_to_string(p).unwrap())
            .unwrap_or_default();
        self.seen.lock().unwrap().push((
            inv.env["XDP_GIGAS_MODE"].to_str().unwrap().to_owned(),
            commandline,
        ));
        fs::write(&inv.env["XDP_GIGAS_OUT"], self.output).unwrap();
        Ok(RunOutcome {
            exit_code: self.exit_code,
            cancelled: false,
            stderr: "hyprctl failed".into(),
        })
    }
}

fn service(
    output: &'static str,
    exit_code: Option<i32>,
) -> (TempDir, BackgroundService<FakeRunner>) {
    let dir = TempDir::new().unwrap();
    make_executable_script(dir.path(), "background.sh", "#!/bin/sh\n");
    let cfg = BackgroundConfig {
        enabled: true,
        script: "background.sh".into(),
        script_dirs: vec![dir.path().to_path_buf()],
        debug: false,
        extra_env: BTreeMap::new(),
    };
    let runner = FakeRunner {
        output,
        exit_code,
        seen: Mutex::default(),
    };
    (dir, BackgroundService::new(cfg, runner))
}

#[test]
fn app_states_come_from_the_script() {
    let (_dir, svc) = service("firefox active\norg.a background\n", Some(0));
    let states = svc.app_states(&CancelToken::new()).unwrap();
    assert_eq!(states.len(), 2);
    assert_eq!(states["firefox"], AppState::Active);
    assert_eq!(svc.runner.seen.lock().unwrap()[0].0, "app-state");
}

#[test]
fn notify_returns_the_choice_and_a_failure_is_an_error() {
    let (_dir, svc) = service("forbid\n", Some(0));
    assert_eq!(
        svc.notify("org.a", "A", &CancelToken::new()).unwrap(),
        NotifyChoice::Forbid
    );
    let (_dir, svc) = service("", Some(1));
    let err = svc.notify("org.a", "A", &CancelToken::new()).unwrap_err();
    assert!(err.to_string().contains("hyprctl failed"), "{err}");
}

#[test]
fn autostart_hands_over_the_command_line_and_reports_enabling() {
    let (_dir, svc) = service("", Some(0));
    let mut req = AutostartRequest {
        app_id: "org.a".into(),
        enable: true,
        commandline: vec!["flatpak".into(), "run".into(), "org.a".into()],
        dbus_activatable: false,
    };
    assert!(svc.autostart(&req, &CancelToken::new()).unwrap());
    assert_eq!(
        svc.runner.seen.lock().unwrap()[0],
        ("autostart".into(), "flatpak\nrun\norg.a\n".into())
    );
    req.enable = false;
    assert!(!svc.autostart(&req, &CancelToken::new()).unwrap());
    req.commandline = vec!["a\nb".into()];
    assert!(svc.autostart(&req, &CancelToken::new()).is_err());
}
