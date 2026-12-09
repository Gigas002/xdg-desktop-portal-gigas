use super::*;

#[test]
fn decodes_wallpaper_uri_and_parses_targets() {
    assert_eq!(
        resolve_wallpaper_path("file:///home/user/my%20wall.png").unwrap(),
        PathBuf::from("/home/user/my wall.png")
    );
    assert!(resolve_wallpaper_path("https://example.com/a.png").is_err());

    assert_eq!(
        "both".parse::<WallpaperTarget>().unwrap(),
        WallpaperTarget::Both
    );
    assert_eq!(
        "lockscreen".parse::<WallpaperTarget>().unwrap(),
        WallpaperTarget::Lockscreen
    );
    assert!("invalid".parse::<WallpaperTarget>().is_err());

    assert!(is_wallpaper_cancelled("cancel\n"));
    assert!(is_wallpaper_cancelled("CANCEL"));
    assert!(!is_wallpaper_cancelled(""));
    assert!(!is_wallpaper_cancelled("ok"));
}

#[test]
fn builds_wallpaper_invocation() {
    let inv = build_wallpaper_invocation(
        PathBuf::from("/bin/wallpaper.sh"),
        &WallpaperRequest {
            app_id: "firefox".into(),
            uri: "file:///tmp/bg.png".into(),
            show_preview: true,
            set_on: WallpaperTarget::Both,
        },
        Path::new("/tmp/bg.png"),
        Path::new("/tmp/out"),
        true,
        &BTreeMap::new(),
    )
    .unwrap();

    assert_eq!(inv.env.get("XDP_GIGAS_SET_ON").unwrap(), "both");
    assert_eq!(inv.env.get("XDP_GIGAS_SHOW_PREVIEW").unwrap(), "1");
    assert!(inv.args.contains(&OsString::from("--show-preview")));
}
