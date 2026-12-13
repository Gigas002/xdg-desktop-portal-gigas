//! CLI integration tests running the real `xdg-desktop-portal-gigas` binary in an isolated HOME.

use std::fs;
use std::path::Path;
use std::process::Command;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_xdg-desktop-portal-gigas")
}

#[test]
fn print_config_works_in_isolated_home_and_exits_0() {
    let home = tempfile::tempdir().expect("tempdir");
    let out = Command::new(bin())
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
fn cli_flag_overrides_config_file_and_no_config_skips_default() {
    let home = tempfile::tempdir().expect("tempdir");
    let app_cfg = home.path().join(".config/xdg-desktop-portal-gigas");
    fs::create_dir_all(&app_cfg).expect("mkdir");
    fs::write(app_cfg.join("config.toml"), "log_level = \"info\"\n").expect("write cfg");

    let from_file = Command::new(bin())
        .arg("--print-config")
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join(".config"))
        .output()
        .expect("run with default cfg");
    assert!(from_file.status.success());
    assert!(String::from_utf8_lossy(&from_file.stdout).contains("log_level = \"info\""));

    let overridden = Command::new(bin())
        .args(["--log-level", "debug", "--print-config"])
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join(".config"))
        .output()
        .expect("run with override");
    assert!(overridden.status.success());
    assert!(String::from_utf8_lossy(&overridden.stdout).contains("log_level = \"debug\""));

    let skipped = Command::new(bin())
        .args(["--no-config", "--print-config"])
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join(".config"))
        .output()
        .expect("run with no-config");
    assert!(skipped.status.success());
    assert!(String::from_utf8_lossy(&skipped.stdout).contains("log_level = \"warn\""));
}

#[test]
fn missing_explicit_config_and_invalid_toml_exit_2() {
    let home = tempfile::tempdir().expect("tempdir");

    let missing = Command::new(bin())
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
    let bad = Command::new(bin())
        .args(["--config", &bad_cfg.to_string_lossy(), "--print-config"])
        .env_clear()
        .env("HOME", home.path())
        .output()
        .expect("run bad config");
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("unknown_key"));
}

#[test]
fn example_config_and_example_scripts_are_valid() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example_cfg = repo_root.join("examples/config.toml");

    let templates = [
        "chooser.sh",
        "screenshot.sh",
        "colorpicker.sh",
        "appchooser.sh",
        "wallpaper.sh",
        "notification.sh",
        "access.sh",
        "inhibit.sh",
        "background.sh",
        "print.sh",
        "account.sh",
        "email.sh",
        "screencast.sh",
        "settings.sh",
        "dynamiclauncher.sh",
    ];
    let presets = [
        "filechooser-yazi-alacritty.sh",
        "screenshot-wayshot-waysip.sh",
        "colorpicker-waypicker.sh",
        "appchooser-tofi.sh",
        "wallpaper-awww-imgvwr.sh",
        "wallpaper-hyprpaper-imgvwr.sh",
        "notification-notred.sh",
        "access-tofi.sh",
        "inhibit-systemd.sh",
        "screencast-waycast-tofi.sh",
        "background-hyprland.sh",
        "print-lp.sh",
        "account-tofi.sh",
        "email-xdg-email.sh",
        "dynamiclauncher-tofi.sh",
    ];

    // Verify POSIX shell syntax of all shipped templates and presets.
    for name in templates {
        let script = repo_root.join("examples").join(name);
        let syntax = Command::new("sh")
            .arg("-n")
            .arg(&script)
            .output()
            .expect("run sh -n");
        assert!(
            syntax.status.success(),
            "examples/{name} syntax error: {}",
            String::from_utf8_lossy(&syntax.stderr)
        );
    }
    for name in presets {
        let script = repo_root.join("examples/presets").join(name);
        let syntax = Command::new("sh")
            .arg("-n")
            .arg(&script)
            .output()
            .expect("run sh -n");
        assert!(
            syntax.status.success(),
            "examples/presets/{name} syntax error: {}",
            String::from_utf8_lossy(&syntax.stderr)
        );
    }

    // Copy examples into an isolated HOME and run --check-config.
    let home = tempfile::tempdir().expect("tempdir");
    let app_cfg = home.path().join(".config/xdg-desktop-portal-gigas");
    fs::create_dir_all(&app_cfg).expect("mkdir");
    fs::copy(&example_cfg, app_cfg.join("config.toml")).expect("copy config");
    for name in templates {
        let dst = app_cfg.join(name);
        fs::copy(repo_root.join("examples").join(name), &dst).expect("copy script");
        #[cfg(unix)]
        fs::set_permissions(&dst, fs::Permissions::from_mode(0o755)).expect("chmod");
    }

    let check = Command::new(bin())
        .arg("--check-config")
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join(".config"))
        .env("XDG_STATE_HOME", home.path().join(".local/state"))
        .env("XDG_CACHE_HOME", home.path().join(".cache"))
        .output()
        .expect("run --check-config");
    assert!(
        check.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&check.stderr)
    );
    let stdout = String::from_utf8(check.stdout).expect("utf8");
    assert!(stdout.contains("config: ok"));
}

