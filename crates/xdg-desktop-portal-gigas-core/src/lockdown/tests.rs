use super::LockdownSwitches;

#[test]
fn nothing_is_locked_by_default() {
    let named = LockdownSwitches::default().named();
    assert_eq!(named.len(), 7);
    assert!(named.iter().all(|(_, locked)| !locked));
}

#[test]
fn each_switch_has_its_property_name() {
    let switches = LockdownSwitches {
        camera: true,
        sound_output: true,
        ..LockdownSwitches::default()
    };
    let locked: Vec<_> = switches
        .named()
        .into_iter()
        .filter(|(_, locked)| *locked)
        .map(|(name, _)| name)
        .collect();
    assert_eq!(locked, ["disable-camera", "disable-sound-output"]);
}
