//! RFC 3986 `file://` URI percent-encoding and decoding for Unix filesystem paths.

use crate::error::CoreError;
use crate::portal::sanitize_text;

const FILE_SCHEME: &str = "file://";
const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";

/// Encodes an absolute Unix path byte slice as an RFC 3986 `file://` URI.
///
/// # Errors
///
/// Returns [`CoreError::InvalidPath`] if `path_bytes` is empty, relative, or contains a NUL byte.
pub fn encode_file_uri(path_bytes: &[u8]) -> Result<String, CoreError> {
    if path_bytes.is_empty() {
        return Err(CoreError::InvalidPath {
            path: String::new(),
            reason: "path must not be empty".into(),
        });
    }
    if path_bytes[0] != b'/' {
        return Err(CoreError::InvalidPath {
            path: sanitize_text(&String::from_utf8_lossy(path_bytes)),
            reason: "path must be absolute (start with '/')".into(),
        });
    }
    if path_bytes.contains(&0) {
        return Err(CoreError::InvalidPath {
            path: sanitize_text(&String::from_utf8_lossy(path_bytes)),
            reason: "path must not contain NUL bytes".into(),
        });
    }

    let mut out = String::with_capacity(FILE_SCHEME.len() + path_bytes.len());
    out.push_str(FILE_SCHEME);
    for &b in path_bytes {
        if is_uri_path_unreserved(b) {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(HEX_UPPER[(b >> 4) as usize]));
            out.push(char::from(HEX_UPPER[(b & 0x0F) as usize]));
        }
    }
    Ok(out)
}

/// Decodes a `file://` URI back into raw Unix path bytes.
///
/// Accepts `file:///...` and `file://localhost/...`.
///
/// # Errors
///
/// Returns [`CoreError::InvalidUri`] if the scheme is not `file://`, the percent encoding is
/// malformed, or the resulting path is relative or contains a NUL byte.
pub fn decode_file_uri(uri: &str) -> Result<Vec<u8>, CoreError> {
    let Some(rest) = uri.strip_prefix(FILE_SCHEME) else {
        return Err(CoreError::InvalidUri {
            input: sanitize_text(uri),
            reason: "URI must start with 'file://'".into(),
        });
    };

    let encoded_path = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
        // Re-include the leading slash by slicing from rest.
        let _ = after_localhost;
        &rest["localhost".len()..]
    } else if rest.starts_with('/') {
        rest
    } else {
        return Err(CoreError::InvalidUri {
            input: sanitize_text(uri),
            reason: "URI must reference a local absolute path (file:///...)".into(),
        });
    };

    let bytes = encoded_path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(CoreError::InvalidUri {
                    input: sanitize_text(uri),
                    reason: "truncated percent-encoding sequence".into(),
                });
            }
            let Some(hi) = hex_value(bytes[i + 1]) else {
                return Err(CoreError::InvalidUri {
                    input: sanitize_text(uri),
                    reason: "invalid hex digit in percent-encoding".into(),
                });
            };
            let Some(lo) = hex_value(bytes[i + 2]) else {
                return Err(CoreError::InvalidUri {
                    input: sanitize_text(uri),
                    reason: "invalid hex digit in percent-encoding".into(),
                });
            };
            let decoded = (hi << 4) | lo;
            if decoded == 0 {
                return Err(CoreError::InvalidUri {
                    input: sanitize_text(uri),
                    reason: "decoded path must not contain NUL bytes".into(),
                });
            }
            out.push(decoded);
            i += 3;
        } else {
            if bytes[i] == 0 {
                return Err(CoreError::InvalidUri {
                    input: sanitize_text(uri),
                    reason: "URI must not contain NUL bytes".into(),
                });
            }
            out.push(bytes[i]);
            i += 1;
        }
    }

    if !out.starts_with(b"/") {
        return Err(CoreError::InvalidUri {
            input: sanitize_text(uri),
            reason: "decoded path must be absolute".into(),
        });
    }

    Ok(out)
}

/// Strips trailing NUL terminators from a D-Bus `ay` C-string byte array and rejects interior NULs.
///
/// # Errors
///
/// Returns [`CoreError::InvalidPath`] if the trimmed byte slice is empty or contains an interior
/// NUL byte.
pub fn decode_dbus_c_bytes(raw: &[u8]) -> Result<Vec<u8>, CoreError> {
    let mut end = raw.len();
    while end > 0 && raw[end - 1] == 0 {
        end -= 1;
    }
    let trimmed = &raw[..end];
    if trimmed.is_empty() {
        return Err(CoreError::InvalidPath {
            path: String::new(),
            reason: "D-Bus byte path must not be empty".into(),
        });
    }
    if trimmed.contains(&0) {
        return Err(CoreError::InvalidPath {
            path: sanitize_text(&String::from_utf8_lossy(trimmed)),
            reason: "D-Bus byte path must not contain interior NUL bytes".into(),
        });
    }
    Ok(trimmed.to_vec())
}

const fn is_uri_path_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/')
}

const fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
