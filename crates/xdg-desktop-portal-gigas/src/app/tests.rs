use std::io;

use crate::settings::{Action, Settings, SystemPaths};

use super::*;

struct FailingWriter(io::ErrorKind);

impl io::Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(self.0))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn sample_settings(root: &std::path::Path, action: Action) -> Settings {
    let paths = SystemPaths {
        config_dir: root.join("config"),
        state_dir: root.join("state"),
        cache_dir: root.join("cache"),
        home_dir: root.join("home"),
    };
    let mut settings = Settings::default_with_paths(&paths);
    settings.action = action;
    settings
}

#[test]
fn print_config_writes_resolved_settings() {
    let dir = tempfile::tempdir().expect("tempdir");
    let settings = sample_settings(dir.path(), Action::PrintConfig);
    let mut buf = Vec::new();
    run(&settings, &mut buf).expect("print_config ok");
    let out = String::from_utf8(buf).expect("utf8");
    assert!(out.contains("log_level = \"warn\""));
    if cfg!(feature = "filechooser") {
        assert!(out.contains("[filechooser]"));
        assert!(out.contains("script = \"chooser.sh\""));
    }
}

#[test]
fn closed_output_pipe_is_not_an_error_but_other_io_errors_surface() {
    let dir = tempfile::tempdir().expect("tempdir");
    let settings = sample_settings(dir.path(), Action::PrintConfig);

    let mut broken = FailingWriter(io::ErrorKind::BrokenPipe);
    assert!(run(&settings, &mut broken).is_ok());

    let mut denied = FailingWriter(io::ErrorKind::PermissionDenied);
    assert!(matches!(run(&settings, &mut denied), Err(CliError::Io(_))));
}

#[cfg(feature = "filechooser")]
#[test]
fn check_config_validates_configured_script() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let mut settings = sample_settings(dir.path(), Action::CheckConfig);
    // Isolate filechooser check from other enabled portals.
    #[cfg(feature = "screenshot")]
    {
        settings.screenshot.enabled = false;
    }
    #[cfg(feature = "appchooser")]
    {
        settings.appchooser.enabled = false;
    }
    #[cfg(feature = "wallpaper")]
    {
        settings.wallpaper.enabled = false;
    }
    #[cfg(feature = "notification")]
    {
        settings.notification.enabled = false;
    }
    #[cfg(feature = "access")]
    {
        settings.access.enabled = false;
    }
    #[cfg(feature = "settings")]
    {
        settings.settings_portal.enabled = false;
    }
    #[cfg(feature = "inhibit")]
    {
        settings.inhibit.enabled = false;
    }
    #[cfg(feature = "background")]
    {
        settings.background.enabled = false;
    }
    #[cfg(feature = "print")]
    {
        settings.print.enabled = false;
    }
    #[cfg(feature = "account")]
    {
        settings.account.enabled = false;
    }
    #[cfg(feature = "email")]
    {
        settings.email.enabled = false;
    }
    #[cfg(feature = "screencast")]
    {
        settings.screencast.enabled = false;
    }
    #[cfg(feature = "dynamiclauncher")]
    {
        settings.dynamiclauncher.enabled = false;
    }
    let mut buf = Vec::new();
    // Missing script fails.
    assert!(matches!(run(&settings, &mut buf), Err(CliError::App(_))));

    // Create executable chooser script in app config dir.
    let app_cfg = dir.path().join("config").join("xdg-desktop-portal-gigas");
    fs::create_dir_all(&app_cfg).expect("mkdir");
    let script = app_cfg.join("chooser.sh");
    fs::write(&script, "#!/bin/sh\n").expect("write");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");

    let mut ok_buf = Vec::new();
    run(&settings, &mut ok_buf).expect("check_config ok");
    let out = String::from_utf8(ok_buf).expect("utf8");
    assert!(out.contains("config: ok"));
    assert!(out.contains(&script.display().to_string()));
}

#[cfg(feature = "filechooser")]
#[test]
fn print_config_escapes_quotes_and_terminal_control_characters() {
    // Regression: print_config previously interpolated env values directly into `"..."`, emitting
    // raw ANSI escape sequences and unescaped quotes to stdout.
    let dir = tempfile::tempdir().expect("tempdir");
    let mut settings = sample_settings(dir.path(), Action::PrintConfig);
    settings
        .filechooser
        .extra_env
        .insert("TERM_TEST".into(), "foot -T \"hi\"\x1b]0;pwn\x07".into());

    let mut buf = Vec::new();
    run(&settings, &mut buf).expect("print_config ok");
    let out = String::from_utf8(buf).expect("utf8");
    assert!(
        !out.contains('\x1b') && !out.contains('\x07'),
        "raw terminal control characters leaked into stdout: {out:?}"
    );
    assert!(out.contains(r#"TERM_TEST = "foot -T \"hi\"\u{1b}]0;pwn\u{7}""#));
}
