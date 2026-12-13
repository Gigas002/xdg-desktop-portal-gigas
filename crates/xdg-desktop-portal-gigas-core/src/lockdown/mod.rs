//! Domain values for `org.freedesktop.impl.portal.Lockdown`: which features are locked down.

/// The seven switches of the `Lockdown` interface; `false` (the default) means allowed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LockdownSwitches {
    /// `disable-printing`: no printing.
    pub printing: bool,
    /// `disable-save-to-disk`: no saving files.
    pub save_to_disk: bool,
    /// `disable-application-handlers`: no opening files or URIs in other apps.
    pub application_handlers: bool,
    /// `disable-location`: no location.
    pub location: bool,
    /// `disable-camera`: no camera.
    pub camera: bool,
    /// `disable-microphone`: no microphone.
    pub microphone: bool,
    /// `disable-sound-output`: no sound output.
    pub sound_output: bool,
}

impl LockdownSwitches {
    /// Every switch with its D-Bus property name, in the spec's order.
    #[must_use]
    pub const fn named(&self) -> [(&'static str, bool); 7] {
        [
            ("disable-printing", self.printing),
            ("disable-save-to-disk", self.save_to_disk),
            ("disable-application-handlers", self.application_handlers),
            ("disable-location", self.location),
            ("disable-camera", self.camera),
            ("disable-microphone", self.microphone),
            ("disable-sound-output", self.sound_output),
        ]
    }
}

#[cfg(test)]
mod tests;
