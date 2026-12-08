use super::*;

#[test]
fn portal_bus_constants_match_xdg_specification() {
    assert_eq!(PORTAL_BUS_NAME, "org.freedesktop.impl.portal.desktop.gigas");
    assert_eq!(PORTAL_OBJECT_PATH, "/org/freedesktop/portal/desktop");
}
