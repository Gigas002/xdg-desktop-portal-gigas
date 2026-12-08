use std::path::Path;

use crate::config;

use super::*;

fn test_paths() -> SystemPaths {
    SystemPaths {
        config_dir: PathBuf::from("/sandbox/.config"),
        state_dir: PathBuf::from("/sandbox/.local/state"),
        home_dir: PathBuf::from("/sandbox"),
    }
}

#[test]
fn example_config_matches_built_in_defaults() {
    let paths = test_paths();
    let example_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/config.toml");
    let raw = std::fs::read_to_string(&example_path).expect("read examples/config.toml");
    let parsed = config::parse_str(&raw, &example_path).expect("parse examples/config.toml");

    let resolved = resolve(&Cli::default(), Some(parsed), &paths).expect("resolve example");
    assert_eq!(resolved, Settings::default_with_paths(&paths));
}

#[test]
fn cli_overrides_config_which_overrides_defaults() {
    let paths = test_paths();
    let file = config::parse_str(
        r#"
log_level = "info"

[filechooser]
script = "~/bin/my-chooser.sh"
default_dir = "~/Downloads"
open_mode = "last"
save_mode = "default"
create_help_file = false
"#,
        Path::new("test.toml"),
    )
    .expect("parse");

    let cli = Cli {
        log_level: Some(LogLevelArg::Debug),
        replace: true,
        print_config: true,
        ..Cli::default()
    };

    let resolved = resolve(&cli, Some(file), &paths).expect("resolve");
    assert_eq!(resolved.log_level, LogLevel::Debug);
    assert!(resolved.replace);
    assert_eq!(resolved.action, Action::PrintConfig);

    #[cfg(feature = "filechooser")]
    {
        assert_eq!(
            resolved.filechooser.script,
            PathBuf::from("/sandbox/bin/my-chooser.sh")
        );
        assert_eq!(
            resolved.filechooser.default_dir,
            PathBuf::from("/sandbox/Downloads")
        );
        assert_eq!(resolved.filechooser.open_mode, StartDirMode::Last);
        assert_eq!(resolved.filechooser.save_mode, StartDirMode::Default);
        assert!(!resolved.filechooser.create_help_file);
        assert!(resolved.filechooser.debug);
    }
}

#[test]
fn rejects_invalid_log_level_and_modes() {
    let paths = test_paths();
    let bad_level = config::parse_str("log_level = \"verbose\"\n", Path::new("t.toml")).unwrap();
    assert!(matches!(
        resolve(&Cli::default(), Some(bad_level), &paths),
        Err(CliError::InvalidSetting { key, .. }) if key == "log_level"
    ));

    #[cfg(feature = "filechooser")]
    {
        let bad_mode = config::parse_str(
            "[filechooser]\nopen_mode = \"random\"\n",
            Path::new("t.toml"),
        )
        .unwrap();
        assert!(matches!(
            resolve(&Cli::default(), Some(bad_mode), &paths),
            Err(CliError::InvalidSetting { key, .. }) if key == "filechooser.open_mode"
        ));
    }
}
