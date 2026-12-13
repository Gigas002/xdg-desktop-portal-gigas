use std::path::Path;

use crate::config;

use super::*;

fn test_paths() -> SystemPaths {
    SystemPaths {
        config_dir: PathBuf::from("/sandbox/.config"),
        state_dir: PathBuf::from("/sandbox/.local/state"),
        cache_dir: PathBuf::from("/sandbox/.cache"),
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

#[test]
fn resolves_all_portal_sections_and_enabled_toggles() {
    let paths = test_paths();
    let file = config::parse_str(
        r##"
[filechooser]
enabled = false

[screenshot]
script = "~/scripts/shot.sh"
colorpicker_script = "~/scripts/pick.sh"
save_dir = "~/Pictures/Shots"

[appchooser]
script = "my-app.sh"

[wallpaper]
enabled = false

[notification]
script = "my-notif.sh"

[access]
script = "my-access.sh"

[settings]
color_scheme = "dark"
accent_color = "#89b4fa"
contrast = "high"
script = "my-settings.sh"

[settings.namespaces."org.gnome.desktop.interface"]
gtk-theme = "Adwaita-dark"
enable-animations = false
text-scaling-factor = 1

[inhibit]
script = "my-inhibit.sh"

[background]
script = "my-background.sh"

[print]
script = "my-print.sh"

[account]
script = "my-account.sh"

[email]
script = "my-email.sh"

[screencast]
script = "my-screencast.sh"
"##,
        Path::new("all.toml"),
    )
    .expect("parse all sections");

    let resolved = resolve(&Cli::default(), Some(file), &paths).expect("resolve all");

    let ifaces = resolved.enabled_interfaces();
    assert!(!ifaces.contains(&"org.freedesktop.impl.portal.FileChooser"));
    assert!(!ifaces.contains(&"org.freedesktop.impl.portal.Wallpaper"));

    #[cfg(feature = "screenshot")]
    {
        assert!(ifaces.contains(&"org.freedesktop.impl.portal.Screenshot"));
        assert_eq!(
            resolved.screenshot.script,
            PathBuf::from("/sandbox/scripts/shot.sh")
        );
        assert_eq!(
            resolved.screenshot.colorpicker_script,
            PathBuf::from("/sandbox/scripts/pick.sh")
        );
        assert_eq!(
            resolved.screenshot.save_dir,
            PathBuf::from("/sandbox/Pictures/Shots")
        );
    }

    #[cfg(feature = "settings")]
    {
        assert!(ifaces.contains(&"org.freedesktop.impl.portal.Settings"));
        assert_eq!(
            resolved
                .settings_portal
                .store
                .read_one("org.freedesktop.appearance", "color-scheme"),
            Some(&SettingValue::U32(1))
        );
        assert_eq!(
            resolved
                .settings_portal
                .store
                .read_one("org.freedesktop.appearance", "contrast"),
            Some(&SettingValue::U32(1))
        );
        assert!(matches!(
            resolved
                .settings_portal
                .store
                .read_one("org.freedesktop.appearance", "accent-color"),
            Some(SettingValue::Rgb(..))
        ));
        assert_eq!(
            resolved
                .settings_portal
                .store
                .read_one("org.gnome.desktop.interface", "gtk-theme"),
            Some(&SettingValue::Str("Adwaita-dark".into()))
        );
        assert_eq!(
            resolved
                .settings_portal
                .store
                .read_one("org.gnome.desktop.interface", "enable-animations"),
            Some(&SettingValue::Bool(false))
        );
        assert_eq!(
            resolved.settings_portal.script,
            Some(PathBuf::from("my-settings.sh"))
        );
    }
}

#[cfg(feature = "lockdown")]
#[test]
fn lockdown_switches_come_from_the_config() {
    let paths = test_paths();
    let defaults = resolve(&Cli::default(), None, &paths).expect("defaults");
    assert!(defaults.lockdown.enabled);
    assert!(defaults.lockdown.switches.named().iter().all(|(_, on)| !on));

    let file = config::parse_str(
        "[lockdown]\ndisable_camera = true\ndisable_printing = true\n",
        Path::new("c.toml"),
    )
    .expect("parse");
    let settings = resolve(&Cli::default(), Some(file), &paths).expect("resolve");
    let locked: Vec<_> = settings
        .lockdown
        .switches
        .named()
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(name, _)| name)
        .collect();
    assert_eq!(locked, ["disable-printing", "disable-camera"]);
    assert!(
        settings
            .enabled_interfaces()
            .contains(&"org.freedesktop.impl.portal.Lockdown")
    );

    let file =
        config::parse_str("[lockdown]\nenabled = false\n", Path::new("c.toml")).expect("parse");
    let settings = resolve(&Cli::default(), Some(file), &paths).expect("resolve");
    assert!(
        !settings
            .enabled_interfaces()
            .contains(&"org.freedesktop.impl.portal.Lockdown")
    );
    assert!(config::parse_str("[lockdown]\ndisable_cmaera = true\n", Path::new("c.toml")).is_err());
}
