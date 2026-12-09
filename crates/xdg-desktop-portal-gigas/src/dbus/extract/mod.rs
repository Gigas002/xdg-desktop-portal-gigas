//! Shared D-Bus `a{sv}` option extraction helpers for portal interfaces.

#[cfg(any(
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "inhibit",
))]
use zbus::OwnedVariant;

/// Extracts a `bool` option from an `a{sv}` dictionary.
#[cfg(any(
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "access",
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
))]
pub fn extract_string(key: &str, val: &OwnedVariant) -> Result<String, String> {
    let cloned = val
        .try_clone()
        .map_err(|err| format!("option '{key}': {err}"))?;
    String::try_from(cloned).map_err(|err| format!("option '{key}' expected string: {err}"))
}
