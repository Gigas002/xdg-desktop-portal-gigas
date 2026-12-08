use std::path::PathBuf;

use super::*;

#[test]
fn missing_default_config_returns_none_but_missing_explicit_errors() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = dir.path().join("config.toml");

    assert_eq!(load(None, false, &missing).expect("optional default"), None);
    assert!(matches!(
        load(Some(&missing), false, &missing),
        Err(CliError::ConfigNotFound { .. })
    ));
    assert_eq!(load(None, true, &missing).expect("no-config"), None);
}

#[test]
fn parses_valid_toml_and_rejects_unknown_keys() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg_path = dir.path().join("config.toml");
    fs::write(
        &cfg_path,
        r#"
log_level = "debug"

[filechooser]
script = "my-picker.sh"
default_dir = "~/Downloads"
open_mode = "last"
save_mode = "default"
create_help_file = false

[filechooser.env]
MY_TERM = "foot"
"#,
    )
    .expect("write");

    let cfg = load(Some(&cfg_path), false, &cfg_path)
        .expect("parse ok")
        .expect("present");
    assert_eq!(cfg.log_level.as_deref(), Some("debug"));
    let fc = cfg.filechooser.expect("filechooser section");
    assert_eq!(fc.script.as_deref(), Some("my-picker.sh"));
    assert_eq!(fc.create_help_file, Some(false));
    assert_eq!(
        fc.env.expect("env").get("MY_TERM").map(String::as_str),
        Some("foot")
    );

    let bad_path = PathBuf::from("bad.toml");
    let err = parse_str("unknown_key = 1\n", &bad_path).expect_err("must reject typo");
    let msg = err.to_string();
    assert!(msg.contains("bad.toml"));
    assert!(msg.contains("unknown_key"));
}
