//! Top-level application dispatch; consumes resolved [`Settings`] only.

use std::io::{self, Write};

use xdg_desktop_portal_gigas_core::PortalCapability;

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
    let caps = format_capabilities();
    writeln!(out, "log_level = \"{}\"", settings.log_level)?;
    writeln!(out, "replace = {}", settings.replace)?;
    writeln!(out, "portals = [{caps}]")?;

    #[cfg(feature = "filechooser")]
    {
        let fc = &settings.filechooser;
        writeln!(out)?;
        writeln!(out, "[filechooser]")?;
        writeln!(out, "script = \"{}\"", fc.script.display())?;
        writeln!(
            out,
            "script_dirs = [{}]",
            fc.script_dirs
                .iter()
                .map(|p| format!("\"{}\"", p.display()))
                .collect::<Vec<_>>()
                .join(", ")
        )?;
        writeln!(out, "default_dir = \"{}\"", fc.default_dir.display())?;
        writeln!(out, "state_dir = \"{}\"", fc.state_dir.display())?;
        writeln!(out, "open_mode = \"{}\"", fc.open_mode)?;
        writeln!(out, "save_mode = \"{}\"", fc.save_mode)?;
        writeln!(out, "create_help_file = {}", fc.create_help_file)?;
        if !fc.extra_env.is_empty() {
            writeln!(out)?;
            writeln!(out, "[filechooser.env]")?;
            for (k, v) in &fc.extra_env {
                writeln!(out, "{k} = \"{v}\"")?;
            }
        }
    }

    Ok(())
}

fn check_config(settings: &Settings, out: &mut impl Write) -> Result<(), CliError> {
    let caps = format_capabilities();
    writeln!(out, "config: ok")?;
    writeln!(
        out,
        "portals: {}",
        if caps.is_empty() { "none" } else { &caps }
    )?;

    #[cfg(feature = "filechooser")]
    {
        use xdg_desktop_portal_gigas_app::{FileChooserService, StdScriptRunner};
        let service = FileChooserService::new(settings.filechooser.clone(), StdScriptRunner);
        let resolved = service.validate_script()?;
        writeln!(out, "filechooser.script: {}", resolved.display())?;
    }

    #[cfg(not(feature = "filechooser"))]
    let _ = settings;

    Ok(())
}

fn run_daemon(settings: &Settings) -> Result<(), CliError> {
    tracing::info!(
        log_level = %settings.log_level,
        replace = settings.replace,
        "portal daemon startup requested"
    );
    Err(CliError::Dbus(
        "D-Bus daemon backend is not wired yet".into(),
    ))
}

fn format_capabilities() -> String {
    PortalCapability::enabled()
        .into_iter()
        .map(|cap| format!("\"{}\"", cap.interface_name()))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests;
