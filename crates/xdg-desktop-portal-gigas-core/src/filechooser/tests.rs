use super::*;

#[test]
fn start_dir_mode_roundtrips_case_insensitively() {
    for (raw, expected) in [
        ("suggested", StartDirMode::Suggested),
        ("SUGGESTED", StartDirMode::Suggested),
        ("default", StartDirMode::Default),
        ("last", StartDirMode::Last),
        (" Last ", StartDirMode::Last),
    ] {
        let parsed: StartDirMode = raw.parse().expect("valid mode");
        assert_eq!(parsed, expected);
        assert_eq!(parsed.to_string(), expected.as_str());
    }
    assert!(matches!(
        "bogus".parse::<StartDirMode>(),
        Err(CoreError::InvalidSelection { .. })
    ));
}

#[test]
fn chooser_mode_display_matches_contract() {
    assert_eq!(ChooserMode::Open.to_string(), "open");
    assert_eq!(ChooserMode::Save.to_string(), "save");
    assert_eq!(ChooserMode::SaveFiles.to_string(), "save-files");
}
