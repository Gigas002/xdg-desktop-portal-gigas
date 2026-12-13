use zbus::{OwnedVariant, Variant};

use crate::dbus::extract::{extract_restore_text, extract_u32};

fn variant(value: Variant<'_>) -> OwnedVariant {
    value.try_into_owned().expect("owned")
}

fn restore_data(vendor: &str, version: u32, text: &str) -> OwnedVariant {
    variant(Variant::from((
        vendor.to_owned(),
        version,
        Variant::from(text.to_owned()),
    )))
}

#[test]
fn this_backend_s_restore_data_gives_its_text_back() {
    let data = restore_data("xdg-desktop-portal-gigas", 1, "output DP-1");
    assert_eq!(extract_restore_text(&data).as_deref(), Some("output DP-1"));
}

#[test]
fn another_vendor_s_or_version_s_restore_data_is_ignored() {
    assert_eq!(
        extract_restore_text(&restore_data("xdg-desktop-portal-hyprland", 1, "x")),
        None
    );
    assert_eq!(
        extract_restore_text(&restore_data("xdg-desktop-portal-gigas", 2, "x")),
        None
    );
    assert_eq!(extract_restore_text(&variant(Variant::from(7u32))), None);
}

#[test]
fn a_u32_option_rejects_another_type() {
    assert_eq!(extract_u32("types", &variant(Variant::from(3u32))), Ok(3));
    let err = extract_u32("types", &variant(Variant::from("3"))).unwrap_err();
    assert!(err.contains("types"), "{err}");
}
