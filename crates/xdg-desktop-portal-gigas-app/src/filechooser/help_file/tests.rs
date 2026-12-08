use super::*;

#[test]
fn creates_unique_help_file_and_cleans_up_on_drop() {
    let dir = tempfile::tempdir().expect("tempdir");
    let existing = dir.path().join("doc.txt");
    fs::write(&existing, "important user data").expect("seed existing");

    let created_path = {
        let guard = HelpFileGuard::create(dir.path(), "doc.txt").expect("create");
        assert_eq!(guard.path(), dir.path().join("doc_1.txt"));
        let contents = fs::read_to_string(guard.path()).expect("read help");
        assert!(contents.contains("How to save this file"));
        guard.path().to_path_buf()
    };

    assert!(
        !created_path.exists(),
        "placeholder must be deleted on drop"
    );
    assert_eq!(
        fs::read_to_string(&existing).expect("existing untouched"),
        "important user data"
    );
}

#[test]
fn keep_preserves_the_placeholder_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let guard = HelpFileGuard::create(dir.path(), "keep.txt").expect("create");
    let path = guard.path().to_path_buf();
    guard.keep();
    assert!(path.exists(), "kept placeholder must stay on disk");
}

#[test]
fn create_handles_overlong_suggested_filename_without_enametoolong() {
    // Regression: creating a placeholder for a 400-byte suggested name previously failed with
    // ENAMETOOLONG on Linux filesystems (NAME_MAX = 255).
    let dir = tempfile::tempdir().expect("tempdir");
    let huge = format!("{}.pdf", "a".repeat(400));
    let guard = HelpFileGuard::create(dir.path(), &huge).expect("bounded filename succeeds");
    assert!(guard.path().exists());
    assert!(
        guard
            .path()
            .file_name()
            .expect("filename")
            .as_encoded_bytes()
            .len()
            <= 255
    );
}
