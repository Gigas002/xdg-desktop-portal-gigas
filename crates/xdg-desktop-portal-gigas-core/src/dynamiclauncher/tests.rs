use std::collections::BTreeMap;
use std::path::Path;

use super::*;

fn request(editable_name: bool) -> LauncherRequest {
    LauncherRequest {
        app_id: "org.web.Browser".into(),
        name: "Mail".into(),
        launcher_type: LauncherType::Webapp,
        target: Some("https://mail.example.org".into()),
        editable_name,
    }
}

#[test]
fn launcher_types_come_from_their_bits() {
    assert_eq!(
        LauncherType::from_bits(1).unwrap(),
        LauncherType::Application
    );
    assert_eq!(LauncherType::from_bits(2).unwrap().as_str(), "webapp");
    assert!(LauncherType::from_bits(3).is_err());
    assert_eq!(SUPPORTED_LAUNCHER_TYPES, 3);
}

#[test]
fn the_first_line_is_the_name_and_nothing_cancels() {
    let req = request(true);
    assert_eq!(
        parse_prepare_output("  Webmail \nmore\n", &req).as_deref(),
        Some("Webmail")
    );
    assert_eq!(parse_prepare_output("", &req), None);
    assert_eq!(parse_prepare_output("   \n", &req), None);
}

#[test]
fn a_name_that_may_not_change_stays_the_suggested_one() {
    assert_eq!(
        parse_prepare_output("Renamed\n", &request(false)).as_deref(),
        Some("Mail")
    );
}

#[test]
fn only_allow_grants_a_token() {
    assert!(parse_token_output("allow\n"));
    for denied in ["", "deny", "Allow", "allow please"] {
        assert!(!parse_token_output(denied), "{denied:?}");
    }
}

#[test]
fn each_mode_gets_its_variables() {
    let out = Path::new("/t/out");
    let env = BTreeMap::new();
    let req = request(false);
    let inv = build_dynamiclauncher_invocation(
        "s".into(),
        LauncherJob::Prepare {
            request: &req,
            icon_file: Some(Path::new("/t/icon")),
        },
        out,
        false,
        &env,
    )
    .unwrap();
    assert_eq!(inv.env["XDP_GIGAS_MODE"], "prepare");
    assert_eq!(inv.env["XDP_GIGAS_NAME"], "Mail");
    assert_eq!(inv.env["XDP_GIGAS_LAUNCHER_TYPE"], "webapp");
    assert_eq!(inv.env["XDP_GIGAS_TARGET"], "https://mail.example.org");
    assert_eq!(inv.env["XDP_GIGAS_EDITABLE_NAME"], "0");
    assert_eq!(inv.env["XDP_GIGAS_ICON_FILE"], "/t/icon");

    let inv = build_dynamiclauncher_invocation(
        "s".into(),
        LauncherJob::Token { app_id: "org.a" },
        out,
        false,
        &env,
    )
    .unwrap();
    assert_eq!(inv.env["XDP_GIGAS_MODE"], "token");
    assert_eq!(inv.env["XDP_GIGAS_APP_ID"], "org.a");
    assert!(!inv.env.contains_key("XDP_GIGAS_NAME"));
    assert!(matches!(
        build_dynamiclauncher_invocation(
            "".into(),
            LauncherJob::Token { app_id: "a" },
            out,
            false,
            &env
        ),
        Err(CoreError::EmptyScriptCommand)
    ));
}
