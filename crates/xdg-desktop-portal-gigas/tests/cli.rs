//! CLI integration tests running the real `xdg-desktop-portal-gigas` binary in an isolated HOME.

use std::fs;
use std::process::Command;

#[test]
fn print_config_works_in_isolated_home_and_exits_0() {
    let home = tempfile::tempdir().expect("tempdir");
    let out = Command::new(env!("CARGO_BIN_EXE_xdg-desktop-portal-gigas"))
        .arg("--print-config")
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join(".config"))
        .env("XDG_STATE_HOME", home.path().join(".local/state"))
        .output()
        .expect("run binary");

    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).expect("utf8 stdout");
    assert!(stdout.contains("log_level = \"warn\""));
    if cfg!(feature = "filechooser") {
        assert!(stdout.contains("script = \"chooser.sh\""));
    }
}

#[test]
fn missing_explicit_config_and_invalid_toml_exit_2() {
    let home = tempfile::tempdir().expect("tempdir");

    let missing = Command::new(env!("CARGO_BIN_EXE_xdg-desktop-portal-gigas"))
        .args([
            "--config",
            &home.path().join("nope.toml").to_string_lossy(),
            "--print-config",
        ])
        .env_clear()
        .env("HOME", home.path())
        .output()
        .expect("run missing config");
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("nope.toml"));

    let bad_cfg = home.path().join("bad.toml");
    fs::write(&bad_cfg, "unknown_key = true\n").expect("write bad toml");
    let bad = Command::new(env!("CARGO_BIN_EXE_xdg-desktop-portal-gigas"))
        .args(["--config", &bad_cfg.to_string_lossy(), "--print-config"])
        .env_clear()
        .env("HOME", home.path())
        .output()
        .expect("run bad config");
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("unknown_key"));
}
