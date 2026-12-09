use std::fs;
use std::os::unix::fs::PermissionsExt;

use crate::testing::{FakeBehavior, FakeScriptRunner};

use super::*;

fn setup_env() -> (tempfile::TempDir, FileChooserConfig) {
    let root = tempfile::tempdir().expect("tempdir");
    let cfg_dir = root.path().join("config");
    let default_dir = root.path().join("home");
    let state_dir = root.path().join("state");
    fs::create_dir_all(&cfg_dir).expect("mkdir cfg");
    fs::create_dir_all(&default_dir).expect("mkdir home");

    let script = cfg_dir.join("chooser.sh");
    fs::write(&script, "#!/bin/sh\n").expect("write stub script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");

    let config = FileChooserConfig {
        enabled: true,
        script: PathBuf::from("chooser.sh"),
        script_dirs: vec![cfg_dir],
        default_dir,
        state_dir,
        open_mode: StartDirMode::Suggested,
        save_mode: StartDirMode::Suggested,
        create_help_file: true,
        debug: false,
        extra_env: BTreeMap::new(),
    };
    (root, config)
}

#[test]
fn open_file_returns_encoded_uris_and_records_last_dir() {
    let (root, mut config) = setup_env();
    config.open_mode = StartDirMode::Last;

    let work = root.path().join("work");
    fs::create_dir(&work).expect("mkdir work");
    let file_a = work.join("hello world.txt");
    let file_b = work.join("100%.txt");
    fs::write(&file_a, "a").expect("write a");
    fs::write(&file_b, "b").expect("write b");

    let runner = FakeScriptRunner::new(FakeBehavior::SelectPaths(vec![
        file_a.clone(),
        file_b.clone(),
    ]));
    let service = FileChooserService::new(config.clone(), runner.clone());

    let req = OpenFileRequest {
        app_id: "org.test.App".into(),
        title: "Pick files".into(),
        multiple: true,
        ..OpenFileRequest::default()
    };

    let res = service
        .open_file(&req, &CancelToken::new())
        .expect("open ok");
    assert_eq!(res.response, PortalResponse::Success);
    assert_eq!(res.uris.len(), 2);
    assert!(res.uris[0].ends_with("/hello%20world.txt"));
    assert!(res.uris[1].ends_with("/100%25.txt"));

    // Second call with Last mode should start in `work`.
    let _ = service
        .open_file(&req, &CancelToken::new())
        .expect("second open ok");
    let calls = runner.recorded();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        calls[0].env.get("XDP_GIGAS_PATH"),
        Some(&config.default_dir.as_os_str().to_os_string())
    );
    assert_eq!(
        calls[1].env.get("XDP_GIGAS_PATH"),
        Some(&work.as_os_str().to_os_string())
    );
}

#[test]
fn open_file_empty_output_and_cancel_return_cancelled() {
    let (_root, config) = setup_env();

    let empty_service =
        FileChooserService::new(config.clone(), FakeScriptRunner::new(FakeBehavior::Empty));
    let res = empty_service
        .open_file(&OpenFileRequest::default(), &CancelToken::new())
        .expect("cancelled ok");
    assert_eq!(res, FileChooserResult::cancelled());

    let cancel_service =
        FileChooserService::new(config, FakeScriptRunner::new(FakeBehavior::Cancelled));
    let res = cancel_service
        .open_file(&OpenFileRequest::default(), &CancelToken::new())
        .expect("cancelled ok");
    assert_eq!(res, FileChooserResult::cancelled());
}

#[test]
fn save_file_creates_and_cleans_help_file_unless_selected() {
    let (root, config) = setup_env();
    let other_target = root.path().join("home").join("chosen_other.txt");
    fs::write(&other_target, "existing").expect("write");

    // Case 1: user picks a different file -> temporary help file must be deleted.
    let runner_other = FakeScriptRunner::new(FakeBehavior::SelectPaths(vec![other_target.clone()]));
    let svc_other = FileChooserService::new(config.clone(), runner_other.clone());
    let req = SaveFileRequest {
        title: "Save".into(),
        current_name: Some("draft.txt".into()),
        ..SaveFileRequest::default()
    };
    let res = svc_other
        .save_file(&req, &CancelToken::new())
        .expect("save ok");
    assert_eq!(res.response, PortalResponse::Success);
    assert!(res.uris[0].ends_with("/chosen_other.txt"));
    assert!(
        !config.default_dir.join("draft.txt").exists(),
        "unused help file must be removed"
    );

    // Case 2: user selects the generated help file -> help file is kept.
    let runner_same = FakeScriptRunner::new(FakeBehavior::SelectSuggestedPath);
    let svc_same = FileChooserService::new(config.clone(), runner_same);
    let res2 = svc_same
        .save_file(&req, &CancelToken::new())
        .expect("save ok");
    assert_eq!(res2.response, PortalResponse::Success);
    assert!(
        config.default_dir.join("draft.txt").exists(),
        "selected help file must remain on disk"
    );
}

#[test]
fn save_file_rejects_directory_target_and_removes_help_file() {
    let (_root, config) = setup_env();
    let runner = FakeScriptRunner::new(FakeBehavior::SelectPaths(vec![config.default_dir.clone()]));
    let svc = FileChooserService::new(config.clone(), runner);

    let req = SaveFileRequest {
        current_name: Some("report.pdf".into()),
        ..SaveFileRequest::default()
    };
    let err = svc
        .save_file(&req, &CancelToken::new())
        .expect_err("directory must be rejected");
    assert!(matches!(err, AppError::InvalidTarget { .. }));
    assert!(!config.default_dir.join("report.pdf").exists());
}

#[test]
fn save_files_builds_safe_non_colliding_uris_in_chosen_dir() {
    let (root, config) = setup_env();
    let target_dir = root.path().join("downloads");
    fs::create_dir(&target_dir).expect("mkdir downloads");
    fs::write(target_dir.join("photo.png"), "existing").expect("seed collision");

    let runner = FakeScriptRunner::new(FakeBehavior::SelectPaths(vec![target_dir.clone()]));
    let svc = FileChooserService::new(config, runner);
    let req = SaveFilesRequest {
        title: "Save batch".into(),
        files: vec!["../photo.png".into(), "notes.txt".into()],
        ..SaveFilesRequest::default()
    };

    let res = svc
        .save_files(&req, &CancelToken::new())
        .expect("save_files ok");
    assert_eq!(res.response, PortalResponse::Success);
    assert_eq!(res.uris.len(), 2);
    assert!(res.uris[0].ends_with("/downloads/photo_1.png"));
    assert!(res.uris[1].ends_with("/downloads/notes.txt"));
}

#[test]
fn script_failure_returns_app_error() {
    let (_root, config) = setup_env();
    let runner = FakeScriptRunner::new(FakeBehavior::Fail {
        status: Some(2),
        stderr: "boom".into(),
    });
    let svc = FileChooserService::new(config, runner);

    let err = svc
        .open_file(&OpenFileRequest::default(), &CancelToken::new())
        .expect_err("must fail");
    assert!(matches!(
        err,
        AppError::ScriptFailed {
            status: Some(2),
            ..
        }
    ));
}

#[test]
fn bounded_output_reader_rejects_oversized_chooser_output() {
    // Regression: read_bounded_output previously did an unbounded fs::read of the script output.
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("huge.out");
    fs::write(&out, vec![b'a'; 128]).expect("write");

    assert!(read_bounded_output(&out, 128).is_ok());
    assert!(matches!(
        read_bounded_output(&out, 64),
        Err(AppError::OutputTooLarge { max_bytes: 64, .. })
    ));
}
