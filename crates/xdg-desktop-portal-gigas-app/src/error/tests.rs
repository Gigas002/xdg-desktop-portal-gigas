use super::*;

#[test]
fn script_not_found_lists_script_and_searched_paths() {
    let err = AppError::ScriptNotFound {
        script: PathBuf::from("chooser.sh"),
        searched: vec![
            PathBuf::from("/cfg/chooser.sh"),
            PathBuf::from("/cfg/scripts/chooser.sh"),
        ],
    };
    let msg = err.to_string();
    assert!(msg.contains("chooser.sh"));
    assert!(msg.contains("/cfg/chooser.sh"));
    assert!(msg.contains("/cfg/scripts/chooser.sh"));
}

#[test]
fn script_failed_includes_status_and_stderr() {
    let err = AppError::ScriptFailed {
        command: PathBuf::from("/cfg/chooser.sh"),
        status: Some(127),
        stderr: "yazi: command not found\n".into(),
    };
    let msg = err.to_string();
    assert!(msg.contains("/cfg/chooser.sh"));
    assert!(msg.contains("127"));
    assert!(msg.contains("yazi: command not found"));

    let signaled = AppError::ScriptFailed {
        command: PathBuf::from("/cfg/chooser.sh"),
        status: None,
        stderr: String::new(),
    };
    assert!(signaled.to_string().contains("terminated by signal"));
}
