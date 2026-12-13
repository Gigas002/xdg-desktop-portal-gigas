//! Shared D-Bus `a{sv}` option extraction helpers for portal interfaces.

#[cfg(any(
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "inhibit",
    feature = "screencast",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "dynamiclauncher",
))]
use zbus::OwnedVariant;

/// Extracts a `bool` option from an `a{sv}` dictionary.
#[cfg(any(
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "access",
    feature = "dynamiclauncher",
))]
pub fn extract_bool(key: &str, val: &OwnedVariant) -> Result<bool, String> {
    let cloned = val
        .try_clone()
        .map_err(|err| format!("option '{key}': {err}"))?;
    bool::try_from(cloned).map_err(|err| format!("option '{key}' expected bool: {err}"))
}

/// Extracts a `String` option from an `a{sv}` dictionary.
#[cfg(any(
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "inhibit",
    feature = "email",
    feature = "account",
    feature = "dynamiclauncher",
))]
pub fn extract_string(key: &str, val: &OwnedVariant) -> Result<String, String> {
    let cloned = val
        .try_clone()
        .map_err(|err| format!("option '{key}': {err}"))?;
    String::try_from(cloned).map_err(|err| format!("option '{key}' expected string: {err}"))
}

/// Extracts a string-list (`as`) option from an `a{sv}` dictionary.
#[cfg(feature = "email")]
pub fn extract_strings(key: &str, val: &OwnedVariant) -> Result<Vec<String>, String> {
    let cloned = val
        .try_clone()
        .map_err(|err| format!("option '{key}': {err}"))?;
    <Vec<String>>::try_from(cloned)
        .map_err(|err| format!("option '{key}' expected string list: {err}"))
}

/// Extracts a `u32` option from an `a{sv}` dictionary.
#[cfg(any(feature = "screencast", feature = "print", feature = "dynamiclauncher",))]
pub fn extract_u32(key: &str, val: &OwnedVariant) -> Result<u32, String> {
    let cloned = val
        .try_clone()
        .map_err(|err| format!("option '{key}': {err}"))?;
    u32::try_from(cloned).map_err(|err| format!("option '{key}' expected uint32: {err}"))
}

/// Extracts this backend's text from a ScreenCast `restore_data` (`(suv)`): `None` for
/// another vendor's or version's data, or another shape, which the spec says to ignore.
#[cfg(feature = "screencast")]
pub fn extract_restore_text(val: &OwnedVariant) -> Option<String> {
    use xdg_desktop_portal_gigas_core::screencast::{RESTORE_VENDOR, RESTORE_VERSION};

    use zbus::Variant;

    let Variant::Structure(data) = &**val else {
        return None;
    };
    match data.fields() {
        [
            Variant::Str(vendor),
            Variant::U32(version),
            Variant::Variant(text),
        ] if vendor.as_str() == RESTORE_VENDOR && *version == RESTORE_VERSION => match &**text {
            Variant::Str(text) => Some(text.as_str().to_owned()),
            _ => None,
        },
        _ => None,
    }
}
