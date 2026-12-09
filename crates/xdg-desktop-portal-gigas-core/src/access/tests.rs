use super::*;

#[test]
fn parses_grant_deny_empty_and_rejects_invalid_tokens() {
    assert_eq!(
        parse_access_output("grant\n").unwrap(),
        AccessDecision::Granted
    );
    assert_eq!(
        parse_access_output("ALLOW").unwrap(),
        AccessDecision::Granted
    );
    assert_eq!(parse_access_output("").unwrap(), AccessDecision::Denied);
    assert_eq!(
        parse_access_output("deny\n").unwrap(),
        AccessDecision::Denied
    );
    assert!(parse_access_output("maybe").is_err());
}

#[test]
fn builds_access_invocation() {
    let inv = build_access_invocation(
        PathBuf::from("/bin/access.sh"),
        &AccessRequest {
            app_id: "org.example.App".into(),
            title: "Allow Camera?".into(),
            subtitle: "App wants access".into(),
            body: "Details".into(),
            grant_label: Some("Allow".into()),
            deny_label: Some("Deny".into()),
            modal: true,
        },
        Path::new("/tmp/out"),
        false,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(inv.env.get("XDP_GIGAS_TITLE").unwrap(), "Allow Camera?");
    assert_eq!(inv.env.get("XDP_GIGAS_GRANT_LABEL").unwrap(), "Allow");
}
