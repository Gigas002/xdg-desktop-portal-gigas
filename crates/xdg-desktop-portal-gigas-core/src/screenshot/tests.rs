use super::*;

#[test]
fn parses_hex_rgb_rgba_and_normalized_float_colors() {
    let hex = parse_color_output("#ff8000\n").unwrap().unwrap();
    assert!((hex.r - 1.0).abs() < 1e-6);
    assert!((hex.g - 128.0 / 255.0).abs() < 1e-6);
    assert!(hex.b.abs() < 1e-6);

    let hex_alpha = parse_color_output("#00ff80ff").unwrap().unwrap();
    assert!(hex_alpha.r.abs() < 1e-6);
    assert!((hex_alpha.g - 1.0).abs() < 1e-6);

    let rgb = parse_color_output("rgb(255, 0, 128)").unwrap().unwrap();
    assert!((rgb.r - 1.0).abs() < 1e-6);
    assert!(rgb.g.abs() < 1e-6);
    assert!((rgb.b - 128.0 / 255.0).abs() < 1e-6);

    let floats = parse_color_output("0.25 0.5 0.75").unwrap().unwrap();
    assert_eq!(floats.as_tuple(), (0.25, 0.5, 0.75));

    assert_eq!(parse_color_output("   \n\t").unwrap(), None);
}

#[test]
fn rejects_invalid_or_out_of_range_colors() {
    for bad in [
        "not-a-color",
        "#zzzzzz",
        "rgb(300, 0, 0)",
        "1.5 0.0 0.0",
        "-0.1 0.5 0.5",
    ] {
        assert!(
            matches!(parse_color_str(bad), Err(CoreError::InvalidColor { .. })),
            "expected error for {bad}"
        );
    }
}

#[test]
fn parses_screenshot_output_and_rejects_relative_or_multiple() {
    assert_eq!(parse_screenshot_output("").unwrap(), None);
    assert_eq!(
        parse_screenshot_output("/tmp/shot.png\n").unwrap(),
        Some(PathBuf::from("/tmp/shot.png"))
    );
    assert!(parse_screenshot_output("relative.png").is_err());
    assert!(parse_screenshot_output("/tmp/a.png\n/tmp/b.png\n").is_err());
    assert!(parse_screenshot_output("/tmp/a\0.png").is_err());
}

#[test]
fn builds_screenshot_and_colorpicker_invocations() {
    let mut extra = BTreeMap::new();
    extra.insert("CUSTOM".into(), "yes".into());
    extra.insert("XDP_GIGAS_MODE".into(), "spoofed".into());

    let shot = build_screenshot_invocation(
        PathBuf::from("/bin/screenshot.sh"),
        &ScreenshotRequest {
            app_id: "org.example.App".into(),
            interactive: true,
            modal: false,
        },
        Path::new("/cache/shot.png"),
        Path::new("/tmp/out"),
        true,
        &extra,
    )
    .unwrap();
    assert_eq!(shot.env.get("XDP_GIGAS_MODE").unwrap(), "screenshot");
    assert_eq!(shot.env.get("XDP_GIGAS_INTERACTIVE").unwrap(), "1");
    assert_eq!(
        shot.env.get("XDP_GIGAS_IMAGE_OUT").unwrap(),
        "/cache/shot.png"
    );
    assert_eq!(shot.env.get("CUSTOM").unwrap(), "yes");
    assert!(shot.args.contains(&OsString::from("--interactive")));
    assert!(shot.args.contains(&OsString::from("--debug")));

    let picker = build_colorpicker_invocation(
        PathBuf::from("/bin/colorpicker.sh"),
        &PickColorRequest {
            app_id: "org.example.App".into(),
        },
        Path::new("/tmp/out"),
        false,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(picker.env.get("XDP_GIGAS_MODE").unwrap(), "pick-color");
    assert_eq!(picker.env.get("XDP_GIGAS_DEBUG").unwrap(), "0");
}
