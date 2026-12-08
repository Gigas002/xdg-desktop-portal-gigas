use std::os::unix::fs::PermissionsExt;

use super::*;

#[test]
fn resolves_bare_script_in_priority_order() {
    let dir = tempfile::tempdir().expect("tempdir");
    let primary = dir.path().join("config");
    let secondary = primary.join("scripts");
    fs::create_dir_all(&secondary).expect("mkdirs");

    let second_script = secondary.join("chooser.sh");
    fs::write(&second_script, "#!/bin/sh\n").expect("write");
    fs::set_permissions(&second_script, fs::Permissions::from_mode(0o755)).expect("chmod");

    let dirs = vec![primary.clone(), secondary.clone()];
    assert_eq!(
        resolve_script(Path::new("chooser.sh"), &dirs).expect("found in secondary"),
        second_script
    );

    let first_script = primary.join("chooser.sh");
    fs::write(&first_script, "#!/bin/sh\n").expect("write");
    fs::set_permissions(&first_script, fs::Permissions::from_mode(0o755)).expect("chmod");

    assert_eq!(
        resolve_script(Path::new("chooser.sh"), &dirs).expect("primary overrides secondary"),
        first_script
    );
}

#[test]
fn rejects_missing_non_executable_and_directory_scripts() {
    let dir = tempfile::tempdir().expect("tempdir");
    let dirs = vec![dir.path().to_path_buf()];

    assert!(matches!(
        resolve_script(Path::new("nope.sh"), &dirs),
        Err(AppError::ScriptNotFound { .. })
    ));

    let non_exec = dir.path().join("plain.sh");
    fs::write(&non_exec, "#!/bin/sh\n").expect("write");
    fs::set_permissions(&non_exec, fs::Permissions::from_mode(0o644)).expect("chmod");
    assert!(matches!(
        resolve_script(&non_exec, &dirs),
        Err(AppError::ScriptNotExecutable { .. })
    ));

    let subdir = dir.path().join("dir.sh");
    fs::create_dir(&subdir).expect("mkdir");
    assert!(matches!(
        resolve_script(&subdir, &dirs),
        Err(AppError::ScriptNotRegularFile { .. })
    ));

    assert!(matches!(
        resolve_script(Path::new(""), &dirs),
        Err(AppError::Core(CoreError::EmptyScriptCommand))
    ));
}
