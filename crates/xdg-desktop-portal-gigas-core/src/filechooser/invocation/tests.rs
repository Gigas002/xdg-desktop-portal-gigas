use super::*;

#[test]
fn builds_flags_and_env_for_open_multiple() {
    let extra = BTreeMap::from([("CUSTOM_TERM".into(), "foot".into())]);
    let ctx = ScriptContext {
        mode: ChooserMode::Open,
        multiple: true,
        directory: false,
        path: Path::new("/home/gigas"),
        out_file: Path::new("/tmp/out.txt"),
        title: "Open\x1b[31m Files",
        app_id: "org.mozilla.firefox",
        current_name: None,
        accept_label: Some("Upload"),
        debug: true,
    };

    let inv = ScriptInvocation::build(PathBuf::from("/cfg/chooser.sh"), &ctx, &extra)
        .expect("valid invocation");

    assert_eq!(
        inv.args,
        vec![
            OsString::from("--mode"),
            OsString::from("open"),
            OsString::from("--path"),
            OsString::from("/home/gigas"),
            OsString::from("--out"),
            OsString::from("/tmp/out.txt"),
            OsString::from("--multiple"),
            OsString::from("--title"),
            OsString::from("Open[31m Files"),
            OsString::from("--app-id"),
            OsString::from("org.mozilla.firefox"),
            OsString::from("--debug"),
        ]
    );
    assert_eq!(inv.env.get("CUSTOM_TERM"), Some(&OsString::from("foot")));
    assert_eq!(inv.env.get("XDP_GIGAS_MODE"), Some(&OsString::from("open")));
    assert_eq!(
        inv.env.get("XDP_GIGAS_MULTIPLE"),
        Some(&OsString::from("1"))
    );
    assert_eq!(
        inv.env.get("XDP_GIGAS_DIRECTORY"),
        Some(&OsString::from("0"))
    );
    assert_eq!(inv.env.get("XDP_GIGAS_SAVE"), Some(&OsString::from("0")));
    assert_eq!(inv.env.get("XDP_GIGAS_DEBUG"), Some(&OsString::from("1")));
    assert_eq!(
        inv.env.get("XDP_GIGAS_ACCEPT_LABEL"),
        Some(&OsString::from("Upload"))
    );
}

#[test]
fn save_files_forces_directory_flag_and_contract_env_wins_over_extra_env() {
    let extra = BTreeMap::from([("XDP_GIGAS_MODE".into(), "hijack".into())]);
    let ctx = ScriptContext {
        mode: ChooserMode::SaveFiles,
        multiple: false,
        directory: false,
        path: Path::new("/home/gigas/Downloads"),
        out_file: Path::new("/tmp/out2"),
        title: "",
        app_id: "",
        current_name: None,
        accept_label: None,
        debug: false,
    };

    let inv = ScriptInvocation::build(PathBuf::from("/cfg/chooser.sh"), &ctx, &extra)
        .expect("valid invocation");

    assert!(inv.args.contains(&OsString::from("--directory")));
    assert!(!inv.args.contains(&OsString::from("--save")));
    assert!(!inv.args.contains(&OsString::from("--title")));
    assert_eq!(
        inv.env.get("XDP_GIGAS_MODE"),
        Some(&OsString::from("save-files"))
    );
    assert_eq!(
        inv.env.get("XDP_GIGAS_DIRECTORY"),
        Some(&OsString::from("1"))
    );
}

#[test]
fn rejects_empty_script_path() {
    let ctx = ScriptContext {
        mode: ChooserMode::Save,
        multiple: false,
        directory: false,
        path: Path::new("/tmp/a.txt"),
        out_file: Path::new("/tmp/out"),
        title: "Save",
        app_id: "",
        current_name: Some("a.txt"),
        accept_label: None,
        debug: false,
    };
    assert_eq!(
        ScriptInvocation::build(PathBuf::new(), &ctx, &BTreeMap::new()),
        Err(CoreError::EmptyScriptCommand)
    );
}
