//! `org.freedesktop.impl.portal.Lockdown` D-Bus interface adapter: seven properties.
//!
//! The values come from `[lockdown]`. The spec declares them writable; a write changes only
//! the running daemon's value (and emits `PropertiesChanged`), never `config.toml`.

use xdg_desktop_portal_gigas_app::LockdownSwitches;

/// D-Bus adapter exposing `org.freedesktop.impl.portal.Lockdown` at
/// `/org/freedesktop/portal/desktop`.
pub struct LockdownInterface {
    switches: LockdownSwitches,
}

impl LockdownInterface {
    /// Creates a new Lockdown interface reporting `switches`.
    #[must_use]
    pub const fn new(switches: LockdownSwitches) -> Self {
        Self { switches }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Lockdown")]
impl LockdownInterface {
    #[zbus(property, name = "disable-printing")]
    const fn disable_printing(&self) -> bool {
        self.switches.printing
    }

    #[zbus(property, name = "disable-printing")]
    const fn set_disable_printing(&mut self, value: bool) {
        self.switches.printing = value;
    }

    #[zbus(property, name = "disable-save-to-disk")]
    const fn disable_save_to_disk(&self) -> bool {
        self.switches.save_to_disk
    }

    #[zbus(property, name = "disable-save-to-disk")]
    const fn set_disable_save_to_disk(&mut self, value: bool) {
        self.switches.save_to_disk = value;
    }

    #[zbus(property, name = "disable-application-handlers")]
    const fn disable_application_handlers(&self) -> bool {
        self.switches.application_handlers
    }

    #[zbus(property, name = "disable-application-handlers")]
    const fn set_disable_application_handlers(&mut self, value: bool) {
        self.switches.application_handlers = value;
    }

    #[zbus(property, name = "disable-location")]
    const fn disable_location(&self) -> bool {
        self.switches.location
    }

    #[zbus(property, name = "disable-location")]
    const fn set_disable_location(&mut self, value: bool) {
        self.switches.location = value;
    }

    #[zbus(property, name = "disable-camera")]
    const fn disable_camera(&self) -> bool {
        self.switches.camera
    }

    #[zbus(property, name = "disable-camera")]
    const fn set_disable_camera(&mut self, value: bool) {
        self.switches.camera = value;
    }

    #[zbus(property, name = "disable-microphone")]
    const fn disable_microphone(&self) -> bool {
        self.switches.microphone
    }

    #[zbus(property, name = "disable-microphone")]
    const fn set_disable_microphone(&mut self, value: bool) {
        self.switches.microphone = value;
    }

    #[zbus(property, name = "disable-sound-output")]
    const fn disable_sound_output(&self) -> bool {
        self.switches.sound_output
    }

    #[zbus(property, name = "disable-sound-output")]
    const fn set_disable_sound_output(&mut self, value: bool) {
        self.switches.sound_output = value;
    }
}
