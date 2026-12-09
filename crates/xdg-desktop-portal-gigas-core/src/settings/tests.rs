use super::*;

#[test]
fn appearance_store_reads_and_matches_namespace_globs() {
    let mut extra = BTreeMap::new();
    let mut gnome = BTreeMap::new();
    gnome.insert("gtk-theme".into(), SettingValue::Str("Sweet-Dark".into()));
    extra.insert("org.gnome.desktop.interface".into(), gnome);

    let store = SettingsStore::from_appearance(
        ColorScheme::Dark,
        Some(parse_accent_color("#ff00ff").unwrap()),
        Contrast::Normal,
        extra,
    );

    assert_eq!(
        store.read_one(APPEARANCE_NAMESPACE, "color-scheme"),
        Some(&SettingValue::U32(1))
    );
    assert_eq!(
        store.read_one(APPEARANCE_NAMESPACE, "contrast"),
        Some(&SettingValue::U32(0))
    );
    assert_eq!(
        store.read_one("org.gnome.desktop.interface", "gtk-theme"),
        Some(&SettingValue::Str("Sweet-Dark".into()))
    );

    assert_eq!(store.read_all(&[]).len(), 2);
    assert_eq!(store.read_all(&[""]).len(), 2);
    assert_eq!(store.read_all(&["org.freedesktop.*"]).len(), 1);
    assert_eq!(store.read_all(&["org.gnome.desktop.interface"]).len(), 1);
    assert!(store.read_all(&["org.kde.*"]).is_empty());
}

#[test]
fn parses_settings_script_output() {
    let raw = "# comment\n\
org.freedesktop.appearance\tcolor-scheme\tu32\t1\n\
org.freedesktop.appearance\taccent-color\trgb\t#336699\n\
org.gnome.desktop.interface\tgtk-theme\tstr\tSweet\n\
org.gnome.desktop.interface\ttext-scaling-factor\tf64\t1.25\n\
org.example\tenabled\tbool\ttrue\n";

    let parsed = parse_settings_script_output(raw).unwrap();
    assert_eq!(
        parsed[APPEARANCE_NAMESPACE]["color-scheme"],
        SettingValue::U32(1)
    );
    assert_eq!(
        parsed["org.gnome.desktop.interface"]["gtk-theme"],
        SettingValue::Str("Sweet".into())
    );
    assert_eq!(
        parsed["org.gnome.desktop.interface"]["text-scaling-factor"],
        SettingValue::F64(1.25)
    );
    assert_eq!(parsed["org.example"]["enabled"], SettingValue::Bool(true));

    assert!(parse_settings_script_output("bad line").is_err());
    assert!(parse_settings_script_output("ns\tk\tbadtype\t1").is_err());
    assert!(parse_settings_script_output("ns\tk\tf64\tNaN").is_err());
}
