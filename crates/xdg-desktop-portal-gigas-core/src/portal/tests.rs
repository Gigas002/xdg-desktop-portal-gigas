use super::*;

#[test]
fn portal_response_codes_match_xdg_spec() {
    assert_eq!(PortalResponse::Success.as_u32(), 0);
    assert_eq!(PortalResponse::Cancelled.as_u32(), 1);
    assert_eq!(PortalResponse::Other.as_u32(), 2);
    assert_eq!(u32::from(PortalResponse::Cancelled), 1);
}

#[test]
fn enabled_capabilities_reflect_cargo_features() {
    let caps = PortalCapability::enabled();
    if cfg!(feature = "filechooser") {
        assert_eq!(caps.len(), 1);
        assert_eq!(
            caps[0].interface_name(),
            "org.freedesktop.impl.portal.FileChooser"
        );
    } else {
        assert!(caps.is_empty());
    }
}

#[test]
fn request_handle_accepts_valid_dbus_paths() {
    let h = RequestHandle::new("/org/freedesktop/portal/desktop/request/1_42/t1")
        .expect("valid D-Bus handle");
    assert_eq!(
        h.as_str(),
        "/org/freedesktop/portal/desktop/request/1_42/t1"
    );

    let root = RequestHandle::new("/").expect("root path is valid in D-Bus");
    assert_eq!(root.as_str(), "/");
}

#[test]
fn request_handle_rejects_malformed_paths() {
    for bad in [
        "",
        "org/freedesktop/portal",
        "/org/freedesktop/",
        "/org//freedesktop",
        "/org/bad-dash/req",
        "/org/bad space/req",
    ] {
        let err = RequestHandle::new(bad).expect_err("must reject invalid handle");
        assert!(matches!(err, CoreError::InvalidRequestHandle { .. }));
    }
}

#[test]
fn sanitize_text_strips_control_chars_and_bounds_length() {
    assert_eq!(
        sanitize_text("Open\x1b]0;pwned\x07\tFile\nName\0!"),
        "Open]0;pwned File Name!"
    );

    let huge = "a".repeat(MAX_SANITIZED_TEXT_LEN + 500);
    let sanitized = sanitize_text(&huge);
    assert_eq!(sanitized.len(), MAX_SANITIZED_TEXT_LEN);
}
