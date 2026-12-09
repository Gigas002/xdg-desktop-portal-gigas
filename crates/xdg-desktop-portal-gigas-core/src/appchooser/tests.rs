use super::*;

#[test]
fn formats_choices_and_parses_selection() {
    let formatted = format_choices_input(&["firefox".into(), "imgvwr\x1b[31m".into()]);
    assert_eq!(formatted, "firefox\nimgvwr[31m\n");

    assert_eq!(parse_appchooser_output("").unwrap(), None);
    assert_eq!(
        parse_appchooser_output("firefox\n").unwrap(),
        Some("firefox".into())
    );
    assert_eq!(
        parse_appchooser_output("imgvwr.desktop\r\n").unwrap(),
        Some("imgvwr".into())
    );
    assert!(parse_appchooser_output("a\nb\n").is_err());
}

#[test]
fn builds_appchooser_invocation() {
    let inv = build_appchooser_invocation(
        PathBuf::from("/bin/appchooser.sh"),
        &AppChooserRequest {
            app_id: "org.example.App".into(),
            choices: vec!["firefox".into(), "zed".into()],
            last_choice: Some("firefox".into()),
            title: Some("Open With".into()),
            content_type: Some("image/png".into()),
            filename: Some("photo.png".into()),
            modal: true,
        },
        Path::new("/tmp/choices"),
        Path::new("/tmp/out"),
        false,
        &BTreeMap::new(),
    )
    .unwrap();

    assert_eq!(inv.env.get("XDP_GIGAS_MODE").unwrap(), "appchooser");
    assert_eq!(inv.env.get("XDP_GIGAS_CONTENT_TYPE").unwrap(), "image/png");
    assert_eq!(inv.env.get("XDP_GIGAS_LAST_CHOICE").unwrap(), "firefox");
    assert!(inv.args.contains(&OsString::from("--choices-file")));
}
