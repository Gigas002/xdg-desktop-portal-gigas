use super::*;

#[test]
fn config_errors_return_exit_code_2_and_runtime_errors_return_1() {
    let cfg_err = CliError::ConfigNotFound {
        path: PathBuf::from("/missing/config.toml"),
    };
    assert_eq!(cfg_err.exit_code(), EXIT_USAGE_OR_CONFIG);
    assert!(cfg_err.to_string().contains("/missing/config.toml"));

    let setting_err = CliError::InvalidSetting {
        key: "log_level".into(),
        reason: "unknown level".into(),
    };
    assert_eq!(setting_err.exit_code(), EXIT_USAGE_OR_CONFIG);

    let dbus_err = CliError::Dbus("cannot connect".into());
    assert_eq!(dbus_err.exit_code(), EXIT_FAILURE);
}
