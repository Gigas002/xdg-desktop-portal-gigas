use std::collections::HashMap;

use zbus::{OwnedVariant, Variant};

use super::{settings_of, vardict_of};

fn ov<'a>(value: impl Into<Variant<'a>>) -> OwnedVariant {
    value.into().try_into_owned().expect("owned")
}

#[test]
fn only_string_settings_are_kept_and_they_round_trip() {
    let mut vardict = HashMap::new();
    vardict.insert("printer".to_owned(), ov("Laser"));
    vardict.insert("n-copies".to_owned(), ov("2"));
    vardict.insert("scale".to_owned(), ov(1.5f64));
    let settings = settings_of(&vardict);
    assert_eq!(settings.len(), 2);
    let back = vardict_of(settings.clone()).unwrap();
    assert_eq!(settings_of(&back), settings);
}
