use std::collections::HashMap;

use xdg_desktop_portal_gigas_core::dynamiclauncher::LauncherType;
use zbus::{OwnedVariant, Variant};

use super::{icon_bytes, launcher_request};

fn ov<T: Into<Variant<'static>>>(v: T) -> OwnedVariant {
    v.into().try_into_owned().unwrap()
}

#[test]
fn a_bytes_icon_gives_its_bytes() {
    let icon = Variant::from(("bytes", Variant::from(vec![1u8, 2, 3])));
    assert_eq!(icon_bytes(&icon), Some(vec![1, 2, 3]));
    let wrapped = Variant::Variant(Box::new(Variant::from(("bytes", Variant::from(vec![4u8])))));
    assert_eq!(icon_bytes(&wrapped), Some(vec![4]));
}

#[test]
fn other_icons_give_nothing() {
    assert_eq!(
        icon_bytes(&Variant::from(("file", Variant::from("/x.png")))),
        None
    );
    assert_eq!(icon_bytes(&Variant::from("bytes")), None);
}

#[test]
fn options_fill_the_request_with_the_spec_defaults() {
    let req = launcher_request("org.a".into(), "A".into(), &HashMap::new()).unwrap();
    assert_eq!(req.launcher_type, LauncherType::Application);
    assert!(req.editable_name);
    assert_eq!(req.target, None);

    let options = HashMap::from([
        ("launcher_type".to_owned(), ov(2u32)),
        ("target".to_owned(), ov("https://x.org")),
        ("editable_name".to_owned(), ov(false)),
    ]);
    let req = launcher_request("org.a".into(), "A".into(), &options).unwrap();
    assert_eq!(req.launcher_type, LauncherType::Webapp);
    assert_eq!(req.target.as_deref(), Some("https://x.org"));
    assert!(!req.editable_name);

    let bad = HashMap::from([("launcher_type".to_owned(), ov(7u32))]);
    assert!(launcher_request("org.a".into(), "A".into(), &bad).is_err());
}
