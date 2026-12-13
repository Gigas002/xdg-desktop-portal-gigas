//! Top-level application dispatch; consumes resolved [`Settings`] only.

use std::io::{self, Write};

use crate::error::CliError;
use crate::settings::{Action, Settings};

/// Runs the selected CLI action (`--print-config`, `--check-config`, or the portal daemon),
/// writing user-facing output to `out`.
///
/// A closed output pipe (`BrokenPipe`, e.g. `| head`) is treated as success.
///
/// # Errors
///
/// Returns [`CliError`] if config validation, D-Bus serving, or non-pipe output fails.
pub fn run(settings: &Settings, out: &mut impl Write) -> Result<(), CliError> {
    let res = match settings.action {
        Action::PrintConfig => print_config(settings, out),
        Action::CheckConfig => check_config(settings, out),
        Action::RunDaemon => run_daemon(settings),
    };

    match res {
        Err(CliError::Io(err)) if err.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

fn print_config(settings: &Settings, out: &mut impl Write) -> Result<(), CliError> {
    let caps = format_capabilities(settings);
    writeln!(out, "log_level = \"{}\"", settings.log_level)?;
    writeln!(out, "replace = {}", settings.replace)?;
    writeln!(out, "portals = [{caps}]")?;

    #[cfg(feature = "filechooser")]
    {
        let fc = &settings.filechooser;
        writeln!(out)?;
        writeln!(out, "[filechooser]")?;
        writeln!(out, "enabled = {}", fc.enabled)?;
        writeln!(out, "script = {:?}", fc.script.display().to_string())?;
        writeln!(out, "script_dirs = [{}]", format_paths(&fc.script_dirs))?;
        writeln!(
            out,
            "default_dir = {:?}",
            fc.default_dir.display().to_string()
        )?;
        writeln!(out, "state_dir = {:?}", fc.state_dir.display().to_string())?;
        writeln!(out, "open_mode = {:?}", fc.open_mode.as_str())?;
        writeln!(out, "save_mode = {:?}", fc.save_mode.as_str())?;
        writeln!(out, "create_help_file = {}", fc.create_help_file)?;
        print_extra_env(out, "filechooser", &fc.extra_env)?;
    }

    #[cfg(feature = "screenshot")]
    {
        let sc = &settings.screenshot;
        writeln!(out)?;
        writeln!(out, "[screenshot]")?;
        writeln!(out, "enabled = {}", sc.enabled)?;
        writeln!(out, "script = {:?}", sc.script.display().to_string())?;
        writeln!(
            out,
            "colorpicker_script = {:?}",
            sc.colorpicker_script.display().to_string()
        )?;
        writeln!(out, "save_dir = {:?}", sc.save_dir.display().to_string())?;
        print_extra_env(out, "screenshot", &sc.extra_env)?;
    }

    #[cfg(feature = "appchooser")]
    {
        let ac = &settings.appchooser;
        writeln!(out)?;
        writeln!(out, "[appchooser]")?;
        writeln!(out, "enabled = {}", ac.enabled)?;
        writeln!(out, "script = {:?}", ac.script.display().to_string())?;
        print_extra_env(out, "appchooser", &ac.extra_env)?;
    }

    #[cfg(feature = "wallpaper")]
    {
        let wp = &settings.wallpaper;
        writeln!(out)?;
        writeln!(out, "[wallpaper]")?;
        writeln!(out, "enabled = {}", wp.enabled)?;
        writeln!(out, "script = {:?}", wp.script.display().to_string())?;
        print_extra_env(out, "wallpaper", &wp.extra_env)?;
    }

    #[cfg(feature = "notification")]
    {
        let nt = &settings.notification;
        writeln!(out)?;
        writeln!(out, "[notification]")?;
        writeln!(out, "enabled = {}", nt.enabled)?;
        writeln!(out, "script = {:?}", nt.script.display().to_string())?;
        print_extra_env(out, "notification", &nt.extra_env)?;
    }

    #[cfg(feature = "access")]
    {
        let ax = &settings.access;
        writeln!(out)?;
        writeln!(out, "[access]")?;
        writeln!(out, "enabled = {}", ax.enabled)?;
        writeln!(out, "script = {:?}", ax.script.display().to_string())?;
        print_extra_env(out, "access", &ax.extra_env)?;
    }

    #[cfg(feature = "settings")]
    {
        let st = &settings.settings_portal;
        writeln!(out)?;
        writeln!(out, "[settings]")?;
        writeln!(out, "enabled = {}", st.enabled)?;
        writeln!(
            out,
            "namespaces = [{}]",
            st.store
                .namespaces
                .keys()
                .map(|ns| format!("{ns:?}"))
                .collect::<Vec<_>>()
                .join(", ")
        )?;
        if let Some(script) = &st.script {
            writeln!(out, "script = {:?}", script.display().to_string())?;
        }
        print_extra_env(out, "settings", &st.extra_env)?;
    }

    #[cfg(feature = "inhibit")]
    {
        let inhibit_cfg = &settings.inhibit;
        writeln!(out)?;
        writeln!(out, "[inhibit]")?;
        writeln!(out, "enabled = {}", inhibit_cfg.enabled)?;
        writeln!(
            out,
            "script = {:?}",
            inhibit_cfg.script.display().to_string()
        )?;
        print_extra_env(out, "inhibit", &inhibit_cfg.extra_env)?;
    }

    #[cfg(feature = "lockdown")]
    {
        let section = &settings.lockdown;
        writeln!(out)?;
        writeln!(out, "[lockdown]")?;
        writeln!(out, "enabled = {}", section.enabled)?;
        for (name, locked) in section.switches.named() {
            writeln!(out, "{} = {locked}", name.replace('-', "_"))?;
        }
    }

    #[cfg(feature = "background")]
    {
        let section = &settings.background;
        writeln!(out)?;
        writeln!(out, "[background]")?;
        writeln!(out, "enabled = {}", section.enabled)?;
        writeln!(out, "script = {:?}", section.script.display().to_string())?;
        print_extra_env(out, "background", &section.extra_env)?;
    }

    #[cfg(feature = "dynamiclauncher")]
    {
        let section = &settings.dynamiclauncher;
        writeln!(out)?;
        writeln!(out, "[dynamiclauncher]")?;
        writeln!(out, "enabled = {}", section.enabled)?;
        writeln!(out, "script = {:?}", section.script.display().to_string())?;
        print_extra_env(out, "dynamiclauncher", &section.extra_env)?;
    }

    #[cfg(feature = "print")]
    {
        let section = &settings.print;
        writeln!(out)?;
        writeln!(out, "[print]")?;
        writeln!(out, "enabled = {}", section.enabled)?;
        writeln!(out, "script = {:?}", section.script.display().to_string())?;
        print_extra_env(out, "print", &section.extra_env)?;
    }

    #[cfg(feature = "account")]
    {
        let section = &settings.account;
        writeln!(out)?;
        writeln!(out, "[account]")?;
        writeln!(out, "enabled = {}", section.enabled)?;
        writeln!(out, "script = {:?}", section.script.display().to_string())?;
        print_extra_env(out, "account", &section.extra_env)?;
    }

    #[cfg(feature = "email")]
    {
        let section = &settings.email;
        writeln!(out)?;
        writeln!(out, "[email]")?;
        writeln!(out, "enabled = {}", section.enabled)?;
        writeln!(out, "script = {:?}", section.script.display().to_string())?;
        print_extra_env(out, "email", &section.extra_env)?;
    }

    #[cfg(feature = "screencast")]
    {
        let section = &settings.screencast;
        writeln!(out)?;
        writeln!(out, "[screencast]")?;
        writeln!(out, "enabled = {}", section.enabled)?;
        writeln!(out, "script = {:?}", section.script.display().to_string())?;
        print_extra_env(out, "screencast", &section.extra_env)?;
    }

    Ok(())
}

fn check_config(settings: &Settings, out: &mut impl Write) -> Result<(), CliError> {
    let caps = format_capabilities(settings);
    writeln!(out, "config: ok")?;
    writeln!(
        out,
        "portals: {}",
        if caps.is_empty() { "none" } else { &caps }
    )?;

    #[cfg(feature = "filechooser")]
    if settings.filechooser.enabled {
        use xdg_desktop_portal_gigas_app::{FileChooserService, StdScriptRunner};
        let service = FileChooserService::new(settings.filechooser.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "filechooser.script: {}", resolved.display())?;
    } else {
        writeln!(out, "filechooser: disabled")?;
    }

    #[cfg(feature = "screenshot")]
    if settings.screenshot.enabled {
        use xdg_desktop_portal_gigas_app::{ScreenshotService, StdScriptRunner};
        let service = ScreenshotService::new(settings.screenshot.clone(), StdScriptRunner);
        let (shot, picker) = service.validate_scripts()?;
        writeln!(out, "screenshot.script: {}", shot.display())?;
        writeln!(out, "screenshot.colorpicker_script: {}", picker.display())?;
    } else {
        writeln!(out, "screenshot: disabled")?;
    }

    #[cfg(feature = "appchooser")]
    if settings.appchooser.enabled {
        use xdg_desktop_portal_gigas_app::{AppChooserService, StdScriptRunner};
        let service = AppChooserService::new(settings.appchooser.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "appchooser.script: {}", resolved.display())?;
    } else {
        writeln!(out, "appchooser: disabled")?;
    }

    #[cfg(feature = "wallpaper")]
    if settings.wallpaper.enabled {
        use xdg_desktop_portal_gigas_app::{StdScriptRunner, WallpaperService};
        let service = WallpaperService::new(settings.wallpaper.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "wallpaper.script: {}", resolved.display())?;
    } else {
        writeln!(out, "wallpaper: disabled")?;
    }

    #[cfg(feature = "notification")]
    if settings.notification.enabled {
        use xdg_desktop_portal_gigas_app::{NotificationService, StdScriptRunner};
        let service = NotificationService::new(settings.notification.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "notification.script: {}", resolved.display())?;
    } else {
        writeln!(out, "notification: disabled")?;
    }

    #[cfg(feature = "access")]
    if settings.access.enabled {
        use xdg_desktop_portal_gigas_app::{AccessService, StdScriptRunner};
        let service = AccessService::new(settings.access.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "access.script: {}", resolved.display())?;
    } else {
        writeln!(out, "access: disabled")?;
    }

    #[cfg(feature = "settings")]
    if settings.settings_portal.enabled {
        use xdg_desktop_portal_gigas_app::{SettingsService, StdScriptRunner};
        let service = SettingsService::new(settings.settings_portal.clone(), StdScriptRunner);
        if let Some(resolved) = service.validate_script()? {
            writeln!(out, "settings.script: {}", resolved.display())?;
        } else {
            writeln!(out, "settings: static")?;
        }
    } else {
        writeln!(out, "settings: disabled")?;
    }

    #[cfg(feature = "inhibit")]
    if settings.inhibit.enabled {
        use xdg_desktop_portal_gigas_app::{InhibitService, StdScriptRunner};
        let service = InhibitService::new(settings.inhibit.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "inhibit.script: {}", resolved.display())?;
    } else {
        writeln!(out, "inhibit: disabled")?;
    }

    #[cfg(feature = "lockdown")]
    if settings.lockdown.enabled {
        writeln!(out, "lockdown: static")?;
    } else {
        writeln!(out, "lockdown: disabled")?;
    }

    #[cfg(feature = "background")]
    if settings.background.enabled {
        use xdg_desktop_portal_gigas_app::{BackgroundService, StdScriptRunner};
        let service = BackgroundService::new(settings.background.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "background.script: {}", resolved.display())?;
    } else {
        writeln!(out, "background: disabled")?;
    }

    #[cfg(feature = "dynamiclauncher")]
    if settings.dynamiclauncher.enabled {
        use xdg_desktop_portal_gigas_app::{DynamicLauncherService, StdScriptRunner};
        let service =
            DynamicLauncherService::new(settings.dynamiclauncher.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "dynamiclauncher.script: {}", resolved.display())?;
    } else {
        writeln!(out, "dynamiclauncher: disabled")?;
    }

    #[cfg(feature = "print")]
    if settings.print.enabled {
        use xdg_desktop_portal_gigas_app::{PrintService, StdScriptRunner};
        let service = PrintService::new(settings.print.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "print.script: {}", resolved.display())?;
    } else {
        writeln!(out, "print: disabled")?;
    }

    #[cfg(feature = "account")]
    if settings.account.enabled {
        use xdg_desktop_portal_gigas_app::{AccountService, StdScriptRunner};
        let service = AccountService::new(settings.account.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "account.script: {}", resolved.display())?;
    } else {
        writeln!(out, "account: disabled")?;
    }

    #[cfg(feature = "email")]
    if settings.email.enabled {
        use xdg_desktop_portal_gigas_app::{EmailService, StdScriptRunner};
        let service = EmailService::new(settings.email.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "email.script: {}", resolved.display())?;
    } else {
        writeln!(out, "email: disabled")?;
    }

    #[cfg(feature = "screencast")]
    if settings.screencast.enabled {
        use xdg_desktop_portal_gigas_app::ScreenCastService;
        let service = ScreenCastService::new(settings.screencast.clone(), ());
        let resolved = service.validate_script()?;
        writeln!(out, "screencast.script: {}", resolved.display())?;
    } else {
        writeln!(out, "screencast: disabled")?;
    }

    Ok(())
}

fn run_daemon(settings: &Settings) -> Result<(), CliError> {
    crate::dbus::serve(settings)
}

fn format_capabilities(settings: &Settings) -> String {
    settings
        .enabled_interfaces()
        .into_iter()
        .map(|name| format!("\"{name}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(feature = "filechooser")]
fn format_paths(paths: &[std::path::PathBuf]) -> String {
    paths
        .iter()
        .map(|p| format!("{:?}", p.display().to_string()))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(any(
    feature = "filechooser",
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "settings",
    feature = "inhibit",
    feature = "screencast",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "background",
    feature = "dynamiclauncher",
))]
fn print_extra_env(
    out: &mut impl Write,
    section: &str,
    env: &std::collections::BTreeMap<String, String>,
) -> io::Result<()> {
    if !env.is_empty() {
        writeln!(out)?;
        writeln!(out, "[{section}.env]")?;
        for (k, v) in env {
            writeln!(out, "{k} = {v:?}")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
