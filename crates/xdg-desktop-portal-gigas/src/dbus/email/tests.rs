use std::collections::HashMap;

use zbus::{OwnedVariant, Variant};

use super::email_request;

fn ov<'a>(value: impl Into<Variant<'a>>) -> OwnedVariant {
    value.into().try_into_owned().expect("owned")
}

#[test]
fn options_become_the_request_with_address_first() {
    let mut options = HashMap::new();
    options.insert("addresses".to_owned(), ov(vec!["b@x.org", "c@x.org"]));
    options.insert("address".to_owned(), ov("a@x.org"));
    options.insert("cc".to_owned(), ov(vec!["d@x.org"]));
    options.insert("subject".to_owned(), ov("Hi"));
    options.insert("body".to_owned(), ov("Body"));
    options.insert("attachments".to_owned(), ov(vec!["file:///tmp/a"]));
    options.insert("activation_token".to_owned(), ov("tok"));
    let req = email_request("org.test.App".into(), &options).unwrap();
    assert_eq!(req.to[0], "a@x.org");
    assert_eq!(req.to.len(), 3);
    assert_eq!(req.cc, ["d@x.org"]);
    assert_eq!((req.subject.as_str(), req.body.as_str()), ("Hi", "Body"));
    assert_eq!(req.attachments, ["file:///tmp/a"]);
}

#[test]
fn a_wrongly_typed_option_is_named() {
    let mut options = HashMap::new();
    options.insert("cc".to_owned(), ov("not-a-list"));
    let err = email_request(String::new(), &options).unwrap_err();
    assert!(err.contains("cc"), "{err}");
}
