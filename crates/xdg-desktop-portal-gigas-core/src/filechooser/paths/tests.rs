use super::*;

#[test]
fn candidate_start_dirs_follows_mode_precedence() {
    let suggested = Path::new("/suggested");
    let last = Path::new("/last");
    let default = Path::new("/home/gigas");

    assert_eq!(
        candidate_start_dirs(
            StartDirMode::Suggested,
            Some(suggested),
            Some(last),
            default
        ),
        vec![PathBuf::from("/suggested"), PathBuf::from("/home/gigas")]
    );
    assert_eq!(
        candidate_start_dirs(StartDirMode::Default, Some(suggested), Some(last), default),
        vec![PathBuf::from("/home/gigas")]
    );
    assert_eq!(
        candidate_start_dirs(StartDirMode::Last, Some(suggested), Some(last), default),
        vec![PathBuf::from("/last"), PathBuf::from("/home/gigas")]
    );
    // Relative suggested path is ignored.
    assert_eq!(
        candidate_start_dirs(
            StartDirMode::Suggested,
            Some(Path::new("relative/dir")),
            None,
            default
        ),
        vec![PathBuf::from("/home/gigas")]
    );
}

#[test]
fn resolve_save_target_name_prefers_current_file_and_strips_traversal() {
    assert_eq!(
        resolve_save_target_name(Some(Path::new("/home/gigas/doc.pdf")), Some("fallback.txt")),
        "doc.pdf"
    );
    assert_eq!(
        resolve_save_target_name(None, Some("../../etc/passwd")),
        "passwd"
    );
    assert_eq!(
        resolve_save_target_name(None, Some("..")),
        DEFAULT_SAVE_FILENAME
    );
    assert_eq!(
        resolve_save_target_name(None, Some("")),
        DEFAULT_SAVE_FILENAME
    );
    assert_eq!(resolve_save_target_name(None, None), DEFAULT_SAVE_FILENAME);
}

#[test]
fn unique_path_in_dir_avoids_collisions_and_preserves_extensions() {
    let dir = Path::new("/tmp/save");
    let existing: HashSet<PathBuf> = [
        dir.join("report.txt"),
        dir.join("report_1.txt"),
        dir.join(".env"),
        dir.join("README"),
    ]
    .into_iter()
    .collect();

    assert_eq!(
        unique_path_in_dir(dir, "report.txt", |p| existing.contains(p)).expect("unique"),
        dir.join("report_2.txt")
    );
    assert_eq!(
        unique_path_in_dir(dir, ".env", |p| existing.contains(p)).expect("unique dotfile"),
        dir.join(".env_1")
    );
    assert_eq!(
        unique_path_in_dir(dir, "README", |p| existing.contains(p)).expect("unique no ext"),
        dir.join("README_1")
    );
    assert!(matches!(
        unique_path_in_dir(Path::new("relative"), "a.txt", |_| false),
        Err(CoreError::InvalidPath { .. })
    ));
}

#[test]
fn build_save_files_paths_sanitizes_and_deduplicates_within_batch() {
    let dir = Path::new("/home/gigas/Downloads");
    let existing = HashSet::from([dir.join("a.txt")]);
    let files = vec![
        "../a.txt".to_string(),
        "a.txt".to_string(),
        "sub/dir/b.png".to_string(),
        "..".to_string(),
    ];

    let out = build_save_files_paths(dir, &files, |p| existing.contains(p)).expect("paths");
    assert_eq!(
        out,
        vec![
            dir.join("a_1.txt"),
            dir.join("a_2.txt"),
            dir.join("b.png"),
            dir.join(DEFAULT_SAVE_FILENAME),
        ]
    );
}

#[test]
fn build_save_files_paths_rejects_excessive_count() {
    let files = vec!["f.txt".to_string(); MAX_SAVE_FILES_COUNT + 1];
    assert!(matches!(
        build_save_files_paths(Path::new("/tmp"), &files, |_| false),
        Err(CoreError::TooManyFiles { .. })
    ));
}

#[test]
fn resolve_save_target_name_bounds_overlong_filenames_within_linux_name_max() {
    // Regression: overlong current_name (>255 bytes) previously bypassed filename length limits
    // and failed with ENAMETOOLONG when creating save placeholder files.
    let long = format!("{}.txt", "я".repeat(200)); // 404 UTF-8 bytes
    let resolved = resolve_save_target_name(None, Some(&long));
    assert!(
        resolved.len() <= 200,
        "resolved length {} exceeded 200 bytes",
        resolved.len()
    );
    assert!(resolved.ends_with(".txt"));
}
