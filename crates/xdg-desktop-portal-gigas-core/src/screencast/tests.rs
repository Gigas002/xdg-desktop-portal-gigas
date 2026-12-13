use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::*;

fn env(inv: &ScriptInvocation, key: &str) -> OsString {
    inv.env.get(key).cloned().unwrap_or_default()
}

#[test]
fn requested_types_keep_monitors_and_windows_and_default_to_monitors() {
    assert_eq!(SourceTypes::requested(0).as_csv(), "monitor");
    assert_eq!(SourceTypes::requested(4).as_csv(), "monitor");
    assert_eq!(SourceTypes::requested(2).as_csv(), "window");
    assert_eq!(SourceTypes::requested(7).as_csv(), "monitor,window");
    assert_eq!(SourceTypes::AVAILABLE.bits(), 3);
}

#[test]
fn cursor_metadata_falls_back_to_embedded() {
    assert_eq!(CursorMode::requested(0), CursorMode::Hidden);
    assert_eq!(CursorMode::requested(1), CursorMode::Hidden);
    assert_eq!(CursorMode::requested(2), CursorMode::Embedded);
    assert_eq!(CursorMode::requested(4), CursorMode::Embedded);
    assert_eq!(CursorMode::AVAILABLE, 3);
}

#[test]
fn the_invocation_carries_the_request() {
    let req = ScreenCastRequest {
        app_id: "org.test.App".into(),
        types: SourceTypes::requested(3),
        cursor: CursorMode::Embedded,
        persist_mode: 2,
        restore: Some("output DP-1".into()),
    };
    let inv = build_screencast_invocation(
        PathBuf::from("/s/screencast.sh"),
        &req,
        Path::new("/tmp/out"),
        false,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(env(&inv, "XDP_GIGAS_MODE"), "screencast");
    assert_eq!(env(&inv, "XDP_GIGAS_TYPES"), "monitor,window");
    assert_eq!(env(&inv, "XDP_GIGAS_CURSOR"), "embedded");
    assert_eq!(env(&inv, "XDP_GIGAS_PERSIST"), "2");
    assert_eq!(env(&inv, "XDP_GIGAS_RESTORE"), "output DP-1");
    assert_eq!(env(&inv, "XDP_GIGAS_OUT"), "/tmp/out");
    assert_eq!(env(&inv, "XDP_GIGAS_APP_ID"), "org.test.App");
    assert!(inv.args.contains(&OsString::from("--restore")));
}

#[test]
fn restore_text_is_sanitized_and_empty_without_one() {
    let req = ScreenCastRequest {
        restore: Some("output\nDP-1\u{1b}".into()),
        ..ScreenCastRequest::default()
    };
    let inv =
        build_screencast_invocation("s".into(), &req, Path::new("o"), false, &BTreeMap::new())
            .unwrap();
    assert_eq!(env(&inv, "XDP_GIGAS_RESTORE"), "output DP-1");
    let inv = build_screencast_invocation(
        "s".into(),
        &ScreenCastRequest::default(),
        Path::new("o"),
        false,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(env(&inv, "XDP_GIGAS_RESTORE"), "");
    assert!(!inv.args.contains(&OsString::from("--restore")));
}

#[test]
fn an_empty_script_is_rejected() {
    let err = build_screencast_invocation(
        PathBuf::new(),
        &ScreenCastRequest::default(),
        Path::new("o"),
        false,
        &BTreeMap::new(),
    );
    assert!(matches!(err, Err(CoreError::EmptyScriptCommand)));
}

#[test]
fn the_node_id_is_a_positive_integer() {
    assert_eq!(parse_node_id("42\n").unwrap(), 42);
    assert_eq!(parse_node_id("  7 ").unwrap(), 7);
    for bad in ["", "0", "-3", "node 42", "4x"] {
        let err = parse_node_id(bad).unwrap_err();
        assert!(err.to_string().contains("PipeWire node id"), "{bad}: {err}");
    }
}

#[test]
fn a_selection_is_a_type_and_restore_text() {
    let both = SourceTypes::requested(3);
    let sel = parse_selection("monitor output DP-1\n", both)
        .unwrap()
        .unwrap();
    assert_eq!(sel.source_type, SourceType::Monitor);
    assert_eq!(sel.restore, "output DP-1");
    let sel = parse_selection("\n window  toplevel abc \n", both)
        .unwrap()
        .unwrap();
    assert_eq!(sel.source_type, SourceType::Window);
    assert_eq!(sel.restore, "toplevel abc");
    let sel = parse_selection("monitor", both).unwrap().unwrap();
    assert_eq!(sel.restore, "");
    assert_eq!(parse_selection(" \n", both).unwrap(), None);
}

#[test]
fn a_selection_of_an_unknown_or_unaccepted_type_is_rejected() {
    let both = SourceTypes::requested(3);
    let err = parse_selection("virtual x", both).unwrap_err();
    assert!(err.to_string().contains("monitor"), "{err}");
    let monitors = SourceTypes::requested(1);
    let err = parse_selection("window toplevel abc", monitors).unwrap_err();
    assert!(err.to_string().contains("accepts only monitor"), "{err}");
}
