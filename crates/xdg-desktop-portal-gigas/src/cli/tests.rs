use clap::Parser;

use super::*;

#[test]
fn parses_defaults_and_flags() {
    let default = Cli::try_parse_from(["xdg-desktop-portal-gigas"]).expect("default args");
    assert_eq!(default, Cli::default());

    let parsed = Cli::try_parse_from([
        "xdg-desktop-portal-gigas",
        "-c",
        "/tmp/my.toml",
        "-l",
        "debug",
        "-r",
        "--bus-address",
        "unix:path=/tmp/bus",
        "--check-config",
    ])
    .expect("valid flags");

    assert_eq!(parsed.config, Some(PathBuf::from("/tmp/my.toml")));
    assert_eq!(parsed.log_level, Some(LogLevelArg::Debug));
    assert!(parsed.replace);
    assert_eq!(parsed.bus_address.as_deref(), Some("unix:path=/tmp/bus"));
    assert!(parsed.check_config);
}

#[test]
fn rejects_conflicting_config_and_action_flags() {
    assert!(
        Cli::try_parse_from([
            "xdg-desktop-portal-gigas",
            "--config",
            "a.toml",
            "--no-config",
        ])
        .is_err()
    );
    assert!(
        Cli::try_parse_from([
            "xdg-desktop-portal-gigas",
            "--print-config",
            "--check-config",
        ])
        .is_err()
    );
}
