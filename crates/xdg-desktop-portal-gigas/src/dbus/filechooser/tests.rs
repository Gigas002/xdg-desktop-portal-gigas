use super::*;

fn ov<T: Into<Variant<'static>>>(v: T) -> OwnedVariant {
    v.into().try_into_owned().expect("valid owned variant")
}

#[test]
fn parses_open_file_options_with_null_terminated_current_folder() {
    let mut opts = HashMap::new();
    opts.insert("multiple".into(), ov(true));
    opts.insert("directory".into(), ov(false));
    opts.insert("modal".into(), ov(true));
    opts.insert("accept_label".into(), ov("Choose"));
    opts.insert("current_folder".into(), ov(b"/home/gigas/docs\0".to_vec()));
    opts.insert("unknown_future_key".into(), ov(42_u32));

    let req = parse_open_options("org.app.Test".into(), "Open".into(), &opts).expect("parsed");
    assert_eq!(req.app_id, "org.app.Test");
    assert_eq!(req.title, "Open");
    assert!(req.multiple);
    assert!(!req.directory);
    assert!(req.modal);
    assert_eq!(req.accept_label.as_deref(), Some("Choose"));
    assert_eq!(req.current_folder, Some(PathBuf::from("/home/gigas/docs")));
}

#[test]
fn parses_save_file_and_save_files_options() {
    let mut save_opts = HashMap::new();
    save_opts.insert("current_name".into(), ov("out.txt"));
    save_opts.insert("current_folder".into(), ov(b"/tmp/dir\0".to_vec()));
    save_opts.insert("current_file".into(), ov(b"/tmp/dir/old.txt\0".to_vec()));

    let save_req =
        parse_save_options("org.app.Save".into(), "Save".into(), &save_opts).expect("save ok");
    assert_eq!(save_req.current_name.as_deref(), Some("out.txt"));
    assert_eq!(save_req.current_folder, Some(PathBuf::from("/tmp/dir")));
    assert_eq!(
        save_req.current_file,
        Some(PathBuf::from("/tmp/dir/old.txt"))
    );

    let mut batch_opts = HashMap::new();
    batch_opts.insert("current_folder".into(), ov(b"/tmp/batch\0".to_vec()));
    batch_opts.insert(
        "files".into(),
        ov(vec![b"a.png\0".to_vec(), b"b.jpg\0".to_vec()]),
    );

    let batch_req =
        parse_save_files_options("org.app.Batch".into(), "Save all".into(), &batch_opts)
            .expect("batch ok");
    assert_eq!(batch_req.current_folder, Some(PathBuf::from("/tmp/batch")));
    assert_eq!(batch_req.files, vec!["a.png", "b.jpg"]);
}

#[test]
fn rejects_wrong_option_types() {
    let mut opts = HashMap::new();
    opts.insert("multiple".into(), ov("not-a-bool"));
    assert!(parse_open_options(String::new(), String::new(), &opts).is_err());

    let mut bad_path = HashMap::new();
    bad_path.insert("current_folder".into(), ov(b"/bad\0interior\0".to_vec()));
    assert!(parse_open_options(String::new(), String::new(), &bad_path).is_err());
}

#[test]
fn encodes_success_and_cancelled_portal_results() {
    let (code, map) =
        encode_portal_result(FileChooserResult::success(vec!["file:///tmp/a".into()]))
            .expect("encode ok");
    assert_eq!(code, 0);
    let uris = Vec::<String>::try_from(map.get("uris").expect("uris").try_clone().unwrap())
        .expect("string array");
    assert_eq!(uris, vec!["file:///tmp/a"]);

    let (cancel_code, cancel_map) =
        encode_portal_result(FileChooserResult::cancelled()).expect("encode cancel");
    assert_eq!(cancel_code, 1);
    assert!(cancel_map.is_empty());
}
