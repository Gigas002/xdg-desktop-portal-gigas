use super::*;

#[test]
fn missing_state_returns_none_and_atomic_write_roundtrips() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = StateStore::new(dir.path().join("state"));

    assert_eq!(store.read_last_dir().expect("missing"), None);

    let target = PathBuf::from("/home/gigas/Projects/my app");
    store.write_last_dir(&target).expect("write");
    assert_eq!(store.read_last_dir().expect("read"), Some(target));
}

#[test]
fn corrupted_or_relative_last_dir_is_ignored() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = StateStore::new(dir.path().to_path_buf());
    fs::write(dir.path().join(LAST_DIR_FILE), "relative/path\n").expect("write");
    assert_eq!(store.read_last_dir().expect("corrupt ignored"), None);
}

#[test]
fn record_selection_stores_dir_or_file_parent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let work = dir.path().join("work");
    fs::create_dir(&work).expect("mkdir");
    let file = work.join("note.md");
    fs::write(&file, "hi").expect("write");

    let store = StateStore::new(dir.path().join("state"));
    store.record_selection(&file);
    assert_eq!(store.read_last_dir().expect("parent"), Some(work.clone()));

    let sub = work.join("sub");
    fs::create_dir(&sub).expect("mkdir sub");
    store.record_selection(&sub);
    assert_eq!(store.read_last_dir().expect("dir"), Some(sub));
}

#[test]
fn oversized_last_dir_state_file_is_ignored_without_unbounded_read() {
    // Regression: read_last_dir previously called unbounded fs::read on last_dir.
    let dir = tempfile::tempdir().expect("tempdir");
    let store = StateStore::new(dir.path().to_path_buf());
    let mut huge = vec![b'/'];
    huge.resize(MAX_LAST_DIR_BYTES + 16, b'a');
    fs::write(dir.path().join(LAST_DIR_FILE), huge).expect("write oversized");
    assert_eq!(store.read_last_dir().expect("ignored safely"), None);
}