#[test]
fn check_config_skips_scripts_for_disabled_portals() {
    let home = tempfile::tempdir().expect("tempdir");
    let app_cfg = home.path().join(".config/xdg-desktop-portal-gigas");
    fs::create_dir_all(&app_cfg).expect("mkdir");
    fs::write(
        app_cfg.join("config.toml"),
        r#"
[filechooser]
enabled = false
[screenshot]
enabled = false
[appchooser]
enabled = false
[wallpaper]
enabled = false
[notification]
enabled = false
[access]
enabled = false
[settings]
enabled = true
color_scheme = "dark"
[inhibit]
enabled = false
[background]
enabled = false
[print]
enabled = false
[account]
enabled = false
[email]
enabled = false
[screencast]
enabled = false
[lockdown]
enabled = false
[dynamiclauncher]
enabled = false
"#,
    )
    .expect("write config");

    let check = Command::new(bin())
        .arg("--check-config")
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join(".config"))
        .env("XDG_STATE_HOME", home.path().join(".local/state"))
        .env("XDG_CACHE_HOME", home.path().join(".cache"))
        .output()
        .expect("run --check-config");
    assert!(
        check.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&check.stderr)
    );
}

/// Regression: the presets used flags the tools no longer take, so their menus and
/// pickers failed before showing: `--prompt-text` (tofi-rs, the `tofi` they target, takes
/// prompts from its own config and theme only), `waysip --freeze` (moved to `wayfreeze`)
/// and `wayshot --color` (moved to `waypicker`). And `wayshot` without `--no-config` read the
/// user's own wayshot config, so an old or personal one broke the portal's screenshots.
#[test]
fn shipped_scripts_pass_only_flags_their_tools_accept() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut scripts: Vec<_> = fs::read_dir(&examples)
        .expect("examples")
        .chain(fs::read_dir(examples.join("presets")).expect("presets"))
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "sh"))
        .collect();
    scripts.sort();
    assert!(scripts.len() > 20, "found {} scripts", scripts.len());
    let rejected = [
        ("tofi", "--prompt-text"),
        ("tofi", "--require-match"),
        ("tofi", "--placeholder-text"),
        ("waysip", "--freeze"),
        ("wayshot", "--color"),
    ];
    for script in scripts {
        let text = fs::read_to_string(&script).expect("read script");
        for line in text
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
        {
            for (tool, flag) in rejected {
                let calls_tool = line
                    .split(|c: char| c.is_whitespace() || "|(\"$".contains(c))
                    .any(|word| word == tool);
                assert!(
                    !(calls_tool && line.contains(flag)),
                    "{} passes {flag} to {tool}, which no longer accepts it: {line}",
                    script.display()
                );
            }
            let calls_wayshot = line
                .split(|c: char| c.is_whitespace() || "|(\\\"$".contains(c))
                .any(|word| word == "wayshot");
            assert!(
                !calls_wayshot || line.contains("--no-config"),
                "{} runs wayshot without --no-config: {line}",
                script.display()
            );
        }
    }
}

/// Regression: hyprpaper 0.8 rejects `preload` ("invalid hyprpaper request"), and the
/// hyprpaper preset failed on it before setting the wallpaper.
#[cfg(unix)]
#[test]
fn hyprpaper_preset_sets_the_wallpaper_when_preload_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let bin_dir = dir.path().join("bin");
    fs::create_dir(&bin_dir).expect("bin dir");
    let calls = dir.path().join("calls");
    let hyprctl = bin_dir.join("hyprctl");
    fs::write(
        &hyprctl,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n\
             [ \"$2\" = preload ] && {{ echo 'error: invalid hyprpaper request'; exit 1; }}\nexit 0\n",
            calls.display()
        ),
    )
    .expect("write hyprctl");
    fs::set_permissions(&hyprctl, fs::Permissions::from_mode(0o755)).expect("chmod");
    let out_file = dir.path().join("out");
    let preset = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/presets/wallpaper-hyprpaper-imgvwr.sh");

    let status = Command::new("sh")
        .arg(&preset)
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin_dir.display()))
        .env("XDP_GIGAS_PATH", "/walls/sea.png")
        .env("XDP_GIGAS_OUT", &out_file)
        .env("XDP_GIGAS_SHOW_PREVIEW", "0")
        .status()
        .expect("run preset");

    assert!(status.success(), "preset failed: {status}");
    let calls = fs::read_to_string(&calls).expect("calls");
    assert!(
        calls
            .lines()
            .any(|l| l == "hyprpaper wallpaper ,/walls/sea.png"),
        "calls: {calls}"
    );
    assert_eq!(fs::read_to_string(&out_file).expect("out"), "");
}
