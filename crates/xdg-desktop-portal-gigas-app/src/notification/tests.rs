use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::notification::{
    AddNotificationRequest, NotificationPriority, RemoveNotificationRequest,
};

use super::*;
use crate::runner::RunOutcome;
use crate::testing::make_executable_script;

struct RecordingRunner {
    modes: Arc<Mutex<Vec<String>>>,
}

impl ScriptRunner for RecordingRunner {
    fn run(
        &self,
        invocation: &ScriptInvocation,
        _cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError> {
        let mode = invocation
            .env
            .get("XDP_GIGAS_MODE")
            .unwrap()
            .to_string_lossy()
            .into_owned();
        self.modes.lock().unwrap().push(mode);
        Ok(RunOutcome {
            exit_code: Some(0),
            cancelled: false,
            stderr: String::new(),
        })
    }
}

#[test]
fn invokes_script_for_add_and_remove() {
    let dir = TempDir::new().unwrap();
    let script = make_executable_script(dir.path(), "notification.sh", "#!/bin/sh\n");
    let modes = Arc::new(Mutex::new(Vec::new()));
    let svc = NotificationService::new(
        NotificationConfig {
            enabled: true,
            script,
            script_dirs: vec![dir.path().to_path_buf()],
            debug: false,
            extra_env: BTreeMap::new(),
        },
        RecordingRunner {
            modes: Arc::clone(&modes),
        },
    );

    svc.add_notification(&AddNotificationRequest {
        app_id: "org.example.App".into(),
        id: "n1".into(),
        title: "Hi".into(),
        body: "Body".into(),
        priority: NotificationPriority::Normal,
        icon: None,
        default_action: None,
    })
    .unwrap();
    svc.remove_notification(&RemoveNotificationRequest {
        app_id: "org.example.App".into(),
        id: "n1".into(),
    })
    .unwrap();

    assert_eq!(*modes.lock().unwrap(), vec!["add", "remove"]);
}
