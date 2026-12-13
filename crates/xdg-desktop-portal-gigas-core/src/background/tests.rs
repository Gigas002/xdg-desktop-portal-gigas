use std::collections::BTreeMap;
use std::path::Path;

use super::*;

#[test]
fn app_states_parse_and_keep_the_most_active() {
    let states =
        parse_app_states("org.a background\nfirefox running\nfirefox active\nfirefox running\n\n")
            .unwrap();
    assert_eq!(states["org.a"], AppState::Background);
    assert_eq!(states["firefox"], AppState::Active);
    assert_eq!(states["firefox"].bits(), 2);
    assert!(parse_app_states("").unwrap().is_empty());
}

#[test]
fn a_bad_app_state_line_is_rejected() {
    for bad in ["firefox", "firefox sleeping"] {
        assert!(parse_app_states(bad).is_err(), "{bad}");
    }
}

#[test]
fn notify_choices_parse_and_nothing_is_allow_once() {
    assert_eq!(parse_notify_choice("allow\n").unwrap(), NotifyChoice::Allow);
    assert_eq!(parse_notify_choice("forbid").unwrap().bits(), 0);
    assert_eq!(parse_notify_choice("allow-once").unwrap().bits(), 2);
    assert_eq!(parse_notify_choice("").unwrap(), NotifyChoice::AllowOnce);
    assert!(parse_notify_choice("maybe").is_err());
}

#[test]
fn the_command_line_is_one_argument_per_line() {
    let args = vec!["flatpak".to_owned(), "run".to_owned(), "a b".to_owned()];
    assert_eq!(commandline_list(&args).unwrap(), "flatpak\nrun\na b\n");
    assert!(commandline_list(&["a\nb".to_owned()]).is_err());
}

#[test]
fn each_mode_gets_its_variables() {
    let out = Path::new("/t/out");
    let env = BTreeMap::new();
    let inv =
        build_background_invocation("s".into(), BackgroundJob::AppState, out, false, &env).unwrap();
    assert_eq!(inv.env["XDP_GIGAS_MODE"], "app-state");
    let inv = build_background_invocation(
        "s".into(),
        BackgroundJob::Notify {
            app_id: "org.a",
            name: "A\nApp",
        },
        out,
        false,
        &env,
    )
    .unwrap();
    assert_eq!(inv.env["XDP_GIGAS_MODE"], "notify");
    assert_eq!(inv.env["XDP_GIGAS_NAME"], "A App");
    let request = AutostartRequest {
        app_id: "org.a".into(),
        enable: true,
        commandline: vec!["a".into()],
        dbus_activatable: true,
    };
    let inv = build_background_invocation(
        "s".into(),
        BackgroundJob::Autostart {
            request: &request,
            commandline_file: Path::new("/t/cmd"),
        },
        out,
        false,
        &env,
    )
    .unwrap();
    assert_eq!(inv.env["XDP_GIGAS_MODE"], "autostart");
    assert_eq!(inv.env["XDP_GIGAS_ENABLE"], "1");
    assert_eq!(inv.env["XDP_GIGAS_DBUS_ACTIVATABLE"], "1");
    assert_eq!(inv.env["XDP_GIGAS_COMMANDLINE_FILE"], "/t/cmd");
    assert!(matches!(
        build_background_invocation("".into(), BackgroundJob::AppState, out, false, &env),
        Err(CoreError::EmptyScriptCommand)
    ));
}
