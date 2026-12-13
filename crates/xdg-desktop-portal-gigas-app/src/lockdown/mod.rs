//! `Lockdown` configuration (`org.freedesktop.impl.portal.Lockdown`): static, no script.

pub use xdg_desktop_portal_gigas_core::lockdown::LockdownSwitches;

/// Runtime configuration for the Lockdown portal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockdownConfig {
    /// Whether this portal interface is enabled at runtime.
    pub enabled: bool,
    /// The switches it reports.
    pub switches: LockdownSwitches,
}

impl Default for LockdownConfig {
    /// Enabled, with nothing locked.
    fn default() -> Self {
        Self {
            enabled: true,
            switches: LockdownSwitches::default(),
        }
    }
}

#[cfg(test)]
mod tests;
