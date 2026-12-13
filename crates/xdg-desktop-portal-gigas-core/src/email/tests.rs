use std::collections::BTreeMap;
use std::path::Path;

use super::*;

fn files() -> EmailFiles<'static> {
    EmailFiles {
        out: Path::new("/t/out"),
        body: Path::new("/t/body"),
        attachments: Path::new("/t/attachments"),
    }
}

#[test]
fn the_invocation_carries_recipients_subject_and_files() {
    let req = EmailRequest {
        app_id: "org.test.Mail".into(),
        to: vec!["a@x.org".into(), " ".into(), "b@x.org\n".into()],
        cc: vec!["c@x.org".into()],
        bcc: Vec::new(),
        subject: "Hi\tthere".into(),
        ..EmailRequest::default()
    };
    let inv = build_email_invocation("/s/email.sh".into(), &req, files(), false, &BTreeMap::new())
        .unwrap();
    let env = |k: &str| inv.env[k].to_str().unwrap().to_owned();
    assert_eq!(env("XDP_GIGAS_MODE"), "email");
    assert_eq!(env("XDP_GIGAS_TO"), "a@x.org\nb@x.org");
    assert_eq!(env("XDP_GIGAS_CC"), "c@x.org");
    assert_eq!(env("XDP_GIGAS_BCC"), "");
    assert_eq!(env("XDP_GIGAS_SUBJECT"), "Hi there");
    assert_eq!(env("XDP_GIGAS_BODY_FILE"), "/t/body");
    assert_eq!(env("XDP_GIGAS_ATTACHMENTS_FILE"), "/t/attachments");
    assert_eq!(env("XDP_GIGAS_OUT"), "/t/out");
}

#[test]
fn the_body_keeps_lines_and_tabs_but_not_other_controls_and_is_bounded() {
    assert_eq!(email_body("a\n\tb\u{1b}[31m\r\n"), "a\n\tb[31m\n");
    let long = "é".repeat(MAX_BODY_BYTES);
    let cut = email_body(&long);
    assert!(cut.len() <= MAX_BODY_BYTES && cut.len() > MAX_BODY_BYTES - 2);
}

#[test]
fn attachments_become_a_path_list() {
    let list = attachment_list(&[
        "file:///home/u/a%20b.pdf".into(),
        "file:///tmp/c.txt".into(),
    ])
    .unwrap();
    assert_eq!(list, b"/home/u/a b.pdf\n/tmp/c.txt\n");
    assert_eq!(attachment_list(&[]).unwrap(), b"");
}

#[test]
fn a_remote_or_newline_attachment_is_rejected() {
    assert!(matches!(
        attachment_list(&["https://x.org/a".into()]),
        Err(CoreError::InvalidUri { .. })
    ));
    assert!(matches!(
        attachment_list(&["file:///tmp/a%0Ab".into()]),
        Err(CoreError::InvalidPath { .. })
    ));
}

#[test]
fn output_is_empty_when_composed_and_cancel_when_cancelled() {
    assert_eq!(parse_email_output("").unwrap(), EmailDecision::Composed);
    assert_eq!(parse_email_output("\n").unwrap(), EmailDecision::Composed);
    assert_eq!(
        parse_email_output("cancel\n").unwrap(),
        EmailDecision::Cancelled
    );
    assert!(parse_email_output("sent").is_err());
}

#[test]
fn an_empty_script_is_rejected() {
    let err = build_email_invocation(
        "".into(),
        &EmailRequest::default(),
        files(),
        false,
        &BTreeMap::new(),
    );
    assert!(matches!(err, Err(CoreError::EmptyScriptCommand)));
}
