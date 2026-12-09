//! Shared XDG Desktop Portal domain primitives.

use crate::error::CoreError;

/// Maximum byte length retained when sanitizing untrusted D-Bus text fields.
pub const MAX_SANITIZED_TEXT_LEN: usize = 4096;

/// Standard XDG Desktop Portal numeric response code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum PortalResponse {
    /// The user completed the interaction successfully (`0`).
    Success = 0,
    /// The user cancelled the interaction (`1`).
    Cancelled = 1,
    /// The interaction ended in another way (e.g. backend error) (`2`).
    Other = 2,
}

impl PortalResponse {
    /// Returns the numeric code defined by the XDG Desktop Portal specification.
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

impl From<PortalResponse> for u32 {
    fn from(value: PortalResponse) -> Self {
        value.as_u32()
    }
}

/// Portal backend interfaces that can be compiled into this workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PortalCapability {
    /// `org.freedesktop.impl.portal.FileChooser`.
    #[cfg(feature = "filechooser")]
    FileChooser,
    /// `org.freedesktop.impl.portal.Screenshot`.
    #[cfg(feature = "screenshot")]
    Screenshot,
    /// `org.freedesktop.impl.portal.AppChooser`.
    #[cfg(feature = "appchooser")]
    AppChooser,
    /// `org.freedesktop.impl.portal.Wallpaper`.
    #[cfg(feature = "wallpaper")]
    Wallpaper,
    /// `org.freedesktop.impl.portal.Notification`.
    #[cfg(feature = "notification")]
    Notification,
    /// `org.freedesktop.impl.portal.Access`.
    #[cfg(feature = "access")]
    Access,
    /// `org.freedesktop.impl.portal.Settings`.
    #[cfg(feature = "settings")]
    Settings,
    /// `org.freedesktop.impl.portal.Inhibit`.
    #[cfg(feature = "inhibit")]
    Inhibit,
}

impl PortalCapability {
    /// Returns the D-Bus interface name for this capability.
    #[must_use]
    pub const fn interface_name(self) -> &'static str {
        match self {
            #[cfg(feature = "filechooser")]
            Self::FileChooser => "org.freedesktop.impl.portal.FileChooser",
            #[cfg(feature = "screenshot")]
            Self::Screenshot => "org.freedesktop.impl.portal.Screenshot",
            #[cfg(feature = "appchooser")]
            Self::AppChooser => "org.freedesktop.impl.portal.AppChooser",
            #[cfg(feature = "wallpaper")]
            Self::Wallpaper => "org.freedesktop.impl.portal.Wallpaper",
            #[cfg(feature = "notification")]
            Self::Notification => "org.freedesktop.impl.portal.Notification",
            #[cfg(feature = "access")]
            Self::Access => "org.freedesktop.impl.portal.Access",
            #[cfg(feature = "settings")]
            Self::Settings => "org.freedesktop.impl.portal.Settings",
            #[cfg(feature = "inhibit")]
            Self::Inhibit => "org.freedesktop.impl.portal.Inhibit",
        }
    }

    /// Returns all portal capabilities compiled into the current build.
    #[must_use]
    pub fn enabled() -> Vec<Self> {
        vec![
            #[cfg(feature = "filechooser")]
            Self::FileChooser,
            #[cfg(feature = "screenshot")]
            Self::Screenshot,
            #[cfg(feature = "appchooser")]
            Self::AppChooser,
            #[cfg(feature = "wallpaper")]
            Self::Wallpaper,
            #[cfg(feature = "notification")]
            Self::Notification,
            #[cfg(feature = "access")]
            Self::Access,
            #[cfg(feature = "settings")]
            Self::Settings,
            #[cfg(feature = "inhibit")]
            Self::Inhibit,
        ]
    }
}

/// Validated D-Bus object path for an `org.freedesktop.impl.portal.Request`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RequestHandle(String);

impl RequestHandle {
    /// Validates and wraps a D-Bus object path string.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidRequestHandle`] if `path` is not a valid D-Bus object path.
    pub fn new(path: impl Into<String>) -> Result<Self, CoreError> {
        let path = path.into();
        if !path.starts_with('/') {
            return Err(CoreError::InvalidRequestHandle {
                handle: sanitize_text(&path),
                reason: "object path must start with '/'".into(),
            });
        }
        if path.len() > 1 {
            if path.ends_with('/') {
                return Err(CoreError::InvalidRequestHandle {
                    handle: sanitize_text(&path),
                    reason: "object path must not end with '/'".into(),
                });
            }
            for segment in path[1..].split('/') {
                if segment.is_empty() {
                    return Err(CoreError::InvalidRequestHandle {
                        handle: sanitize_text(&path),
                        reason: "object path must not contain empty segments".into(),
                    });
                }
                if !segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err(CoreError::InvalidRequestHandle {
                        handle: sanitize_text(&path),
                        reason: "object path segments may only contain ASCII [A-Za-z0-9_]".into(),
                    });
                }
            }
        }
        Ok(Self(path))
    }

    /// Returns the validated object path string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Sanitizes untrusted text received from D-Bus callers before passing it to scripts or logs.
///
/// Replaces tabs and newlines with spaces, strips all other ASCII control characters
/// (including ESC `0x1b` and NUL `0x00`), and bounds the output length.
#[must_use]
pub fn sanitize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len().min(MAX_SANITIZED_TEXT_LEN));
    for ch in input.chars() {
        let mapped = match ch {
            '\t' | '\n' | '\r' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        };
        if let Some(c) = mapped {
            if out.len() + c.len_utf8() > MAX_SANITIZED_TEXT_LEN {
                break;
            }
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests;
