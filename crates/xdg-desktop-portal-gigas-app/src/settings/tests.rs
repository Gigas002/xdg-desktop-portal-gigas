use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use xdg_desktop_portal_gigas_core::ScriptInvocation;
use xdg_desktop_portal_gigas_core::settings::{
    APPEARANCE_NAMESPACE, ColorScheme, Contrast, SettingValue, SettingsStore,
};

use super::*;
use crate::runner::{RunOutcome, StdScriptRunner};
use crate::testing::make_executable_script;

struct FakeSettingsRunner {
    output: String,
}

impl ScriptRunner for FakeSettingsRunner {
    fn run(
        &self,
        invocation: &ScriptInvocation,
        _cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError> {
        let out_path = PathBuf::from(invocation.env.get("XDP_GIGAS_OUT").unwrap());
        fs::write(out_path, &self.output).unwrap();
        Ok(RunOutcome {
            exit_code: Some(0),
            cancelled: false,
            stderr: String::new(),
        })
    }
}

#[test]
fn serves_static_store_and_optional_script_overrides() {
    let store =
        SettingsStore::from_appearance(ColorScheme::Dark, None, Contrast::Normal, BTreeMap::new());

    let static_svc = SettingsService::new(
        SettingsConfig {
            enabled: true,
            store: store.clone(),
            script: None,
            script_dirs: Vec::new(),
            debug: false,
            extra_env: BTreeMap::new(),
        },
        StdScriptRunner,
    );
    assert_eq!(
        static_svc
            .read_one(APPEARANCE_NAMESPACE, "color-scheme")
            .unwrap(),
        Some(SettingValue::U32(1))
    );

    let dir = TempDir::new().unwrap();
    let script = make_executable_script(dir.path(), "settings.sh", "#!/bin/sh\n");
    let dynamic_svc = SettingsService::new(
        SettingsConfig {
            enabled: true,
            store,
            script: Some(script),
            script_dirs: vec![dir.path().to_path_buf()],
            debug: false,
            extra_env: BTreeMap::new(),
        },
        FakeSettingsRunner {
            output: "org.freedesktop.appearance\tcolor-scheme\tu32\t2\n".into(),
        },
    );
    assert_eq!(
        dynamic_svc
            .read_one(APPEARANCE_NAMESPACE, "color-scheme")
            .unwrap(),
        Some(SettingValue::U32(2))
    );
}
