use std::collections::BTreeMap;
use std::path::Path;

use super::*;

#[test]
fn the_invocation_carries_the_reason() {
    let req = AccountRequest {
        app_id: "org.test.App".into(),
        reason: "To sign\nyour recipes".into(),
    };
    let inv = build_account_invocation(
        "/s/account.sh".into(),
        &req,
        Path::new("/t/out"),
        false,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(inv.env["XDP_GIGAS_MODE"], "account");
    assert_eq!(inv.env["XDP_GIGAS_REASON"], "To sign your recipes");
    assert_eq!(inv.env["XDP_GIGAS_OUT"], "/t/out");
    assert!(matches!(
        build_account_invocation("".into(), &req, Path::new("o"), false, &BTreeMap::new()),
        Err(CoreError::EmptyScriptCommand)
    ));
}

#[test]
fn lines_give_the_user_s_information_and_a_path_becomes_a_uri() {
    let info = parse_account_output("id=gigas\nname=Gi Gas\nimage=/home/gigas/.face pic\n")
        .unwrap()
        .unwrap();
    assert_eq!(info.id, "gigas");
    assert_eq!(info.name, "Gi Gas");
    assert_eq!(
        info.image.as_deref(),
        Some("file:///home/gigas/.face%20pic")
    );
    let info = parse_account_output("id=u\nimage=file:///a.png\n")
        .unwrap()
        .unwrap();
    assert_eq!(info.image.as_deref(), Some("file:///a.png"));
    assert_eq!(
        parse_account_output("id=u\nimage=\n")
            .unwrap()
            .unwrap()
            .image,
        None
    );
}

#[test]
fn nothing_written_is_a_decline() {
    assert_eq!(parse_account_output("").unwrap(), None);
    assert_eq!(parse_account_output("\n \n").unwrap(), None);
}

#[test]
fn bad_lines_are_rejected() {
    for bad in [
        "id gigas",
        "email=a@x.org",
        "image=relative.png",
        "image=https://x/a.png",
    ] {
        assert!(parse_account_output(bad).is_err(), "{bad}");
    }
}
